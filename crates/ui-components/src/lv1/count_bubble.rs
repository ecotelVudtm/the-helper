use helper_domain::geometry::{Point, Rect, Size};
use helper_ui_core::base::Text;
use helper_ui_core::component::{Component, Constraints, PaintCtx};
use helper_ui_core::tokens::{Color, ColorTokens, TextAlign, TextStyle};
use helper_ui_core::RenderCanvas;

/// Lv1 Atom: Floating mini liquid-water notification bubble badge showing held file count at top-right.
#[derive(Debug, Clone, Copy)]
pub struct CountBubble {
    pub count: usize,
    pub radius: f32,
    pub accent: Color,
    pub opacity: f32,
    pub is_downloading: bool,
}

impl CountBubble {
    pub fn new(count: usize, radius: f32, accent: Color, opacity: f32) -> Self {
        Self {
            count,
            radius,
            accent,
            opacity,
            is_downloading: false,
        }
    }

    pub fn with_downloading(mut self, downloading: bool) -> Self {
        self.is_downloading = downloading;
        self
    }
}

impl Component for CountBubble {
    type Action = ();

    fn measure(&self, _constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        let d = self.radius * 2.0 + 4.0;
        Size::new(d, d)
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        if self.count == 0 || self.opacity <= 0.04 {
            return;
        }
        let center = bounds.center();
        let r = self.radius.clamp(6.5, 13.0);

        // Soft outer liquid glow
        canvas.fill_circle(
            center,
            r + 2.5,
            self.accent.with_alpha(0.28 * self.opacity),
        );
        // Translucent saturated liquid bubble body
        canvas.fill_circle(
            center,
            r,
            Color::rgba(
                (self.accent.r * 0.72).clamp(0.08, 0.92),
                (self.accent.g * 0.72).clamp(0.08, 0.92),
                (self.accent.b * 0.72).clamp(0.08, 0.95),
                0.92 * self.opacity,
            ),
        );
        // Crisp luminous water meniscus rim dot highlight at top-left
        canvas.fill_circle(
            Point::new(center.x - r * 0.28, center.y - r * 0.30),
            (r * 0.24).max(1.5),
            Color::from_rgb_u8(255, 255, 255, 0.42 * self.opacity),
        );

        if self.is_downloading {
            let orbit_r = r + 2.6;
            for k in 0..3 {
                let angle =
                    ctx.time_secs * 5.2 + (k as f32) * std::f32::consts::TAU / 3.0;
                let dot = Point::new(
                    center.x + angle.cos() * orbit_r,
                    center.y + angle.sin() * orbit_r,
                );
                canvas.fill_circle(
                    dot,
                    1.9,
                    Color::from_rgb_u8(230, 248, 255, (0.95 - k as f32 * 0.22) * self.opacity),
                );
            }
        }

        let label = if self.count > 99 {
            "99+".to_string()
        } else {
            self.count.to_string()
        };
        let font_size = if label.len() >= 3 {
            8.0
        } else if label.len() == 2 {
            9.0
        } else {
            10.0
        };
        Text::new(
            label,
            TextStyle {
                size: font_size,
                weight: 700,
                color: ColorTokens::TEXT_PRIMARY.with_alpha(self.opacity),
                align: TextAlign::Center,
            },
        )
        .paint(bounds, canvas, ctx);
    }
}
