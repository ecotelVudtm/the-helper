use helper_domain::geometry::{Rect, Size};
use helper_ui_core::component::{Component, Constraints, PaintCtx};
use helper_ui_core::tokens::Color;
use helper_ui_core::RenderCanvas;

/// Lv1 Atom: Live WASAPI-driven liquid equalizer bars matching current music tint.
#[derive(Debug, Clone, Copy)]
pub struct AudioVisualizer {
    pub bar_count: usize,
    pub peak: f32,
    pub is_active: bool,
    pub opacity: f32,
    pub accent: Color,
}

impl AudioVisualizer {
    pub fn new(
        bar_count: usize,
        peak: f32,
        is_active: bool,
        opacity: f32,
        accent: Color,
    ) -> Self {
        Self {
            bar_count: bar_count.clamp(3, 8),
            peak: peak.clamp(0.0, 1.0),
            is_active,
            opacity,
            accent,
        }
    }
}

impl Component for AudioVisualizer {
    type Action = ();

    fn measure(&self, constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        Size::new(self.bar_count as f32 * 5.0, constraints.max.height.min(24.0))
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        if self.opacity <= 0.04 || bounds.width <= 4.0 || bounds.height <= 4.0 {
            return;
        }
        let n = self.bar_count;
        let gap = 2.5_f32;
        let total_gaps = (n.saturating_sub(1) as f32) * gap;
        let bar_w = ((bounds.width - total_gaps) / n as f32).clamp(2.0, 4.5);
        let used_w = n as f32 * bar_w + total_gaps;
        let start_x = bounds.x + (bounds.width - used_w) * 0.5;
        let max_h = bounds.height.max(6.0);
        let center_y = bounds.y + bounds.height * 0.5;

        let energy = if self.is_active {
            (self.peak * 1.65).clamp(0.22, 1.0)
        } else {
            0.0
        };

        let light_accent = Color::rgba(
            (self.accent.r + (1.0 - self.accent.r) * 0.45).clamp(0.0, 1.0),
            (self.accent.g + (1.0 - self.accent.g) * 0.45).clamp(0.0, 1.0),
            (self.accent.b + (1.0 - self.accent.b) * 0.45).clamp(0.0, 1.0),
            0.90 * self.opacity,
        );
        let main_accent = self.accent.with_alpha(0.92 * self.opacity);

        for i in 0..n {
            let phase = ctx.time_secs * (4.2 + i as f32 * 0.85) + i as f32 * 1.15;
            let wave = 0.52 + 0.48 * phase.sin();
            let h = if self.is_active {
                (3.5 + (max_h - 3.5) * energy * wave).clamp(3.0, max_h)
            } else {
                3.0
            };
            let x = start_x + i as f32 * (bar_w + gap);
            let y = center_y - h * 0.5;
            let color = if i % 2 == 0 {
                main_accent
            } else {
                light_accent
            };
            canvas.fill_rounded_rect(Rect::new(x, y, bar_w, h), bar_w * 0.5, color);
        }
    }
}
