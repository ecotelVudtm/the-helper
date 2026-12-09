use helper_application::actions::UiAction;
use helper_application::state::AppState;
use helper_domain::geometry::{Rect, Size};
use helper_ui_core::base::Interactive;
use helper_ui_core::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};
use helper_ui_core::tokens::{Color, GlassMaterial};
use helper_ui_core::RenderCanvas;

use crate::lv1::CountBubble;
use crate::lv2::{DropletFace, TopPillBar};

/// Lv3 View: Top-docked Dynamic Island liquid pill with ceiling adhesion, tiny top-center eyes, and top-right count bubble.
pub struct TopPillView {
    pub face: DropletFace,
    pub bar: TopPillBar,
    pub badge_btn: Option<Interactive<CountBubble, UiAction>>,
}

impl TopPillView {
    pub fn from_state(state: &AppState, material: GlassMaterial) -> Self {
        let screen_morph = state.screen_morph.current.clamp(0.0, 1.0);
        let pill_morph = state.pill_morph.current.clamp(0.0, 1.0);
        let shelf_morph = state.shelf_morph.current.clamp(0.0, 1.0);
        let bar_alpha = ((pill_morph - 0.50) / 0.50).clamp(0.0, 1.0)
            * (1.0 - screen_morph * 2.0).clamp(0.0, 1.0)
            * (1.0 - shelf_morph * 2.0).clamp(0.0, 1.0);
        let shelf_count = state.shelf_files.len();
        let accent = Color::from_tint_accent(state.current_tint);
        let badge_btn = if shelf_count > 0 && bar_alpha > 0.1 {
            Some(
                Interactive::new(
                    CountBubble::new(shelf_count, 8.5, accent, bar_alpha)
                        .with_downloading(state.has_active_downloads() || state.ocr_busy),
                )
                .with_on_click(UiAction::OpenFileShelf),
            )
        } else {
            None
        };
        Self {
            face: DropletFace::new(
                screen_morph,
                pill_morph,
                &state.water_physics,
                material,
                state.emotion,
            )
            .with_ceiling_stick(state.ceiling_stick.current),
            bar: TopPillBar::from_state(state, bar_alpha),
            badge_btn,
        }
    }

    fn bar_rect(bounds: Rect) -> Rect {
        Rect::new(
            bounds.x + 30.0,
            bounds.y + 21.0,
            (bounds.width - 60.0).max(0.0),
            36.0,
        )
    }

    fn badge_rect(bounds: Rect) -> Rect {
        Rect::new(bounds.right() - 28.0, bounds.y + 4.0, 20.0, 20.0)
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

        if let Some(badge) = &self.badge_btn {
            badge.paint(Self::badge_rect(bounds), canvas, ctx);
        }
    }

    fn on_event(
        &mut self,
        bounds: Rect,
        event: &UiEvent,
        ctx: &mut EventCtx<Self::Action>,
    ) -> bool {
        if let Some(badge) = &mut self.badge_btn {
            if badge.on_event(Self::badge_rect(bounds), event, ctx) {
                return true;
            }
        }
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
