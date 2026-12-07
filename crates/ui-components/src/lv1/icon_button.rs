use helper_domain::geometry::{Rect, Size};
use helper_ui_core::base::{Icon, Interactive};
use helper_ui_core::canvas::IconId;
use helper_ui_core::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};
use helper_ui_core::tokens::Color;
use helper_ui_core::RenderCanvas;

/// Lv1 Atom: Pure circular translucent icon button (`fill_circle`) with centered icon and zero rectangular border/tooltip.
pub struct IconButton<A: Clone> {
    pub interactive: Interactive<Icon, A>,
    pub size: f32,
    pub opacity: f32,
}

impl<A: Clone> IconButton<A> {
    pub fn new(icon: IconId, color: Color, size: f32, opacity: f32, action: A) -> Self {
        let icon_size = (size * 0.50).max(10.0);
        Self {
            interactive: Interactive::new(Icon::new(icon, color, icon_size))
                .with_on_click(action),
            size,
            opacity,
        }
    }
}

impl<A: Clone> Component for IconButton<A> {
    type Action = A;

    fn measure(&self, _constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        Size::new(self.size, self.size)
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        if self.opacity <= 0.02 {
            return;
        }
        let radius = bounds.width.min(bounds.height) * 0.5;
        let center = bounds.center();
        let hovered = ctx.hovered_point.is_some_and(|p| {
            let dx = p.x - center.x;
            let dy = p.y - center.y;
            (dx * dx + dy * dy) <= radius * radius
        });
        let bg = if hovered {
            Color::from_rgb_u8(255, 255, 255, 0.28 * self.opacity)
        } else {
            Color::from_rgb_u8(10, 26, 48, 0.46 * self.opacity)
        };
        canvas.fill_circle(center, radius, bg);

        let mut icon = self.interactive.child;
        icon.color = icon.color.with_alpha(self.opacity);
        icon.paint(bounds, canvas, ctx);
    }

    fn on_event(
        &mut self,
        bounds: Rect,
        event: &UiEvent,
        ctx: &mut EventCtx<Self::Action>,
    ) -> bool {
        if self.opacity <= 0.1 {
            return false;
        }
        self.interactive.on_event(bounds, event, ctx)
    }
}
