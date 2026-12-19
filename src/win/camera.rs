use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use rune::Pixels;

pub fn open_mirror_window() {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{
            FindWindowW, SW_RESTORE, SetForegroundWindow, ShowWindow,
        };
        use windows::core::w;

        unsafe {
            if let Ok(hwnd) = FindWindowW(None, w!("Cove Pre-Call Mirror"))
                && !hwnd.0.is_null()
            {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
                return;
            }
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe)
            .arg("--mirror-window")
            .spawn();
    }
}

pub struct MirrorWorker {
    pub pixels: Pixels,
    pub mirrored: Arc<AtomicBool>,
    pub has_frame: Arc<AtomicBool>,
    pub mic_level_permille: Arc<AtomicU32>,
    pub status: Arc<std::sync::Mutex<String>>,
    pub stop: Arc<AtomicBool>,
}

impl Drop for MirrorWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl MirrorWorker {
    pub fn start() -> Self {
        let pixels = Pixels::new();
        let mirrored = Arc::new(AtomicBool::new(true));
        let has_frame = Arc::new(AtomicBool::new(false));
        let mic_level_permille = Arc::new(AtomicU32::new(0));
        let status = Arc::new(std::sync::Mutex::new("Initializing camera…".to_owned()));
        let stop = Arc::new(AtomicBool::new(false));

        let px_cam = pixels.clone();
        let mir_cam = mirrored.clone();
        let hf_cam = has_frame.clone();
        let st_cam = status.clone();
        let stop_cam = stop.clone();

        std::thread::Builder::new()
            .name("cove-camera".into())
            .spawn(move || {
                #[cfg(windows)]
                run_camera_loop(px_cam, mir_cam, hf_cam, st_cam, stop_cam);
                #[cfg(not(windows))]
                {
                    let _ = (px_cam, mir_cam, hf_cam, st_cam, stop_cam);
                }
            })
            .ok();

        let mic_val = mic_level_permille.clone();
        let stop_mic = stop.clone();
        let px_mic = pixels.clone();
        std::thread::Builder::new()
            .name("cove-mic-meter".into())
            .spawn(move || {
                #[cfg(windows)]
                run_mic_meter_loop(mic_val, stop_mic, px_mic);
                #[cfg(not(windows))]
                {
                    let _ = (mic_val, stop_mic, px_mic);
                }
            })
            .ok();

        Self {
            pixels,
            mirrored,
            has_frame,
            mic_level_permille,
            status,
            stop,
        }
    }
}

#[cfg(windows)]
fn run_mic_meter_loop(
    mic_level_permille: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    wake: Pixels,
) {
    use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
    use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eConsole};
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    };

    let co_init_ok = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() };

    let meter: Option<IAudioMeterInformation> = unsafe {
        CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .ok()
            .and_then(|e| e.GetDefaultAudioEndpoint(eCapture, eConsole).ok())
            .and_then(|d| d.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None).ok())
    };

    let mut prev = 0u32;
    while !stop.load(Ordering::Relaxed) {
        if let Some(ref m) = meter
            && let Ok(peak) = unsafe { m.GetPeakValue() }
        {
            let pm = (peak.clamp(0.0, 1.0) * 1000.0).round() as u32;
            if pm != prev {
                prev = pm;
                mic_level_permille.store(pm, Ordering::Relaxed);
                wake.source.notify();
            }
        }
        std::thread::sleep(Duration::from_millis(60));
    }

    if co_init_ok {
        unsafe { CoUninitialize() };
    }
}

#[cfg(windows)]
fn run_camera_loop(
    pixels: Pixels,
    mirrored: Arc<AtomicBool>,
    has_frame: Arc<AtomicBool>,
    status: Arc<std::sync::Mutex<String>>,
    stop: Arc<AtomicBool>,
) {
    use windows::Win32::Media::MediaFoundation::{
        IMFAttributes, IMFSourceReader, MF_API_VERSION, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
        MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID, MF_MT_FRAME_SIZE, MF_MT_SUBTYPE,
        MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, MF_SOURCE_READER_FIRST_VIDEO_STREAM,
        MFCreateAttributes, MFCreateMediaType, MFCreateSourceReaderFromMediaSource,
        MFShutdown, MFStartup, MFSTARTUP_NOSOCKET, MFVideoFormat_RGB32, MFEnumDeviceSources,
    };
    use windows::Win32::System::Com::{
        COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
    };

    let co_init_ok = unsafe {
        let ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        if MFStartup(MF_API_VERSION, MFSTARTUP_NOSOCKET).is_err() {
            if let Ok(mut g) = status.lock() {
                *g = "Media Foundation unavailable".into();
            }
            if ok {
                CoUninitialize();
            }
            return;
        }
        ok
    };

    let capture_res: Result<(), String> = (|| unsafe {
        let mut enum_attrs: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut enum_attrs, 1).map_err(|e| format!("MFCreateAttributes: {e}"))?;
        let enum_attrs = enum_attrs.ok_or("Missing IMFAttributes")?;
        enum_attrs
            .SetGUID(
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
            )
            .map_err(|e| format!("SetGUID vidcap: {e}"))?;

        let mut devices_ptr = std::ptr::null_mut();
        let mut count = 0u32;
        MFEnumDeviceSources(&enum_attrs, &mut devices_ptr, &mut count)
            .map_err(|e| format!("MFEnumDeviceSources: {e}"))?;
        if count == 0 || devices_ptr.is_null() {
            return Err("No camera detected on this PC".into());
        }

        let mut first_activate = None;
        for i in 0..count as usize {
            let item = std::ptr::read(devices_ptr.add(i));
            if i == 0 {
                first_activate = item;
            }
            // Any remaining `IMFActivate` items drop cleanly here so zero COM refs leak.
        }
        CoTaskMemFree(Some(devices_ptr.cast()));

        let activate = first_activate.ok_or("Camera handle unavailable")?;
        let media_source: windows::Win32::Media::MediaFoundation::IMFMediaSource = activate
            .ActivateObject()
            .map_err(|_| "Camera blocked or in use by another app".to_owned())?;

        let mut r_attrs: Option<IMFAttributes> = None;
        let _ = MFCreateAttributes(&mut r_attrs, 1);
        if let Some(ref ra) = r_attrs {
            let _ = ra.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1);
        }

        let reader: IMFSourceReader =
            MFCreateSourceReaderFromMediaSource(&media_source, r_attrs.as_ref())
                .map_err(|e| format!("SourceReader: {e}"))?;

        let out_type = MFCreateMediaType().map_err(|e| format!("MFCreateMediaType: {e}"))?;
        out_type
            .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)
            .map_err(|e| format!("RGB32 subtype: {e}"))?;
        let _ = reader.SetCurrentMediaType(
            MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
            None,
            &out_type,
        );

        let actual = reader
            .GetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32)
            .map_err(|e| format!("GetCurrentMediaType: {e}"))?;
        let packed = actual
            .GetUINT64(&MF_MT_FRAME_SIZE)
            .map_err(|e| format!("FrameSize: {e}"))?;
        let width = (packed >> 32) as u32;
        let height = (packed & 0xFFFF_FFFF) as u32;
        if width == 0 || height == 0 {
            return Err("Invalid webcam frame size".into());
        }

        if let Ok(mut g) = status.lock() {
            *g = format!("Live · {width}×{height}");
        }

        let mut spare_buf = Vec::new();
        while !stop.load(Ordering::Relaxed) {
            let mut flags = 0u32;
            let mut sample = None;
            let hr = reader.ReadSample(
                MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                0,
                None,
                Some(&mut flags),
                None,
                Some(&mut sample),
            );
            if hr.is_err() {
                std::thread::sleep(Duration::from_millis(30));
                continue;
            }
            let Some(sample) = sample else {
                std::thread::sleep(Duration::from_millis(10));
                continue;
            };
            let Ok(buf) = sample.ConvertToContiguousBuffer() else {
                continue;
            };
            let mut ptr = std::ptr::null_mut();
            let mut cur_len = 0u32;
            if buf.Lock(&mut ptr, None, Some(&mut cur_len)).is_err() || ptr.is_null() {
                continue;
            }

            let row_bytes = (width * 4) as usize;
            let need = row_bytes * (height as usize);
            if (cur_len as usize) >= need {
                let src = std::slice::from_raw_parts(ptr as *const u8, need);
                spare_buf.resize(need, 255);
                let flip = mirrored.load(Ordering::Relaxed);
                for y in 0..height as usize {
                    let row_off = y * row_bytes;
                    for x in 0..width as usize {
                        let sx = if flip { (width as usize - 1) - x } else { x };
                        let s_idx = row_off + sx * 4;
                        let d_idx = row_off + x * 4;
                        spare_buf[d_idx] = src[s_idx + 2];
                        spare_buf[d_idx + 1] = src[s_idx + 1];
                        spare_buf[d_idx + 2] = src[s_idx];
                        spare_buf[d_idx + 3] = 255;
                    }
                }
                let prev = pixels.replace(width, height, std::mem::take(&mut spare_buf));
                spare_buf = prev;
                has_frame.store(true, Ordering::Relaxed);
            }
            let _ = buf.Unlock();
        }
        Ok(())
    })();

    if let Err(err) = capture_res
        && let Ok(mut g) = status.lock()
    {
        *g = err;
    }

    unsafe {
        let _ = MFShutdown();
        if co_init_ok {
            CoUninitialize();
        }
    }
}
