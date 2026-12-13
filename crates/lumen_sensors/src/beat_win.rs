// [Diubah oleh Gemini - 2026-12-12] Port detektor bass 20-150Hz + onset beat + energi pita lebar 20-750Hz WASAPI Loopback dari Glass Island (sensors/src/beat.rs)

use lumen_core::bloom::MediaBeatSample;
use std::{ptr, slice, time::Instant};
use windows::core::{GUID, PWSTR};
use windows::Win32::Media::Audio::{
    eMultimedia, eRender, IAudioCaptureClient, IAudioClient, IMMDevice, IMMDeviceEnumerator,
    MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_LOOPBACK, WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};

/// Detektor bass (20-150 Hz), onset beat drum, dan energi pita lebar (20-750 Hz) murni di memori (0 disk, 0 jaringan).
pub struct BeatDetector {
    decimation: u32,
    decim_left: u32,
    sum: f32,
    frames_per_window: u32,
    frames: u32,
    power: f32,
    high_alpha: f32,
    low_alpha: f32,
    dc: f32,
    low: f32,
    bass: f32,
    fast: f32,
    floor: f32,
    peak: f32,
    previous: f32,
    windows: u32,
    cooldown: u32,
    level: f32,
    beat: bool,
    wide_power: f32,
    wide_fast: f32,
    wide_peak: f32,
    energy: f32,
}

impl BeatDetector {
    pub fn new(rate: u32) -> Self {
        let decimation = (rate / 1500).max(1);
        let filtered_rate = rate as f32 / decimation as f32;
        let alpha = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / filtered_rate).exp();
        Self {
            decimation,
            decim_left: decimation,
            sum: 0.0,
            frames_per_window: (filtered_rate / 100.0).round().max(1.0) as u32,
            frames: 0,
            power: 0.0,
            high_alpha: alpha(20.0),
            low_alpha: alpha(150.0),
            dc: 0.0,
            low: 0.0,
            bass: 0.0,
            fast: 0.0,
            floor: 0.0,
            peak: 0.012,
            previous: 0.0,
            windows: 0,
            cooldown: 0,
            level: 0.0,
            beat: false,
            wide_power: 0.0,
            wide_fast: 0.0,
            wide_peak: 0.012,
            energy: 0.0,
        }
    }

    #[inline]
    pub fn push(&mut self, sample: f32) {
        self.sum += sample;
        self.decim_left -= 1;
        if self.decim_left != 0 {
            return;
        }
        self.finish_decimation();
    }

    pub fn push_silence(&mut self, mut frames: u32) {
        while frames >= self.decim_left {
            frames -= self.decim_left;
            self.finish_decimation();
        }
        self.decim_left -= frames;
    }

    #[inline]
    fn finish_decimation(&mut self) {
        let sample = self.sum / self.decimation as f32;
        self.sum = 0.0;
        self.decim_left = self.decimation;
        let sample = if sample.is_finite() {
            sample.clamp(-1.0, 1.0)
        } else {
            0.0
        };

        self.dc += (sample - self.dc) * self.high_alpha;
        self.low += (sample - self.dc - self.low) * self.low_alpha;
        self.bass += (self.low - self.bass) * self.low_alpha;
        self.power += self.bass * self.bass;
        self.wide_power += (sample - self.dc) * (sample - self.dc);
        self.frames += 1;
        if self.frames == self.frames_per_window {
            let rms = (self.power / self.frames as f32).sqrt();
            let wide = (self.wide_power / self.frames as f32).sqrt();
            self.frames = 0;
            self.power = 0.0;
            self.wide_power = 0.0;
            self.update(rms);
            self.update_wide(wide);
        }
    }

    fn update(&mut self, rms: f32) {
        self.windows = self.windows.saturating_add(1);
        self.cooldown = self.cooldown.saturating_sub(1);
        let speed = if rms > self.fast { 0.48 } else { 0.20 };
        self.fast += (rms - self.fast) * speed;
        self.floor += (self.fast - self.floor) * 0.045;
        self.peak = (self.peak * 0.993).max(self.fast).max(0.012);
        let rising = self.fast - self.previous > (self.floor * 0.17).max(0.0015);
        if self.windows > 12
            && self.cooldown == 0
            && rising
            && self.fast > (self.floor * 1.65).max(0.006)
        {
            self.beat = true;
            self.cooldown = 19;
        }
        self.previous = self.fast;
        self.level = ((self.fast - 0.001).max(0.0) / self.peak).clamp(0.0, 1.0);
    }

    fn update_wide(&mut self, rms: f32) {
        let speed = if rms > self.wide_fast { 0.48 } else { 0.20 };
        self.wide_fast += (rms - self.wide_fast) * speed;
        self.wide_peak = (self.wide_peak * 0.993).max(self.wide_fast).max(0.012);
        self.energy = ((self.wide_fast - 0.001).max(0.0) / self.wide_peak).clamp(0.0, 1.0);
    }

    pub fn take(&mut self) -> MediaBeatSample {
        MediaBeatSample {
            level: self.level,
            beat: std::mem::take(&mut self.beat),
            energy: self.energy,
        }
    }
}

#[derive(Clone, Copy)]
enum Encoding {
    Float32,
    Float64,
    Pcm16,
    Pcm24,
    Pcm32,
}

impl Encoding {
    fn bytes(self) -> usize {
        match self {
            Self::Float64 => 8,
            Self::Float32 | Self::Pcm32 => 4,
            Self::Pcm16 => 2,
            Self::Pcm24 => 3,
        }
    }

    fn sample(self, bytes: &[u8]) -> f32 {
        match self {
            Self::Float32 => f32::from_le_bytes(bytes.try_into().unwrap()),
            Self::Float64 => f64::from_le_bytes(bytes.try_into().unwrap()) as f32,
            Self::Pcm16 => i16::from_le_bytes(bytes.try_into().unwrap()) as f32 / 32768.0,
            Self::Pcm24 => {
                i32::from_le_bytes([0, bytes[0], bytes[1], bytes[2]]) as f32 / 2147483648.0
            }
            Self::Pcm32 => i32::from_le_bytes(bytes.try_into().unwrap()) as f32 / 2147483648.0,
        }
    }
}

struct Format {
    encoding: Encoding,
    channels: usize,
    frame_bytes: usize,
    rate: u32,
}

struct MixFormat(*mut WAVEFORMATEX);

impl Drop for MixFormat {
    fn drop(&mut self) {
        unsafe {
            CoTaskMemFree(Some(self.0.cast()));
        }
    }
}

impl Format {
    fn read(mix: &MixFormat) -> Result<Self, String> {
        let info = unsafe { mix.0.read_unaligned() };
        let tag = match info.wFormatTag {
            0xfffe if info.cbSize >= 22 => {
                let fmt = unsafe { mix.0.cast::<WAVEFORMATEXTENSIBLE>().read_unaligned() };
                let subtype = fmt.SubFormat;
                match subtype {
                    id if id == GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71) => 1,
                    id if id == GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71) => 3,
                    _ => 0,
                }
            }
            tag => tag,
        };
        let encoding = match (tag, info.wBitsPerSample) {
            (3, 32) => Encoding::Float32,
            (3, 64) => Encoding::Float64,
            (1, 16) => Encoding::Pcm16,
            (1, 24) => Encoding::Pcm24,
            (1, 32) => Encoding::Pcm32,
            _ => return Err("Format audio loopback tidak didukung".into()),
        };
        let channels = usize::from(info.nChannels);
        let frame_bytes = usize::from(info.nBlockAlign);
        let rate = info.nSamplesPerSec;
        if channels == 0 || rate == 0 || frame_bytes < channels * encoding.bytes() {
            return Err("Format audio loopback tidak valid".into());
        }
        Ok(Self {
            encoding,
            channels,
            frame_bytes,
            rate,
        })
    }
}

fn device_id(device: &IMMDevice) -> windows::core::Result<String> {
    let id: PWSTR = unsafe { device.GetId()? };
    let text = unsafe { id.to_string() };
    unsafe {
        CoTaskMemFree(Some(id.0.cast()));
    }
    text.map_err(Into::into)
}

/// Penangkap audio render Windows (WASAPI Loopback) murni di memori untuk analisis bass & energi lagu real-time.
pub struct BeatLoopback {
    enumerator: IMMDeviceEnumerator,
    device_id: String,
    client: IAudioClient,
    capture: IAudioCaptureClient,
    format: Format,
    detector: BeatDetector,
    last_packet: Option<Instant>,
}

impl BeatLoopback {
    pub fn start() -> Result<Self, String> {
        let to_error = |error: windows::core::Error| format!("WASAPI loopback: {error}");
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(to_error)?;
            let device = enumerator
                .GetDefaultAudioEndpoint(eRender, eMultimedia)
                .map_err(to_error)?;
            let device_id = device_id(&device).map_err(to_error)?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None).map_err(to_error)?;
            let mix = MixFormat(client.GetMixFormat().map_err(to_error)?);
            let format = Format::read(&mix)?;
            client
                .Initialize(
                    AUDCLNT_SHAREMODE_SHARED,
                    AUDCLNT_STREAMFLAGS_LOOPBACK,
                    2_000_000,
                    0,
                    mix.0,
                    None,
                )
                .map_err(to_error)?;
            let capture = client.GetService().map_err(to_error)?;
            client.Start().map_err(to_error)?;
            let detector = BeatDetector::new(format.rate);
            Ok(Self {
                enumerator,
                device_id,
                client,
                capture,
                format,
                detector,
                last_packet: None,
            })
        }
    }

    pub fn is_default(&self) -> bool {
        unsafe {
            self.enumerator
                .GetDefaultAudioEndpoint(eRender, eMultimedia)
        }
        .and_then(|device| device_id(&device))
        .is_ok_and(|id| id == self.device_id)
    }

    fn push_float(&mut self, samples: &[f32]) {
        match self.format.channels {
            1 => {
                for &sample in samples {
                    self.detector.push(sample);
                }
            }
            2 => {
                for &[left, right] in samples.as_chunks::<2>().0 {
                    self.detector.push((left + right) * 0.5);
                }
            }
            n => {
                for frame in samples.chunks_exact(n) {
                    self.detector.push(frame.iter().sum::<f32>() / n as f32);
                }
            }
        }
    }

    pub fn poll(&mut self) -> Result<MediaBeatSample, String> {
        let to_error = |error: windows::core::Error| format!("WASAPI loopback: {error}");
        unsafe {
            while self.capture.GetNextPacketSize().map_err(to_error)? > 0 {
                let mut data = ptr::null_mut();
                let mut frames = 0;
                let mut flags = 0;
                self.capture
                    .GetBuffer(&mut data, &mut frames, &mut flags, None, None)
                    .map_err(to_error)?;
                if frames == 0 {
                    break;
                }
                if data.is_null() || flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                    self.detector.push_silence(frames);
                } else if matches!(self.format.encoding, Encoding::Float32)
                    && self.format.frame_bytes == self.format.channels * 4
                    && data.cast::<f32>().is_aligned()
                {
                    let samples = slice::from_raw_parts(
                        data.cast::<f32>(),
                        frames as usize * self.format.channels,
                    );
                    self.push_float(samples);
                } else {
                    let bytes =
                        slice::from_raw_parts(data, frames as usize * self.format.frame_bytes);
                    let stride = self.format.encoding.bytes();
                    for frame in bytes.chunks_exact(self.format.frame_bytes) {
                        let mut sum = 0.0;
                        for sample in frame.chunks_exact(stride).take(self.format.channels) {
                            sum += self.format.encoding.sample(sample);
                        }
                        self.detector.push(sum / self.format.channels as f32);
                    }
                }
                self.capture.ReleaseBuffer(frames).map_err(to_error)?;
                self.last_packet = Some(Instant::now());
            }
        }
        if self
            .last_packet
            .is_some_and(|at| at.elapsed() >= std::time::Duration::from_millis(100))
        {
            self.detector = BeatDetector::new(self.format.rate);
            self.last_packet = None;
        }
        Ok(self.detector.take())
    }
}

impl Drop for BeatLoopback {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn analyze(signal: impl Fn(f32) -> f32) -> (usize, f32) {
        let rate = 48_000;
        let mut detector = BeatDetector::new(rate);
        let mut beats = 0;
        let mut max: f32 = 0.0;
        for frame in 0..rate * 5 {
            detector.push(signal(frame as f32 / rate as f32));
            if frame % 480 == 479 {
                let sample = detector.take();
                beats += usize::from(sample.beat);
                max = max.max(sample.level);
            }
        }
        (beats, max)
    }

    #[test]
    fn kick_at_120_bpm_produces_about_two_beats_per_second() {
        let (count, level) = analyze(|t| {
            let kick = (t + 0.25) % 0.5;
            0.65 * (-kick * 30.0).exp() * (std::f32::consts::TAU * 64.0 * kick).sin()
        });
        assert!((9..=11).contains(&count), "{count} onset selama 5 detik");
        assert!(level > 0.7);
    }

    #[test]
    fn energy_follows_full_band_loudness_without_bass() {
        let rate = 48_000;
        let mut detector = BeatDetector::new(rate);
        let (mut low, mut high) = (1.0f32, 0.0f32);
        for frame in 0..rate * 4 {
            let t = frame as f32 / rate as f32;
            let swell = 0.05 + 0.45 * (0.5 + 0.5 * (std::f32::consts::TAU * 1.5 * t).sin());
            detector.push(swell * (std::f32::consts::TAU * 420.0 * t).sin());
            if frame % 1632 == 1631 && t > 1.0 {
                let energy = detector.take().energy;
                low = low.min(energy);
                high = high.max(energy);
            }
        }
        assert!(high > 0.8, "puncak energi {high}");
        assert!(low < 0.35, "lembah energi {low}");
    }

    #[test]
    fn silence_has_zero_level_energy_and_beats() {
        let mut detector = BeatDetector::new(48_000);
        detector.push_silence(48_000);
        let s = detector.take();
        assert_eq!(s.level, 0.0);
        assert_eq!(s.energy, 0.0);
        assert!(!s.beat);
    }

    #[test]
    fn continuous_bass_tone_has_level_without_false_beats() {
        let (count, level) = analyze(|t| 0.3 * (std::f32::consts::TAU * 75.0 * t).sin());
        assert_eq!(count, 0);
        assert!(level > 0.7);
    }
}
