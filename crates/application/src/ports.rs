use helper_domain::bot::{
    AudioStatus, ClipboardImageItem, ClipboardTextItem, MediaPlaybackInfo, ShelfFileItem,
    WindowHandle,
};
use helper_domain::config::AppConfig;
use helper_domain::geometry::{MonitorInfo, VirtualPoint};

/// Port for persisting and loading user configuration.
pub trait ConfigStorePort {
    fn load(&self) -> AppConfig;
    fn save(&self, config: &AppConfig) -> Result<(), String>;
}

/// Port for persisting held documents on the water-orb File Shelf.
pub trait FileShelfStorePort {
    fn load_shelf(&self) -> Vec<ShelfFileItem>;
    fn save_shelf(&self, items: &[ShelfFileItem]) -> Result<(), String>;
}

/// Port for persisting captured Clipboard Hub text and image history.
pub trait ClipboardStorePort {
    fn load_texts(&self) -> Vec<ClipboardTextItem>;
    fn save_texts(&self, items: &[ClipboardTextItem]) -> Result<(), String>;
    fn load_images(&self) -> Vec<ClipboardImageItem>;
    fn save_images(&self, items: &[ClipboardImageItem]) -> Result<(), String>;
}

/// Port for querying connected displays.
pub trait DisplayPort {
    fn monitors(&self) -> Vec<MonitorInfo>;
    fn monitor_at(&self, point: VirtualPoint) -> Option<MonitorInfo>;
    fn refresh_hz_for_window(&self, hwnd: WindowHandle) -> f32;
}

/// Port for querying and controlling OS media sessions.
pub trait MediaSessionPort {
    fn current_media(&self) -> MediaPlaybackInfo;
    fn toggle_play_pause(&self);
    fn next_track(&self);
    fn prev_track(&self);
    fn seek_to_secs(&self, secs: f64);
}

/// Port for querying and controlling master OS audio volume and peak level.
pub trait AudioControlPort {
    fn current_audio(&self) -> AudioStatus;
    fn set_volume(&self, level: f32);
    fn adjust_volume(&self, delta: f32);
    fn toggle_mute(&self);
}

/// Port for monotonic time measurement.
pub trait ClockPort {
    fn now_secs(&self) -> f64;
}
