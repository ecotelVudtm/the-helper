use helper_application::actions::UiAction;
use helper_domain::bot::DropletEmotion;
use helper_domain::geometry::{Rect, Size};
use helper_domain::physics::WaterBodyPhysics;
use helper_ui_core::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};
use helper_ui_core::tokens::GlassMaterial;
use helper_ui_core::RenderCanvas;

use crate::lv2::DropletFace;

/// Lv3 View: Complete floating sloshing water orb bot view.
#[derive(Debug, Clone)]
pub struct DropletBotView {
    pub face: DropletFace,
}

impl DropletBotView {
    pub fn new(
        screen_morph: f32,
        pill_morph: f32,
        physics: &WaterBodyPhysics,
        material: GlassMaterial,
        emotion: DropletEmotion,
    ) -> Self {
        Self {
            face: DropletFace::new(screen_morph, pill_morph, physics, material, emotion),
        }
    }
}

impl Component for DropletBotView {
    type Action = UiAction;

    fn measure(&self, constraints: Constraints, canvas: &dyn RenderCanvas) -> Size {
        self.face.measure(constraints, canvas)
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        self.face.paint(bounds, canvas, ctx);
    }

    fn on_event(
        &mut self,
        bounds: Rect,
        event: &UiEvent,
        ctx: &mut EventCtx<Self::Action>,
    ) -> bool {
        if let UiEvent::DoubleClick(pt) = *event {
            if bounds.contains(pt) {
                ctx.emit(UiAction::ToggleExpandedIsland);
                return true;
            }
        }
        false
    }
}
