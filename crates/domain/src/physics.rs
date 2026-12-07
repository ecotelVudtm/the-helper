use crate::geometry::Point;

/// Frame-rate-independent critically-damped exponential transition.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring1D {
    pub current: f32,
    pub target: f32,
    pub stiffness: f32,
}

impl Spring1D {
    pub const fn new(initial: f32, stiffness: f32) -> Self {
        Self {
            current: initial,
            target: initial,
            stiffness,
        }
    }

    /// Advances the spring by `dt_secs` using `1 - e^(-k * dt)`.
    /// Returns `true` if value changed or is still animating.
    pub fn step(&mut self, dt_secs: f32) -> bool {
        let dt = dt_secs.clamp(0.0, 0.05);
        if (self.target - self.current).abs() <= 0.0005 {
            let changed = (self.target - self.current).abs() > f32::EPSILON;
            self.current = self.target;
            return changed;
        }
        let alpha = 1.0 - (-self.stiffness * dt).exp();
        self.current += (self.target - self.current) * alpha;
        if (self.target - self.current).abs() <= 0.0005 {
            self.current = self.target;
        }
        true
    }

    pub fn snap_if_settled(&mut self, epsilon: f32) {
        if (self.target - self.current).abs() <= epsilon {
            self.current = self.target;
        }
    }

    pub fn is_settled(&self) -> bool {
        (self.target - self.current).abs() <= 0.0005
    }
}

/// 2nd-order underdamped liquid water physics (inertia lean, slosh ripples, continuous global eye tracking, blinking).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaterBodyPhysics {
    /// Current sideways/vertical inertia lean in normalized `-0.85..=0.85`.
    pub lean: Point,
    pub lean_vel: Point,
    /// Secondary spring for cute eye inertia lag behind the water body.
    pub eye_lag: Point,
    pub eye_vel: Point,
    /// Smooth continuous global cursor gaze (`-1.0..=1.0`).
    pub eye_look: Point,
    pub eye_look_target: Point,
    /// Smooth vertical expression scaling (no abrupt jump on hover/drag).
    pub eye_scale_y: f32,
    pub eye_scale_y_target: f32,
    /// Surface slosh energy (`0.0..=1.0`), boosted on drag/hover and decaying smoothly.
    pub slosh_energy: f32,
    /// Continuous wave phase (radians) driving gentle organic water surface ripples.
    pub wave_phase: f32,
    pub blink_timer: f32,
    /// `0.0` = eyes open, `1.0` = eyes closed.
    pub blink_amount: f32,
}

impl Default for WaterBodyPhysics {
    fn default() -> Self {
        Self::new()
    }
}

impl WaterBodyPhysics {
    pub const fn new() -> Self {
        Self {
            lean: Point::new(0.0, 0.0),
            lean_vel: Point::new(0.0, 0.0),
            eye_lag: Point::new(0.0, 0.0),
            eye_vel: Point::new(0.0, 0.0),
            eye_look: Point::new(0.0, 0.0),
            eye_look_target: Point::new(0.0, 0.0),
            eye_scale_y: 1.0,
            eye_scale_y_target: 1.0,
            slosh_energy: 0.0,
            wave_phase: 0.0,
            blink_timer: 0.0,
            blink_amount: 0.0,
        }
    }

    pub fn set_look_target(&mut self, tx: f32, ty: f32) {
        self.eye_look_target = Point::new(tx.clamp(-1.0, 1.0), ty.clamp(-1.0, 1.0));
    }

    pub fn set_eye_scale_y_target(&mut self, target: f32) {
        self.eye_scale_y_target = target.clamp(0.5, 1.3);
    }

    /// Injects an inertia impulse opposite to the drag delta so the water orb leans & sloshes.
    pub fn apply_drag_delta(&mut self, dx_px: f32, dy_px: f32) {
        let ix = (-dx_px * 0.22).clamp(-6.5, 6.5);
        let iy = (-dy_px * 0.22).clamp(-6.5, 6.5);
        self.lean_vel.x = (self.lean_vel.x + ix).clamp(-10.0, 10.0);
        self.lean_vel.y = (self.lean_vel.y + iy).clamp(-10.0, 10.0);
        self.eye_vel.x = (self.eye_vel.x + ix * 0.85).clamp(-9.0, 9.0);
        self.eye_vel.y = (self.eye_vel.y + iy * 0.85).clamp(-9.0, 9.0);

        let speed = (dx_px * dx_px + dy_px * dy_px).sqrt();
        let boost = (speed * 0.045).clamp(0.0, 0.65);
        self.slosh_energy = (self.slosh_energy + boost).min(1.0);
    }

    /// Gentle ripple when the pointer first touches the water orb.
    pub fn apply_hover_ripple(&mut self) {
        self.slosh_energy = (self.slosh_energy + 0.28).min(1.0);
    }

    /// Splash impulse when morphing between orb, top pill, and expanded YouTube screen.
    pub fn apply_morph_splash(&mut self) {
        self.slosh_energy = (self.slosh_energy + 0.65).min(1.0);
        self.lean_vel.y = (self.lean_vel.y + 3.2).clamp(-10.0, 10.0);
    }

    /// Advances liquid springs, smooth eye gaze, surface wave phase, and periodic blinking.
    pub fn step(&mut self, dt_secs: f32) {
        let dt = dt_secs.clamp(0.0005, 0.033);
        let sub_steps = if dt > 0.012 { 2 } else { 1 };
        let sub_dt = dt / sub_steps as f32;

        for _ in 0..sub_steps {
            // 1. Continuous organic water surface wave
            self.wave_phase += sub_dt * (2.6 + self.slosh_energy * 5.0);
            if self.wave_phase > std::f32::consts::TAU * 64.0 {
                self.wave_phase -= std::f32::consts::TAU * 64.0;
            }

            // 2. 2nd-order underdamped spring for liquid lean (omega = 15, zeta = 0.28)
            let omega = 15.0_f32;
            let zeta = 0.28_f32;
            let k = omega * omega;
            let c = 2.0 * zeta * omega;

            let ax = -k * self.lean.x - c * self.lean_vel.x;
            let ay = -k * self.lean.y - c * self.lean_vel.y;
            self.lean_vel.x += ax * sub_dt;
            self.lean_vel.y += ay * sub_dt;
            self.lean.x = (self.lean.x + self.lean_vel.x * sub_dt).clamp(-0.85, 0.85);
            self.lean.y = (self.lean.y + self.lean_vel.y * sub_dt).clamp(-0.85, 0.85);

            // 3. Secondary eye lag spring chasing `lean * 0.75` (omega = 13, zeta = 0.34)
            let e_omega = 13.0_f32;
            let e_zeta = 0.34_f32;
            let ek = e_omega * e_omega;
            let ec = 2.0 * e_zeta * e_omega;
            let target_ex = self.lean.x * 0.75;
            let target_ey = self.lean.y * 0.75;

            let eax = ek * (target_ex - self.eye_lag.x) - ec * self.eye_vel.x;
            let eay = ek * (target_ey - self.eye_lag.y) - ec * self.eye_vel.y;
            self.eye_vel.x += eax * sub_dt;
            self.eye_vel.y += eay * sub_dt;
            self.eye_lag.x = (self.eye_lag.x + self.eye_vel.x * sub_dt).clamp(-0.9, 0.9);
            self.eye_lag.y = (self.eye_lag.y + self.eye_vel.y * sub_dt).clamp(-0.9, 0.9);

            // 4. Silky-smooth continuous global gaze & vertical expression easing (zero jump)
            let look_alpha = 1.0 - (-12.0 * sub_dt).exp();
            self.eye_look.x += (self.eye_look_target.x - self.eye_look.x) * look_alpha;
            self.eye_look.y += (self.eye_look_target.y - self.eye_look.y) * look_alpha;

            let scale_alpha = 1.0 - (-14.0 * sub_dt).exp();
            self.eye_scale_y += (self.eye_scale_y_target - self.eye_scale_y) * scale_alpha;

            // 5. Smoothly decay slosh energy
            self.slosh_energy *= (-2.8 * sub_dt).exp();
            if self.slosh_energy < 0.001 {
                self.slosh_energy = 0.0;
            }
        }

        // 6. Periodic natural blink (0.14s blink every 4.5s)
        self.blink_timer += dt;
        let cycle = 4.5_f32;
        if self.blink_timer >= cycle {
            self.blink_timer -= cycle;
        }
        let blink_dur = 0.14_f32;
        if self.blink_timer < blink_dur {
            let phase = self.blink_timer / blink_dur;
            self.blink_amount = (phase * std::f32::consts::PI).sin().clamp(0.0, 1.0);
        } else {
            self.blink_amount = 0.0;
        }
    }

    pub fn is_high_activity(&self) -> bool {
        self.slosh_energy > 0.02
            || self.lean.x.abs() > 0.01
            || self.lean.y.abs() > 0.01
            || self.lean_vel.x.abs() > 0.01
            || self.lean_vel.y.abs() > 0.01
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_converges_consistently_across_60hz_and_240hz() {
        let mut s60 = Spring1D::new(0.0, 14.0);
        s60.target = 1.0;
        for _ in 0..30 {
            s60.step(1.0 / 60.0);
        }

        let mut s240 = Spring1D::new(0.0, 14.0);
        s240.target = 1.0;
        for _ in 0..120 {
            s240.step(1.0 / 240.0);
        }

        assert!((s60.current - s240.current).abs() < 0.01);
        assert!(s60.current > 0.99);
    }

    #[test]
    fn water_physics_leans_opposite_drag_and_oscillates_to_rest() {
        let mut wp = WaterBodyPhysics::new();
        wp.apply_drag_delta(20.0, 0.0);
        wp.step(0.016);
        assert!(wp.lean.x < -0.02, "expected negative lean.x, got {}", wp.lean.x);
        assert!(wp.slosh_energy > 0.3);

        let mut saw_positive_overshoot = false;
        for _ in 0..130 {
            wp.step(0.016);
            if wp.lean.x > 0.01 {
                saw_positive_overshoot = true;
            }
        }
        assert!(saw_positive_overshoot, "expected underdamped overshoot");
        assert!(wp.lean.x.abs() < 0.02, "expected settled lean, got {}", wp.lean.x);
        assert!(wp.slosh_energy < 0.02);
    }

    #[test]
    fn eye_look_converges_smoothly_without_instant_snap() {
        let mut wp = WaterBodyPhysics::new();
        wp.set_look_target(1.0, -0.5);
        wp.step(0.016);
        // After 1 frame, it moves smoothly partway rather than snapping to 1.0
        assert!(wp.eye_look.x > 0.05 && wp.eye_look.x < 0.5);
        for _ in 0..40 {
            wp.step(0.016);
        }
        assert!((wp.eye_look.x - 1.0).abs() < 0.02);
        assert!((wp.eye_look.y + 0.5).abs() < 0.02);
    }
}
