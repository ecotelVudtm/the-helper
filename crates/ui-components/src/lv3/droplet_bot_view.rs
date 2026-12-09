use helper_application::actions::UiAction;
use helper_domain::bot::DropletEmotion;
use helper_domain::geometry::{Point, Rect, Size};
use helper_domain::physics::WaterBodyPhysics;
use helper_ui_core::base::Icon;
use helper_ui_core::canvas::IconId;
use helper_ui_core::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};
use helper_ui_core::tokens::{Color, ColorTokens, GlassMaterial};
use helper_ui_core::RenderCanvas;

use crate::lv1::CountBubble;
use crate::lv2::DropletFace;

/// Lv3 View: Complete floating sloshing water orb bot view with top-right liquid count bubble & drop-hover hint.
#[derive(Debug, Clone)]
pub struct DropletBotView {
    pub face: DropletFace,
    pub shelf_count: usize,
    pub is_drop_hover: bool,
    pub accent: Color,
    pub screen_morph: f32,
    pub pill_morph: f32,
    pub corner_stick: f32,
}

impl DropletBotView {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        screen_morph: f32,
        pill_morph: f32,
        corner_stick: f32,
        corner_side: f32,
        physics: &WaterBodyPhysics,
        material: GlassMaterial,
        emotion: DropletEmotion,
        shelf_count: usize,
        is_drop_hover: bool,
        accent: Color,
    ) -> Self {
        Self {
            face: DropletFace::new(screen_morph, pill_morph, physics, material, emotion)
                .with_corner_stick(corner_stick, corner_side),
            shelf_count,
            is_drop_hover,
            accent,
            screen_morph,
            pill_morph,
            corner_stick,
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

        if self.screen_morph < 0.15 && self.pill_morph < 0.25 {
            let orb_r = bounds.width.min(bounds.height) * 0.31;
            let center = bounds.center();

            if self.is_drop_hover {
                let drop_center = Point::new(center.x, center.y + orb_r * 0.56);
                canvas.fill_circle(
                    drop_center,
                    10.0,
                    Color::from_rgb_u8(255, 255, 255, 0.24),
                );
                Icon::new(IconId::File, ColorTokens::TEXT_PRIMARY.with_alpha(0.92), 11.5)
                    .paint(
                        Rect::new(drop_center.x - 6.0, drop_center.y - 6.0, 12.0, 12.0),
                        canvas,
                        ctx,
                    );
            }

            if self.shelf_count > 0 && self.corner_stick <= 0.35 {
                // Separate mini floating water-bubble badge at classic top-right corner
                let bx = (center.x + orb_r * 0.78).min(bounds.right() - 12.0);
                let by = (center.y - orb_r * 0.76).max(bounds.y + 12.0);
                let badge_rect = Rect::new(bx - 11.0, by - 11.0, 22.0, 22.0);
                CountBubble::new(self.shelf_count, 9.5, self.accent, 1.0)
                    .paint(badge_rect, canvas, ctx);
            }
        }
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
