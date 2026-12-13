// [Diubah oleh Gemini - 2026-12-09] Generator 7 Nada Prosedural + Pemutar Adzan Lokal + Suara Latar Fokus Offline (0 MB aset, 0% CPU loop via PlaySoundW)

use lumen_core::settings::{AmbientSoundKind, TonePreset};
use std::f32::consts::TAU;
use std::path::Path;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Media::Audio::{
    PlaySoundW, SND_ASYNC, SND_FILENAME, SND_LOOP, SND_MEMORY, SND_NODEFAULT,
};

const SAMPLE_RATE: u32 = 22_050;

/// Membangun buffer file WAV PCM 16-bit mono valid di memori.
fn encode_wav_mono(samples: &[i16], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // Mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// Menghasilkan 7 nada prosedural orisinal clean-room (tanpa aset pihak ketiga).
pub fn synthesize_tone_wav(preset: TonePreset) -> Vec<u8> {
    let notes: &[(f32, f32, f32)] = match preset {
        TonePreset::Kristal => &[(1046.5, 0.0, 0.28), (1318.5, 0.10, 0.34)],
        TonePreset::Tetes => &[(784.0, 0.0, 0.16), (1174.7, 0.09, 0.22)],
        TonePreset::Lonceng => &[(880.0, 0.0, 0.55), (1760.0, 0.0, 0.35)],
        TonePreset::Sinyal => &[(659.25, 0.0, 0.14), (880.0, 0.16, 0.22)],
        TonePreset::Neon => &[(523.25, 0.0, 0.20), (659.25, 0.08, 0.24), (783.99, 0.16, 0.30)],
        TonePreset::Kalimba => &[(587.33, 0.0, 0.26), (880.0, 0.11, 0.30), (1174.66, 0.22, 0.35)],
        TonePreset::AdzanChime => &[
            (440.0, 0.0, 0.36),
            (554.37, 0.28, 0.42),
            (659.25, 0.58, 0.52),
            (587.33, 0.96, 0.55),
        ],
    };

    let dur_sec = notes
        .iter()
        .map(|(_, st, len)| st + len)
        .fold(0.45_f32, f32::max);
    let total = (dur_sec * SAMPLE_RATE as f32) as usize;
    let mut pcm = vec![0i16; total];
    for (i, slot) in pcm.iter_mut().enumerate() {
        let t = (i as f32) / (SAMPLE_RATE as f32);
        let mut mix = 0.0_f32;
        for &(freq, start, len) in notes {
            if t >= start && t <= start + len {
                let lt = t - start;
                let attack = (lt / 0.012).min(1.0);
                let decay = (-lt * (5.2 / len.max(0.1))).exp();
                let env = attack * decay;
                mix += (TAU * freq * lt).sin() * env * 0.34;
                mix += (TAU * freq * 2.0 * lt).sin() * env * 0.08;
            }
        }
        *slot = (mix.clamp(-0.95, 0.95) * 24_000.0) as i16;
    }
    encode_wav_mono(&pcm, SAMPLE_RATE)
}

/// Menghasilkan loop mulus 3 detik untuk suara latar fokus prosedural 100% offline.
pub fn synthesize_ambient_wav(kind: AmbientSoundKind) -> Vec<u8> {
    let secs = 3usize;
    let total = secs * SAMPLE_RATE as usize;
    let mut pcm = vec![0i16; total];
    let mut seed = 0x9E37_79B9_u32;
    let mut brown = 0.0_f32;
    let mut pink_b0 = 0.0_f32;
    let mut pink_b1 = 0.0_f32;
    let mut pink_b2 = 0.0_f32;

    for (i, slot) in pcm.iter_mut().enumerate() {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let white = ((seed >> 8) as f32 / (1u32 << 24) as f32) * 2.0 - 1.0;

        let sample = match kind {
            AmbientSoundKind::Off => 0.0,
            AmbientSoundKind::BrownNoise => {
                brown = (brown + 0.03 * white).clamp(-1.0, 1.0);
                brown * 0.42
            }
            AmbientSoundKind::PinkNoise => {
                pink_b0 = 0.997 * pink_b0 + white * 0.029;
                pink_b1 = 0.985 * pink_b1 + white * 0.032;
                pink_b2 = 0.950 * pink_b2 + white * 0.048;
                (pink_b0 + pink_b1 + pink_b2 + white * 0.015) * 0.45
            }
            AmbientSoundKind::Rain => {
                pink_b0 = 0.92 * pink_b0 + white * 0.18;
                let droplet = if (seed & 0x3FF) == 0 { white * 0.35 } else { 0.0 };
                (pink_b0 * 0.36 + droplet).clamp(-0.9, 0.9)
            }
            AmbientSoundKind::Ocean => {
                brown = (brown + 0.025 * white).clamp(-1.0, 1.0);
                let wave = 0.55 + 0.45 * (TAU * (i as f32) / (total as f32)).sin();
                brown * wave * 0.55
            }
        };

        // Crossfade 80ms di ujung agar sambungan loop bebas klik
        let fade_n = (SAMPLE_RATE as usize) / 12;
        let env = if i < fade_n {
            (i as f32) / (fade_n as f32)
        } else if i + fade_n > total {
            ((total - i) as f32) / (fade_n as f32)
        } else {
            1.0
        };
        *slot = ((sample * env).clamp(-0.9, 0.9) * 14_000.0) as i16;
    }
    encode_wav_mono(&pcm, SAMPLE_RATE)
}

/// Pengelola pemutaran nada & suara latar fokus (menyimpan buffer WAV agar `PlaySoundW(SND_MEMORY)` aman).
#[derive(Default)]
pub struct SoundEngine {
    active_wav: Vec<u8>,
    active_ambient: AmbientSoundKind,
}

impl SoundEngine {
    pub fn play_tone(&mut self, preset: TonePreset) {
        self.active_ambient = AmbientSoundKind::Off;
        self.active_wav = synthesize_tone_wav(preset);
        unsafe {
            let _ = PlaySoundW(
                PCWSTR(self.active_wav.as_ptr().cast()),
                None,
                SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
            );
        }
    }

    pub fn play_local_wav(&mut self, path: &Path) -> bool {
        if !path.is_file() {
            return false;
        }
        self.active_ambient = AmbientSoundKind::Off;
        let h = HSTRING::from(path.as_os_str());
        unsafe {
            PlaySoundW(
                PCWSTR(h.as_ptr()),
                None,
                SND_FILENAME | SND_ASYNC | SND_NODEFAULT,
            )
            .as_bool()
        }
    }

    pub fn set_ambient(&mut self, kind: AmbientSoundKind) {
        if self.active_ambient == kind {
            return;
        }
        self.active_ambient = kind;
        if kind == AmbientSoundKind::Off {
            self.stop();
            return;
        }
        self.active_wav = synthesize_ambient_wav(kind);
        unsafe {
            let _ = PlaySoundW(
                PCWSTR(self.active_wav.as_ptr().cast()),
                None,
                SND_MEMORY | SND_ASYNC | SND_LOOP | SND_NODEFAULT,
            );
        }
    }

    pub fn stop(&mut self) {
        self.active_ambient = AmbientSoundKind::Off;
        unsafe {
            let _ = PlaySoundW(PCWSTR::null(), None, SND_ASYNC);
        }
    }
}

impl Drop for SoundEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn procedural_tones_and_ambient_generate_valid_wav_headers() {
        let wav = synthesize_tone_wav(TonePreset::Kristal);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert!(wav.len() > 2000);

        let rain = synthesize_ambient_wav(AmbientSoundKind::Rain);
        assert_eq!(&rain[0..4], b"RIFF");
        assert!(rain.len() > 40_000);
    }
}
