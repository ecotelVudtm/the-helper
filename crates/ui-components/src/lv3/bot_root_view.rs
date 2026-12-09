use helper_application::actions::UiAction;
use helper_application::state::AppState;
use helper_domain::geometry::{Rect, Size};
use helper_ui_core::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};
use helper_ui_core::tokens::{Color, GlassMaterial};
use helper_ui_core::RenderCanvas;

use crate::lv3::{
    DropletBotView, ExpandedIslandView, FileShelfView, RegionLensView, TopPillView,
};

/// Lv3 Root View: Synchronizes hierarchical components from [`AppState`] and handles continuous morphing.
pub struct BotRootView {
    screen_morph: f32,
    pill_morph: f32,
    shelf_morph: f32,
    lens_morph: f32,
    droplet: DropletBotView,
    top_pill: TopPillView,
    expanded_island: ExpandedIslandView,
    file_shelf: FileShelfView,
    region_lens: RegionLensView,
}

impl BotRootView {
    pub fn from_state(state: &AppState) -> Self {
        let screen_morph = state.screen_morph.current.clamp(0.0, 1.0);
        let pill_morph = state.pill_morph.current.clamp(0.0, 1.0);
        let shelf_morph = state.shelf_morph.current.clamp(0.0, 1.0);
        let lens_morph = state.lens_morph.current.clamp(0.0, 1.0);
        let material = GlassMaterial::from_preset_and_tint(
            state.config.glass_preset,
            state.config.glass_opacity,
            state.current_tint,
        );

        let busy_spinner = state.has_active_downloads() || state.ocr_busy;
        let droplet = DropletBotView::new(
            screen_morph,
            pill_morph,
            state.corner_stick.current.clamp(0.0, 1.0),
            state.corner_side,
            &state.water_physics,
            material,
            state.emotion,
            state.shelf_files.len(),
            busy_spinner,
            state.is_drop_hover,
            Color::from_tint_accent(state.current_tint),
        );
        let top_pill = TopPillView::from_state(state, material);
        let expanded_island = ExpandedIslandView::from_state(state, material);
        let file_shelf = FileShelfView::from_state(state, material);
        let region_lens = RegionLensView::from_state(state);

        Self {
            screen_morph,
            pill_morph,
            shelf_morph,
            lens_morph,
            droplet,
            top_pill,
            expanded_island,
            file_shelf,
            region_lens,
        }
    }
}

impl Component for BotRootView {
    type Action = UiAction;

    fn measure(&self, constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        constraints.max
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        if self.lens_morph > 0.08 {
            self.region_lens.paint(bounds, canvas, ctx);
        } else if self.shelf_morph > 0.08 {
            self.file_shelf.paint(bounds, canvas, ctx);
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
        if self.lens_morph > 0.35 {
            self.region_lens.on_event(bounds, event, ctx)
        } else if self.shelf_morph > 0.35 {
            self.file_shelf.on_event(bounds, event, ctx)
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
    use helper_domain::bot::{BotMode, MediaPlaybackInfo, PlacementZone, ShelfFileItem, SystemStatus};
    use helper_domain::config::AppConfig;
    use helper_domain::geometry::{MonitorInfo, Point};
    use helper_ui_core::{DrawCommand, IconId, MembraneMedia, MockCanvas};

    #[test]
    fn renders_droplet_top_pill_expanded_island_and_file_shelf_controls() {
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

        // 3. ExpandedIsland collapses on DoubleClick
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
        let mut dbl_ctx = EventCtx::default();
        assert!(island_root.on_event(
            island_bounds,
            &UiEvent::DoubleClick(Point::new(200.0, 110.0)),
            &mut dbl_ctx
        ));
        assert!(dbl_ctx.actions.contains(&UiAction::CollapseToCompact));

        // 4. FileShelf shows dropped files (and long names truncate with "..."), Droplet & ExpandedIsland show CountBubble
        reduce(
            &mut state,
            AppInput::FilesDropped(vec![ShelfFileItem {
                path: "C:\\Docs\\very_long_contract_document_final_v2_approved.pdf".into(),
                file_name: "very_long_contract_document_final_v2_approved.pdf".into(),
                size_bytes: 2048,
                is_dir: false,
                is_downloading: false,
            }]),
        );

        // Verify ExpandedIsland renders CountBubble badge when shelf_files > 0
        state.mode = BotMode::ExpandedIsland;
        state.screen_morph.current = 1.0;
        state.screen_morph.target = 1.0;
        state.shelf_morph.current = 0.0;
        state.shelf_morph.target = 0.0;
        let mut exp_badge_canvas = MockCanvas::new();
        let exp_badge_root = BotRootView::from_state(&state);
        exp_badge_root.paint(island_bounds, &mut exp_badge_canvas, &paint_ctx);
        assert!(exp_badge_canvas
            .commands
            .iter()
            .any(|c| matches!(c, DrawCommand::DrawText(_, t) if t == "1")));

        // Verify tucked BottomRightCorner Droplet also renders CountBubble badge
        state.mode = BotMode::Droplet;
        state.placement = PlacementZone::BottomRightCorner;
        state.corner_side = 1.0;
        state.corner_stick.current = 1.0;
        state.screen_morph.current = 0.0;
        state.pill_morph.current = 0.0;
        let mut corner_badge_canvas = MockCanvas::new();
        let corner_root = BotRootView::from_state(&state);
        corner_root.paint(Rect::new(0.0, 0.0, 72.0, 72.0), &mut corner_badge_canvas, &paint_ctx);
        assert!(corner_badge_canvas
            .commands
            .iter()
            .any(|c| matches!(c, DrawCommand::DrawText(_, t) if t == "1")));

        state.corner_stick.current = 0.0;
        state.corner_side = 0.0;
        state.mode = BotMode::FileShelf;
        state.screen_morph.current = 0.0;
        state.screen_morph.target = 0.0;
        state.shelf_morph.current = 1.0;
        state.shelf_morph.target = 1.0;
        state.shelf_height_spring.current = state.shelf_height_spring.target;
        let shelf_sz = state.shelf_size();
        let shelf_bounds = Rect::new(0.0, 0.0, shelf_sz.width, shelf_sz.height);
        let mut shelf_canvas = MockCanvas::new();
        let mut shelf_root = BotRootView::from_state(&state);
        shelf_root.paint(shelf_bounds, &mut shelf_canvas, &paint_ctx);

        assert!(shelf_canvas
            .commands
            .iter()
            .any(|c| matches!(c, DrawCommand::DrawText(_, t) if t.ends_with("..."))));
        let file_icon_rect = shelf_canvas
            .commands
            .iter()
            .find_map(|c| match c {
                DrawCommand::DrawIcon(r, IconId::File, _) => Some(*r),
                _ => None,
            })
            .expect("file icon in FileShelf");
        let mut drag_ctx = EventCtx::default();
        assert!(shelf_root.on_event(
            shelf_bounds,
            &UiEvent::PointerDown(file_icon_rect.center()),
            &mut drag_ctx
        ));
        assert!(drag_ctx
            .actions
            .iter()
            .any(|a| matches!(a, UiAction::ArmFileDrag { index: 0, .. })));

        let close_rect = shelf_canvas
            .commands
            .iter()
            .find_map(|c| match c {
                DrawCommand::DrawIcon(r, IconId::Close, _) => Some(*r),
                _ => None,
            })
            .expect("close icon on FileShelf row");
        let mut rm_ctx = EventCtx::default();
        assert!(shelf_root.on_event(
            shelf_bounds,
            &UiEvent::PointerDown(close_rect.center()),
            &mut rm_ctx
        ));
        assert!(shelf_root.on_event(
            shelf_bounds,
            &UiEvent::PointerUp(close_rect.center()),
            &mut rm_ctx
        ));
        assert!(rm_ctx.actions.contains(&UiAction::RemoveShelfFile(0)));

        let trash_rect = shelf_canvas
            .commands
            .iter()
            .find_map(|c| match c {
                DrawCommand::DrawIcon(r, IconId::Trash, _) => Some(*r),
                _ => None,
            })
            .expect("trash icon in FileShelf header");
        let mut clr_ctx = EventCtx::default();
        assert!(shelf_root.on_event(
            shelf_bounds,
            &UiEvent::PointerDown(trash_rect.center()),
            &mut clr_ctx
        ));
        assert!(shelf_root.on_event(
            shelf_bounds,
            &UiEvent::PointerUp(trash_rect.center()),
            &mut clr_ctx
        ));
        assert!(clr_ctx.actions.contains(&UiAction::ClearShelf));

        // 5. RegionLensView renders Confirm (Check) & Cancel (Close) buttons and handles clicks
        reduce(&mut state, AppInput::Ui(UiAction::StartOcrLens));
        state.lens_morph.current = 1.0;
        let lens_bounds = Rect::new(0.0, 0.0, 340.0, 170.0);
        let mut lens_canvas = MockCanvas::new();
        let mut lens_root = BotRootView::from_state(&state);
        lens_root.paint(lens_bounds, &mut lens_canvas, &paint_ctx);
        let check_rect = lens_canvas
            .commands
            .iter()
            .find_map(|c| match c {
                DrawCommand::DrawIcon(r, IconId::Check, _) => Some(*r),
                _ => None,
            })
            .expect("check icon in RegionLensView");
        let mut lens_ctx = EventCtx::default();
        assert!(lens_root.on_event(
            lens_bounds,
            &UiEvent::PointerDown(check_rect.center()),
            &mut lens_ctx
        ));
        assert!(lens_root.on_event(
            lens_bounds,
            &UiEvent::PointerUp(check_rect.center()),
            &mut lens_ctx
        ));
        assert!(lens_ctx.actions.contains(&UiAction::ConfirmLens));
    }
}
