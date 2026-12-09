use helper_application::actions::UiAction;
use helper_application::state::AppState;
use helper_domain::geometry::{Rect, Size};
use helper_ui_core::base::Interactive;
use helper_ui_core::canvas::MembraneMedia;
use helper_ui_core::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};
use helper_ui_core::tokens::{Color, GlassMaterial};
use helper_ui_core::RenderCanvas;

use crate::lv1::{BotEyes, CountBubble, DropletShell, ResizeHandle};
use crate::lv2::{IslandHeaderBar, IslandMediaDeck};

/// Lv3 View: Compact Expanded Dynamic Island panel with inline media + volume controls and top-right file badge.
pub struct ExpandedIslandView {
    pub screen_morph: f32,
    pub shell: DropletShell,
    pub eyes: BotEyes,
    pub header_bar: IslandHeaderBar,
    pub media_deck: IslandMediaDeck,
    pub badge_btn: Option<Interactive<CountBubble, UiAction>>,
    pub resize_handle: ResizeHandle,
}

impl ExpandedIslandView {
    pub fn from_state(state: &AppState, material: GlassMaterial) -> Self {
        let screen_morph = state.screen_morph.current.clamp(0.0, 1.0);
        let pill_morph = state.pill_morph.current.clamp(0.0, 1.0);
        let content_alpha = ((screen_morph - 0.35) / 0.65).clamp(0.0, 1.0);
        let membrane_media = if state.has_media_thumbnail {
            MembraneMedia::AmbientThumbnail
        } else {
            MembraneMedia::None
        };
        let shelf_count = state.shelf_files.len();
        let accent = Color::from_tint_accent(state.current_tint);
        let badge_btn = if shelf_count > 0 && content_alpha > 0.1 {
            Some(
                Interactive::new(
                    CountBubble::new(shelf_count, 9.0, accent, content_alpha)
                        .with_downloading(state.has_active_downloads() || state.ocr_busy),
                )
                .with_on_click(UiAction::OpenFileShelf),
            )
        } else {
            None
        };

        Self {
            screen_morph,
            shell: DropletShell::new(screen_morph, pill_morph, &state.water_physics, material)
                .with_media(membrane_media, content_alpha),
            eyes: BotEyes::new(screen_morph, pill_morph, &state.water_physics),
            header_bar: IslandHeaderBar::from_state(state, content_alpha),
            media_deck: IslandMediaDeck::from_state(state, content_alpha),
            badge_btn,
            resize_handle: ResizeHandle::new((content_alpha * 1.1).clamp(0.0, 1.0)),
        }
    }

    fn header_rect(bounds: Rect) -> Rect {
        Rect::new(
            bounds.x + 38.0,
            bounds.y + 22.0,
            (bounds.width - 76.0).max(0.0),
            20.0,
        )
    }

    fn media_deck_rect(bounds: Rect) -> Rect {
        let top = bounds.y + 46.0;
        let bottom = bounds.bottom() - 16.0;
        Rect::new(
            bounds.x + 26.0,
            top,
            (bounds.width - 52.0).max(0.0),
            (bottom - top).max(0.0),
        )
    }

    fn badge_rect(bounds: Rect) -> Rect {
        Rect::new(bounds.right() - 34.0, bounds.y + 12.0, 22.0, 22.0)
    }

    fn resize_handle_rect(bounds: Rect) -> Rect {
        Rect::new(
            bounds.right() - 42.0,
            bounds.bottom() - 36.0,
            26.0,
            22.0,
        )
    }
}

impl Component for ExpandedIslandView {
    type Action = UiAction;

    fn measure(&self, constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        constraints.max
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        self.shell.paint(bounds, canvas, ctx);

        if self.screen_morph > 0.35 {
            self.header_bar
                .paint(Self::header_rect(bounds), canvas, ctx);
            self.media_deck
                .paint(Self::media_deck_rect(bounds), canvas, ctx);
            self.resize_handle
                .paint(Self::resize_handle_rect(bounds), canvas, ctx);
            if let Some(badge) = &self.badge_btn {
                badge.paint(Self::badge_rect(bounds), canvas, ctx);
            }
        }

        // Tiny centered top-crown eyes stay visible on top of the expanded Dynamic Island.
        self.eyes.paint(bounds, canvas, ctx);
    }

    fn on_event(
        &mut self,
        bounds: Rect,
        event: &UiEvent,
        ctx: &mut EventCtx<Self::Action>,
    ) -> bool {
        if self.screen_morph <= 0.35 {
            return false;
        }
        if let Some(badge) = &mut self.badge_btn {
            if badge.on_event(Self::badge_rect(bounds), event, ctx) {
                return true;
            }
        }
        if self
            .resize_handle
            .on_event(Self::resize_handle_rect(bounds), event, ctx)
        {
            return true;
        }
        if self
            .media_deck
            .on_event(Self::media_deck_rect(bounds), event, ctx)
        {
            return true;
        }
        if let UiEvent::DoubleClick(pt) = *event {
            if bounds.contains(pt) {
                ctx.emit(UiAction::CollapseToCompact);
                return true;
            }
        }
        false
    }
}
