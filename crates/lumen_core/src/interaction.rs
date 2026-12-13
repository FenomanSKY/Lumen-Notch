// [Diubah oleh Gemini - 2026-12-08] State machine Drag-Aside (tarik bebas tanpa membuka menu + auto-return 3 detik) & klik/sentuh tahan jitter 8 DIP

use crate::layout::RectF;
use crate::physics::{Spring2D, SpringConfig};

/// Ambang jarak gerak mouse/sentuh (DIP) sebelum tekan dianggap Drag-Aside (tahan tremor jari).
pub const DRAG_THRESHOLD_DIP: f32 = 8.0;

/// Status tarik-bebas overlay untuk menyingkirkan kapsul dari tab browser.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DragDodgePhase {
    /// Berada di posisi jangkar normal atas layar.
    Anchored,
    /// Mouse/sentuh baru ditekan pada kapsul; belum pasti klik atau drag.
    PendingPress {
        start_x: f32,
        start_y: f32,
        base_offset_x: f32,
        base_offset_y: f32,
        from_holding: bool,
        drag_enabled: bool,
    },
    /// Sedang ditarik bebas oleh pengguna — ekspansi menu utama DIBLOKIR MUTLAK.
    Dragging {
        start_x: f32,
        start_y: f32,
        base_offset_x: f32,
        base_offset_y: f32,
    },
    /// Baru dilepas di posisi sementara; menunggu jeda (default 3000 ms) sebelum balik.
    Holding {
        remaining_ms: u32,
        total_ms: u32,
    },
    /// Meluncur kembali ke jangkar atas (0, 0) dengan fisika pegas 2D.
    Returning,
}

/// Hasil evaluasi pelepasan klik pada kapsul idle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseOutcome {
    /// Klik bersih tanpa drag (boleh membuka/menutup menu utama).
    CleanClick,
    /// Pelepasan dari Drag-Aside (DILARANG membuka menu utama; mulai jeda kembali).
    DragReleased,
    /// Tidak ada aksi.
    None,
}

/// Pengelola posisi offset Drag-Aside yang deterministik dan teruji.
#[derive(Debug, Clone, PartialEq)]
pub struct DragDodgeController {
    pub phase: DragDodgePhase,
    pub offset: Spring2D,
}

impl Default for DragDodgeController {
    fn default() -> Self {
        Self::new()
    }
}

impl DragDodgeController {
    pub const fn new() -> Self {
        Self {
            phase: DragDodgePhase::Anchored,
            offset: Spring2D::new(0.0, 0.0),
        }
    }

    pub fn offset_xy(&self) -> (f32, f32) {
        (self.offset.x.value, self.offset.y.value)
    }

    /// Mengembalikan `true` jika menu utama BOLEH dibuka (hover/klik).
    /// Selama `Dragging`, `Holding`, atau `Returning`, ekspansi diblokir agar tidak mengganggu tab browser.
    pub fn can_expand_menu(&self) -> bool {
        matches!(self.phase, DragDodgePhase::Anchored)
    }

    pub fn is_dragging(&self) -> bool {
        matches!(self.phase, DragDodgePhase::Dragging { .. })
    }

    pub fn is_pressing_or_dragging(&self) -> bool {
        matches!(
            self.phase,
            DragDodgePhase::PendingPress { .. } | DragDodgePhase::Dragging { .. }
        )
    }

    /// Kemajuan countdown kembali (1.0 = baru dilepas, 0.0 = siap meluncur balik).
    pub fn hold_progress(&self) -> Option<f32> {
        match self.phase {
            DragDodgePhase::Holding {
                remaining_ms,
                total_ms,
            } if total_ms > 0 => Some((remaining_ms as f32 / total_ms as f32).clamp(0.0, 1.0)),
            _ => None,
        }
    }

    /// Menekan tombol kiri mouse / sentuh pada kapsul idle (selalu catat PendingPress agar klik/tap selalu membuka notch walau Drag-Aside mati).
    pub fn pointer_down(&mut self, screen_x: f32, screen_y: f32, drag_enabled: bool) {
        let from_holding = matches!(
            self.phase,
            DragDodgePhase::Holding { .. } | DragDodgePhase::Returning
        );
        self.offset.snap(self.offset.x.value, self.offset.y.value);
        self.phase = DragDodgePhase::PendingPress {
            start_x: screen_x,
            start_y: screen_y,
            base_offset_x: self.offset.x.value,
            base_offset_y: self.offset.y.value,
            from_holding,
            drag_enabled,
        };
    }

    /// Menggerakkan mouse saat tombol ditahan; mengembalikan `true` bila masuk/berada di mode `Dragging`.
    pub fn pointer_move(
        &mut self,
        screen_x: f32,
        screen_y: f32,
        home_rect: RectF,
        work_area: RectF,
    ) -> bool {
        match self.phase {
            DragDodgePhase::PendingPress {
                start_x,
                start_y,
                base_offset_x,
                base_offset_y,
                drag_enabled,
                ..
            } => {
                if !drag_enabled {
                    return false;
                }
                let dx = screen_x - start_x;
                let dy = screen_y - start_y;
                if dx.hypot(dy) > DRAG_THRESHOLD_DIP {
                    self.phase = DragDodgePhase::Dragging {
                        start_x,
                        start_y,
                        base_offset_x,
                        base_offset_y,
                    };
                    let (cx, cy) = clamp_offset(
                        base_offset_x + dx,
                        base_offset_y + dy,
                        home_rect,
                        work_area,
                    );
                    self.offset.snap(cx, cy);
                    true
                } else {
                    false
                }
            }
            DragDodgePhase::Dragging {
                start_x,
                start_y,
                base_offset_x,
                base_offset_y,
            } => {
                let (cx, cy) = clamp_offset(
                    base_offset_x + (screen_x - start_x),
                    base_offset_y + (screen_y - start_y),
                    home_rect,
                    work_area,
                );
                self.offset.snap(cx, cy);
                true
            }
            _ => false,
        }
    }

    /// Melepas tombol mouse; menentukan apakah klik bersih atau akhir Drag-Aside.
    pub fn pointer_up(&mut self, return_delay_ms: u32) -> ReleaseOutcome {
        match self.phase {
            DragDodgePhase::PendingPress { from_holding, .. } => {
                if from_holding {
                    // Klik singkat saat sedang ditahan -> reset jeda tanpa membuka menu
                    self.phase = DragDodgePhase::Holding {
                        remaining_ms: return_delay_ms,
                        total_ms: return_delay_ms,
                    };
                    ReleaseOutcome::DragReleased
                } else {
                    self.phase = DragDodgePhase::Anchored;
                    ReleaseOutcome::CleanClick
                }
            }
            DragDodgePhase::Dragging { .. } => {
                self.phase = DragDodgePhase::Holding {
                    remaining_ms: return_delay_ms,
                    total_ms: return_delay_ms,
                };
                ReleaseOutcome::DragReleased
            }
            _ => ReleaseOutcome::None,
        }
    }

    /// Membatalkan drag (mis. jendela kehilangan capture) dengan kembali aman.
    pub fn cancel_capture(&mut self, return_delay_ms: u32) {
        if matches!(
            self.phase,
            DragDodgePhase::Dragging { .. } | DragDodgePhase::PendingPress { .. }
        ) {
            let (ox, oy) = self.offset_xy();
            if ox.hypot(oy) > 1.0 {
                self.phase = DragDodgePhase::Holding {
                    remaining_ms: return_delay_ms,
                    total_ms: return_delay_ms,
                };
            } else {
                self.phase = DragDodgePhase::Anchored;
            }
        }
    }

    /// Memajukan timer countdown & animasi pegas balik. Mengembalikan `true` jika perlu frame berikutnya.
    pub fn tick(&mut self, dt_ms: u32, reduced_motion: bool) -> bool {
        match self.phase {
            DragDodgePhase::Holding {
                remaining_ms,
                total_ms,
            } => {
                let next = remaining_ms.saturating_sub(dt_ms);
                if next == 0 {
                    self.phase = DragDodgePhase::Returning;
                    self.offset.set_target(0.0, 0.0);
                } else {
                    self.phase = DragDodgePhase::Holding {
                        remaining_ms: next,
                        total_ms,
                    };
                }
                true
            }
            DragDodgePhase::Returning => {
                let moving = self.offset.step(
                    (dt_ms as f32) / 1000.0,
                    SpringConfig::RETURN_GLIDE,
                    reduced_motion,
                );
                if !moving {
                    self.offset.snap(0.0, 0.0);
                    self.phase = DragDodgePhase::Anchored;
                }
                moving
            }
            DragDodgePhase::Dragging { .. } => true,
            DragDodgePhase::Anchored | DragDodgePhase::PendingPress { .. } => false,
        }
    }

    /// Memulihkan langsung ke jangkar atas (mis. saat tombol Hide-to-Line ditekan).
    pub fn reset_home(&mut self) {
        self.offset.snap(0.0, 0.0);
        self.phase = DragDodgePhase::Anchored;
    }
}

fn clamp_offset(dx: f32, dy: f32, home: RectF, work: RectF) -> (f32, f32) {
    let margin = 8.0;
    let min_x = (work.x + margin) - home.x;
    let max_x = (work.right() - margin - home.w) - home.x;
    let min_y = (work.y + margin) - home.y;
    let max_y = (work.bottom() - margin - home.h) - home.y;
    (
        dx.clamp(min_x.min(max_x), min_x.max(max_x)),
        dy.clamp(min_y.min(max_y), min_y.max(max_y)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_home() -> RectF {
        RectF::new(857.0, 8.0, 206.0, 36.0)
    }

    fn test_work() -> RectF {
        RectF::new(0.0, 0.0, 1920.0, 1040.0)
    }

    #[test]
    fn drag_blocks_menu_expand_holds_3s_and_returns_smoothly() {
        let mut ctrl = DragDodgeController::new();
        assert!(ctrl.can_expand_menu());

        // Tekan & geser 180 dip ke kanan-bawah (menyingkir dari tab browser)
        ctrl.pointer_down(960.0, 26.0, true);
        let dragging = ctrl.pointer_move(1140.0, 126.0, test_home(), test_work());
        assert!(dragging);
        assert!(ctrl.is_dragging());
        assert!(!ctrl.can_expand_menu(), "Expand MUST be blocked while dragging");
        assert!((ctrl.offset_xy().0 - 180.0).abs() < 0.01);
        assert!((ctrl.offset_xy().1 - 100.0).abs() < 0.01);

        // Lepas mouse -> TIDAK membuka menu utama, mulai jeda 3000 ms
        let outcome = ctrl.pointer_up(3_000);
        assert_eq!(outcome, ReleaseOutcome::DragReleased);
        assert!(!ctrl.can_expand_menu());
        assert_eq!(ctrl.hold_progress(), Some(1.0));

        // Setelah 2000 ms masih tertahan di posisi sementara
        ctrl.tick(2_000, false);
        assert!(matches!(ctrl.phase, DragDodgePhase::Holding { remaining_ms: 1_000, .. }));
        assert!((ctrl.offset_xy().0 - 180.0).abs() < 0.01);

        // Setelah total 3000 ms masuk fase Returning lalu kembali mulus ke (0, 0)
        ctrl.tick(1_000, false);
        assert_eq!(ctrl.phase, DragDodgePhase::Returning);

        for _ in 0..90 {
            if !ctrl.tick(16, false) {
                break;
            }
        }
        assert_eq!(ctrl.phase, DragDodgePhase::Anchored);
        assert_eq!(ctrl.offset_xy(), (0.0, 0.0));
        assert!(ctrl.can_expand_menu());
    }

    #[test]
    fn re_dragging_during_hold_resets_timer_without_opening_menu() {
        let mut ctrl = DragDodgeController::new();
        ctrl.pointer_down(960.0, 26.0, true);
        ctrl.pointer_move(1080.0, 96.0, test_home(), test_work());
        assert_eq!(ctrl.pointer_up(3_000), ReleaseOutcome::DragReleased);
        ctrl.tick(2_500, false);
        assert!(matches!(ctrl.phase, DragDodgePhase::Holding { remaining_ms: 500, .. }));

        // Tarik lagi sebelum 3 detik habis -> timer reset penuh ke 3000 ms
        ctrl.pointer_down(1080.0, 96.0, true);
        ctrl.pointer_move(1120.0, 140.0, test_home(), test_work());
        assert_eq!(ctrl.pointer_up(3_000), ReleaseOutcome::DragReleased);
        assert!(matches!(ctrl.phase, DragDodgePhase::Holding { remaining_ms: 3_000, .. }));
        assert!(!ctrl.can_expand_menu());
    }

    #[test]
    fn small_click_without_drag_returns_clean_click() {
        let mut ctrl = DragDodgeController::new();
        ctrl.pointer_down(960.0, 26.0, true);
        let dragging = ctrl.pointer_move(962.0, 27.0, test_home(), test_work());
        assert!(!dragging);
        assert_eq!(ctrl.pointer_up(3_000), ReleaseOutcome::CleanClick);
        assert!(ctrl.can_expand_menu());
    }

    #[test]
    fn drag_offset_is_clamped_inside_monitor_work_area() {
        let mut ctrl = DragDodgeController::new();
        ctrl.pointer_down(960.0, 26.0, true);
        ctrl.pointer_move(9999.0, -500.0, test_home(), test_work());
        let (ox, oy) = ctrl.offset_xy();
        let moved = test_home().translate(ox, oy);
        assert!(moved.right() <= test_work().right() - 7.5);
        assert!(moved.y >= test_work().y + 7.5);
    }

    #[test]
    fn click_with_drag_disabled_still_returns_clean_click() {
        let mut ctrl = DragDodgeController::new();
        ctrl.pointer_down(960.0, 26.0, false);
        let dragging = ctrl.pointer_move(980.0, 40.0, test_home(), test_work());
        assert!(!dragging, "Drag must stay disabled when drag_aside_enabled=false");
        assert_eq!(
            ctrl.pointer_up(3_000),
            ReleaseOutcome::CleanClick,
            "Click/tap MUST still emit CleanClick even when drag_aside_enabled=false"
        );
    }

    #[test]
    fn touch_tap_with_small_jitter_up_to_8_dip_returns_clean_click_when_drag_enabled() {
        let mut ctrl = DragDodgeController::new();
        ctrl.pointer_down(960.0, 26.0, true);
        // Jitter sentuh wajar ~6.5 dip tidak boleh disalahartikan sebagai drag
        let dragging = ctrl.pointer_move(965.0, 30.0, test_home(), test_work());
        assert!(
            !dragging,
            "Small 6.4-dip touch tremor must NOT enter Dragging state"
        );
        assert_eq!(ctrl.pointer_up(3_000), ReleaseOutcome::CleanClick);
    }
}
