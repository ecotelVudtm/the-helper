use helper_domain::bot::{AudioStatus, MediaPlaybackInfo, WindowHandle};
use helper_domain::capture::{CaptureRecord, IdeWorkspaceTarget};
use helper_domain::config::AppConfig;
use helper_domain::geometry::{MonitorInfo, VirtualPoint};

/// Port for persisting and loading user configuration.
pub trait ConfigStorePort {
    fn load(&self) -> AppConfig;
    fn save(&self, config: &AppConfig) -> Result<(), String>;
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

// ============================================================================
// Phase 2 Ports (clean contracts ready for HTML/Dropdown Scanner & IDE Export)
// ============================================================================

/// Phase 2 port for communicating with the Companion Browser Extension.
pub trait BrowserBridgePort {
    fn request_capture(&self, capture_name: &str) -> Result<CaptureRecord, String>;
    fn is_extension_connected(&self) -> bool;
}

/// Phase 2 port for managing named webpage capture packages on drive C:.
pub trait CaptureVaultPort {
    fn list_captures(&self) -> Result<Vec<CaptureRecord>, String>;
    fn delete_capture(&self, name: &str) -> Result<(), String>;
}

/// Phase 2 port for detecting open IDE workspaces and exporting a capture package + AI_HANDOFF.md.
pub trait IdeExportPort {
    fn detect_open_workspaces(&self) -> Vec<IdeWorkspaceTarget>;
    fn export_to_workspace(
        &self,
        capture_name: &str,
        target: &IdeWorkspaceTarget,
    ) -> Result<String, String>;
}
