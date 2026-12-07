use helper_application::actions::UiAction;
use helper_domain::geometry::{Rect, Size};
use helper_ui_core::base::{Icon, Interactive};
use helper_ui_core::canvas::IconId;
use helper_ui_core::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};
use helper_ui_core::tokens::{Color, ColorTokens};
use helper_ui_core::RenderCanvas;

/// Lv1 Atom: Sleek curved inner-shadow/glow corner arc tucked inside the bottom-right liquid membrane.
pub struct ResizeHandle {
    pub interactive: Interactive<Icon, UiAction>,
    pub opacity: f32,
}

impl ResizeHandle {
    pub fn new(opacity: f32) -> Self {
        let icon = Icon::new(IconId::ResizeGrip, ColorTokens::TEXT_MUTED, 28.0);
        let interactive = Interactive::new(icon).with_on_press(UiAction::StartResize);
        Self {
            interactive,
            opacity,
        }
    }
}

impl Component for ResizeHandle {
    type Action = UiAction;

    fn measure(&self, _constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        Size::new(32.0, 26.0)
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        if self.opacity <= 0.04 {
            return;
        }
        let hovered = ctx.hovered_point.is_some_and(|p| bounds.contains(p));
        let arc_color = if hovered {
            ColorTokens::ACCENT_GLOW.with_alpha(0.92 * self.opacity)
        } else {
            Color::from_rgb_u8(215, 240, 255, 0.45 * self.opacity)
        };
        canvas.draw_icon(bounds, IconId::ResizeGrip, arc_color);
    }

    fn on_event(
        &mut self,
        bounds: Rect,
        event: &UiEvent,
        ctx: &mut EventCtx<Self::Action>,
    ) -> bool {
        self.interactive.on_event(bounds, event, ctx)
    }
}
