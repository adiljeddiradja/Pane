use std::f32::consts::TAU;
use std::sync::OnceLock;

use windows::core::PCWSTR;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

const SAMPLE_RATE: u32 = 22_050;

static MEOW_WAV: OnceLock<Vec<u8>> = OnceLock::new();
static PURR_WAV: OnceLock<Vec<u8>> = OnceLock::new();

/// Builds a standard 16-bit mono PCM RIFF/WAVE buffer in memory.
fn encode_wav_i16(samples: &[i16]) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let byte_rate = SAMPLE_RATE * 2;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_size.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    wav.extend_from_slice(&1u16.to_le_bytes()); // Mono
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes()); // Block align
    wav.extend_from_slice(&16u16.to_le_bytes()); // Bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    wav
}

/// Synthesizes a soft, cute harmonic cat "Meow" (~0.32s).
fn synth_meow() -> Vec<u8> {
    let dur = 0.32f32;
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    let mut samples = Vec::with_capacity(n);
    let mut phase = 0.0f32;

    for i in 0..n {
        let u = i as f32 / n as f32; // 0..1
        let t = i as f32 / SAMPLE_RATE as f32;

        // Smooth pitch sweep: 540 Hz -> peak 835 Hz at u=0.34 -> gentle fall to 490 Hz
        let freq = if u < 0.34 {
            let k = u / 0.34;
            540.0 + 295.0 * (k * std::f32::consts::FRAC_PI_2).sin()
        } else {
            let k = (u - 0.34) / 0.66;
            835.0 - 345.0 * (k * k * (3.0 - 2.0 * k))
        };
        let vibrato = 1.0 + 0.014 * (TAU * 9.0 * t).sin();
        phase += TAU * (freq * vibrato) / SAMPLE_RATE as f32;

        // Warm cat formant harmonics (soft & pleasant, never harsh)
        let tone = 0.62 * phase.sin()
            + 0.26 * (2.0 * phase).sin()
            + 0.09 * (3.0 * phase).sin()
            + 0.03 * (4.0 * phase).sin();

        // Smooth attack (0..0.12) & release (0.68..1.0)
        let attack = (u / 0.12).min(1.0);
        let release = ((1.0 - u) / 0.32).min(1.0);
        let env = attack * attack * release * release;

        // Gentle volume (~24% peak so it is cute and non-intrusive)
        let v = (tone * env * 0.24).clamp(-1.0, 1.0);
        samples.push((v * 32_767.0) as i16);
    }
    encode_wav_i16(&samples)
}

/// Synthesizes a warm, low-frequency cat "Purr" (~0.95s).
fn synth_purr() -> Vec<u8> {
    let dur = 0.95f32;
    let n = (SAMPLE_RATE as f32 * dur) as usize;
    let mut samples = Vec::with_capacity(n);

    for i in 0..n {
        let u = i as f32 / n as f32;
        let t = i as f32 / SAMPLE_RATE as f32;

        // 25 Hz purr rumble modulation over soft low-frequency body resonance
        let rumble = 0.55 + 0.45 * (TAU * 25.0 * t).sin();
        let inhale_exhale = 0.72 + 0.28 * (TAU * 1.15 * t).sin();
        let base = 0.55 * (TAU * 52.0 * t).sin()
            + 0.30 * (TAU * 78.0 * t).sin()
            + 0.15 * (TAU * 104.0 * t).sin();

        let fade = (u / 0.16).min(1.0) * ((1.0 - u) / 0.22).min(1.0);
        let v = (base * rumble * inhale_exhale * fade * 0.19).clamp(-1.0, 1.0);
        samples.push((v * 32_767.0) as i16);
    }
    encode_wav_i16(&samples)
}

/// Plays the in-memory synthesized cute "Meow" asynchronously (non-blocking).
pub fn play_meow() {
    let buf = MEOW_WAV.get_or_init(synth_meow);
    unsafe {
        let _ = PlaySoundW(
            PCWSTR(buf.as_ptr() as *const u16),
            None,
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        );
    }
}

/// Plays the in-memory synthesized soft "Purr" asynchronously (non-blocking).
pub fn play_purr() {
    let buf = PURR_WAV.get_or_init(synth_purr);
    unsafe {
        let _ = PlaySoundW(
            PCWSTR(buf.as_ptr() as *const u16),
            None,
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        );
    }
}
