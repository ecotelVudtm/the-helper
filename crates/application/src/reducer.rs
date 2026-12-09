use helper_domain::bot::{
    BotMode, ClipboardImageItem, ClipboardTextItem, DropletEmotion, LensKind, PlacementZone,
    ShelfTab,
};
use helper_domain::geometry::{Point, Size, VirtualPoint, VirtualRect};
use helper_domain::physics::Spring1D;
use helper_domain::placement::{
    clamp_window_to_monitor, default_droplet_position, detect_placement_zone, position_for_anchor,
    resolve_monitor, snap_corner_position, snap_top_pill_position, CORNER_EXIT_DIP,
};

use crate::actions::{AppEffect, AppInput, TrayAction, UiAction};
use crate::state::{AppState, DragState};

const DRAG_ARM_THRESHOLD_PX: i32 = 4;
const FILE_DRAG_THRESHOLD_PX: i32 = 5;
const MIN_ISLAND_SIZE: Size = Size::new(360.0, 150.0);
const MAX_ISLAND_SIZE: Size = Size::new(560.0, 280.0);
const MIN_LENS_SIZE: Size = Size::new(180.0, 100.0);
const VOLUME_HUD_DURATION_SECS: f32 = 1.8;
const TOAST_DURATION_SECS: f32 = 2.4;
const MAX_SHELF_ITEMS: usize = 50;
const VISIBLE_SHELF_ROWS: usize = 5;

/// Pure state transition reducer. Never mutates user browser windows.
pub fn reduce(state: &mut AppState, input: AppInput) -> Vec<AppEffect> {
    let mut effects = Vec::new();

    match input {
        AppInput::PointerMoved { local, screen } => {
            state.pointer_local = Some(local);
            if !state.hovered {
                state.hovered = true;
                state.hover_controls_spring.target = 1.0;
                state.water_physics.apply_hover_ripple();
                refresh_emotion(state);
                effects.push(AppEffect::RequestRedraw);
            } else if matches!(state.mode, BotMode::Droplet | BotMode::FileShelf)
                && matches!(state.drag, DragState::Idle)
            {
                effects.push(AppEffect::RequestRedraw);
            }

            match state.drag {
                DragState::Idle => {}
                DragState::Armed {
                    start_screen,
                    window_origin,
                } => {
                    let dx = (screen.x - start_screen.x).abs();
                    let dy = (screen.y - start_screen.y).abs();
                    if dx >= DRAG_ARM_THRESHOLD_PX || dy >= DRAG_ARM_THRESHOLD_PX {
                        let size_px = state.current_physical_size();
                        let rx = ((start_screen.x - window_origin.x) as f32
                            / size_px.0.max(1) as f32)
                            .clamp(0.15, 0.85);
                        let ry = ((start_screen.y - window_origin.y) as f32
                            / size_px.1.max(1) as f32)
                            .clamp(0.15, 0.85);
                        state.drag = DragState::Dragging {
                            grab_ratio: Point::new(rx, ry),
                            velocity: Point::new(0.0, 0.0),
                            last_screen: screen,
                        };
                        refresh_emotion(state);
                        apply_drag_move(state, screen, &mut effects);
                    }
                }
                DragState::Dragging { .. } => {
                    apply_drag_move(state, screen, &mut effects);
                }
                DragState::ArmedFileDrag {
                    index,
                    start_screen,
                } => {
                    let dx = (screen.x - start_screen.x).abs();
                    let dy = (screen.y - start_screen.y).abs();
                    if dx >= FILE_DRAG_THRESHOLD_PX || dy >= FILE_DRAG_THRESHOLD_PX {
                        state.drag = DragState::Idle;
                        if let Some(item) = state.shelf_files.get(index) {
                            effects.push(AppEffect::BeginFileDragOut(item.path.clone()));
                        }
                    }
                }
                DragState::ArmedImageDrag {
                    index,
                    start_screen,
                } => {
                    let dx = (screen.x - start_screen.x).abs();
                    let dy = (screen.y - start_screen.y).abs();
                    if dx >= FILE_DRAG_THRESHOLD_PX || dy >= FILE_DRAG_THRESHOLD_PX {
                        state.drag = DragState::Idle;
                        if let Some(img) = state.clipboard_images.get(index) {
                            effects.push(AppEffect::BeginFileDragOut(img.path.clone()));
                        }
                    }
                }
                DragState::Resizing {
                    start_screen,
                    start_size,
                } => {
                    let scale = state.active_monitor.scale_factor();
                    let dx = (screen.x - start_screen.x) as f32 / scale;
                    let dy = (screen.y - start_screen.y) as f32 / scale;
                    if state.mode == BotMode::RegionLens {
                        let max_w =
                            (state.active_monitor.work_area.width() as f32 / scale).max(MIN_LENS_SIZE.width);
                        let max_h = (state.active_monitor.work_area.height() as f32 / scale)
                            .max(MIN_LENS_SIZE.height);
                        state.config.lens_size = Size::new(start_size.width + dx, start_size.height + dy)
                            .clamp(MIN_LENS_SIZE, Size::new(max_w, max_h));
                    } else {
                        state.config.island_size = Size::new(start_size.width + dx, start_size.height + dy)
                            .clamp(MIN_ISLAND_SIZE, MAX_ISLAND_SIZE);
                    }
                    let size_px = state.current_physical_size();
                    state.window_pos =
                        clamp_window_to_monitor(state.window_pos, size_px, &state.active_monitor);
                    state.anchor_center = window_center(state);
                    effects.push(AppEffect::ApplyWindowRect {
                        pos: state.window_pos,
                        size_px,
                    });
                    effects.push(AppEffect::RequestRedraw);
                }
            }
        }
        AppInput::PointerDown { local: _, screen } => {
            if matches!(state.drag, DragState::Idle) {
                state.drag = DragState::Armed {
                    start_screen: screen,
                    window_origin: state.window_pos,
                };
            }
        }
        AppInput::PointerUp { screen: _ } => {
            finish_drag(state, &mut effects);
        }
        AppInput::CaptureLost => {
            finish_drag(state, &mut effects);
        }
        AppInput::PointerLeft => {
            state.hovered = false;
            state.pointer_local = None;
            state.hover_controls_spring.target = 0.0;
            refresh_emotion(state);
            effects.push(AppEffect::RequestRedraw);
        }
        AppInput::DoubleClick => {
            state.drag = DragState::Idle;
            state.pending_single_click_secs = None;
            match state.mode {
                BotMode::Droplet | BotMode::TopPill => {
                    if !state.placement.is_bottom_corner() {
                        expand_to_island(state, &mut effects);
                    }
                }
                BotMode::ExpandedIsland | BotMode::FileShelf => {
                    collapse_to_compact(state, &mut effects);
                }
                BotMode::RegionLens => {
                    confirm_region_lens(state, &mut effects);
                }
            }
        }
        AppInput::EmptyAreaClicked => match state.mode {
            BotMode::Droplet | BotMode::TopPill => {
                if !state.placement.is_bottom_corner() {
                    state.pending_single_click_secs = Some(0.22);
                    effects.push(AppEffect::RequestRedraw);
                }
            }
            BotMode::FileShelf => {
                collapse_to_compact(state, &mut effects);
            }
            BotMode::ExpandedIsland | BotMode::RegionLens => {}
        },
        AppInput::MouseWheel(notches) => {
            if state.mode == BotMode::FileShelf {
                let max_scroll = state.active_tab_len().saturating_sub(VISIBLE_SHELF_ROWS);
                if max_scroll > 0 {
                    if notches < 0.0 {
                        state.shelf_scroll_offset = (state.shelf_scroll_offset + 1).min(max_scroll);
                    } else if notches > 0.0 {
                        state.shelf_scroll_offset = state.shelf_scroll_offset.saturating_sub(1);
                    }
                    effects.push(AppEffect::RequestRedraw);
                }
            } else {
                let delta = (notches * 0.04).clamp(-0.20, 0.20);
                if delta.abs() > 0.001 {
                    state.audio.volume = (state.audio.volume + delta).clamp(0.0, 1.0);
                    if delta > 0.0 {
                        state.audio.muted = false;
                    }
                    state.volume_hud_secs = VOLUME_HUD_DURATION_SECS;
                    state.water_physics.apply_hover_ripple();
                    effects.push(AppEffect::AdjustSystemVolume(delta));
                    effects.push(AppEffect::RequestRedraw);
                }
            }
        }
        AppInput::Tick {
            dt_secs,
            cursor_screen,
        } => {
            let dt = dt_secs.max(0.0);
            state.time_secs += dt;

            if state.media.is_playing && state.media.duration_secs > 1.0 {
                state.media_position_display_secs =
                    (state.media_position_display_secs + dt as f64).min(state.media.duration_secs);
            }

            if state.volume_hud_secs > 0.0 {
                state.volume_hud_secs = (state.volume_hud_secs - dt).max(0.0);
            }
            if state.toast_secs > 0.0 {
                state.toast_secs = (state.toast_secs - dt).max(0.0);
                if state.toast_secs <= 0.0 {
                    state.toast_text = None;
                }
            }

            let target_peak = if state.audio.muted {
                0.0
            } else {
                state.audio.peak_level.clamp(0.0, 1.0)
            };
            let rate = if target_peak > state.audio_peak_smooth {
                16.0
            } else {
                7.5
            };
            let blend = 1.0 - (-rate * dt.clamp(0.0, 0.05)).exp();
            state.audio_peak_smooth += (target_peak - state.audio_peak_smooth) * blend;

            let target_tint = state.media.theme_tint.unwrap_or_default();
            let c_alpha = 1.0 - (-4.2 * dt.clamp(0.0, 0.05)).exp();
            state.current_tint = state.current_tint.lerp(target_tint, c_alpha);

            if let Some(remaining) = state.pending_single_click_secs {
                let next = remaining - dt;
                if next <= 0.0 {
                    state.pending_single_click_secs = None;
                    if !state.placement.is_bottom_corner() {
                        open_file_shelf(state, &mut effects);
                    }
                } else {
                    state.pending_single_click_secs = Some(next);
                }
            }

            if let Some(cursor) = cursor_screen {
                let center = window_center(state);
                let dx = (cursor.x - center.x) as f32;
                let dy = (cursor.y - center.y) as f32;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist > 0.5 {
                    let radius = 180.0 * state.active_monitor.scale_factor();
                    let gain = dist / (dist + radius);
                    state
                        .water_physics
                        .set_look_target((dx / dist) * gain, (dy / dist) * gain);
                } else {
                    state.water_physics.set_look_target(0.0, 0.0);
                }
            }
            let target_scale_y = match state.emotion {
                DropletEmotion::Hover | DropletEmotion::DropHover => 1.08,
                DropletEmotion::Dragging => 0.82,
                _ => 1.0,
            };
            state.water_physics.set_eye_scale_y_target(target_scale_y);

            state.ceiling_stick.target =
                if state.mode == BotMode::TopPill && state.placement == PlacementZone::TopDock {
                    let dist_dip = ((state.window_pos.y - state.active_monitor.work_area.top) as f32
                        / state.active_monitor.scale_factor())
                    .max(0.0);
                    (1.0 - dist_dip / 28.0).clamp(0.0, 1.0)
                } else {
                    0.0
                };

            let old_size = state.current_physical_size();
            state.corner_stick.target = if state.mode == BotMode::Droplet
                && state.placement.is_bottom_corner()
                && !state.is_drop_hover
            {
                if state.snap_pos.is_some() || !state.is_dragging() {
                    1.0
                } else {
                    let scale = state.active_monitor.scale_factor();
                    let wa = state.active_monitor.work_area;
                    let dist_bottom =
                        ((wa.bottom - (state.window_pos.y + old_size.1)) as f32 / scale).max(0.0);
                    let dist_side = match state.placement {
                        PlacementZone::BottomLeftCorner => {
                            ((state.window_pos.x - wa.left) as f32 / scale).max(0.0)
                        }
                        PlacementZone::BottomRightCorner => {
                            ((wa.right - (state.window_pos.x + old_size.0)) as f32 / scale).max(0.0)
                        }
                        _ => CORNER_EXIT_DIP,
                    };
                    let d = dist_bottom.max(dist_side);
                    let prox = (1.0 - (d / 20.0).clamp(0.0, 1.0)).clamp(0.0, 1.0);
                    prox * prox
                }
            } else {
                0.0
            };

            let screen_changed = state.screen_morph.step(dt);
            let pill_changed = state.pill_morph.step(dt);
            let shelf_changed = state.shelf_morph.step(dt);
            let lens_changed = state.lens_morph.step(dt);
            let shelf_h_changed = state.shelf_height_spring.step(dt);
            let drop_hover_changed = state.drop_hover_spring.step(dt);
            let stick_changed = state.ceiling_stick.step(dt);
            let corner_changed = state.corner_stick.step(dt);
            let hover_changed = state.hover_controls_spring.step(dt);
            state.water_physics.step(dt);

            let mut need_rect_apply = false;
            if screen_changed
                || pill_changed
                || shelf_changed
                || lens_changed
                || shelf_h_changed
                || drop_hover_changed
                || corner_changed
            {
                let new_size = state.current_physical_size();
                if new_size != old_size {
                    if let DragState::Dragging {
                        grab_ratio,
                        last_screen,
                        ..
                    } = &mut state.drag
                    {
                        let alpha = 1.0 - (-10.0 * dt.clamp(0.0, 0.05)).exp();
                        grab_ratio.x += (0.5 - grab_ratio.x) * alpha;
                        grab_ratio.y += (0.5 - grab_ratio.y) * alpha;
                        let candidate = VirtualPoint::new(
                            last_screen.x - (new_size.0 as f32 * grab_ratio.x).round() as i32,
                            last_screen.y - (new_size.1 as f32 * grab_ratio.y).round() as i32,
                        );
                        state.window_pos = clamp_window_to_monitor(
                            candidate,
                            new_size,
                            &state.active_monitor,
                        );
                        state.anchor_center = window_center(state);
                    } else if let Some((ref mut sx, ref mut sy)) = state.snap_pos {
                        let target = if state.placement.is_bottom_corner() {
                            snap_corner_position(state.placement, new_size, &state.active_monitor)
                        } else {
                            snap_top_pill_position(
                                state.anchor_center.x,
                                new_size,
                                &state.active_monitor,
                            )
                        };
                        sx.target = target.x as f32;
                        sy.target = target.y as f32;
                    } else if !state.is_dragging() {
                        state.window_pos = position_for_anchor(
                            state.anchor_center,
                            new_size,
                            &state.active_monitor,
                            state.placement,
                        );
                    }
                    need_rect_apply = true;
                }
            }

            if let Some((mut sx, mut sy)) = state.snap_pos.take() {
                let _ = sx.step(dt);
                let _ = sy.step(dt);
                let cur_size = state.current_physical_size();
                let candidate = VirtualPoint::new(
                    sx.current.round() as i32,
                    sy.current.round() as i32,
                );
                state.window_pos =
                    clamp_window_to_monitor(candidate, cur_size, &state.active_monitor);
                state.anchor_center = window_center(state);
                need_rect_apply = true;
                if sx.is_settled() && sy.is_settled() {
                    let exact = VirtualPoint::new(
                        sx.target.round() as i32,
                        sy.target.round() as i32,
                    );
                    state.window_pos =
                        clamp_window_to_monitor(exact, cur_size, &state.active_monitor);
                    state.anchor_center = window_center(state);
                    state.config.position = Some(state.window_pos);
                    effects.push(AppEffect::SaveConfig(state.config.clone()));
                } else {
                    state.snap_pos = Some((sx, sy));
                }
            }

            if need_rect_apply {
                effects.push(AppEffect::ApplyWindowRect {
                    pos: state.window_pos,
                    size_px: state.current_physical_size(),
                });
            }

            if screen_changed
                || pill_changed
                || shelf_changed
                || lens_changed
                || shelf_h_changed
                || drop_hover_changed
                || stick_changed
                || corner_changed
                || hover_changed
                || need_rect_apply
                || state.visible
            {
                effects.push(AppEffect::RequestRedraw);
            }
        }
        AppInput::DisplayChanged(monitors) => {
            if !monitors.is_empty() {
                state.monitors = monitors;
                if let Some(mon) = resolve_monitor(state.anchor_center, &state.monitors).cloned() {
                    state.active_monitor = mon;
                }
                let size_px = state.current_physical_size();
                state.window_pos =
                    clamp_window_to_monitor(state.window_pos, size_px, &state.active_monitor);
                state.anchor_center = window_center(state);
                effects.push(AppEffect::ApplyWindowRect {
                    pos: state.window_pos,
                    size_px,
                });
                effects.push(AppEffect::RequestRedraw);
            }
        }
        AppInput::DpiChanged { dpi, refresh_hz } => {
            if state.is_dragging() {
                return effects;
            }
            state.active_monitor.dpi = dpi;
            if refresh_hz > 20.0 {
                state.active_monitor.refresh_hz = refresh_hz;
            }
            let size_px = state.current_physical_size();
            state.window_pos =
                clamp_window_to_monitor(state.window_pos, size_px, &state.active_monitor);
            effects.push(AppEffect::ApplyWindowRect {
                pos: state.window_pos,
                size_px,
            });
            effects.push(AppEffect::RequestRedraw);
        }
        AppInput::MediaChanged(media) => {
            state.media_position_display_secs = media.position_secs;
            state.media = media;
            refresh_emotion(state);
            effects.push(AppEffect::RequestRedraw);
        }
        AppInput::MediaThumbnailUpdated(has_thumb) => {
            if state.has_media_thumbnail != has_thumb {
                state.has_media_thumbnail = has_thumb;
                effects.push(AppEffect::RequestRedraw);
            }
        }
        AppInput::AudioChanged(audio) => {
            if state.audio_initialized
                && ((audio.volume - state.audio.volume).abs() > 0.008
                    || audio.muted != state.audio.muted)
            {
                state.volume_hud_secs = VOLUME_HUD_DURATION_SECS;
            }
            state.audio_initialized = true;
            state.audio = audio;
            effects.push(AppEffect::RequestRedraw);
        }
        AppInput::SystemStatusChanged(sys) => {
            state.system = sys;
            effects.push(AppEffect::RequestRedraw);
        }
        AppInput::DropHoverChanged(hovering) => {
            if state.is_drop_hover != hovering {
                state.is_drop_hover = hovering;
                state.drop_hover_spring.target = if hovering { 1.0 } else { 0.0 };
                if hovering {
                    state.water_physics.apply_hover_ripple();
                }
                refresh_emotion(state);
                effects.push(AppEffect::RequestRedraw);
            }
        }
        AppInput::FilesDropped(items) => {
            state.is_drop_hover = false;
            state.drop_hover_spring.target = 0.0;
            if !items.is_empty() {
                for incoming in items.into_iter().rev() {
                    let key = incoming.path.to_ascii_lowercase();
                    state
                        .shelf_files
                        .retain(|existing| existing.path.to_ascii_lowercase() != key);
                    state.shelf_files.insert(0, incoming);
                }
                if state.shelf_files.len() > MAX_SHELF_ITEMS {
                    state.shelf_files.truncate(MAX_SHELF_ITEMS);
                }
                state.shelf_scroll_offset = 0;
                state.shelf_height_spring.target = state.target_shelf_height();
                open_file_shelf(state, &mut effects);
                let ready = ready_shelf_items(state);
                effects.push(AppEffect::SaveShelf(ready));
                effects.push(AppEffect::RequestRedraw);
            }
        }
        AppInput::DownloadCompleted { temp_path, item } => {
            let key = temp_path.to_ascii_lowercase();
            if let Some(pos) = state
                .shelf_files
                .iter()
                .position(|existing| existing.path.to_ascii_lowercase() == key)
            {
                if let Some(ready_item) = item {
                    state.shelf_files[pos] = ready_item;
                } else {
                    state.shelf_files.remove(pos);
                }
                let max_scroll = state.active_tab_len().saturating_sub(VISIBLE_SHELF_ROWS);
                state.shelf_scroll_offset = state.shelf_scroll_offset.min(max_scroll);
                state.shelf_height_spring.target = state.target_shelf_height();
                refresh_emotion(state);
                let ready = ready_shelf_items(state);
                effects.push(AppEffect::SaveShelf(ready));
                effects.push(AppEffect::RequestRedraw);
            }
        }
        AppInput::ClipboardTextCaptured(raw_text) => {
            if insert_clipboard_text(state, raw_text) {
                if state.mode == BotMode::FileShelf && state.active_shelf_tab == ShelfTab::Text {
                    state.shelf_scroll_offset = 0;
                    state.shelf_height_spring.target = state.target_shelf_height();
                }
                effects.push(AppEffect::SaveClipboardTexts(state.clipboard_texts.clone()));
                effects.push(AppEffect::RequestRedraw);
            }
        }
        AppInput::ClipboardImageCaptured(img) => {
            insert_clipboard_image(state, img);
            if state.mode == BotMode::FileShelf && state.active_shelf_tab == ShelfTab::Images {
                state.shelf_scroll_offset = 0;
                state.shelf_height_spring.target = state.target_shelf_height();
            }
            effects.push(AppEffect::SaveClipboardImages(state.clipboard_images.clone()));
            effects.push(AppEffect::RequestRedraw);
        }
        AppInput::OcrCompleted(opt_text) => {
            state.ocr_busy = false;
            match opt_text {
                Some(text) if !text.trim().is_empty() => {
                    let clean = text.trim().to_string();
                    insert_clipboard_text(state, clean.clone());
                    state.active_shelf_tab = ShelfTab::Text;
                    state.shelf_scroll_offset = 0;
                    state.shelf_height_spring.target = state.target_shelf_height();
                    open_file_shelf(state, &mut effects);
                    set_toast(state, "Đã quét & copy chữ!");
                    effects.push(AppEffect::CopyTextToClipboard(clean));
                    effects.push(AppEffect::SaveClipboardTexts(state.clipboard_texts.clone()));
                    effects.push(AppEffect::RequestRedraw);
                }
                _ => {
                    set_toast(state, "Không thấy chữ trong vùng");
                    effects.push(AppEffect::RequestRedraw);
                }
            }
        }
        AppInput::RegionCaptureCompleted(opt_img) => {
            if let Some(img) = opt_img {
                let path = img.path.clone();
                insert_clipboard_image(state, img);
                state.active_shelf_tab = ShelfTab::Images;
                state.shelf_scroll_offset = 0;
                state.shelf_height_spring.target = state.target_shelf_height();
                open_file_shelf(state, &mut effects);
                set_toast(state, "Đã chụp & copy ảnh!");
                effects.push(AppEffect::CopyImageToClipboard(path));
                effects.push(AppEffect::SaveClipboardImages(state.clipboard_images.clone()));
                effects.push(AppEffect::RequestRedraw);
            } else {
                set_toast(state, "Chụp màn hình thất bại");
                effects.push(AppEffect::RequestRedraw);
            }
        }
        AppInput::Ui(action) => match action {
            UiAction::ToggleExpandedIsland => match state.mode {
                BotMode::Droplet | BotMode::TopPill => {
                    expand_to_island(state, &mut effects);
                }
                BotMode::ExpandedIsland | BotMode::FileShelf | BotMode::RegionLens => {
                    collapse_to_compact(state, &mut effects);
                }
            },
            UiAction::OpenFileShelf => {
                open_file_shelf(state, &mut effects);
            }
            UiAction::CollapseToCompact => {
                collapse_to_compact(state, &mut effects);
            }
            UiAction::SelectShelfTab(tab) => {
                if state.active_shelf_tab != tab {
                    state.active_shelf_tab = tab;
                    state.shelf_scroll_offset = 0;
                    state.shelf_height_spring.target = state.target_shelf_height();
                    effects.push(AppEffect::RequestRedraw);
                }
            }
            UiAction::ArmFileDrag { index, local } => {
                if index < state.shelf_files.len() {
                    let scale = state.active_monitor.scale_factor();
                    let start_screen = VirtualPoint::new(
                        state.window_pos.x + (local.x * scale).round() as i32,
                        state.window_pos.y + (local.y * scale).round() as i32,
                    );
                    state.drag = DragState::ArmedFileDrag {
                        index,
                        start_screen,
                    };
                }
            }
            UiAction::RemoveShelfFile(idx) => {
                if idx < state.shelf_files.len() {
                    state.shelf_files.remove(idx);
                    let max_scroll = state.active_tab_len().saturating_sub(VISIBLE_SHELF_ROWS);
                    state.shelf_scroll_offset = state.shelf_scroll_offset.min(max_scroll);
                    state.shelf_height_spring.target = state.target_shelf_height();
                    refresh_emotion(state);
                    let ready = ready_shelf_items(state);
                    effects.push(AppEffect::SaveShelf(ready));
                    effects.push(AppEffect::RequestRedraw);
                }
            }
            UiAction::CopyTextItem(idx) => {
                if let Some(item) = state.clipboard_texts.get(idx) {
                    let text = item.text.clone();
                    set_toast(state, "Đã copy chữ!");
                    effects.push(AppEffect::CopyTextToClipboard(text));
                    effects.push(AppEffect::RequestRedraw);
                }
            }
            UiAction::RemoveTextItem(idx) => {
                if idx < state.clipboard_texts.len() {
                    state.clipboard_texts.remove(idx);
                    let max_scroll = state.active_tab_len().saturating_sub(VISIBLE_SHELF_ROWS);
                    state.shelf_scroll_offset = state.shelf_scroll_offset.min(max_scroll);
                    state.shelf_height_spring.target = state.target_shelf_height();
                    effects.push(AppEffect::SaveClipboardTexts(state.clipboard_texts.clone()));
                    effects.push(AppEffect::RequestRedraw);
                }
            }
            UiAction::CopyImageItem(idx) => {
                if let Some(img) = state.clipboard_images.get(idx) {
                    let path = img.path.clone();
                    set_toast(state, "Đã copy ảnh!");
                    effects.push(AppEffect::CopyImageToClipboard(path));
                    effects.push(AppEffect::RequestRedraw);
                }
            }
            UiAction::ArmImageDrag { index, local } => {
                if index < state.clipboard_images.len() {
                    let scale = state.active_monitor.scale_factor();
                    let start_screen = VirtualPoint::new(
                        state.window_pos.x + (local.x * scale).round() as i32,
                        state.window_pos.y + (local.y * scale).round() as i32,
                    );
                    state.drag = DragState::ArmedImageDrag {
                        index,
                        start_screen,
                    };
                }
            }
            UiAction::RemoveImageItem(idx) => {
                if idx < state.clipboard_images.len() {
                    state.clipboard_images.remove(idx);
                    let max_scroll = state.active_tab_len().saturating_sub(VISIBLE_SHELF_ROWS);
                    state.shelf_scroll_offset = state.shelf_scroll_offset.min(max_scroll);
                    state.shelf_height_spring.target = state.target_shelf_height();
                    effects.push(AppEffect::SaveClipboardImages(state.clipboard_images.clone()));
                    effects.push(AppEffect::RequestRedraw);
                }
            }
            UiAction::ClearShelf => {
                state.shelf_scroll_offset = 0;
                match state.active_shelf_tab {
                    ShelfTab::Files => {
                        state.shelf_files.clear();
                        refresh_emotion(state);
                        effects.push(AppEffect::SaveShelf(Vec::new()));
                    }
                    ShelfTab::Text => {
                        state.clipboard_texts.clear();
                        effects.push(AppEffect::SaveClipboardTexts(Vec::new()));
                    }
                    ShelfTab::Images => {
                        state.clipboard_images.clear();
                        effects.push(AppEffect::SaveClipboardImages(Vec::new()));
                    }
                }
                state.shelf_height_spring.target = state.target_shelf_height();
                effects.push(AppEffect::RequestRedraw);
            }
            UiAction::StartOcrLens => {
                start_region_lens(state, LensKind::Ocr, &mut effects);
            }
            UiAction::StartCaptureLens => {
                start_region_lens(state, LensKind::Capture, &mut effects);
            }
            UiAction::ConfirmLens => {
                confirm_region_lens(state, &mut effects);
            }
            UiAction::CancelLens => {
                collapse_to_compact(state, &mut effects);
            }
            UiAction::TogglePlayPause => {
                effects.push(AppEffect::ToggleMediaPlayPause);
            }
            UiAction::PrevTrack => {
                effects.push(AppEffect::SkipPreviousTrack);
            }
            UiAction::NextTrack => {
                effects.push(AppEffect::SkipNextTrack);
            }
            UiAction::SeekMedia(frac) => {
                if state.media.duration_secs > 1.0 {
                    let target = frac.clamp(0.0, 1.0) as f64 * state.media.duration_secs;
                    state.media_position_display_secs = target;
                    effects.push(AppEffect::SeekMediaSecs(target));
                    effects.push(AppEffect::RequestRedraw);
                }
            }
            UiAction::SetVolume(frac) => {
                let v = frac.clamp(0.0, 1.0);
                state.audio.volume = v;
                state.audio.muted = false;
                state.volume_hud_secs = VOLUME_HUD_DURATION_SECS;
                effects.push(AppEffect::SetSystemVolume(v));
                effects.push(AppEffect::RequestRedraw);
            }
            UiAction::ToggleMute => {
                state.audio.muted = !state.audio.muted;
                state.volume_hud_secs = VOLUME_HUD_DURATION_SECS;
                effects.push(AppEffect::ToggleSystemMute);
                effects.push(AppEffect::RequestRedraw);
            }
            UiAction::StartResize(screen_pt_local) => {
                if matches!(state.mode, BotMode::ExpandedIsland | BotMode::RegionLens) {
                    let scale = state.active_monitor.scale_factor();
                    let screen = VirtualPoint::new(
                        state.window_pos.x + (screen_pt_local.x * scale).round() as i32,
                        state.window_pos.y + (screen_pt_local.y * scale).round() as i32,
                    );
                    state.drag = DragState::Resizing {
                        start_screen: screen,
                        start_size: if state.mode == BotMode::RegionLens {
                            state.config.lens_size
                        } else {
                            state.config.island_size
                        },
                    };
                }
            }
        },
        AppInput::Tray(tray_action) => match tray_action {
            TrayAction::ToggleVisible => {
                state.visible = !state.visible;
                effects.push(AppEffect::SetVisible(state.visible));
                if state.visible {
                    effects.push(AppEffect::RequestRedraw);
                }
            }
            TrayAction::ToggleExpandedIsland => match state.mode {
                BotMode::Droplet | BotMode::TopPill => {
                    expand_to_island(state, &mut effects);
                }
                BotMode::ExpandedIsland | BotMode::FileShelf | BotMode::RegionLens => {
                    collapse_to_compact(state, &mut effects);
                }
            },
            TrayAction::StartOcrLens => {
                start_region_lens(state, LensKind::Ocr, &mut effects);
            }
            TrayAction::StartCaptureLens => {
                start_region_lens(state, LensKind::Capture, &mut effects);
            }
            TrayAction::ToggleGhostMode => {
                state.config.ghost_mode = !state.config.ghost_mode;
                effects.push(AppEffect::SetGhostMode(state.config.ghost_mode));
                effects.push(AppEffect::SaveConfig(state.config.clone()));
            }
            TrayAction::ResetPosition => {
                let primary = state
                    .monitors
                    .iter()
                    .find(|m| m.is_primary)
                    .cloned()
                    .unwrap_or_else(|| state.active_monitor.clone());
                state.active_monitor = primary.clone();
                state.placement = PlacementZone::Floating;
                state.pill_morph.target = 0.0;
                state.corner_stick.target = 0.0;
                state.corner_side = 0.0;
                state.snap_pos = None;
                if state.mode == BotMode::TopPill {
                    state.mode = BotMode::Droplet;
                }
                let droplet_px = primary
                    .logical_to_physical(Size::new(state.config.droplet_size, state.config.droplet_size));
                state.window_pos = default_droplet_position(&primary, droplet_px.0);
                let size_px = state.current_physical_size();
                state.window_pos = clamp_window_to_monitor(state.window_pos, size_px, &primary);
                state.anchor_center = window_center(state);
                state.config.position = Some(state.window_pos);
                effects.push(AppEffect::ApplyWindowRect {
                    pos: state.window_pos,
                    size_px,
                });
                effects.push(AppEffect::SaveConfig(state.config.clone()));
                effects.push(AppEffect::RequestRedraw);
            }
            TrayAction::Quit => {
                effects.push(AppEffect::SaveConfig(state.config.clone()));
                effects.push(AppEffect::SaveShelf(ready_shelf_items(state)));
                effects.push(AppEffect::SaveClipboardTexts(state.clipboard_texts.clone()));
                effects.push(AppEffect::SaveClipboardImages(state.clipboard_images.clone()));
                effects.push(AppEffect::ExitApp);
            }
        },
    }

    effects
}

fn apply_drag_move(state: &mut AppState, screen: VirtualPoint, effects: &mut Vec<AppEffect>) {
    state.pending_single_click_secs = None;
    state.snap_pos = None;
    let size_px = state.current_physical_size();
    let (raw_vx, raw_vy, active_ratio) = if let DragState::Dragging {
        grab_ratio,
        velocity,
        last_screen,
    } = &mut state.drag
    {
        let vx = (screen.x - last_screen.x) as f32;
        let vy = (screen.y - last_screen.y) as f32;
        *velocity = Point::new(
            velocity.x * 0.6 + vx * 0.4,
            velocity.y * 0.6 + vy * 0.4,
        );
        *last_screen = screen;
        (vx, vy, *grab_ratio)
    } else {
        return;
    };

    if let Some(mon) = resolve_monitor(screen, &state.monitors).cloned() {
        state.active_monitor = mon;
    }
    let candidate_pos = VirtualPoint::new(
        screen.x - (size_px.0 as f32 * active_ratio.x).round() as i32,
        screen.y - (size_px.1 as f32 * active_ratio.y).round() as i32,
    );
    state.window_pos = clamp_window_to_monitor(candidate_pos, size_px, &state.active_monitor);
    state.anchor_center = window_center(state);

    if !matches!(
        state.mode,
        BotMode::ExpandedIsland | BotMode::FileShelf | BotMode::RegionLens
    ) {
        let new_zone =
            detect_placement_zone(state.window_pos, size_px, &state.active_monitor, state.placement);
        if new_zone != state.placement {
            state.placement = new_zone;
            state.water_physics.apply_morph_splash();
            match new_zone {
                PlacementZone::TopDock => {
                    state.mode = BotMode::TopPill;
                    state.pill_morph.target = 1.0;
                }
                PlacementZone::BottomLeftCorner | PlacementZone::BottomRightCorner => {
                    state.mode = BotMode::Droplet;
                    state.pill_morph.target = 0.0;
                    state.corner_side = new_zone.corner_side();
                }
                PlacementZone::Floating => {
                    state.mode = BotMode::Droplet;
                    state.pill_morph.target = 0.0;
                }
            }
            if let DragState::Dragging { grab_ratio, .. } = &mut state.drag {
                grab_ratio.x += (0.5 - grab_ratio.x) * 0.35;
                grab_ratio.y += (0.5 - grab_ratio.y) * 0.35;
            }
        }
    }

    let scale = state.active_monitor.scale_factor();
    state
        .water_physics
        .apply_drag_delta(raw_vx / scale, raw_vy / scale);

    effects.push(AppEffect::ApplyWindowRect {
        pos: state.window_pos,
        size_px,
    });
    effects.push(AppEffect::RequestRedraw);
}

fn finish_drag(state: &mut AppState, effects: &mut Vec<AppEffect>) {
    let was_dragging_or_resizing = state.is_dragging();
    state.drag = DragState::Idle;
    refresh_emotion(state);
    if was_dragging_or_resizing {
        let snap_target =
            if state.mode == BotMode::TopPill && state.placement == PlacementZone::TopDock {
                let size_px = state.current_physical_size();
                Some(snap_top_pill_position(
                    state.anchor_center.x,
                    size_px,
                    &state.active_monitor,
                ))
            } else if state.mode == BotMode::Droplet && state.placement.is_bottom_corner() {
                let size_px = state.current_physical_size();
                Some(snap_corner_position(
                    state.placement,
                    size_px,
                    &state.active_monitor,
                ))
            } else {
                None
            };

        if let Some(target) = snap_target {
            if (target.x - state.window_pos.x).abs() > 1
                || (target.y - state.window_pos.y).abs() > 1
                || state.placement.is_bottom_corner()
            {
                let stiffness = if state.placement.is_bottom_corner() {
                    8.5
                } else {
                    11.0
                };
                state.snap_pos = Some((
                    Spring1D {
                        current: state.window_pos.x as f32,
                        target: target.x as f32,
                        stiffness,
                    },
                    Spring1D {
                        current: state.window_pos.y as f32,
                        target: target.y as f32,
                        stiffness,
                    },
                ));
                effects.push(AppEffect::RequestRedraw);
                return;
            }
            state.window_pos = target;
        }
        state.anchor_center = window_center(state);
        state.config.position = Some(state.window_pos);
        effects.push(AppEffect::SaveConfig(state.config.clone()));
        effects.push(AppEffect::RequestRedraw);
    }
}

fn expand_to_island(state: &mut AppState, effects: &mut Vec<AppEffect>) {
    state.pending_single_click_secs = None;
    state.mode = BotMode::ExpandedIsland;
    state.screen_morph.target = 1.0;
    state.shelf_morph.target = 0.0;
    state.lens_morph.target = 0.0;
    state.water_physics.apply_morph_splash();
    refresh_emotion(state);
    effects.push(AppEffect::RequestRedraw);
}

fn open_file_shelf(state: &mut AppState, effects: &mut Vec<AppEffect>) {
    state.pending_single_click_secs = None;
    state.mode = BotMode::FileShelf;
    state.shelf_morph.target = 1.0;
    state.screen_morph.target = 0.0;
    state.lens_morph.target = 0.0;
    state.shelf_height_spring.target = state.target_shelf_height();
    state.water_physics.apply_morph_splash();
    refresh_emotion(state);
    effects.push(AppEffect::RequestRedraw);
}

fn start_region_lens(state: &mut AppState, kind: LensKind, effects: &mut Vec<AppEffect>) {
    state.pending_single_click_secs = None;
    state.mode = BotMode::RegionLens;
    state.lens_kind = kind;
    state.lens_morph.target = 1.0;
    state.screen_morph.target = 0.0;
    state.shelf_morph.target = 0.0;
    state.pill_morph.target = 0.0;
    state.corner_stick.target = 0.0;
    state.snap_pos = None;
    state.water_physics.apply_morph_splash();
    refresh_emotion(state);
    effects.push(AppEffect::RequestRedraw);
}

fn confirm_region_lens(state: &mut AppState, effects: &mut Vec<AppEffect>) {
    let scale = state.active_monitor.scale_factor();
    let (w_px, h_px) = state.current_physical_size();
    let pad_x = (8.0 * scale).round() as i32;
    let top_inset = (38.0 * scale).round() as i32;
    let bot_inset = (8.0 * scale).round() as i32;
    let capture_rect = VirtualRect::new(
        state.window_pos.x + pad_x,
        state.window_pos.y + top_inset,
        state.window_pos.x + (w_px - pad_x).max(pad_x + 4),
        state.window_pos.y + (h_px - bot_inset).max(top_inset + 4),
    );
    let kind = state.lens_kind;
    collapse_to_compact(state, effects);
    match kind {
        LensKind::Ocr => {
            state.ocr_busy = true;
            set_toast(state, "Đang quét chữ...");
            effects.push(AppEffect::RunRegionOcr(capture_rect));
        }
        LensKind::Capture => {
            effects.push(AppEffect::RunRegionCapture(capture_rect));
        }
    }
}

fn collapse_to_compact(state: &mut AppState, effects: &mut Vec<AppEffect>) {
    state.pending_single_click_secs = None;
    state.mode = match state.placement {
        PlacementZone::TopDock => BotMode::TopPill,
        PlacementZone::Floating
        | PlacementZone::BottomLeftCorner
        | PlacementZone::BottomRightCorner => BotMode::Droplet,
    };
    state.screen_morph.target = 0.0;
    state.shelf_morph.target = 0.0;
    state.lens_morph.target = 0.0;
    state.water_physics.apply_morph_splash();
    refresh_emotion(state);
    effects.push(AppEffect::RequestRedraw);
}

fn insert_clipboard_text(state: &mut AppState, raw_text: String) -> bool {
    let trimmed = raw_text.trim();
    if trimmed.is_empty() {
        return false;
    }
    state.clipboard_texts.retain(|t| t.text != raw_text);
    let id = state.next_clip_id;
    state.next_clip_id += 1;
    state
        .clipboard_texts
        .insert(0, ClipboardTextItem::new(id, raw_text));
    if state.clipboard_texts.len() > MAX_SHELF_ITEMS {
        state.clipboard_texts.truncate(MAX_SHELF_ITEMS);
    }
    true
}

fn insert_clipboard_image(state: &mut AppState, mut img: ClipboardImageItem) {
    let key = img.path.to_ascii_lowercase();
    state
        .clipboard_images
        .retain(|existing| existing.path.to_ascii_lowercase() != key);
    if img.id == 0 {
        img.id = state.next_clip_id;
        state.next_clip_id += 1;
    }
    state.clipboard_images.insert(0, img);
    if state.clipboard_images.len() > MAX_SHELF_ITEMS {
        state.clipboard_images.truncate(MAX_SHELF_ITEMS);
    }
}

fn set_toast(state: &mut AppState, msg: &str) {
    state.toast_text = Some(msg.to_string());
    state.toast_secs = TOAST_DURATION_SECS;
}

fn refresh_emotion(state: &mut AppState) {
    state.emotion = if state.is_drop_hover {
        DropletEmotion::DropHover
    } else {
        match state.mode {
            BotMode::ExpandedIsland | BotMode::RegionLens => DropletEmotion::PlayingMedia,
            BotMode::FileShelf => DropletEmotion::HoldingFiles,
            BotMode::Droplet | BotMode::TopPill => {
                if matches!(state.drag, DragState::Dragging { .. }) {
                    DropletEmotion::Dragging
                } else if state.hovered {
                    DropletEmotion::Hover
                } else if state.media.is_playing {
                    DropletEmotion::PlayingMedia
                } else if !state.shelf_files.is_empty() {
                    DropletEmotion::HoldingFiles
                } else {
                    DropletEmotion::Idle
                }
            }
        }
    };
}

fn ready_shelf_items(state: &AppState) -> Vec<helper_domain::bot::ShelfFileItem> {
    state
        .shelf_files
        .iter()
        .filter(|item| !item.is_downloading)
        .cloned()
        .collect()
}

fn window_center(state: &AppState) -> VirtualPoint {
    let (w, h) = state.current_physical_size();
    VirtualPoint::new(state.window_pos.x + w / 2, state.window_pos.y + h / 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use helper_domain::bot::{AudioStatus, MediaPlaybackInfo, ShelfFileItem};
    use helper_domain::config::AppConfig;
    use helper_domain::geometry::{MonitorInfo, VirtualRect};

    fn multi_monitor_state() -> AppState {
        let monitors = vec![
            MonitorInfo {
                id: 1,
                bounds: VirtualRect::new(0, 0, 1920, 1080),
                work_area: VirtualRect::new(0, 0, 1920, 1040),
                dpi: 96,
                refresh_hz: 144.0,
                is_primary: true,
            },
            MonitorInfo {
                id: 2,
                bounds: VirtualRect::new(-1920, 0, 0, 1080),
                work_area: VirtualRect::new(-1920, 0, 0, 1040),
                dpi: 120,
                refresh_hz: 60.0,
                is_primary: false,
            },
        ];
        AppState::new(AppConfig::default(), monitors)
    }

    #[test]
    fn drag_respects_threshold_and_persists_across_monitors() {
        let mut state = multi_monitor_state();
        let origin = state.window_pos;

        reduce(
            &mut state,
            AppInput::PointerDown {
                local: Point::new(20.0, 20.0),
                screen: VirtualPoint::new(origin.x + 20, origin.y + 20),
            },
        );
        reduce(
            &mut state,
            AppInput::PointerMoved {
                local: Point::new(22.0, 20.0),
                screen: VirtualPoint::new(origin.x + 22, origin.y + 20),
            },
        );
        assert!(!state.is_dragging());

        reduce(
            &mut state,
            AppInput::PointerMoved {
                local: Point::new(20.0, 20.0),
                screen: VirtualPoint::new(-400, 300),
            },
        );
        assert!(state.is_dragging());
        assert_eq!(state.active_monitor.id, 2);

        let before_dpi = state.window_pos;
        let dpi_effects = reduce(
            &mut state,
            AppInput::DpiChanged {
                dpi: 96,
                refresh_hz: 144.0,
            },
        );
        assert!(dpi_effects.is_empty());
        assert_eq!(state.window_pos, before_dpi);

        let up_effects = reduce(
            &mut state,
            AppInput::PointerUp {
                screen: VirtualPoint::new(-400, 300),
            },
        );
        assert!(!state.is_dragging());
        assert!(state.window_pos.x < 0);
        assert!(up_effects
            .iter()
            .any(|e| matches!(e, AppEffect::SaveConfig(_))));
    }

    #[test]
    fn dragging_to_top_morphs_into_top_pill_and_back() {
        let mut state = multi_monitor_state();
        let origin = state.window_pos;
        reduce(
            &mut state,
            AppInput::PointerDown {
                local: Point::new(40.0, 40.0),
                screen: VirtualPoint::new(origin.x + 40, origin.y + 40),
            },
        );
        reduce(
            &mut state,
            AppInput::PointerMoved {
                local: Point::new(40.0, 40.0),
                screen: VirtualPoint::new(900, 45),
            },
        );
        assert_eq!(state.placement, PlacementZone::TopDock);
        assert_eq!(state.mode, BotMode::TopPill);
        assert_eq!(state.pill_morph.target, 1.0);

        reduce(
            &mut state,
            AppInput::PointerMoved {
                local: Point::new(40.0, 40.0),
                screen: VirtualPoint::new(900, 200),
            },
        );
        assert_eq!(state.placement, PlacementZone::Floating);
        assert_eq!(state.mode, BotMode::Droplet);
        assert_eq!(state.pill_morph.target, 0.0);
    }

    #[test]
    fn double_click_expands_at_anchor_and_collapses_back_to_placement_mode() {
        let mut state = multi_monitor_state();
        state.placement = PlacementZone::TopDock;
        state.mode = BotMode::TopPill;
        state.pill_morph.current = 1.0;
        state.pill_morph.target = 1.0;
        state.anchor_center = VirtualPoint::new(800, 34);

        reduce(&mut state, AppInput::DoubleClick);
        assert_eq!(state.mode, BotMode::ExpandedIsland);
        assert_eq!(state.screen_morph.target, 1.0);

        for _ in 0..60 {
            reduce(
                &mut state,
                AppInput::Tick {
                    dt_secs: 0.016,
                    cursor_screen: None,
                },
            );
        }
        let (vw, _) = state.current_physical_size();
        assert!((state.window_pos.x + vw / 2 - 800).abs() <= 4);

        reduce(&mut state, AppInput::DoubleClick);
        assert_eq!(state.mode, BotMode::TopPill);
        assert_eq!(state.screen_morph.target, 0.0);
    }

    #[test]
    fn dragging_wide_top_pill_down_keeps_shrinking_orb_under_cursor() {
        let mut state = multi_monitor_state();
        state.placement = PlacementZone::TopDock;
        state.mode = BotMode::TopPill;
        state.pill_morph.current = 1.0;
        state.pill_morph.target = 1.0;
        state.window_pos = VirtualPoint::new(600, 4);

        let grab_screen = VirtualPoint::new(600 + 290, 30);
        reduce(
            &mut state,
            AppInput::PointerDown {
                local: Point::new(290.0, 26.0),
                screen: grab_screen,
            },
        );
        let drag_cursor = VirtualPoint::new(890, 240);
        reduce(
            &mut state,
            AppInput::PointerMoved {
                local: Point::new(290.0, 26.0),
                screen: drag_cursor,
            },
        );
        assert_eq!(state.mode, BotMode::Droplet);
        assert_eq!(state.pill_morph.target, 0.0);

        for _ in 0..50 {
            reduce(
                &mut state,
                AppInput::Tick {
                    dt_secs: 0.016,
                    cursor_screen: Some(drag_cursor),
                },
            );
            let (w, h) = state.current_physical_size();
            assert!(
                drag_cursor.x >= state.window_pos.x && drag_cursor.x <= state.window_pos.x + w
            );
            assert!(
                drag_cursor.y >= state.window_pos.y && drag_cursor.y <= state.window_pos.y + h
            );
        }
    }

    #[test]
    fn wheel_volume_triggers_hud_and_decays_and_audio_syncs() {
        let mut state = multi_monitor_state();
        state.audio.volume = 0.5;
        state.audio_initialized = true;

        let eff = reduce(&mut state, AppInput::MouseWheel(2.0));
        assert!((state.audio.volume - 0.58).abs() < 0.001);
        assert!(state.is_volume_hud_active());
        assert!(eff
            .iter()
            .any(|e| matches!(e, AppEffect::AdjustSystemVolume(d) if (*d - 0.08).abs() < 0.001)));

        for _ in 0..120 {
            reduce(
                &mut state,
                AppInput::Tick {
                    dt_secs: 0.02,
                    cursor_screen: None,
                },
            );
        }
        assert!(!state.is_volume_hud_active());

        reduce(
            &mut state,
            AppInput::AudioChanged(AudioStatus {
                volume: 0.72,
                muted: false,
                peak_level: 0.3,
                device_name: "Speakers".into(),
            }),
        );
        assert!(state.is_volume_hud_active());
    }

    #[test]
    fn media_seek_and_dynamic_tint_interpolation_work() {
        let mut state = multi_monitor_state();
        let warm_coral = helper_domain::bot::ThemeTint {
            r: 0.92,
            g: 0.28,
            b: 0.34,
        };
        reduce(
            &mut state,
            AppInput::MediaChanged(MediaPlaybackInfo {
                has_session: true,
                is_playing: true,
                title: "Test Track".into(),
                artist: "Artist".into(),
                app_name: "Chrome".into(),
                position_secs: 10.0,
                duration_secs: 200.0,
                can_skip_prev: true,
                can_skip_next: true,
                theme_tint: Some(warm_coral),
            }),
        );
        assert_eq!(state.emotion, DropletEmotion::PlayingMedia);

        let seek_eff = reduce(&mut state, AppInput::Ui(UiAction::SeekMedia(0.5)));
        assert!((state.media_position_display_secs - 100.0).abs() < 0.01);
        assert!(seek_eff
            .iter()
            .any(|e| matches!(e, AppEffect::SeekMediaSecs(s) if (*s - 100.0).abs() < 0.01)));

        for _ in 0..80 {
            reduce(
                &mut state,
                AppInput::Tick {
                    dt_secs: 0.02,
                    cursor_screen: None,
                },
            );
        }
        assert!(state.current_tint.r > 0.85 && state.current_tint.b < 0.40);

        reduce(&mut state, AppInput::MediaChanged(MediaPlaybackInfo::default()));
        for _ in 0..80 {
            reduce(
                &mut state,
                AppInput::Tick {
                    dt_secs: 0.02,
                    cursor_screen: None,
                },
            );
        }
        let default_tint = helper_domain::bot::ThemeTint::default();
        assert!(state.current_tint.distance_sq(default_tint) < 0.002);
    }

    #[test]
    fn file_shelf_drop_drag_out_remove_clear_and_click_disambiguation() {
        let mut state = multi_monitor_state();

        // 1. Drop hover swells orb; dropping files auto-opens FileShelf smoothly
        reduce(&mut state, AppInput::DropHoverChanged(true));
        assert_eq!(state.drop_hover_spring.target, 1.0);
        for _ in 0..30 {
            reduce(
                &mut state,
                AppInput::Tick {
                    dt_secs: 0.016,
                    cursor_screen: None,
                },
            );
        }
        assert!(state.current_logical_size().width > state.config.droplet_size + 10.0);

        let f1 = ShelfFileItem {
            path: "C:\\Docs\\report.pdf".into(),
            file_name: "report.pdf".into(),
            size_bytes: 4096,
            is_dir: false,
            is_downloading: false,
        };
        let f2 = ShelfFileItem {
            path: "C:\\Docs\\slides.pptx".into(),
            file_name: "slides.pptx".into(),
            size_bytes: 8192,
            is_dir: false,
            is_downloading: false,
        };
        let drop_eff = reduce(
            &mut state,
            AppInput::FilesDropped(vec![f1.clone(), f2.clone()]),
        );
        assert_eq!(state.shelf_files.len(), 2);
        assert_eq!(state.shelf_files[0].file_name, "report.pdf");
        assert_eq!(state.mode, BotMode::FileShelf);
        assert_eq!(state.shelf_morph.target, 1.0);
        assert!(drop_eff
            .iter()
            .any(|e| matches!(e, AppEffect::SaveShelf(items) if items.len() == 2)));

        // Re-dropping f2 (case-insensitive) moves it to top without duplicating
        let f2_dup = ShelfFileItem {
            path: "c:\\docs\\SLIDES.PPTX".into(),
            ..f2.clone()
        };
        reduce(&mut state, AppInput::FilesDropped(vec![f2_dup]));
        assert_eq!(state.shelf_files.len(), 2);
        assert_eq!(state.shelf_files[0].file_name, "slides.pptx");

        // Advance shelf morph ticks to settle
        for _ in 0..40 {
            reduce(
                &mut state,
                AppInput::Tick {
                    dt_secs: 0.016,
                    cursor_screen: None,
                },
            );
        }

        // 2. Arming file drag and moving >= 5px triggers BeginFileDragOut(path)
        let origin = state.window_pos;
        reduce(
            &mut state,
            AppInput::Ui(UiAction::ArmFileDrag {
                index: 0,
                local: Point::new(80.0, 60.0),
            }),
        );
        let drag_eff = reduce(
            &mut state,
            AppInput::PointerMoved {
                local: Point::new(90.0, 62.0),
                screen: VirtualPoint::new(origin.x + 90, origin.y + 62),
            },
        );
        assert!(drag_eff
            .iter()
            .any(|e| matches!(e, AppEffect::BeginFileDragOut(p) if p == "c:\\docs\\SLIDES.PPTX")));

        // 3. Removing and clearing shelf files animate shelf_height_spring smoothly (not instant jump)
        let h_before = state.shelf_height_spring.current;
        let rm_eff = reduce(&mut state, AppInput::Ui(UiAction::RemoveShelfFile(0)));
        assert_eq!(state.shelf_files.len(), 1);
        assert!((state.shelf_height_spring.current - h_before).abs() < 0.01);
        assert!(state.shelf_height_spring.target < h_before);
        assert!(rm_eff
            .iter()
            .any(|e| matches!(e, AppEffect::SaveShelf(items) if items.len() == 1)));

        let clr_eff = reduce(&mut state, AppInput::Ui(UiAction::ClearShelf));
        assert!(state.shelf_files.is_empty());
        assert!(clr_eff
            .iter()
            .any(|e| matches!(e, AppEffect::SaveShelf(items) if items.is_empty())));

        // 4. Clicking empty area closes FileShelf; single click opens FileShelf; double click cancels into ExpandedIsland
        reduce(&mut state, AppInput::EmptyAreaClicked);
        assert_eq!(state.mode, BotMode::Droplet);

        reduce(&mut state, AppInput::EmptyAreaClicked);
        assert!(state.pending_single_click_secs.is_some());
        reduce(
            &mut state,
            AppInput::Tick {
                dt_secs: 0.25,
                cursor_screen: None,
            },
        );
        assert_eq!(state.mode, BotMode::FileShelf);
        reduce(&mut state, AppInput::EmptyAreaClicked);
        assert_eq!(state.mode, BotMode::Droplet);

        reduce(&mut state, AppInput::EmptyAreaClicked);
        reduce(
            &mut state,
            AppInput::Tick {
                dt_secs: 0.08,
                cursor_screen: None,
            },
        );
        reduce(&mut state, AppInput::DoubleClick);
        assert_eq!(state.mode, BotMode::ExpandedIsland);
        assert!(state.pending_single_click_secs.is_none());
    }

    #[test]
    fn releasing_top_pill_below_ceiling_glides_smoothly_and_sticks_meniscus() {
        let mut state = multi_monitor_state();
        let origin = state.window_pos;
        reduce(
            &mut state,
            AppInput::PointerDown {
                local: Point::new(40.0, 40.0),
                screen: VirtualPoint::new(origin.x + 40, origin.y + 40),
            },
        );
        // Drag near top edge (`y` below TOP_DOCK_ENTER_DIP -> enters TopDock)
        reduce(
            &mut state,
            AppInput::PointerMoved {
                local: Point::new(40.0, 40.0),
                screen: VirtualPoint::new(800, 50),
            },
        );
        // Pull down slightly inside hysteresis zone (~35px from top) before release
        reduce(
            &mut state,
            AppInput::PointerMoved {
                local: Point::new(40.0, 40.0),
                screen: VirtualPoint::new(800, 75),
            },
        );
        let y_on_release = state.window_pos.y;
        assert!(y_on_release > 10);

        reduce(
            &mut state,
            AppInput::PointerUp {
                screen: VirtualPoint::new(800, 75),
            },
        );
        // Does NOT teleport instantaneously on release
        assert_eq!(state.window_pos.y, y_on_release);
        assert!(state.snap_pos.is_some());

        for _ in 0..80 {
            reduce(
                &mut state,
                AppInput::Tick {
                    dt_secs: 0.016,
                    cursor_screen: None,
                },
            );
        }
        assert_eq!(state.window_pos.y, 0);
        assert!(state.snap_pos.is_none());
        assert!(state.ceiling_stick.current > 0.90);
    }

    #[test]
    fn bottom_corner_tuck_glides_shrinks_ignores_clicks_and_toggles_ghost_mode() {
        let mut state = multi_monitor_state();
        assert!(state.config.ghost_mode);

        let origin = state.window_pos;
        reduce(
            &mut state,
            AppInput::PointerDown {
                local: Point::new(56.0, 56.0),
                screen: VirtualPoint::new(origin.x + 56, origin.y + 56),
            },
        );
        // Drag near bottom-right corner of primary monitor (dist <= 14px)
        reduce(
            &mut state,
            AppInput::PointerMoved {
                local: Point::new(56.0, 56.0),
                screen: VirtualPoint::new(1920 - 60, 1040 - 60),
            },
        );
        assert_eq!(state.placement, PlacementZone::BottomRightCorner);
        assert_eq!(state.corner_side, 1.0);
        assert_eq!(state.mode, BotMode::Droplet);

        reduce(
            &mut state,
            AppInput::PointerUp {
                screen: VirtualPoint::new(1920 - 60, 1040 - 60),
            },
        );
        assert!(state.snap_pos.is_some());

        for _ in 0..160 {
            reduce(
                &mut state,
                AppInput::Tick {
                    dt_secs: 0.016,
                    cursor_screen: None,
                },
            );
        }
        let size_px = state.current_physical_size();
        assert_eq!(state.window_pos, VirtualPoint::new(1920 - size_px.0, 1040 - size_px.1));
        assert!(state.corner_stick.current > 0.92);
        assert!(state.snap_pos.is_none());

        // Passive tucked state ignores click & double-click
        reduce(&mut state, AppInput::EmptyAreaClicked);
        assert!(state.pending_single_click_secs.is_none());
        reduce(&mut state, AppInput::DoubleClick);
        assert_eq!(state.mode, BotMode::Droplet);

        // Toggle Ghost Mode updates config & emits SetGhostMode + SaveConfig
        let eff = reduce(&mut state, AppInput::Tray(TrayAction::ToggleGhostMode));
        assert!(!state.config.ghost_mode);
        assert!(eff.contains(&AppEffect::SetGhostMode(false)));
        assert!(eff.iter().any(|e| matches!(e, AppEffect::SaveConfig(c) if !c.ghost_mode)));
    }

    #[test]
    fn download_completed_replaces_or_removes_placeholder_cleanly() {
        let mut state = multi_monitor_state();
        let placeholder_ok = ShelfFileItem {
            path: "download://1".into(),
            file_name: "photo.png".into(),
            size_bytes: 0,
            is_dir: false,
            is_downloading: true,
        };
        let placeholder_fail = ShelfFileItem {
            path: "download://2".into(),
            file_name: "broken.png".into(),
            size_bytes: 0,
            is_dir: false,
            is_downloading: true,
        };
        let drop_eff = reduce(
            &mut state,
            AppInput::FilesDropped(vec![placeholder_ok, placeholder_fail]),
        );
        assert!(state.has_active_downloads());
        assert!(drop_eff
            .iter()
            .any(|e| matches!(e, AppEffect::SaveShelf(v) if v.is_empty())));

        // Success replaces in-place
        let ready = ShelfFileItem {
            path: "C:\\Downloads\\photo.png".into(),
            file_name: "photo.png".into(),
            size_bytes: 12_345,
            is_dir: false,
            is_downloading: false,
        };
        let eff_ok = reduce(
            &mut state,
            AppInput::DownloadCompleted {
                temp_path: "download://1".into(),
                item: Some(ready.clone()),
            },
        );
        assert_eq!(state.shelf_files[0], ready);
        assert!(state.has_active_downloads());
        assert!(eff_ok
            .iter()
            .any(|e| matches!(e, AppEffect::SaveShelf(v) if v.len() == 1)));

        // Failure removes placeholder cleanly
        reduce(
            &mut state,
            AppInput::DownloadCompleted {
                temp_path: "download://2".into(),
                item: None,
            },
        );
        assert!(!state.has_active_downloads());
        assert_eq!(state.shelf_files.len(), 1);
    }

    #[test]
    fn region_lens_ocr_and_clipboard_hub_work_end_to_end() {
        let mut state = multi_monitor_state();

        reduce(&mut state, AppInput::Ui(UiAction::StartOcrLens));
        assert_eq!(state.mode, BotMode::RegionLens);
        assert_eq!(state.lens_kind, LensKind::Ocr);
        for _ in 0..80 {
            reduce(
                &mut state,
                AppInput::Tick {
                    dt_secs: 0.016,
                    cursor_screen: None,
                },
            );
        }
        assert!(state.lens_morph.current > 0.9);

        // Resizing RegionLens can grow up to full monitor work_area (no 960x640 cap)
        reduce(
            &mut state,
            AppInput::Ui(UiAction::StartResize(Point::new(330.0, 160.0))),
        );
        let drag_start_x = state.window_pos.x + 330;
        let drag_start_y = state.window_pos.y + 160;
        reduce(
            &mut state,
            AppInput::PointerMoved {
                local: Point::new(1920.0, 1040.0),
                screen: VirtualPoint::new(drag_start_x + 1700, drag_start_y + 950),
            },
        );
        assert!(state.config.lens_size.width > 1200.0);
        assert!(state.config.lens_size.height > 800.0);
        reduce(
            &mut state,
            AppInput::PointerUp {
                screen: VirtualPoint::new(drag_start_x + 1700, drag_start_y + 950),
            },
        );

        // Double-click anywhere in RegionLens captures/scans immediately
        let ocr_eff = reduce(&mut state, AppInput::DoubleClick);
        assert!(state.ocr_busy);
        assert!(ocr_eff
            .iter()
            .any(|e| matches!(e, AppEffect::RunRegionOcr(_))));

        let done_eff = reduce(
            &mut state,
            AppInput::OcrCompleted(Some("Hello OCR World".into())),
        );
        assert!(!state.ocr_busy);
        assert_eq!(state.mode, BotMode::FileShelf);
        assert_eq!(state.active_shelf_tab, ShelfTab::Text);
        assert_eq!(state.clipboard_texts.len(), 1);
        assert!(done_eff
            .iter()
            .any(|e| matches!(e, AppEffect::CopyTextToClipboard(t) if t == "Hello OCR World")));

        // External clipboard updates deduplicate cleanly
        reduce(
            &mut state,
            AppInput::ClipboardTextCaptured("Copied snippet".into()),
        );
        reduce(
            &mut state,
            AppInput::ClipboardTextCaptured("Hello OCR World".into()),
        );
        assert_eq!(state.clipboard_texts.len(), 2);
        assert_eq!(state.clipboard_texts[0].text, "Hello OCR World");

        let copy_eff = reduce(&mut state, AppInput::Ui(UiAction::CopyTextItem(1)));
        assert!(copy_eff
            .iter()
            .any(|e| matches!(e, AppEffect::CopyTextToClipboard(t) if t == "Copied snippet")));
    }
}
