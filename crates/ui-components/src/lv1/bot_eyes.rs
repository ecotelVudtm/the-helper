use helper_domain::geometry::{Point, Rect, Size};
use helper_domain::physics::WaterBodyPhysics;
use helper_ui_core::component::{Component, Constraints, PaintCtx};
use helper_ui_core::tokens::Color;
use helper_ui_core::RenderCanvas;

/// Lv1 Atom: ONLY 2 clean, soft translucent oval eyes (no dark border or extra rings).
#[derive(Debug, Clone)]
pub struct BotEyes {
    pub screen_morph: f32,
    pub pill_morph: f32,
    pub corner_stick: f32,
    pub corner_side: f32,
    pub eye_lag: Point,
    pub eye_look: Point,
    pub eye_scale_y: f32,
    pub blink_amount: f32,
}

impl BotEyes {
    pub fn new(screen_morph: f32, pill_morph: f32, physics: &WaterBodyPhysics) -> Self {
        Self {
            screen_morph,
            pill_morph,
            corner_stick: 0.0,
            corner_side: 0.0,
            eye_lag: physics.eye_lag,
            eye_look: physics.eye_look,
            eye_scale_y: physics.eye_scale_y,
            blink_amount: physics.blink_amount,
        }
    }

    pub fn with_corner_stick(mut self, stick: f32, side: f32) -> Self {
        self.corner_stick = stick.clamp(0.0, 1.0);
        self.corner_side = side.clamp(-1.0, 1.0);
        self
    }
}

impl Component for BotEyes {
    type Action = ();

    fn measure(&self, constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        constraints.max
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, _ctx: &PaintCtx) {
        let expanded_t = self.screen_morph.max(self.pill_morph).clamp(0.0, 1.0);
        let corner_t = self.corner_stick.clamp(0.0, 1.0) * (1.0 - expanded_t);

        let orb_r = bounds.width.min(bounds.height) * 0.31;
        let orb_center = bounds.center();
        let corner_center = Point::new(
            orb_center.x + 15.0 * self.corner_side * corner_t,
            orb_center.y + 15.0 * corner_t,
        );
        let top_crown = Point::new(orb_center.x, bounds.y + 15.0);
        let base_center = corner_center.lerp(top_crown, expanded_t);

        let motion_scale = (1.0 - expanded_t * 0.65) * (1.0 - corner_t * 0.55);
        let look_offset = Point::new(
            self.eye_look.x * 4.0 * motion_scale,
            self.eye_look.y * 3.0 * motion_scale,
        );
        let lag_offset = Point::new(
            self.eye_lag.x * 6.0 * motion_scale,
            self.eye_lag.y * 4.5 * motion_scale,
        );

        let eye_center_x = base_center.x + lag_offset.x + look_offset.x;
        let eye_center_y = base_center.y + lag_offset.y + look_offset.y;

        let corner_shrink = 1.0 - 0.32 * corner_t;
        let orb_dx = (orb_r * 0.37).clamp(11.0, 15.0) * corner_shrink;
        let crown_dx = 4.6_f32;
        let eye_dx = orb_dx + (crown_dx - orb_dx) * expanded_t;

        let orb_rx = (orb_r * 0.195).clamp(5.4, 8.6) * corner_shrink;
        let crown_rx = 1.9_f32;
        let rx = orb_rx + (crown_rx - orb_rx) * expanded_t;

        let orb_ry = (orb_r * 0.255).clamp(7.0, 11.4) * corner_shrink;
        let crown_ry = 2.4_f32;
        let base_ry = orb_ry + (crown_ry - orb_ry) * expanded_t;

        let blink_scale = (1.0 - self.blink_amount * 0.88).clamp(0.14, 1.0);
        let ry = (base_ry * self.eye_scale_y * blink_scale).max(0.7);

        let left_eye = Point::new(eye_center_x - eye_dx, eye_center_y);
        let right_eye = Point::new(eye_center_x + eye_dx, eye_center_y);

        // Soft paler translucent eyes with zero border/halo
        let eye_color = Color::from_rgb_u8(236, 246, 255, 0.72);
        canvas.fill_ellipse(left_eye, rx, ry, eye_color);
        canvas.fill_ellipse(right_eye, rx, ry, eye_color);
    }
}
