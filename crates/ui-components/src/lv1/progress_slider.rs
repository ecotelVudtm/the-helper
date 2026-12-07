use helper_domain::geometry::{Point, Rect, Size};
use helper_ui_core::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};
use helper_ui_core::tokens::Color;
use helper_ui_core::RenderCanvas;

/// Lv1 Atom: Frameless liquid capsule slider used for interactive media seeking and volume control.
pub struct ProgressSlider<A: Clone> {
    pub value: f32,
    pub opacity: f32,
    pub accent: Color,
    pub on_change: Box<dyn Fn(f32) -> A>,
}

impl<A: Clone> ProgressSlider<A> {
    pub fn new(
        value: f32,
        opacity: f32,
        accent: Color,
        on_change: impl Fn(f32) -> A + 'static,
    ) -> Self {
        Self {
            value: value.clamp(0.0, 1.0),
            opacity,
            accent,
            on_change: Box::new(on_change),
        }
    }
}

impl<A: Clone> Component for ProgressSlider<A> {
    type Action = A;

    fn measure(&self, constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        Size::new(constraints.max.width, 16.0)
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        if self.opacity <= 0.02 || bounds.width <= 8.0 {
            return;
        }
        let track_h = 5.0_f32;
        let track_y = bounds.y + (bounds.height - track_h) * 0.5;
        let track_rect = Rect::new(bounds.x, track_y, bounds.width, track_h);
        canvas.fill_rounded_rect(
            track_rect,
            track_h * 0.5,
            Color::from_rgb_u8(210, 238, 255, 0.22 * self.opacity),
        );

        let fill_w = (bounds.width * self.value).max(track_h).min(bounds.width);
        let fill_rect = Rect::new(bounds.x, track_y, fill_w, track_h);
        canvas.fill_rounded_rect(
            fill_rect,
            track_h * 0.5,
            self.accent.with_alpha(0.92 * self.opacity),
        );

        let hovered = ctx.hovered_point.is_some_and(|p| bounds.contains(p));
        let thumb_r = if hovered { 5.5 } else { 3.5 };
        let thumb_x = (bounds.x + bounds.width * self.value)
            .clamp(bounds.x + thumb_r, bounds.right() - thumb_r);
        let thumb_y = bounds.y + bounds.height * 0.5;

        canvas.fill_circle(
            Point::new(thumb_x, thumb_y),
            thumb_r,
            Color::from_rgb_u8(245, 252, 255, 0.96 * self.opacity),
        );
    }

    fn on_event(
        &mut self,
        bounds: Rect,
        event: &UiEvent,
        ctx: &mut EventCtx<Self::Action>,
    ) -> bool {
        if self.opacity <= 0.1 || bounds.width <= 4.0 {
            return false;
        }
        match *event {
            UiEvent::PointerDown(pt) if bounds.contains(pt) => {
                let frac = ((pt.x - bounds.x) / bounds.width.max(1.0)).clamp(0.0, 1.0);
                ctx.emit((self.on_change)(frac));
                true
            }
            UiEvent::PointerUp(pt) if bounds.contains(pt) => true,
            _ => false,
        }
    }
}
