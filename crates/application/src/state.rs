use helper_domain::bot::{
    AudioStatus, BotMode, DropletEmotion, MediaPlaybackInfo, PlacementZone, SystemStatus,
    ThemeTint, ToolId,
};
use helper_domain::config::AppConfig;
use helper_domain::geometry::{MonitorInfo, Point, Size, VirtualPoint};
use helper_domain::physics::{Spring1D, WaterBodyPhysics};
use helper_domain::placement::{
    clamp_window_to_monitor, default_droplet_position, detect_placement_zone, resolve_monitor,
};

/// Pointer drag / resize state machine.
#[derive(Debug, Clone, PartialEq)]
pub enum DragState {
    Idle,
    Armed {
        start_screen: VirtualPoint,
        window_origin: VirtualPoint,
    },
    Dragging {
        grab_ratio: Point,
        velocity: Point,
        last_screen: VirtualPoint,
    },
    Resizing {
        start_screen: VirtualPoint,
        start_size: Size,
    },
}

/// Central application state managed purely by `reducer::reduce`.
#[derive(Debug, Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub mode: BotMode,
    pub placement: PlacementZone,
    pub emotion: DropletEmotion,
    /// `0.0` = compact (`Droplet`/`TopPill`), `1.0` = `ExpandedIsland`.
    pub screen_morph: Spring1D,
    /// `0.0` = round `Droplet`, `1.0` = horizontal `TopPill`.
    pub pill_morph: Spring1D,
    /// `0.0` = closed, `1.0` = single-click `ToolDock`.
    pub tool_morph: Spring1D,
    pub hover_controls_spring: Spring1D,
    pub water_physics: WaterBodyPhysics,
    pub window_pos: VirtualPoint,
    /// Spatial center anchor where the user placed the bot (expands/collapses right here).
    pub anchor_center: VirtualPoint,
    pub active_monitor: MonitorInfo,
    pub monitors: Vec<MonitorInfo>,
    pub drag: DragState,
    pub hovered: bool,
    pub pointer_local: Option<Point>,
    pub visible: bool,
    pub media: MediaPlaybackInfo,
    pub has_media_thumbnail: bool,
    pub media_position_display_secs: f64,
    pub audio: AudioStatus,
    pub audio_initialized: bool,
    pub audio_peak_smooth: f32,
    pub volume_hud_secs: f32,
    pub system: SystemStatus,
    pub current_tint: ThemeTint,
    pub pending_single_click_secs: Option<f32>,
    pub tool_status_message: Option<String>,
    pub time_secs: f32,
}

impl AppState {
    pub fn new(config: AppConfig, monitors: Vec<MonitorInfo>) -> Self {
        let initial_monitors = if monitors.is_empty() {
            vec![MonitorInfo::default()]
        } else {
            monitors
        };

        let droplet_size_px =
            ((config.droplet_size * initial_monitors[0].scale_factor()).round() as i32).max(32);

        let (resolved_monitor, window_pos) = if let Some(saved) = config.position {
            let mon = resolve_monitor(saved, &initial_monitors)
                .cloned()
                .unwrap_or_default();
            let px = mon.logical_to_physical(Size::new(config.droplet_size, config.droplet_size));
            (mon.clone(), clamp_window_to_monitor(saved, px, &mon))
        } else {
            let mon = initial_monitors
                .iter()
                .find(|m| m.is_primary)
                .cloned()
                .unwrap_or_else(|| initial_monitors[0].clone());
            (mon.clone(), default_droplet_position(&mon, droplet_size_px))
        };

        let placement = detect_placement_zone(window_pos, &resolved_monitor, PlacementZone::Floating);
        let (mode, pill_initial) = if placement == PlacementZone::TopDock {
            (BotMode::TopPill, 1.0)
        } else {
            (BotMode::Droplet, 0.0)
        };

        let init_logical = Size::new(config.droplet_size, config.droplet_size)
            .lerp(config.pill_size, pill_initial);
        let init_px = resolved_monitor.logical_to_physical(init_logical);
        let anchor_center = VirtualPoint::new(
            window_pos.x + init_px.0 / 2,
            window_pos.y + init_px.1 / 2,
        );

        Self {
            config,
            mode,
            placement,
            emotion: DropletEmotion::Idle,
            screen_morph: Spring1D::new(0.0, 11.0),
            pill_morph: Spring1D::new(pill_initial, 13.0),
            tool_morph: Spring1D::new(0.0, 12.0),
            hover_controls_spring: Spring1D::new(0.0, 16.0),
            water_physics: WaterBodyPhysics::new(),
            window_pos,
            anchor_center,
            active_monitor: resolved_monitor,
            monitors: initial_monitors,
            drag: DragState::Idle,
            hovered: false,
            pointer_local: None,
            visible: true,
            media: MediaPlaybackInfo::default(),
            has_media_thumbnail: false,
            media_position_display_secs: 0.0,
            audio: AudioStatus::default(),
            audio_initialized: false,
            audio_peak_smooth: 0.0,
            volume_hud_secs: 0.0,
            system: SystemStatus::default(),
            current_tint: ThemeTint::default(),
            pending_single_click_secs: None,
            tool_status_message: None,
            time_secs: 0.0,
        }
    }

    pub fn available_tools(&self) -> Vec<ToolId> {
        vec![ToolId::HtmlScanner]
    }

    pub fn tool_dock_size(&self) -> Size {
        let w = (164.0 + self.available_tools().len() as f32 * 84.0).clamp(248.0, 460.0);
        Size::new(w, 132.0)
    }

    pub fn current_logical_size(&self) -> Size {
        let droplet = Size::new(self.config.droplet_size, self.config.droplet_size);
        let compact = droplet.lerp(self.config.pill_size, self.pill_morph.current.clamp(0.0, 1.0));
        let with_island = compact.lerp(
            self.config.island_size,
            self.screen_morph.current.clamp(0.0, 1.0),
        );
        with_island.lerp(self.tool_dock_size(), self.tool_morph.current.clamp(0.0, 1.0))
    }

    pub fn current_physical_size(&self) -> (i32, i32) {
        self.active_monitor
            .logical_to_physical(self.current_logical_size())
    }

    pub fn is_dragging(&self) -> bool {
        matches!(
            self.drag,
            DragState::Dragging { .. } | DragState::Resizing { .. }
        )
    }

    pub fn is_animating(&self) -> bool {
        let target_tint = self.media.theme_tint.unwrap_or_default();
        !self.screen_morph.is_settled()
            || !self.pill_morph.is_settled()
            || !self.tool_morph.is_settled()
            || !self.hover_controls_spring.is_settled()
            || self.water_physics.is_high_activity()
            || self.volume_hud_secs > 0.01
            || self.media.is_playing
            || self.audio_peak_smooth > 0.02
            || self.pending_single_click_secs.is_some()
            || self.current_tint.distance_sq(target_tint) > 0.00002
    }

    pub fn display_media_title(&self) -> String {
        if !self.media.title.is_empty() {
            return self.media.title.clone();
        }
        if self.media.has_session && !self.media.app_name.is_empty() {
            return self.media.app_name.clone();
        }
        "Chưa có nhạc đang phát".to_string()
    }

    pub fn display_media_subtitle(&self) -> String {
        match (
            self.media.artist.trim().is_empty(),
            self.media.app_name.trim().is_empty(),
        ) {
            (false, false) => format!("{} • {}", self.media.artist.trim(), self.media.app_name.trim()),
            (false, true) => self.media.artist.trim().to_string(),
            (true, false) => self.media.app_name.trim().to_string(),
            (true, true) => "Mở YouTube / Spotify bất kỳ".to_string(),
        }
    }

    pub fn is_volume_hud_active(&self) -> bool {
        self.volume_hud_secs > 0.01
    }

    pub fn media_progress(&self) -> f32 {
        if self.media.duration_secs > 1.0 {
            (self.media_position_display_secs / self.media.duration_secs)
                .clamp(0.0, 1.0) as f32
        } else {
            0.0
        }
    }
}
