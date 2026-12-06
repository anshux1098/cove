use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundCue {
    AgentDone,
    PermissionPrompt,
    AgentError,
    TimerComplete,
}

static WAV_AGENT_DONE: OnceLock<Vec<u8>> = OnceLock::new();
static WAV_PERMISSION: OnceLock<Vec<u8>> = OnceLock::new();
static WAV_ERROR: OnceLock<Vec<u8>> = OnceLock::new();
static WAV_TIMER: OnceLock<Vec<u8>> = OnceLock::new();

pub fn play(cue: SoundCue) {
    #[cfg(windows)]
    {
        let bytes = match cue {
            SoundCue::AgentDone => WAV_AGENT_DONE.get_or_init(|| synth_chime(&[(523.25, 0.0, 0.14), (783.99, 0.10, 0.22)], 0.22)),
            SoundCue::PermissionPrompt => WAV_PERMISSION.get_or_init(|| synth_chime(&[(659.25, 0.0, 0.10), (880.00, 0.12, 0.16)], 0.25)),
            SoundCue::AgentError => WAV_ERROR.get_or_init(|| synth_chime(&[(392.00, 0.0, 0.12), (311.13, 0.12, 0.20)], 0.24)),
            SoundCue::TimerComplete => WAV_TIMER.get_or_init(|| synth_chime(&[(523.25, 0.0, 0.12), (659.25, 0.12, 0.12), (783.99, 0.24, 0.24)], 0.26)),
        };

        use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
        use windows::core::PCWSTR;
        unsafe {
            let _ = PlaySoundW(
                PCWSTR(bytes.as_ptr() as *const u16),
                None,
                SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
            );
        }
    }
    #[cfg(not(windows))]
    {
        let _ = cue;
    }
}

#[cfg(windows)]
fn synth_chime(notes: &[(f32, f32, f32)], volume: f32) -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    let total_secs = notes
        .iter()
        .map(|(_, start, dur)| start + dur)
        .fold(0.0f32, f32::max)
        + 0.04;
    let total_samples = (total_secs * SAMPLE_RATE as f32) as usize;
    let data_bytes = (total_samples * 2) as u32;

    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // Mono
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());

    for i in 0..total_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let mut mix = 0.0f32;
        for &(freq, start, dur) in notes {
            if t >= start && t <= start + dur {
                let local = t - start;
                let attack = (local / 0.012).min(1.0);
                let decay = (-local * (5.2 / dur.max(0.05))).exp();
                let env = attack * decay;
                mix += (2.0 * std::f32::consts::PI * freq * local).sin() * env;
                mix += 0.22 * (4.0 * std::f32::consts::PI * freq * local).sin() * env;
            }
        }
        let sample = (mix * volume).clamp(-0.98, 0.98);
        let pcm = (sample * i16::MAX as f32) as i16;
        wav.extend_from_slice(&pcm.to_le_bytes());
    }
    wav
}
