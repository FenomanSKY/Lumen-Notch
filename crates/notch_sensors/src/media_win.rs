// [Diubah oleh Gemini - 2026-12-12] Sensor & Kontrol Media Windows via WinRT GSMTC + Ekstrapolasi Timeline Real-Time (LastUpdatedTime + fallback Instant) & Sampul Album BGRA8

use crate::{MediaCommand, MediaSnapshot};
use notch_core::dock::BgraBitmap;
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, BitmapTransform, ColorManagementMode,
    ExifOrientationMode,
};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};

const FILETIME_UNIX_EPOCH_TICKS: i64 = 116_444_736_000_000_000;

#[derive(Default)]
pub struct MediaMonitor {
    manager: Option<GlobalSystemMediaTransportControlsSessionManager>,
    last_art_key: String,
    cached_art: Option<Arc<BgraBitmap>>,
    last_raw_pos_key: String,
    last_raw_pos_ms: u64,
    last_raw_pos_at: Option<Instant>,
}

impl MediaMonitor {
    fn ensure_manager(&mut self) -> Option<&GlobalSystemMediaTransportControlsSessionManager> {
        if self.manager.is_none() {
            let op = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().ok()?;
            self.manager = op.join().ok();
        }
        self.manager.as_ref()
    }

    fn pick_session(&mut self) -> Option<GlobalSystemMediaTransportControlsSession> {
        let mgr = self.ensure_manager()?;
        if let Ok(sessions) = mgr.GetSessions() {
            let count = sessions.Size().unwrap_or(0);
            for i in 0..count {
                if let Ok(sess) = sessions.GetAt(i) {
                    if let Ok(info) = sess.GetPlaybackInfo() {
                        if info.PlaybackStatus().ok()
                            == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
                        {
                            return Some(sess);
                        }
                    }
                }
            }
        }
        mgr.GetCurrentSession().ok()
    }

    pub fn sample(&mut self) -> MediaSnapshot {
        let Some(sess) = self.pick_session() else {
            return MediaSnapshot::default();
        };

        let playing = sess
            .GetPlaybackInfo()
            .ok()
            .and_then(|i| i.PlaybackStatus().ok())
            .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
            .unwrap_or(false);

        let props_opt = sess
            .TryGetMediaPropertiesAsync()
            .ok()
            .and_then(|op| op.join().ok());

        let (title, artist) = props_opt
            .as_ref()
            .map(|props| {
                let t = props.Title().map(|s| s.to_string_lossy()).unwrap_or_default();
                let a = props.Artist().map(|s| s.to_string_lossy()).unwrap_or_default();
                (t, a)
            })
            .unwrap_or_default();

        if title.trim().is_empty() && artist.trim().is_empty() {
            return MediaSnapshot::default();
        }

        // Dekode sampul album nyata hanya sekali per pergantian judul+artis (0 beban ulang saat idle)
        let art_key = format!("{title}|{artist}");
        if art_key != self.last_art_key {
            self.last_art_key = art_key.clone();
            self.cached_art = props_opt
                .as_ref()
                .and_then(decode_gsmtc_thumbnail)
                .map(Arc::new);
        }

        let now_100ns = now_winrt_universal_time_100ns();
        let (raw_pos_ms, duration_ms, last_upd_100ns) = sess
            .GetTimelineProperties()
            .ok()
            .map(|tl| {
                let pos = tl
                    .Position()
                    .map(|d| (d.Duration.max(0) / 10_000) as u64)
                    .unwrap_or(0);
                let end = tl
                    .EndTime()
                    .map(|d| (d.Duration.max(0) / 10_000) as u64)
                    .unwrap_or(0);
                let upd = tl
                    .LastUpdatedTime()
                    .map(|dt| dt.UniversalTime)
                    .unwrap_or(0);
                (pos, end, upd)
            })
            .unwrap_or((0, 0, 0));

        // Ekstrapolasi posisi aktual GSMTC: Windows hanya memperbarui `tl.Position()` pada saat play/pause/seek.
        // Bila `LastUpdatedTime` tidak tersedia (=0), gunakan fallback jam lokal `Instant` sejak `raw_pos_ms` berubah.
        let mut position_ms = extrapolate_gsmtc_position_ms(
            raw_pos_ms,
            duration_ms,
            last_upd_100ns,
            now_100ns,
            playing,
        );
        if playing && last_upd_100ns <= 0 {
            if self.last_raw_pos_key != art_key || self.last_raw_pos_ms != raw_pos_ms {
                self.last_raw_pos_key = art_key;
                self.last_raw_pos_ms = raw_pos_ms;
                self.last_raw_pos_at = Some(Instant::now());
            } else if let Some(since) = self.last_raw_pos_at {
                let extra = since.elapsed().as_millis() as u64;
                position_ms = raw_pos_ms.saturating_add(extra);
                if duration_ms > 0 {
                    position_ms = position_ms.min(duration_ms);
                }
            }
        } else {
            self.last_raw_pos_key = art_key;
            self.last_raw_pos_ms = raw_pos_ms;
            self.last_raw_pos_at = Some(Instant::now());
        }

        let app_id = sess
            .SourceAppUserModelId()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default();
        let source_name = prettify_media_source(&app_id);

        MediaSnapshot {
            active: true,
            playing,
            title,
            artist: if artist.trim().is_empty() {
                source_name.clone()
            } else {
                artist
            },
            source_name,
            position_ms,
            duration_ms,
            artwork: self.cached_art.clone(),
        }
    }

    pub fn control(&mut self, cmd: MediaCommand) -> bool {
        let Some(sess) = self.pick_session() else {
            return false;
        };
        let op = match cmd {
            MediaCommand::TogglePlayPause => sess.TryTogglePlayPauseAsync(),
            MediaCommand::Next => sess.TrySkipNextAsync(),
            MediaCommand::Previous => sess.TrySkipPreviousAsync(),
        };
        op.ok().and_then(|o| o.join().ok()).unwrap_or(false)
    }
}

fn now_winrt_universal_time_100ns() -> i64 {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    FILETIME_UNIX_EPOCH_TICKS
        .saturating_add((dur.as_secs() as i64).saturating_mul(10_000_000))
        .saturating_add((dur.subsec_nanos() / 100) as i64)
}

/// Menghitung posisi putar aktual (`ms`) dari snapshot `Position` + `LastUpdatedTime` WinRT GSMTC.
pub fn extrapolate_gsmtc_position_ms(
    raw_pos_ms: u64,
    duration_ms: u64,
    last_updated_100ns: i64,
    now_100ns: i64,
    playing: bool,
) -> u64 {
    let extra_ms = if playing && last_updated_100ns > FILETIME_UNIX_EPOCH_TICKS && now_100ns > last_updated_100ns {
        ((now_100ns - last_updated_100ns) / 10_000).min(7_200_000) as u64
    } else {
        0
    };
    let pos = raw_pos_ms.saturating_add(extra_ms);
    if duration_ms > 0 {
        pos.min(duration_ms)
    } else {
        pos
    }
}

fn decode_gsmtc_thumbnail(
    props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Option<BgraBitmap> {
    let thumb_ref = props.Thumbnail().ok()?;
    let stream = thumb_ref.OpenReadAsync().ok()?.join().ok()?;
    let decoder = BitmapDecoder::CreateAsync(&stream).ok()?.join().ok()?;
    let target_sz = 128u32;
    let tf = BitmapTransform::new().ok()?;
    let _ = tf.SetScaledWidth(target_sz);
    let _ = tf.SetScaledHeight(target_sz);
    let data = decoder
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Premultiplied,
            &tf,
            ExifOrientationMode::RespectExifOrientation,
            ColorManagementMode::ColorManageToSRgb,
        )
        .ok()?
        .join()
        .ok()?;
    let bytes = data.DetachPixelData().ok()?;
    let pixels: Vec<u8> = bytes.to_vec();
    let bmp = BgraBitmap {
        width: target_sz,
        height: target_sz,
        pixels,
    };
    bmp.is_valid().then_some(bmp)
}

pub fn prettify_media_source(app_id: &str) -> String {
    let lower = app_id.to_ascii_lowercase();
    if lower.contains("spotify") {
        "Spotify".to_string()
    } else if lower.contains("chrome") {
        "Chrome".to_string()
    } else if lower.contains("msedge") || lower.contains("edge") {
        "Edge".to_string()
    } else if lower.contains("firefox") {
        "Firefox".to_string()
    } else if lower.contains("opera") {
        "Opera".to_string()
    } else if lower.contains("vlc") {
        "VLC".to_string()
    } else {
        let tail = app_id.rsplit(['\\', '!']).next().unwrap_or(app_id);
        let clean = tail.strip_suffix(".exe").unwrap_or(tail);
        if clean.is_empty() {
            "Media".to_string()
        } else {
            clean.to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prettifies_common_media_aumids() {
        assert_eq!(prettify_media_source("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"), "Spotify");
        assert_eq!(prettify_media_source("Chrome"), "Chrome");
        assert_eq!(prettify_media_source("MSEdge"), "Edge");
    }

    #[test]
    fn extrapolates_frozen_gsmtc_position_when_playing_and_clamps_to_duration() {
        let base_upd = FILETIME_UNIX_EPOCH_TICKS + 1_795_726_000_i64 * 10_000_000;
        let now_plus_12s = base_upd + 12_500_i64 * 10_000;
        // Saat playing, posisi 10.000 ms + 12.500 ms berlalu = 22.500 ms
        assert_eq!(
            extrapolate_gsmtc_position_ms(10_000, 210_000, base_upd, now_plus_12s, true),
            22_500
        );
        // Saat paused, posisi tidak bertambah
        assert_eq!(
            extrapolate_gsmtc_position_ms(10_000, 210_000, base_upd, now_plus_12s, false),
            10_000
        );
        // Clamp aman di akhir lagu
        assert_eq!(
            extrapolate_gsmtc_position_ms(205_000, 210_000, base_upd, now_plus_12s, true),
            210_000
        );
    }
}
