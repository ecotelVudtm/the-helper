use helper_domain::geometry::{Point, Rect, Size};
use helper_ui_core::base::{Icon, Interactive, Text};
use helper_ui_core::canvas::IconId;
use helper_ui_core::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};
use helper_ui_core::tokens::{Color, ColorTokens, TextAlign, TextStyle};
use helper_ui_core::RenderCanvas;

/// Lv1 Atom: Circular translucent tool button (`42px`) with short label underneath.
pub struct ToolChip<A: Clone> {
    pub icon: IconId,
    pub label: String,
    pub opacity: f32,
    interactive: Interactive<Icon, A>,
}

impl<A: Clone> ToolChip<A> {
    pub fn new(icon: IconId, label: impl Into<String>, opacity: f32, action: A) -> Self {
        Self {
            icon,
            label: label.into(),
            opacity,
            interactive: Interactive::new(Icon::new(icon, ColorTokens::TEXT_PRIMARY, 20.0))
                .with_on_click(action),
        }
    }
}

impl<A: Clone> Component for ToolChip<A> {
    type Action = A;

    fn measure(&self, _constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        Size::new(76.0, 64.0)
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        if self.opacity <= 0.04 {
            return;
        }
        let circle_d = 42.0_f32.min(bounds.width);
        let circle_r = circle_d * 0.5;
        let center = Point::new(bounds.x + bounds.width * 0.5, bounds.y + circle_r + 1.0);

        let hovered = ctx.hovered_point.is_some_and(|p| bounds.contains(p));
        let circle_bg = if hovered {
            Color::from_rgb_u8(120, 224, 255, 0.34 * self.opacity)
        } else {
            Color::from_rgb_u8(10, 28, 52, 0.52 * self.opacity)
        };
        canvas.fill_circle(center, circle_r, circle_bg);

        let icon_rect = Rect::new(
            center.x - circle_r,
            center.y - circle_r,
            circle_d,
            circle_d,
        );
        Icon::new(
            self.icon,
            if hovered {
                ColorTokens::ACCENT_GLOW.with_alpha(self.opacity)
            } else {
                ColorTokens::TEXT_PRIMARY.with_alpha(self.opacity)
            },
            20.0,
        )
        .paint(icon_rect, canvas, ctx);

        let label_rect = Rect::new(
            bounds.x,
            center.y + circle_r + 3.0,
            bounds.width,
            (bounds.bottom() - (center.y + circle_r + 3.0)).max(14.0),
        );
        Text::new(
            self.label.clone(),
            TextStyle {
                size: 10.5,
                weight: 600,
                color: ColorTokens::TEXT_PRIMARY.with_alpha(0.92 * self.opacity),
                align: TextAlign::Center,
            },
        )
        .paint(label_rect, canvas, ctx);
    }

    fn on_event(
        &mut self,
        bounds: Rect,
        event: &UiEvent,
        ctx: &mut EventCtx<Self::Action>,
    ) -> bool {
        if self.opacity <= 0.12 {
            return false;
        }
        self.interactive.on_event(bounds, event, ctx)
    }
}
