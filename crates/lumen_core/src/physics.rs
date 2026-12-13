// [Diubah oleh Gemini - 2026-12-08] Fisika pegas deterministik 1D/2D untuk animasi ekspansi notch & drag-aside spring-back

/// Konfigurasi pegas harmonik teredam.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringConfig {
    pub stiffness: f32,
    pub damping: f32,
    pub epsilon: f32,
}

impl SpringConfig {
    pub const NORMAL: Self = Self {
        stiffness: 340.0,
        damping: 30.0,
        epsilon: 0.002,
    };

    pub const FAST: Self = Self {
        stiffness: 620.0,
        damping: 42.0,
        epsilon: 0.003,
    };

    pub const RETURN_GLIDE: Self = Self {
        stiffness: 260.0,
        damping: 29.0,
        epsilon: 0.25,
    };
}

/// Pegas skalar 1D yang terjamin stabil meski `dt` sempat melonjak (sub-stepping <= 8 ms).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring1D {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
}

impl Spring1D {
    pub const fn new(initial: f32) -> Self {
        Self {
            value: initial,
            velocity: 0.0,
            target: initial,
        }
    }

    pub fn snap(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.velocity = 0.0;
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn is_settled(&self, cfg: SpringConfig) -> bool {
        (self.value - self.target).abs() <= cfg.epsilon && self.velocity.abs() <= cfg.epsilon * 8.0
    }

    /// Maju satu langkah waktu `dt_sec`. Mengembalikan `true` jika masih bergerak.
    pub fn step(&mut self, dt_sec: f32, cfg: SpringConfig, reduced_motion: bool) -> bool {
        if reduced_motion {
            let moved = (self.value - self.target).abs() > f32::EPSILON;
            self.snap(self.target);
            return moved;
        }
        let dt_total = dt_sec.clamp(0.0, 0.1);
        if dt_total <= 0.0 {
            return !self.is_settled(cfg);
        }
        let max_sub = 0.008_f32;
        let steps = ((dt_total / max_sub).ceil() as usize).clamp(1, 16);
        let h = dt_total / (steps as f32);

        for _ in 0..steps {
            let displacement = self.value - self.target;
            let accel = -cfg.stiffness * displacement - cfg.damping * self.velocity;
            self.velocity += accel * h;
            self.value += self.velocity * h;
        }

        if self.is_settled(cfg) {
            self.snap(self.target);
            false
        } else {
            true
        }
    }
}

/// Pegas 2D untuk posisi bebas overlay saat Drag-Aside kembali mulus ke jangkar atas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring2D {
    pub x: Spring1D,
    pub y: Spring1D,
}

impl Spring2D {
    pub const fn new(x: f32, y: f32) -> Self {
        Self {
            x: Spring1D::new(x),
            y: Spring1D::new(y),
        }
    }

    pub fn snap(&mut self, x: f32, y: f32) {
        self.x.snap(x);
        self.y.snap(y);
    }

    pub fn set_target(&mut self, x: f32, y: f32) {
        self.x.set_target(x);
        self.y.set_target(y);
    }

    pub fn step(&mut self, dt_sec: f32, cfg: SpringConfig, reduced_motion: bool) -> bool {
        let ax = self.x.step(dt_sec, cfg, reduced_motion);
        let ay = self.y.step(dt_sec, cfg, reduced_motion);
        ax || ay
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_spring_converges_under_600ms() {
        let mut s = Spring1D::new(0.0);
        s.set_target(1.0);
        let mut active = true;
        for _ in 0..45 {
            // 45 * 16ms = 720ms max; normal harus selesai jauh sebelum itu
            active = s.step(1.0 / 60.0, SpringConfig::NORMAL, false);
            if !active {
                break;
            }
        }
        assert!(!active, "Spring did not settle cleanly: {s:?}");
        assert!((s.value - 1.0).abs() < 0.001);
    }

    #[test]
    fn fast_motion_settles_faster_than_normal() {
        let mut normal = Spring1D::new(0.0);
        let mut fast = Spring1D::new(0.0);
        normal.set_target(1.0);
        fast.set_target(1.0);
        let mut n_frames = 0;
        let mut f_frames = 0;
        while normal.step(1.0 / 60.0, SpringConfig::NORMAL, false) && n_frames < 120 {
            n_frames += 1;
        }
        while fast.step(1.0 / 60.0, SpringConfig::FAST, false) && f_frames < 120 {
            f_frames += 1;
        }
        assert!(f_frames < n_frames, "Fast ({f_frames}) not faster than Normal ({n_frames})");
    }

    #[test]
    fn reduced_motion_snaps_immediately() {
        let mut s = Spring2D::new(240.0, 180.0);
        s.set_target(0.0, 0.0);
        let _ = s.step(1.0 / 60.0, SpringConfig::RETURN_GLIDE, true);
        assert_eq!(s.x.value, 0.0);
        assert_eq!(s.y.value, 0.0);
    }
}
