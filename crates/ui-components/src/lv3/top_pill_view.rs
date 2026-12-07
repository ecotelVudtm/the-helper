use helper_application::actions::UiAction;
use helper_application::state::AppState;
use helper_domain::geometry::{Rect, Size};
use helper_ui_core::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};
use helper_ui_core::tokens::GlassMaterial;
use helper_ui_core::RenderCanvas;

use crate::lv2::{DropletFace, TopPillBar};

/// Lv3 View: Top-docked Dynamic Island liquid pill with tiny top-center eyes + adaptive Media / Volume / Clock HUD.
pub struct TopPillView {
    pub face: DropletFace,
    pub bar: TopPillBar,
}

impl TopPillView {
    pub fn from_state(state: &AppState, material: GlassMaterial) -> Self {
        let screen_morph = state.screen_morph.current.clamp(0.0, 1.0);
        let pill_morph = state.pill_morph.current.clamp(0.0, 1.0);
        let bar_alpha = ((pill_morph - 0.50) / 0.50).clamp(0.0, 1.0)
            * (1.0 - screen_morph * 2.0).clamp(0.0, 1.0);
        Self {
            face: DropletFace::new(
                screen_morph,
                pill_morph,
                &state.water_physics,
                material,
                state.emotion,
            ),
            bar: TopPillBar::from_state(state, bar_alpha),
        }
    }

    fn bar_rect(bounds: Rect) -> Rect {
        Rect::new(
            bounds.x + 18.0,
            bounds.y + 21.0,
            (bounds.width - 36.0).max(0.0),
            36.0,
        )
    }
}

impl Component for TopPillView {
    type Action = UiAction;

    fn measure(&self, constraints: Constraints, canvas: &dyn RenderCanvas) -> Size {
        self.face.measure(constraints, canvas)
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        self.face.paint(bounds, canvas, ctx);
        self.bar.paint(Self::bar_rect(bounds), canvas, ctx);
    }

    fn on_event(
        &mut self,
        bounds: Rect,
        event: &UiEvent,
        ctx: &mut EventCtx<Self::Action>,
    ) -> bool {
        if self.bar.on_event(Self::bar_rect(bounds), event, ctx) {
            return true;
        }
        if let UiEvent::DoubleClick(pt) = *event {
            if bounds.contains(pt) {
                ctx.emit(UiAction::ToggleExpandedIsland);
                return true;
            }
        }
        false
    }
}
