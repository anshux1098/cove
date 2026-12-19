use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rune::{Color, Image, ImageCache, OverlayHandle};

use crate::media::lyrics::{self, LyricsStatus, LyricsTrack};
use crate::state::{IslandState, MediaCommand, MediaState};

/// Spawns background Windows SMTC media integration + async album art & synced lyrics resolver.
pub fn spawn(overlay: OverlayHandle<IslandState>) -> Sender<MediaCommand> {
    let (tx, rx) = mpsc::channel::<MediaCommand>();

    std::thread::Builder::new()
        .name("cove-media".into())
        .spawn(move || {
            #[cfg(windows)]
            run_windows_media_loop(overlay, rx);
            #[cfg(not(windows))]
            {
                let _ = (overlay, rx);
            }
        })
        .ok();

    tx
}

#[cfg(windows)]
const FILETIME_UNIX_DIFF_TICKS: i64 = 116_444_736_000_000_000;

#[cfg(windows)]
fn now_filetime_ticks() -> Option<i64> {
    let dur = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    let unix_ticks = (dur.as_secs() as i64)
        .checked_mul(10_000_000)?
        .checked_add((dur.subsec_nanos() / 100) as i64)?;
    unix_ticks.checked_add(FILETIME_UNIX_DIFF_TICKS)
}

#[cfg(windows)]
fn run_windows_media_loop(overlay: OverlayHandle<IslandState>, rx: mpsc::Receiver<MediaCommand>) {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };

    let wake_handle = overlay.clone();
    let image_cache = ImageCache::new(Arc::new(move || {
        wake_handle.update(|_, _| {});
    }));

    let mut manager: Option<GlobalSystemMediaTransportControlsSessionManager> = None;
    let mut last_track_key = String::new();
    let mut cached_artwork: Option<Image> = None;
    let mut cached_accent: Option<Color> = None;
    let mut last_pushed: Option<(String, String, String, bool, bool, u64, u64)> = None;

    loop {
        if manager.is_none() {
            manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
                .and_then(|op| op.join())
                .ok();
        }

        while let Ok(cmd) = rx.try_recv() {
            if let Some(mgr) = &manager
                && let Ok(session) = mgr.GetCurrentSession()
            {
                match cmd {
                    MediaCommand::PlayPause => {
                        let _ = session.TryTogglePlayPauseAsync().and_then(|op| op.join());
                    }
                    MediaCommand::Next => {
                        let _ = session.TrySkipNextAsync().and_then(|op| op.join());
                    }
                    MediaCommand::Previous => {
                        let _ = session.TrySkipPreviousAsync().and_then(|op| op.join());
                    }
                    MediaCommand::SeekSeconds(secs) => {
                        let ticks = (secs.max(0.0) * 10_000_000.0).round() as i64;
                        let _ = session.TryChangePlaybackPositionAsync(ticks).and_then(|op| op.join());
                    }
                }
            }
        }

        let snapshot = match manager.as_ref().and_then(|m| m.GetCurrentSession().ok()) {
            Some(session) => {
                let props = session
                    .TryGetMediaPropertiesAsync()
                    .and_then(|op| op.join())
                    .ok();
                let title = props
                    .as_ref()
                    .and_then(|p| p.Title().ok())
                    .map(|s| s.to_string_lossy())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Unknown Track".into());
                let artist = props
                    .as_ref()
                    .and_then(|p| p.Artist().ok())
                    .map(|s| s.to_string_lossy())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Now Playing".into());
                let playing = session
                    .GetPlaybackInfo()
                    .and_then(|info| info.PlaybackStatus())
                    .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
                    .unwrap_or(false);
                let source_app = session
                    .SourceAppUserModelId()
                    .ok()
                    .map(|id| clean_app_name(&id.to_string_lossy()))
                    .unwrap_or_else(|| "Media".into());

                let mut position = 0.0f64;
                let mut duration = 0.0f64;
                if let Ok(tl) = session.GetTimelineProperties() {
                    if let Ok(pos_ts) = tl.Position() {
                        position = (pos_ts.Duration as f64 / 10_000_000.0).max(0.0);
                    }
                    if let Ok(end_ts) = tl.EndTime() {
                        duration = (end_ts.Duration as f64 / 10_000_000.0).max(0.0);
                    }
                    if playing
                        && let Ok(last_dt) = tl.LastUpdatedTime()
                        && last_dt.UniversalTime > FILETIME_UNIX_DIFF_TICKS
                        && let Some(now_ticks) = now_filetime_ticks()
                    {
                        let elapsed = (now_ticks - last_dt.UniversalTime) as f64 / 10_000_000.0;
                        if elapsed > 0.0 && elapsed < 3600.0 {
                            position += elapsed;
                        }
                    }
                }
                if duration > 0.0 {
                    position = position.min(duration);
                }

                let track_key = format!("{artist} — {title}");
                if track_key != last_track_key && title != "Unknown Track" {
                    last_track_key = track_key.clone();

                    // Decode real SMTC album art thumbnail & extract vibrant dominant color
                    if let Some(bytes) = props.as_ref().and_then(read_thumbnail_bytes) {
                        cached_accent = extract_dominant_color(&bytes);
                        let bytes_arc: Arc<[u8]> = Arc::from(bytes);
                        cached_artwork = Some(image_cache.load_scaled(bytes_arc, 64.0, 2.0));
                    } else {
                        cached_artwork = None;
                        cached_accent = None;
                    }

                    // Mark lyrics loading immediately, then resolve asynchronously off the polling loop
                    let tk_load = track_key.clone();
                    overlay.update(move |s, _| {
                        s.lyrics = LyricsTrack {
                            track_key: tk_load,
                            status: LyricsStatus::Loading,
                            ..Default::default()
                        };
                    });
                    let ov_lyrics = overlay.clone();
                    let a_clone = artist.clone();
                    let t_clone = title.clone();
                    std::thread::Builder::new()
                        .name("cove-lyrics".into())
                        .spawn(move || {
                            let resolved = lyrics::resolve_track_lyrics(
                                &a_clone,
                                &t_clone,
                                duration,
                                &track_key,
                            );
                            ov_lyrics.update(move |s, _| {
                                if s.media.track_key() == resolved.track_key {
                                    s.lyrics = resolved;
                                }
                            });
                        })
                        .ok();
                }

                MediaState {
                    title,
                    artist,
                    source_app,
                    playing,
                    available: true,
                    position_secs: position,
                    duration_secs: duration,
                    artwork: cached_artwork.clone(),
                    accent_color: cached_accent,
                }
            }
            None => {
                if !last_track_key.is_empty() {
                    last_track_key.clear();
                    cached_artwork = None;
                    cached_accent = None;
                }
                MediaState {
                    title: "No media playing".into(),
                    artist: "Windows SMTC".into(),
                    source_app: "Media".into(),
                    playing: false,
                    available: false,
                    position_secs: 0.0,
                    duration_secs: 0.0,
                    artwork: None,
                    accent_color: None,
                }
            }
        };

        let push_key = (
            snapshot.title.clone(),
            snapshot.artist.clone(),
            snapshot.source_app.clone(),
            snapshot.playing,
            snapshot.available,
            snapshot.position_secs as u64,
            snapshot.duration_secs as u64,
        );
        if snapshot.playing || last_pushed.as_ref() != Some(&push_key) {
            last_pushed = Some(push_key);
            overlay.update(move |s, _| {
                if !snapshot.available {
                    s.lyrics = LyricsTrack::default();
                }
                s.media = snapshot;
            });
        }

        std::thread::sleep(Duration::from_millis(400));
    }
}

#[cfg(windows)]
fn read_thumbnail_bytes(
    props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Option<Vec<u8>> {
    use windows::Storage::Streams::DataReader;

    let thumb_ref = props.Thumbnail().ok()?;
    let stream = thumb_ref.OpenReadAsync().ok()?.join().ok()?;
    let size_u64 = stream.Size().ok()?;
    if size_u64 == 0 || size_u64 > 8 * 1024 * 1024 {
        return None;
    }
    let size = size_u64 as u32;
    let input = stream.GetInputStreamAt(0).ok()?;
    let reader = DataReader::CreateDataReader(&input).ok()?;
    let loaded = reader.LoadAsync(size).ok()?.join().ok()?;
    if loaded == 0 {
        return None;
    }
    let mut buf = vec![0u8; loaded as usize];
    reader.ReadBytes(&mut buf).ok()?;
    Some(buf)
}

#[cfg(windows)]
fn extract_dominant_color(bytes: &[u8]) -> Option<Color> {
    let img = image::load_from_memory(bytes).ok()?;
    let small = img.thumbnail(16, 16).to_rgba8();
    let mut r_sum = 0f32;
    let mut g_sum = 0f32;
    let mut b_sum = 0f32;
    let mut w_sum = 0f32;

    for px in small.pixels() {
        if px[3] < 128 {
            continue;
        }
        let r = px[0] as f32 / 255.0;
        let g = px[1] as f32 / 255.0;
        let b = px[2] as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let sat = if max > 0.0 { (max - min) / max } else { 0.0 };
        let luma = 0.299 * r + 0.587 * g + 0.114 * b;
        // Prefer vibrant mid-bright tones for an attractive notch ambient glow
        let weight = 0.15 + sat * 2.5 + if luma > 0.2 && luma < 0.85 { 0.5 } else { 0.0 };
        r_sum += r * weight;
        g_sum += g * weight;
        b_sum += b * weight;
        w_sum += weight;
    }
    if w_sum <= 0.0 {
        return None;
    }
    let r = (r_sum / w_sum).clamp(0.25, 0.95);
    let g = (g_sum / w_sum).clamp(0.25, 0.95);
    let b = (b_sum / w_sum).clamp(0.25, 0.95);
    Some(Color { r, g, b, a: 1.0 })
}

#[cfg(windows)]
fn clean_app_name(raw: &str) -> String {
    let base = raw.rsplit(['\\', '/', '!']).next().unwrap_or(raw);
    let trimmed = base
        .strip_suffix(".exe")
        .or_else(|| base.strip_suffix(".EXE"))
        .unwrap_or(base);
    if trimmed.is_empty() {
        "Media".into()
    } else {
        trimmed.to_owned()
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::clean_app_name;

    #[test]
    fn cleans_smtc_source_app_names() {
        assert_eq!(clean_app_name(r"C:\Program Files\Spotify\Spotify.exe"), "Spotify");
        assert_eq!(clean_app_name("chrome.EXE"), "chrome");
        assert_eq!(clean_app_name("AppleInc.AppleMusicWin_nzyj5cx40ttqa!App"), "App");
        assert_eq!(clean_app_name(""), "Media");
    }
}
