// [Diubah oleh Gemini - 2026-12-09] Perekam Memo Suara Offline (.WAV 16kHz 16-bit mono via WinMM waveInOpen, 0 cloud)

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use windows::Win32::Media::Audio::{
    waveInAddBuffer, waveInClose, waveInOpen, waveInPrepareHeader, waveInReset, waveInStart,
    waveInStop, waveInUnprepareHeader, HWAVEIN, MIDI_WAVE_OPEN_TYPE, WAVEFORMATEX, WAVEHDR,
    WAVE_MAPPER,
};

const WAVE_FORMAT_PCM_TAG: u16 = 1;

const SAMPLE_RATE: u32 = 16_000;
const CHANNELS: u16 = 1;
const BITS_PER_SAMPLE: u16 = 16;
const WHDR_DONE: u32 = 0x0000_0001;

pub struct VoiceMemoRecorder {
    stop: Arc<AtomicBool>,
    saved_path: Arc<Mutex<Option<PathBuf>>>,
    join: Option<JoinHandle<()>>,
}

impl VoiceMemoRecorder {
    pub fn start() -> Result<Self, String> {
        let out_dir = std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Documents")
            .join("Lumen-Memos");
        let _ = fs::create_dir_all(&out_dir);
        let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
        let out_path = out_dir.join(format!("Memo_{stamp}.wav"));

        let stop = Arc::new(AtomicBool::new(false));
        let stop_bg = Arc::clone(&stop);
        let saved_path = Arc::new(Mutex::new(None));
        let saved_bg = Arc::clone(&saved_path);

        // Pastikan perangkat mikrofon tersedia sebelum menjalankan thread rekam
        let wfx = build_pcm_format();
        let mut probe_h = HWAVEIN::default();
        let rc = unsafe {
            waveInOpen(
                Some(&mut probe_h),
                WAVE_MAPPER,
                &wfx,
                None,
                None,
                MIDI_WAVE_OPEN_TYPE(0),
            )
        };
        if rc != 0 {
            return Err(format!("Mikrofon tidak tersedia (kode WinMM {rc})"));
        }
        unsafe {
            let _ = waveInClose(probe_h);
        }

        let join = thread::Builder::new()
            .name("notch-voice-memo".to_string())
            .spawn(move || {
                if let Ok(bytes) = record_pcm_loop(&stop_bg) {
                    if !bytes.is_empty() {
                        let wav = wrap_pcm16_wav(&bytes, SAMPLE_RATE, CHANNELS);
                        if fs::write(&out_path, wav).is_ok() {
                            if let Ok(mut g) = saved_bg.lock() {
                                *g = Some(out_path);
                            }
                        }
                    }
                }
            })
            .map_err(|e| format!("Gagal mulai thread rekam: {e}"))?;

        Ok(Self {
            stop,
            saved_path,
            join: Some(join),
        })
    }

    pub fn stop_and_save(mut self) -> Option<PathBuf> {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
        self.saved_path.lock().ok().and_then(|mut g| g.take())
    }
}

impl Drop for VoiceMemoRecorder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

fn build_pcm_format() -> WAVEFORMATEX {
    let block_align = CHANNELS * (BITS_PER_SAMPLE / 8);
    WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM_TAG,
        nChannels: CHANNELS,
        nSamplesPerSec: SAMPLE_RATE,
        nAvgBytesPerSec: SAMPLE_RATE * u32::from(block_align),
        nBlockAlign: block_align,
        wBitsPerSample: BITS_PER_SAMPLE,
        cbSize: 0,
    }
}

fn record_pcm_loop(stop: &AtomicBool) -> Result<Vec<u8>, String> {
    let wfx = build_pcm_format();
    let mut hwi = HWAVEIN::default();
    let rc = unsafe {
        waveInOpen(
            Some(&mut hwi),
            WAVE_MAPPER,
            &wfx,
            None,
            None,
            MIDI_WAVE_OPEN_TYPE(0),
        )
    };
    if rc != 0 {
        return Err(format!("waveInOpen gagal ({rc})"));
    }

    const BUF_COUNT: usize = 3;
    const CHUNK_BYTES: usize = 6_400; // ~200 ms @ 16kHz 16-bit mono
    let mut bufs: Vec<Vec<u8>> = (0..BUF_COUNT).map(|_| vec![0u8; CHUNK_BYTES]).collect();
    let mut hdrs: Vec<WAVEHDR> = Vec::with_capacity(BUF_COUNT);
    for b in &mut bufs {
        hdrs.push(WAVEHDR {
            lpData: windows::core::PSTR(b.as_mut_ptr()),
            dwBufferLength: b.len() as u32,
            ..Default::default()
        });
    }

    let hdr_sz = std::mem::size_of::<WAVEHDR>() as u32;
    unsafe {
        for h in &mut hdrs {
            let _ = waveInPrepareHeader(hwi, h, hdr_sz);
            let _ = waveInAddBuffer(hwi, h, hdr_sz);
        }
        let _ = waveInStart(hwi);
    }

    let mut pcm_out: Vec<u8> = Vec::with_capacity(SAMPLE_RATE as usize * 2 * 10);
    // Batas aman maksimal 5 menit (~9.6 MB) agar RAM tetap terjaga
    const MAX_PCM_BYTES: usize = 9_600_000;

    while !stop.load(Ordering::Relaxed) && pcm_out.len() < MAX_PCM_BYTES {
        for i in 0..BUF_COUNT {
            if (hdrs[i].dwFlags & WHDR_DONE) != 0 {
                let recorded = (hdrs[i].dwBytesRecorded as usize).min(bufs[i].len());
                if recorded > 0 {
                    pcm_out.extend_from_slice(&bufs[i][..recorded]);
                }
                hdrs[i].dwBytesRecorded = 0;
                hdrs[i].dwFlags &= !WHDR_DONE;
                unsafe {
                    let _ = waveInAddBuffer(hwi, &mut hdrs[i], hdr_sz);
                }
            }
        }
        thread::sleep(Duration::from_millis(25));
    }

    unsafe {
        let _ = waveInStop(hwi);
        let _ = waveInReset(hwi);
        for i in 0..BUF_COUNT {
            let recorded = (hdrs[i].dwBytesRecorded as usize).min(bufs[i].len());
            if recorded > 0 && (hdrs[i].dwFlags & WHDR_DONE) != 0 {
                pcm_out.extend_from_slice(&bufs[i][..recorded]);
            }
            let _ = waveInUnprepareHeader(hwi, &mut hdrs[i], hdr_sz);
        }
        let _ = waveInClose(hwi);
    }
    Ok(pcm_out)
}

/// Membungkus byte PCM 16-bit menjadi berkas RIFF WAVE valid.
pub fn wrap_pcm16_wav(pcm: &[u8], sample_rate: u32, channels: u16) -> Vec<u8> {
    let data_len = pcm.len() as u32;
    let byte_rate = sample_rate * u32::from(channels) * 2;
    let block_align = channels * 2;
    let mut out = Vec::with_capacity(44 + pcm.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(pcm);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_pcm16_into_valid_riff_wav() {
        let wav = wrap_pcm16_wav(&[0u8; 320], 16_000, 1);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(wav.len(), 44 + 320);
    }
}
