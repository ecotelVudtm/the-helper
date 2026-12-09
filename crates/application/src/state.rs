use helper_domain::bot::{
    AudioStatus, BotMode, ClipboardImageItem, ClipboardTextItem, DropletEmotion, LensKind,
    MediaPlaybackInfo, PlacementZone, ShelfFileItem, ShelfTab, SystemStatus, ThemeTint,
};
use helper_domain::config::AppConfig;
use helper_domain::geometry::{MonitorInfo, Point, Size, VirtualPoint};
use helper_domain::physics::{Spring1D, WaterBodyPhysics};
use helper_domain::placement::{
    clamp_window_to_monitor, default_droplet_position, detect_placement_zone, resolve_monitor,
    snap_corner_position,
};

/// Pointer drag / resize / file-drag-out state machine.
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
    ArmedFileDrag {
        index: usize,
        start_screen: VirtualPoint,
    },
    ArmedImageDrag {
        index: usize,
        start_screen: VirtualPoint,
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
    /// `0.0` = closed, `1.0` = single-click `FileShelf`.
    pub shelf_morph: Spring1D,
    /// `0.0` = closed, `1.0` = transparent Google Lens-style `RegionLens`.
    pub lens_morph: Spring1D,
    pub lens_kind: LensKind,
    /// Smoothly animates `FileShelf` height on add/remove/clear.
    pub shelf_height_spring: Spring1D,
    /// Smoothly swells the orb when dragging files over it.
    pub drop_hover_spring: Spring1D,
    /// Smooth ceiling meniscus adhesion (`0.0` = floating, `1.0` = flush on ceiling).
    pub ceiling_stick: Spring1D,
    /// Smooth bottom-corner water bubble adhesion (`0.0` = floating, `1.0` = flush in bottom corner).
    pub corner_stick: Spring1D,
    /// `-1.0` for bottom-left corner, `+1.0` for bottom-right corner, `0.0` otherwise.
    pub corner_side: f32,
    /// Smooth spring glide onto `TopDock` or bottom corners when released.
    pub snap_pos: Option<(Spring1D, Spring1D)>,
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
    pub active_shelf_tab: ShelfTab,
    pub shelf_files: Vec<ShelfFileItem>,
    pub clipboard_texts: Vec<ClipboardTextItem>,
    pub clipboard_images: Vec<ClipboardImageItem>,
    pub next_clip_id: u64,
    pub shelf_scroll_offset: usize,
    pub is_drop_hover: bool,
    pub ocr_busy: bool,
    pub toast_text: Option<String>,
    pub toast_secs: f32,
    pub time_secs: f32,
}

impl AppState {
    pub fn new(config: AppConfig, monitors: Vec<MonitorInfo>) -> Self {
        Self::with_stores(config, monitors, Vec::new(), Vec::new(), Vec::new())
    }

    pub fn with_shelf(
        config: AppConfig,
        monitors: Vec<MonitorInfo>,
        shelf_files: Vec<ShelfFileItem>,
    ) -> Self {
        Self::with_stores(config, monitors, shelf_files, Vec::new(), Vec::new())
    }

    pub fn with_stores(
        config: AppConfig,
        monitors: Vec<MonitorInfo>,
        shelf_files: Vec<ShelfFileItem>,
        clipboard_texts: Vec<ClipboardTextItem>,
        clipboard_images: Vec<ClipboardImageItem>,
    ) -> Self {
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

        let droplet_px =
            resolved_monitor.logical_to_physical(Size::new(config.droplet_size, config.droplet_size));
        let placement =
            detect_placement_zone(window_pos, droplet_px, &resolved_monitor, PlacementZone::Floating);
        let (mode, pill_initial) = if placement == PlacementZone::TopDock {
            (BotMode::TopPill, 1.0)
        } else {
            (BotMode::Droplet, 0.0)
        };
        let corner_initial = if placement.is_bottom_corner() {
            1.0
        } else {
            0.0
        };
        let corner_side = placement.corner_side();

        let (window_pos, init_px) = if placement.is_bottom_corner() {
            let corner_px =
                resolved_monitor.logical_to_physical(Size::new(config.corner_size, config.corner_size));
            (snap_corner_position(placement, corner_px, &resolved_monitor), corner_px)
        } else {
            let init_logical = Size::new(config.droplet_size, config.droplet_size)
                .lerp(config.pill_size, pill_initial);
            (window_pos, resolved_monitor.logical_to_physical(init_logical))
        };
        let anchor_center = VirtualPoint::new(
            window_pos.x + init_px.0 / 2,
            window_pos.y + init_px.1 / 2,
        );

        let initial_shelf_h = Self::target_shelf_height_for(shelf_files.len());
        let max_text_id = clipboard_texts.iter().map(|t| t.id).max().unwrap_or(0);
        let max_img_id = clipboard_images.iter().map(|i| i.id).max().unwrap_or(0);
        let next_clip_id = max_text_id.max(max_img_id) + 1;
        let stick_initial = if placement == PlacementZone::TopDock {
            1.0
        } else {
            0.0
        };

        let mut s = Self {
            config,
            mode,
            placement,
            emotion: DropletEmotion::Idle,
            screen_morph: Spring1D::new(0.0, 11.0),
            pill_morph: Spring1D::new(pill_initial, 13.0),
            shelf_morph: Spring1D::new(0.0, 12.0),
            lens_morph: Spring1D::new(0.0, 12.0),
            lens_kind: LensKind::Ocr,
            shelf_height_spring: Spring1D::new(initial_shelf_h, 11.0),
            drop_hover_spring: Spring1D::new(0.0, 13.0),
            ceiling_stick: Spring1D::new(stick_initial, 11.0),
            corner_stick: Spring1D::new(corner_initial, 7.5),
            corner_side,
            snap_pos: None,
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
            active_shelf_tab: ShelfTab::Files,
            shelf_files,
            clipboard_texts,
            clipboard_images,
            next_clip_id,
            shelf_scroll_offset: 0,
            is_drop_hover: false,
            ocr_busy: false,
            toast_text: None,
            toast_secs: 0.0,
            time_secs: 0.0,
        };
        if !s.shelf_files.is_empty() {
            s.emotion = DropletEmotion::HoldingFiles;
        }
        s
    }

    pub fn target_shelf_height_for(count: usize) -> f32 {
        if count == 0 {
            152.0
        } else {
            let visible_rows = count.min(5) as f32;
            (86.0 + visible_rows * 38.0 + 18.0).clamp(148.0, 298.0)
        }
    }

    pub fn active_tab_len(&self) -> usize {
        match self.active_shelf_tab {
            ShelfTab::Files => self.shelf_files.len(),
            ShelfTab::Text => self.clipboard_texts.len(),
            ShelfTab::Images => self.clipboard_images.len(),
        }
    }

    pub fn target_shelf_height(&self) -> f32 {
        Self::target_shelf_height_for(self.active_tab_len())
    }

    pub fn shelf_size(&self) -> Size {
        Size::new(348.0, self.shelf_height_spring.current)
    }

    pub fn current_logical_size(&self) -> Size {
        let hover_t = self.drop_hover_spring.current.clamp(0.0, 1.0);
        let swell = 1.0 + 0.24 * hover_t;
        let droplet_side = self.config.droplet_size * swell;
        let droplet_full = Size::new(droplet_side, droplet_side);
        let corner_t = self.corner_stick.current.clamp(0.0, 1.0) * (1.0 - hover_t);
        let droplet = droplet_full.lerp(
            Size::new(self.config.corner_size, self.config.corner_size),
            corner_t,
        );
        let compact = droplet.lerp(self.config.pill_size, self.pill_morph.current.clamp(0.0, 1.0));
        let with_island = compact.lerp(
            self.config.island_size,
            self.screen_morph.current.clamp(0.0, 1.0),
        );
        let with_shelf = with_island.lerp(self.shelf_size(), self.shelf_morph.current.clamp(0.0, 1.0));
        with_shelf.lerp(self.config.lens_size, self.lens_morph.current.clamp(0.0, 1.0))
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

    pub fn has_active_downloads(&self) -> bool {
        self.shelf_files.iter().any(|item| item.is_downloading)
    }

    pub fn is_animating(&self) -> bool {
        let target_tint = self.media.theme_tint.unwrap_or_default();
        !self.screen_morph.is_settled()
            || !self.pill_morph.is_settled()
            || !self.shelf_morph.is_settled()
            || !self.lens_morph.is_settled()
            || !self.shelf_height_spring.is_settled()
            || !self.drop_hover_spring.is_settled()
            || !self.ceiling_stick.is_settled()
            || !self.corner_stick.is_settled()
            || self.snap_pos.is_some()
            || !self.hover_controls_spring.is_settled()
            || self.water_physics.is_high_activity()
            || self.volume_hud_secs > 0.01
            || self.toast_secs > 0.01
            || self.media.is_playing
            || self.audio_peak_smooth > 0.02
            || self.pending_single_click_secs.is_some()
            || self.is_drop_hover
            || self.has_active_downloads()
            || self.ocr_busy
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
            (false, false) => format!(
                "{} • {}",
                self.media.artist.trim(),
                self.media.app_name.trim()
            ),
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
