use helper_domain::bot::{
    AudioStatus, ClipboardImageItem, ClipboardTextItem, MediaPlaybackInfo, ShelfFileItem,
    ShelfTab, SystemStatus,
};
use helper_domain::config::AppConfig;
use helper_domain::geometry::{MonitorInfo, Point, VirtualPoint, VirtualRect};

/// High-level intents emitted by UI components.
#[derive(Debug, Clone, PartialEq)]
pub enum UiAction {
    ToggleExpandedIsland,
    OpenFileShelf,
    CollapseToCompact,
    SelectShelfTab(ShelfTab),
    ArmFileDrag { index: usize, local: Point },
    RemoveShelfFile(usize),
    CopyTextItem(usize),
    RemoveTextItem(usize),
    CopyImageItem(usize),
    ArmImageDrag { index: usize, local: Point },
    RemoveImageItem(usize),
    ClearShelf,
    StartOcrLens,
    StartCaptureLens,
    ConfirmLens,
    CancelLens,
    TogglePlayPause,
    PrevTrack,
    NextTrack,
    SeekMedia(f32),
    SetVolume(f32),
    ToggleMute,
    StartResize(Point),
}

/// Commands emitted from the system tray menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayAction {
    ToggleVisible,
    ToggleExpandedIsland,
    StartOcrLens,
    StartCaptureLens,
    ToggleGhostMode,
    ResetPosition,
    Quit,
}

/// All inputs fed into the application reducer.
#[derive(Debug, Clone, PartialEq)]
pub enum AppInput {
    PointerMoved {
        local: Point,
        screen: VirtualPoint,
    },
    PointerDown {
        local: Point,
        screen: VirtualPoint,
    },
    PointerUp {
        screen: VirtualPoint,
    },
    DoubleClick,
    EmptyAreaClicked,
    PointerLeft,
    CaptureLost,
    MouseWheel(f32),
    Tick {
        dt_secs: f32,
        cursor_screen: Option<VirtualPoint>,
    },
    DisplayChanged(Vec<MonitorInfo>),
    DpiChanged {
        dpi: u32,
        refresh_hz: f32,
    },
    MediaChanged(MediaPlaybackInfo),
    MediaThumbnailUpdated(bool),
    AudioChanged(AudioStatus),
    SystemStatusChanged(SystemStatus),
    DropHoverChanged(bool),
    FilesDropped(Vec<ShelfFileItem>),
    DownloadCompleted {
        temp_path: String,
        item: Option<ShelfFileItem>,
    },
    ClipboardTextCaptured(String),
    ClipboardImageCaptured(ClipboardImageItem),
    OcrCompleted(Option<String>),
    RegionCaptureCompleted(Option<ClipboardImageItem>),
    Ui(UiAction),
    Tray(TrayAction),
}

/// Side-effect commands returned by the reducer for infrastructure execution.
#[derive(Debug, Clone, PartialEq)]
pub enum AppEffect {
    ApplyWindowRect {
        pos: VirtualPoint,
        size_px: (i32, i32),
    },
    SetVisible(bool),
    SetGhostMode(bool),
    ToggleMediaPlayPause,
    SkipPreviousTrack,
    SkipNextTrack,
    SeekMediaSecs(f64),
    SetSystemVolume(f32),
    AdjustSystemVolume(f32),
    ToggleSystemMute,
    SaveConfig(AppConfig),
    SaveShelf(Vec<ShelfFileItem>),
    SaveClipboardTexts(Vec<ClipboardTextItem>),
    SaveClipboardImages(Vec<ClipboardImageItem>),
    CopyTextToClipboard(String),
    CopyImageToClipboard(String),
    BeginFileDragOut(String),
    RunRegionOcr(VirtualRect),
    RunRegionCapture(VirtualRect),
    RequestRedraw,
    ExitApp,
}
