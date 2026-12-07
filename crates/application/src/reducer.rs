use helper_domain::bot::{BotMode, DropletEmotion, PlacementZone, ToolId};
use helper_domain::geometry::{Point, Size, VirtualPoint};
use helper_domain::placement::{
    clamp_window_to_monitor, default_droplet_position, detect_placement_zone, position_for_anchor,
    resolve_monitor, snap_top_pill_position,
};

use crate::actions::{AppEffect, AppInput, TrayAction, UiAction};
use crate::state::{AppState, DragState};

const DRAG_ARM_THRESHOLD_PX: i32 = 4;
const MIN_ISLAND_SIZE: Size = Size::new(340.0, 195.0);
const MAX_ISLAND_SIZE: Size = Size::new(560.0, 320.0);
const VOLUME_HUD_DURATION_SECS: f32 = 1.8;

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
            } else if state.mode == BotMode::Droplet && matches!(state.drag, DragState::Idle) {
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
                DragState::Resizing {
                    start_screen,
                    start_size,
                } => {
                    let scale = state.active_monitor.scale_factor();
                    let dx = (screen.x - start_screen.x) as f32 / scale;
                    let dy = (screen.y - start_screen.y) as f32 / scale;
                    let next = Size::new(start_size.width + dx, start_size.height + dy)
                        .clamp(MIN_ISLAND_SIZE, MAX_ISLAND_SIZE);
                    state.config.island_size = next;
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
                    expand_to_island(state, &mut effects);
                }
                BotMode::ExpandedIsland | BotMode::ToolDock => {
                    collapse_to_compact(state, &mut effects);
                }
            }
        }
        AppInput::EmptyAreaClicked => match state.mode {
            BotMode::Droplet | BotMode::TopPill => {
                state.pending_single_click_secs = Some(0.22);
                effects.push(AppEffect::RequestRedraw);
            }
            BotMode::ToolDock => {
                collapse_to_compact(state, &mut effects);
            }
            BotMode::ExpandedIsland => {}
        },
        AppInput::MouseWheel(notches) => {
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
                    open_tool_dock(state, &mut effects);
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
                DropletEmotion::Hover => 1.07,
                DropletEmotion::Dragging => 0.82,
                _ => 1.0,
            };
            state.water_physics.set_eye_scale_y_target(target_scale_y);

            let old_size = state.current_physical_size();
            let screen_changed = state.screen_morph.step(dt);
            let pill_changed = state.pill_morph.step(dt);
            let tool_changed = state.tool_morph.step(dt);
            let hover_changed = state.hover_controls_spring.step(dt);
            state.water_physics.step(dt);

            if screen_changed || pill_changed || tool_changed {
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
                    } else if !state.is_dragging() {
                        state.window_pos = position_for_anchor(
                            state.anchor_center,
                            new_size,
                            &state.active_monitor,
                            state.placement,
                        );
                    }
                    effects.push(AppEffect::ApplyWindowRect {
                        pos: state.window_pos,
                        size_px: new_size,
                    });
                }
            }

            if screen_changed || pill_changed || tool_changed || hover_changed || state.visible {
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
        AppInput::Ui(action) => match action {
            UiAction::ToggleExpandedIsland => match state.mode {
                BotMode::Droplet | BotMode::TopPill => {
                    expand_to_island(state, &mut effects);
                }
                BotMode::ExpandedIsland | BotMode::ToolDock => {
                    collapse_to_compact(state, &mut effects);
                }
            },
            UiAction::CollapseToCompact => {
                collapse_to_compact(state, &mut effects);
            }
            UiAction::LaunchTool(tool) => {
                match tool {
                    ToolId::HtmlScanner => {
                        state.tool_status_message =
                            Some("Quét HTML web — sẵn sàng kích hoạt".to_string());
                    }
                }
                state.water_physics.apply_hover_ripple();
                effects.push(AppEffect::RequestRedraw);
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
                if state.mode == BotMode::ExpandedIsland {
                    let scale = state.active_monitor.scale_factor();
                    let screen = VirtualPoint::new(
                        state.window_pos.x + (screen_pt_local.x * scale).round() as i32,
                        state.window_pos.y + (screen_pt_local.y * scale).round() as i32,
                    );
                    state.drag = DragState::Resizing {
                        start_screen: screen,
                        start_size: state.config.island_size,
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
                BotMode::ExpandedIsland | BotMode::ToolDock => {
                    collapse_to_compact(state, &mut effects);
                }
            },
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
                effects.push(AppEffect::ExitApp);
            }
        },
    }

    effects
}

fn apply_drag_move(state: &mut AppState, screen: VirtualPoint, effects: &mut Vec<AppEffect>) {
    state.pending_single_click_secs = None;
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

    if !matches!(state.mode, BotMode::ExpandedIsland | BotMode::ToolDock) {
        let new_zone =
            detect_placement_zone(state.window_pos, &state.active_monitor, state.placement);
        if new_zone != state.placement {
            state.placement = new_zone;
            state.water_physics.apply_morph_splash();
            match new_zone {
                PlacementZone::TopDock => {
                    state.mode = BotMode::TopPill;
                    state.pill_morph.target = 1.0;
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
        if state.mode == BotMode::TopPill && state.placement == PlacementZone::TopDock {
            let size_px = state.current_physical_size();
            state.window_pos =
                snap_top_pill_position(state.anchor_center.x, size_px, &state.active_monitor);
            state.anchor_center = window_center(state);
            effects.push(AppEffect::ApplyWindowRect {
                pos: state.window_pos,
                size_px,
            });
        } else {
            state.anchor_center = window_center(state);
        }
        state.config.position = Some(state.window_pos);
        effects.push(AppEffect::SaveConfig(state.config.clone()));
        effects.push(AppEffect::RequestRedraw);
    }
}

fn expand_to_island(state: &mut AppState, effects: &mut Vec<AppEffect>) {
    state.pending_single_click_secs = None;
    state.mode = BotMode::ExpandedIsland;
    state.screen_morph.target = 1.0;
    state.tool_morph.target = 0.0;
    state.water_physics.apply_morph_splash();
    refresh_emotion(state);
    effects.push(AppEffect::RequestRedraw);
}

fn open_tool_dock(state: &mut AppState, effects: &mut Vec<AppEffect>) {
    state.pending_single_click_secs = None;
    state.mode = BotMode::ToolDock;
    state.tool_morph.target = 1.0;
    state.screen_morph.target = 0.0;
    state.tool_status_message = None;
    state.water_physics.apply_morph_splash();
    refresh_emotion(state);
    effects.push(AppEffect::RequestRedraw);
}

fn collapse_to_compact(state: &mut AppState, effects: &mut Vec<AppEffect>) {
    state.pending_single_click_secs = None;
    state.mode = match state.placement {
        PlacementZone::TopDock => BotMode::TopPill,
        PlacementZone::Floating => BotMode::Droplet,
    };
    state.screen_morph.target = 0.0;
    state.tool_morph.target = 0.0;
    state.tool_status_message = None;
    state.water_physics.apply_morph_splash();
    refresh_emotion(state);
    effects.push(AppEffect::RequestRedraw);
}

fn refresh_emotion(state: &mut AppState) {
    state.emotion = match state.mode {
        BotMode::ExpandedIsland => DropletEmotion::PlayingMedia,
        BotMode::ToolDock => DropletEmotion::Scanning,
        BotMode::Droplet | BotMode::TopPill => {
            if matches!(state.drag, DragState::Dragging { .. }) {
                DropletEmotion::Dragging
            } else if state.hovered {
                DropletEmotion::Hover
            } else if state.media.is_playing {
                DropletEmotion::PlayingMedia
            } else {
                DropletEmotion::Idle
            }
        }
    };
}

fn window_center(state: &AppState) -> VirtualPoint {
    let (w, h) = state.current_physical_size();
    VirtualPoint::new(state.window_pos.x + w / 2, state.window_pos.y + h / 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use helper_domain::bot::{AudioStatus, MediaPlaybackInfo};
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

        // Advance time past HUD duration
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

        // External audio change triggers HUD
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
    fn single_click_opens_tool_dock_and_double_click_cancels_into_island() {
        let mut state = multi_monitor_state();

        // Single click schedules ToolDock, opens after 0.22s
        reduce(&mut state, AppInput::EmptyAreaClicked);
        assert!(state.pending_single_click_secs.is_some());
        reduce(
            &mut state,
            AppInput::Tick {
                dt_secs: 0.25,
                cursor_screen: None,
            },
        );
        assert_eq!(state.mode, BotMode::ToolDock);
        assert_eq!(state.tool_morph.target, 1.0);

        // Launching HTML scanner sets status feedback
        reduce(&mut state, AppInput::Ui(UiAction::LaunchTool(ToolId::HtmlScanner)));
        assert!(state.tool_status_message.is_some());

        // Single click on empty area inside ToolDock closes back to compact
        reduce(&mut state, AppInput::EmptyAreaClicked);
        assert_eq!(state.mode, BotMode::Droplet);
        assert_eq!(state.tool_morph.target, 0.0);

        // Rapid double click within 0.10s cancels pending single-click and opens ExpandedIsland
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
}
