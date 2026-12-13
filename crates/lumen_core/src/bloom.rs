// [Diubah oleh Gemini - 2026-12-12] Port fisika Pulse & parameter Garis Bloom Equalizer dari project Glass Island (beat_visual.rs) untuk Lumen Notch v3

/// Panjang dasar garis cahaya bloom di tepi atas layar saat diam (identik Glass Island `IdleStyle::Glowline`).
pub const BLOOM_BASE_WIDTH_DIP: f32 = 220.0;
/// Tinggi kotak halo garis bloom di tepi atas layar (`y = 0..8 DIP`, identik `.idle-glow`).
pub const BLOOM_HEIGHT_DIP: f32 = 8.0;
/// Tinggi lapisan batang equalizer beat di tepi atas layar (`y = 0..6 DIP`, identik `beat_visual.rs`).
pub const BLOOM_BEAT_HEIGHT_DIP: f32 = 6.0;
/// Rasio pemanjangan ekstra maksimum garis saat puncak beat (`1.0 + 0.8 = 1.8x` -> `220..396 DIP`).
pub const BLOOM_EXTEND_RATIO: f32 = 0.80;

/// Sampel beat audio real-time hasil analisis WASAPI Loopback (bass 20-150 Hz + onset + energi pita lebar 20-750 Hz).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MediaBeatSample {
    pub level: f32,
    pub beat: bool,
    pub energy: f32,
}

/// Keluaran envelope visual per frame untuk merender lapisan equalizer beat Garis Bloom.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BloomMetrics {
    /// Opasitas batang beat equalizer (`0.0..=1.0`, termasuk kilat `flash` saat hentakan bass).
    pub alpha: f32,
    /// Panjang relatif ekstra garis (`0.0` = panjang dasar `220 DIP`, `1.0` = panjang penuh `396 DIP`).
    pub reach: f32,
}

/// Mesin envelope beat & peregangan panjang garis identik `Pulse` di Glass Island (`beat_visual.rs`):
/// - Attack cepat (`35 ms`), release elastis (`145 ms`)
/// - Kilat onset drum/bass (`+0.26` meluruh `85 ms`)
/// - Lantai adaptif energi pita lebar (naik `1,0 dtk`, turun `0,25 dtk`) agar vokal/gitar/synth juga menggerakkan panjang garis.
#[derive(Debug, Clone, Default)]
pub struct BloomPulse {
    level: f32,
    flash: f32,
    energy: f32,
    floor: Option<f32>,
}

impl BloomPulse {
    /// Memajukan envelope berdasarkan sampel WASAPI Loopback terbaru (`level`, `beat`, `energy`) dan selang waktu `seconds`.
    pub fn step(&mut self, sample: MediaBeatSample, seconds: f32) -> BloomMetrics {
        let dt = seconds.clamp(0.001, 0.25);

        // 1. Jalur bass + onset beat flash (attack 35 ms, release 145 ms)
        let target = sample.level.clamp(0.0, 1.0) * 0.74;
        let time = if target > self.level { 0.035 } else { 0.145 };
        self.level += (target - self.level) * (1.0 - (-dt / time).exp());
        self.flash = if sample.beat {
            0.26
        } else {
            self.flash * (-dt / 0.085).exp()
        };

        // 2. Jalur energi pita lebar (vokal, gitar, synth) dengan lantai adaptif
        let energy = sample.energy.clamp(0.0, 1.0);
        let floor = self.floor.get_or_insert(energy);
        let floor_time = if energy > *floor { 1.0 } else { 0.25 };
        *floor += (energy - *floor) * (1.0 - (-dt / floor_time).exp());
        let energy_target = ((energy - *floor) / (1.0 - *floor).max(1e-3) * 1.2).clamp(0.0, 1.0);
        let energy_time = if energy_target > self.energy {
            0.035
        } else {
            0.145
        };
        self.energy += (energy_target - self.energy) * (1.0 - (-dt / energy_time).exp());

        // Snap ke nol bersih saat benar-benar hening agar tidak membuang render
        if sample.level <= 0.001 && sample.energy <= 0.001 && !sample.beat {
            if self.level < 0.002 {
                self.level = 0.0;
            }
            if self.flash < 0.002 {
                self.flash = 0.0;
            }
            if self.energy < 0.002 {
                self.energy = 0.0;
            }
        }

        BloomMetrics {
            alpha: self.alpha(),
            reach: self.reach(),
        }
    }

    pub fn alpha(&self) -> f32 {
        (self.level + self.flash).clamp(0.0, 1.0)
    }

    /// Jangkauan peregangan panjang garis (`0.0..=1.0`), identik `Pulse::reach` di Glass Island.
    pub fn reach(&self) -> f32 {
        // Level ternormalisasi jarang di bawah 0.3: bagian itu dianggap dasar agar kontras memanjang-memendek sangat terlihat.
        let base = (self.level / 0.74).max(self.energy);
        ((base - 0.30) / 0.65 + self.flash * 2.0).clamp(0.0, 1.0)
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alpha_attacks_faster_than_release_and_beat_flash_decays() {
        let dt = 0.034;
        let mut pulse = BloomPulse::default();
        let attack = pulse
            .step(
                MediaBeatSample {
                    level: 0.8,
                    beat: false,
                    energy: 0.0,
                },
                dt,
            )
            .alpha;
        let peak = pulse
            .step(
                MediaBeatSample {
                    level: 0.8,
                    beat: false,
                    energy: 0.0,
                },
                dt,
            )
            .alpha;
        let release = pulse
            .step(
                MediaBeatSample {
                    level: 0.0,
                    beat: false,
                    energy: 0.0,
                },
                dt,
            )
            .alpha;
        assert!(peak > attack && peak > release);
        assert!(attack > peak - release);

        let mut accent = BloomPulse::default();
        let mut steady = 0.0;
        for _ in 0..20 {
            steady = accent
                .step(
                    MediaBeatSample {
                        level: 0.8,
                        beat: false,
                        energy: 0.0,
                    },
                    dt,
                )
                .alpha;
        }
        let flash = accent
            .step(
                MediaBeatSample {
                    level: 0.8,
                    beat: true,
                    energy: 0.0,
                },
                dt,
            )
            .alpha;
        assert!(flash > steady && flash < 1.0);
        assert!(
            accent
                .step(
                    MediaBeatSample {
                        level: 0.8,
                        beat: false,
                        energy: 0.0,
                    },
                    dt,
                )
                .alpha
                < flash
        );
        for _ in 0..80 {
            accent.step(MediaBeatSample::default(), dt);
        }
        assert_eq!(accent.alpha(), 0.0);
    }

    #[test]
    fn reach_follows_bass_level_and_beat_onset() {
        let dt = 0.034;
        let steady = |level: f32| {
            let mut pulse = BloomPulse::default();
            for _ in 0..40 {
                pulse.step(
                    MediaBeatSample {
                        level,
                        beat: false,
                        energy: 0.0,
                    },
                    dt,
                );
            }
            pulse
        };
        let (quiet, loud) = (steady(0.2), steady(0.8));
        assert_eq!(quiet.reach(), 0.0);
        assert!(loud.reach() >= 0.65 && loud.reach() <= 1.0);

        let mut hit = steady(0.4);
        let before = hit.reach();
        hit.step(
            MediaBeatSample {
                level: 0.4,
                beat: true,
                energy: 0.0,
            },
            dt,
        );
        assert!(hit.reach() > before);
    }

    #[test]
    fn reach_follows_wide_band_swells_and_resets_on_flat_energy() {
        let dt = 0.034;
        let mut pulse = BloomPulse::default();
        let mut seen = [false; 3];
        for i in 0..300 {
            let t = i as f32 * dt;
            let energy = 0.55 + 0.4 * (std::f32::consts::TAU * 1.2 * t).sin();
            let m = pulse.step(
                MediaBeatSample {
                    level: 0.0,
                    beat: false,
                    energy,
                },
                dt,
            );
            if t > 2.0 {
                seen[0] |= m.reach <= 0.18;
                seen[1] |= (0.33..=0.68).contains(&m.reach);
                seen[2] |= m.reach >= 0.82;
            }
        }
        assert_eq!(seen, [true; 3], "panjang harus menyebar pendek-sedang-panjang");

        let mut flat = BloomPulse::default();
        for _ in 0..200 {
            flat.step(
                MediaBeatSample {
                    level: 0.0,
                    beat: false,
                    energy: 0.9,
                },
                dt,
            );
        }
        assert!(flat.reach() < 0.05, "energi datar kembali ke panjang dasar");
    }
}
