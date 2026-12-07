use helper_application::actions::UiAction;
use helper_application::state::AppState;
use helper_domain::geometry::{Rect, Size};
use helper_ui_core::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};
use helper_ui_core::tokens::GlassMaterial;
use helper_ui_core::RenderCanvas;

use crate::lv3::{DropletBotView, ExpandedIslandView, ToolDockView, TopPillView};

/// Lv3 Root View: Synchronizes hierarchical components from [`AppState`] and handles continuous morphing.
pub struct BotRootView {
    screen_morph: f32,
    pill_morph: f32,
    tool_morph: f32,
    droplet: DropletBotView,
    top_pill: TopPillView,
    expanded_island: ExpandedIslandView,
    tool_dock: ToolDockView,
}

impl BotRootView {
    pub fn from_state(state: &AppState) -> Self {
        let screen_morph = state.screen_morph.current.clamp(0.0, 1.0);
        let pill_morph = state.pill_morph.current.clamp(0.0, 1.0);
        let tool_morph = state.tool_morph.current.clamp(0.0, 1.0);
        let material = GlassMaterial::from_preset_and_tint(
            state.config.glass_preset,
            state.config.glass_opacity,
            state.current_tint,
        );

        let droplet = DropletBotView::new(
            screen_morph,
            pill_morph,
            &state.water_physics,
            material,
            state.emotion,
        );
        let top_pill = TopPillView::from_state(state, material);
        let expanded_island = ExpandedIslandView::from_state(state, material);
        let tool_dock = ToolDockView::from_state(state, material);

        Self {
            screen_morph,
            pill_morph,
            tool_morph,
            droplet,
            top_pill,
            expanded_island,
            tool_dock,
        }
    }
}

impl Component for BotRootView {
    type Action = UiAction;

    fn measure(&self, constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        constraints.max
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        if self.tool_morph > 0.08 {
            self.tool_dock.paint(bounds, canvas, ctx);
        } else if self.screen_morph > 0.08 {
            self.expanded_island.paint(bounds, canvas, ctx);
        } else if self.pill_morph > 0.25 {
            self.top_pill.paint(bounds, canvas, ctx);
        } else {
            self.droplet.paint(bounds, canvas, ctx);
        }
    }

    fn on_event(
        &mut self,
        bounds: Rect,
        event: &UiEvent,
        ctx: &mut EventCtx<Self::Action>,
    ) -> bool {
        if self.tool_morph > 0.35 {
            self.tool_dock.on_event(bounds, event, ctx)
        } else if self.screen_morph > 0.35 {
            self.expanded_island.on_event(bounds, event, ctx)
        } else if self.pill_morph > 0.55 {
            self.top_pill.on_event(bounds, event, ctx)
        } else {
            self.droplet.on_event(bounds, event, ctx)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use helper_application::actions::AppInput;
    use helper_application::reducer::reduce;
    use helper_domain::bot::{BotMode, MediaPlaybackInfo, PlacementZone, SystemStatus, ToolId};
    use helper_domain::config::AppConfig;
    use helper_domain::geometry::{MonitorInfo, Point};
    use helper_ui_core::{DrawCommand, IconId, MembraneMedia, MockCanvas};

    #[test]
    fn renders_droplet_top_pill_expanded_island_and_tool_dock_controls() {
        let mut state = AppState::new(AppConfig::default(), vec![MonitorInfo::default()]);
        let droplet_bounds = Rect::new(0.0, 0.0, 112.0, 112.0);
        let paint_ctx = PaintCtx {
            time_secs: 0.0,
            hovered_point: Some(Point::new(56.0, 56.0)),
        };

        // 1. Droplet mode renders DropletGlass + ONLY 2 clean soft eyes (2 ellipses total)
        let mut canvas = MockCanvas::new();
        let root = BotRootView::from_state(&state);
        root.paint(droplet_bounds, &mut canvas, &paint_ctx);
        assert!(canvas.commands.iter().any(|c| matches!(
            c,
            DrawCommand::DropletGlass(_, s, p, MembraneMedia::None) if *s < 0.1 && *p < 0.1
        )));
        let eye_ellipses = canvas
            .commands
            .iter()
            .filter(|c| matches!(c, DrawCommand::FillEllipse(_, _, _, _)))
            .count();
        assert_eq!(eye_ellipses, 2);

        // 2. TopPill Media mode renders Prev/Play/Next inside bounds
        state.placement = PlacementZone::TopDock;
        state.mode = BotMode::TopPill;
        state.pill_morph.current = 1.0;
        state.pill_morph.target = 1.0;
        state.system = SystemStatus {
            hour: 12,
            minute: 30,
            battery_percent: Some(85),
            is_charging: false,
        };
        reduce(
            &mut state,
            AppInput::MediaChanged(MediaPlaybackInfo {
                has_session: true,
                is_playing: true,
                title: "Lofi Chill".into(),
                artist: "Artist".into(),
                app_name: "Chrome".into(),
                position_secs: 45.0,
                duration_secs: 180.0,
                can_skip_prev: true,
                can_skip_next: true,
                theme_tint: None,
            }),
        );

        let pill_bounds = Rect::new(0.0, 0.0, 388.0, 68.0);
        let mut media_pill_canvas = MockCanvas::new();
        let mut media_pill_root = BotRootView::from_state(&state);
        media_pill_root.paint(pill_bounds, &mut media_pill_canvas, &paint_ctx);
        let pill_next_rect = media_pill_canvas
            .commands
            .iter()
            .find_map(|c| match c {
                DrawCommand::DrawIcon(r, IconId::NextTrack, _) => Some(*r),
                _ => None,
            })
            .expect("next button icon in TopPill");
        let mut pill_ev_ctx = EventCtx::default();
        assert!(media_pill_root.on_event(
            pill_bounds,
            &UiEvent::PointerDown(pill_next_rect.center()),
            &mut pill_ev_ctx
        ));
        assert!(media_pill_root.on_event(
            pill_bounds,
            &UiEvent::PointerUp(pill_next_rect.center()),
            &mut pill_ev_ctx
        ));
        assert!(pill_ev_ctx.actions.contains(&UiAction::NextTrack));

        // 3. ExpandedIsland has NO chevron button, keeps controls centered away from corners, collapses on DoubleClick
        state.mode = BotMode::ExpandedIsland;
        state.screen_morph.current = 1.0;
        state.screen_morph.target = 1.0;
        state.has_media_thumbnail = true;
        let island_bounds = Rect::new(0.0, 0.0, 408.0, 224.0);
        let mut island_canvas = MockCanvas::new();
        let mut island_root = BotRootView::from_state(&state);
        island_root.paint(island_bounds, &mut island_canvas, &paint_ctx);
        assert!(island_canvas.commands.iter().any(|c| matches!(
            c,
            DrawCommand::DropletGlass(_, s, _, MembraneMedia::AmbientThumbnail) if *s > 0.9
        )));
        assert!(island_canvas
            .commands
            .iter()
            .any(|c| matches!(c, DrawCommand::DrawIcon(_, IconId::ResizeGrip, _))));
        assert!(island_canvas
            .commands
            .iter()
            .filter_map(|c| match c {
                DrawCommand::DrawIcon(r, _, _) => Some(*r),
                _ => None,
            })
            .all(|r| island_bounds.contains(r.center())));

        let mut dbl_ctx = EventCtx::default();
        assert!(island_root.on_event(
            island_bounds,
            &UiEvent::DoubleClick(Point::new(200.0, 110.0)),
            &mut dbl_ctx
        ));
        assert!(dbl_ctx.actions.contains(&UiAction::CollapseToCompact));

        // 4. ToolDock renders HtmlScanner ("Quét HTML") and clicking it emits UiAction::LaunchTool
        state.mode = BotMode::ToolDock;
        state.screen_morph.current = 0.0;
        state.screen_morph.target = 0.0;
        state.tool_morph.current = 1.0;
        state.tool_morph.target = 1.0;
        let dock_size = state.tool_dock_size();
        let dock_bounds = Rect::new(0.0, 0.0, dock_size.width, dock_size.height);
        let mut dock_canvas = MockCanvas::new();
        let mut dock_root = BotRootView::from_state(&state);
        dock_root.paint(dock_bounds, &mut dock_canvas, &paint_ctx);
        let scan_rect = dock_canvas
            .commands
            .iter()
            .find_map(|c| match c {
                DrawCommand::DrawIcon(r, IconId::CodeScan, _) => Some(*r),
                _ => None,
            })
            .expect("CodeScan icon in ToolDock");
        let mut tool_ctx = EventCtx::default();
        assert!(dock_root.on_event(
            dock_bounds,
            &UiEvent::PointerDown(scan_rect.center()),
            &mut tool_ctx
        ));
        assert!(dock_root.on_event(
            dock_bounds,
            &UiEvent::PointerUp(scan_rect.center()),
            &mut tool_ctx
        ));
        assert!(tool_ctx
            .actions
            .contains(&UiAction::LaunchTool(ToolId::HtmlScanner)));
    }
}
