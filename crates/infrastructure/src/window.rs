use std::cell::RefCell;
use std::mem::size_of;
use std::time::Instant;

use helper_application::actions::{AppEffect, AppInput, TrayAction};
use helper_application::ports::{
    AudioControlPort, ClipboardStorePort, ConfigStorePort, DisplayPort, FileShelfStorePort,
    MediaSessionPort,
};
use helper_application::reducer::reduce;
use helper_application::state::AppState;
use helper_domain::bot::{BotMode, MediaPlaybackInfo, PlacementZone, ShelfFileItem, SystemStatus};
use helper_domain::geometry::{Point, Rect, VirtualPoint};
use helper_ui_components::BotRootView;
use helper_ui_core::component::{Component, EventCtx, PaintCtx, UiEvent};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::Threading::INFINITE;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_SINGLETHREADED};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessagePos,
    MsgWaitForMultipleObjectsEx, PeekMessageW, PostQuitMessage, RegisterClassExW,
    SetWindowDisplayAffinity, SetWindowPos, ShowWindow, TranslateMessage, CS_DBLCLKS, HWND_TOPMOST,
    MSG, MWMO_INPUTAVAILABLE, PM_REMOVE, QS_ALLINPUT, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE,
    SW_SHOWNOACTIVATE, WDA_EXCLUDEFROMCAPTURE, WDA_NONE, WM_CAPTURECHANGED, WM_DESTROY,
    WM_DISPLAYCHANGE, WM_DPICHANGED, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_QUIT, WM_RBUTTONUP, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::audio::{WasapiAudioAdapter, WM_APP_AUDIO_UPDATE, WM_APP_SYSTEM_STATUS};
use crate::clipboard::{ClipboardMonitor, ExternalClipboardData, WM_CLIPBOARDUPDATE_MSG};
use crate::config_store::JsonConfigStore;
use crate::display::{monitor_from_point, Win32DisplayAdapter};
use crate::drag_drop::{
    self, DropTargetRegistration, WM_APP_DOWNLOAD_DONE, WM_APP_DROP_HOVER, WM_APP_FILES_DROPPED,
};
use crate::lens::{LensWorker, WM_APP_CAPTURE_DONE, WM_APP_OCR_DONE};
use crate::media::{SmtcMediaAdapter, ThumbnailBitmap, WM_APP_MEDIA_UPDATE};
use crate::renderer::GpuRenderer;
use crate::tray::{self, SystemTray, WM_APP_TRAY};

const WM_MOUSELEAVE: u32 = 0x02A3;

struct HostRuntime {
    hwnd: HWND,
    state: AppState,
    config_store: JsonConfigStore,
    _display: Win32DisplayAdapter,
    renderer: GpuRenderer,
    media: SmtcMediaAdapter,
    audio: WasapiAudioAdapter,
    drop_target: DropTargetRegistration,
    clipboard: ClipboardMonitor,
    lens_worker: LensWorker,
    _tray: SystemTray,
    needs_redraw: bool,
    tracking_leave: bool,
    last_tick: Instant,
    trimmed_since_idle: bool,
    pending_menu: bool,
    pending_drag_out: Option<String>,
    last_down_local: Option<Point>,
    pointer_down_on_control: bool,
}

thread_local! {
    static HOST_CTX: RefCell<Option<Box<HostRuntime>>> = const { RefCell::new(None) };
}

fn with_ctx<R>(f: impl FnOnce(&mut HostRuntime) -> R) -> Option<R> {
    HOST_CTX.with(|cell| {
        if let Ok(mut guard) = cell.try_borrow_mut() {
            guard.as_mut().map(|rt| f(rt))
        } else {
            None
        }
    })
}

pub fn run_app() -> Result<(), String> {
    init_platform()?;
    let config_store = JsonConfigStore::new();
    let config = config_store.load();
    let initial_shelf = config_store.load_shelf();
    let initial_texts = config_store.load_texts();
    let initial_images = config_store.load_images();
    let display = Win32DisplayAdapter;
    let monitors = display.monitors();
    let state = AppState::with_stores(
        config,
        monitors,
        initial_shelf,
        initial_texts,
        initial_images,
    );
    let size_px = state.current_physical_size();

    let hwnd = create_overlay_window(state.window_pos, size_px, true)?;
    apply_ghost_mode(hwnd, state.config.ghost_mode);
    let renderer = GpuRenderer::new(
        hwnd,
        size_px.0 as u32,
        size_px.1 as u32,
        state.active_monitor.dpi,
    )
    .map_err(|e| format!("GpuRenderer init failed: {e}"))?;

    let media = SmtcMediaAdapter::start(hwnd);
    let audio = WasapiAudioAdapter::start(hwnd);
    let drop_target = DropTargetRegistration::register(hwnd);
    let clipboard = ClipboardMonitor::register(hwnd);
    let lens_worker = LensWorker::new(hwnd);
    let tray = SystemTray::create(hwnd);

    let runtime = Box::new(HostRuntime {
        hwnd,
        state,
        config_store,
        _display: display,
        renderer,
        media,
        audio,
        drop_target,
        clipboard,
        lens_worker,
        _tray: tray,
        needs_redraw: true,
        tracking_leave: false,
        last_tick: Instant::now(),
        trimmed_since_idle: false,
        pending_menu: false,
        pending_drag_out: None,
        last_down_local: None,
        pointer_down_on_control: false,
    });

    HOST_CTX.with(|cell| {
        *cell.borrow_mut() = Some(runtime);
    });

    // Sync initial snapshots AFTER HOST_CTX is ready so no startup update is ever missed.
    with_ctx(|rt| {
        let thumb_ready = rt.media.current_thumbnail().is_some();
        let eff1 = reduce(&mut rt.state, AppInput::MediaThumbnailUpdated(thumb_ready));
        apply_effects(rt, eff1);

        let initial_media = rt.media.current_media();
        let eff2 = reduce(&mut rt.state, AppInput::MediaChanged(initial_media));
        apply_effects(rt, eff2);

        let initial_audio = rt.audio.current_audio();
        let eff3 = reduce(&mut rt.state, AppInput::AudioChanged(initial_audio));
        apply_effects(rt, eff3);

        let initial_sys = rt.audio.current_system_status();
        let eff4 = reduce(&mut rt.state, AppInput::SystemStatusChanged(initial_sys));
        apply_effects(rt, eff4);
    });

    render_now();
    run_event_loop();

    HOST_CTX.with(|cell| {
        *cell.borrow_mut() = None;
    });
    Ok(())
}

/// Automated smoke test verifying Win32 + OLE DragDrop + DirectComposition + D3D11 + D2D1 + DirectWrite
/// across `Droplet`, `TopPill`, `ExpandedIsland`, and `FileShelf` modes.
pub fn run_self_test() -> Result<(), String> {
    init_platform()?;
    let display = Win32DisplayAdapter;
    let monitors = display.monitors();
    let mut state = AppState::new(Default::default(), monitors);
    let size_px = state.current_physical_size();

    let hwnd = create_overlay_window(state.window_pos, size_px, false)?;
    apply_ghost_mode(hwnd, state.config.ghost_mode);
    let _drop_reg = DropTargetRegistration::register(hwnd);
    let mut renderer = GpuRenderer::new(
        hwnd,
        size_px.0 as u32,
        size_px.1 as u32,
        state.active_monitor.dpi,
    )
    .map_err(|e| format!("Self-test GpuRenderer failed: {e}"))?;

    // 1. Render round water orb
    paint_frame_with(&mut renderer, &state, None)?;

    // 1b. Render bottom-right corner water bubble
    state.placement = PlacementZone::BottomRightCorner;
    state.corner_side = 1.0;
    state.corner_stick.current = 1.0;
    state.corner_stick.target = 1.0;
    let corner_px = state.current_physical_size();
    renderer
        .resize(
            corner_px.0 as u32,
            corner_px.1 as u32,
            state.active_monitor.dpi,
        )
        .map_err(|e| format!("Self-test CornerBubble resize failed: {e}"))?;
    paint_frame_with(&mut renderer, &state, None)?;
    state.corner_stick.current = 0.0;
    state.corner_stick.target = 0.0;
    state.corner_side = 0.0;

    // 2. Render TopPill (Media HUD + Volume HUD)
    state.placement = PlacementZone::TopDock;
    state.mode = BotMode::TopPill;
    state.pill_morph.current = 1.0;
    state.pill_morph.target = 1.0;
    let _ = reduce(
        &mut state,
        AppInput::SystemStatusChanged(SystemStatus {
            hour: 12,
            minute: 30,
            battery_percent: Some(90),
            is_charging: true,
        }),
    );
    let _ = reduce(
        &mut state,
        AppInput::MediaChanged(MediaPlaybackInfo {
            has_session: true,
            is_playing: true,
            title: "Self-Test Background Track".into(),
            artist: "Dynamic Island".into(),
            app_name: "Chrome".into(),
            position_secs: 42.0,
            duration_secs: 180.0,
            can_skip_prev: true,
            can_skip_next: true,
            theme_tint: None,
        }),
    );
    let pill_px = state.current_physical_size();
    renderer
        .resize(pill_px.0 as u32, pill_px.1 as u32, state.active_monitor.dpi)
        .map_err(|e| format!("Self-test TopPill resize failed: {e}"))?;
    paint_frame_with(&mut renderer, &state, None)?;

    let _ = reduce(&mut state, AppInput::MouseWheel(1.0));
    paint_frame_with(&mut renderer, &state, None)?;

    // 3. Render ExpandedIsland
    let _ = reduce(&mut state, AppInput::DoubleClick);
    for _ in 0..50 {
        let _ = reduce(
            &mut state,
            AppInput::Tick {
                dt_secs: 0.016,
                cursor_screen: None,
            },
        );
    }
    let island_px = state.current_physical_size();
    renderer
        .resize(
            island_px.0 as u32,
            island_px.1 as u32,
            state.active_monitor.dpi,
        )
        .map_err(|e| format!("Self-test ExpandedIsland resize failed: {e}"))?;
    paint_frame_with(&mut renderer, &state, None)?;

    // 4. Collapse back then open FileShelf (empty + populated)
    let _ = reduce(&mut state, AppInput::DoubleClick);
    let _ = reduce(
        &mut state,
        AppInput::FilesDropped(vec![ShelfFileItem {
            path: "C:\\SelfTest\\sample.pdf".into(),
            file_name: "sample.pdf".into(),
            size_bytes: 2048,
            is_dir: false,
            is_downloading: false,
        }]),
    );
    let _ = reduce(&mut state, AppInput::EmptyAreaClicked);
    for _ in 0..50 {
        let _ = reduce(
            &mut state,
            AppInput::Tick {
                dt_secs: 0.02,
                cursor_screen: None,
            },
        );
    }
    let shelf_px = state.current_physical_size();
    renderer
        .resize(
            shelf_px.0 as u32,
            shelf_px.1 as u32,
            state.active_monitor.dpi,
        )
        .map_err(|e| format!("Self-test FileShelf resize failed: {e}"))?;
    paint_frame_with(&mut renderer, &state, None)?;

    // 5. Render transparent Google Lens-style RegionLens view
    state.shelf_morph.current = 0.0;
    state.shelf_morph.target = 0.0;
    state.mode = BotMode::RegionLens;
    state.lens_morph.current = 1.0;
    state.lens_morph.target = 1.0;
    let lens_px = state.current_physical_size();
    renderer
        .resize(
            lens_px.0 as u32,
            lens_px.1 as u32,
            state.active_monitor.dpi,
        )
        .map_err(|e| format!("Self-test RegionLens resize failed: {e}"))?;
    paint_frame_with(&mut renderer, &state, None)?;

    drop(_drop_reg);
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
    Ok(())
}

fn init_platform() -> Result<(), String> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = OleInitialize(None);
        let _ = RoInitialize(RO_INIT_SINGLETHREADED);
    }
    Ok(())
}

fn apply_ghost_mode(hwnd: HWND, enabled: bool) {
    unsafe {
        let affinity = if enabled {
            WDA_EXCLUDEFROMCAPTURE
        } else {
            WDA_NONE
        };
        let _ = SetWindowDisplayAffinity(hwnd, affinity);
    }
}

fn create_overlay_window(
    pos: VirtualPoint,
    size_px: (i32, i32),
    show: bool,
) -> Result<HWND, String> {
    unsafe {
        let hinstance = GetModuleHandleW(None).map_err(|e| format!("GetModuleHandleW: {e}"))?;
        let class_name: Vec<u16> = "TheHelperLiquidBotWindow\0".encode_utf16().collect();
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let title: Vec<u16> = "The Helper\0".encode_utf16().collect();
        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP,
            pos.x,
            pos.y,
            size_px.0.max(2),
            size_px.1.max(2),
            None,
            None,
            HINSTANCE::from(hinstance),
            None,
        )
        .map_err(|e| format!("CreateWindowExW: {e}"))?;

        if show {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        Ok(hwnd)
    }
}

fn run_event_loop() {
    let mut msg = MSG::default();
    loop {
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    return;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        // Launch OLE DoDragDrop completely OUTSIDE any RefCell borrow!
        let drag_out = with_ctx(|rt| {
            rt.pending_drag_out
                .take()
                .map(|p| (p, rt.drop_target.dragging_out_flag()))
        })
        .flatten();
        if let Some((path, flag)) = drag_out {
            unsafe {
                let _ = ReleaseCapture();
            }
            let _ = drag_drop::start_file_drag_out(&path, &flag);
            continue;
        }

        let should_open_menu = with_ctx(|rt| {
            if rt.pending_menu {
                rt.pending_menu = false;
                Some((rt.hwnd, rt.state.visible, rt.state.mode, rt.state.config.ghost_mode))
            } else {
                None
            }
        })
        .flatten();

        if let Some((hwnd, visible, mode, ghost_mode)) = should_open_menu {
            if let Some(action) = tray::show_context_menu(hwnd, visible, mode, ghost_mode) {
                dispatch_input(AppInput::Tray(action));
            }
            continue;
        }

        let (is_animating, is_visible, is_dragging, hz) = with_ctx(|rt| {
            let now = Instant::now();
            let dt = (now - rt.last_tick).as_secs_f32().clamp(0.001, 0.05);
            rt.last_tick = now;

            let mut pt = POINT::default();
            let cursor_screen = unsafe {
                if GetCursorPos(&mut pt).is_ok() {
                    Some(VirtualPoint::new(pt.x, pt.y))
                } else {
                    None
                }
            };

            if rt.state.visible {
                let effects = reduce(
                    &mut rt.state,
                    AppInput::Tick {
                        dt_secs: dt,
                        cursor_screen,
                    },
                );
                apply_effects(rt, effects);
                rt.trimmed_since_idle = false;
            }
            (
                rt.state.is_animating(),
                rt.state.visible,
                rt.state.is_dragging(),
                rt.state.active_monitor.refresh_hz.clamp(30.0, 360.0),
            )
        })
        .unwrap_or((false, false, false, 60.0));

        if with_ctx(|rt| rt.needs_redraw).unwrap_or(false) {
            render_now();
        }

        let timeout_ms = if !is_visible {
            with_ctx(|rt| {
                if !rt.trimmed_since_idle {
                    rt.renderer.trim_gpu_memory();
                    rt.trimmed_since_idle = true;
                }
            });
            INFINITE
        } else if is_animating || is_dragging {
            ((1000.0 / hz).round() as u32).clamp(2, 16)
        } else {
            16
        };

        unsafe {
            let _ = MsgWaitForMultipleObjectsEx(None, timeout_ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
    }
}

fn dispatch_input(input: AppInput) {
    with_ctx(|rt| {
        let effects = reduce(&mut rt.state, input);
        apply_effects(rt, effects);
    });
}

fn apply_effects(rt: &mut HostRuntime, effects: Vec<AppEffect>) {
    for effect in effects {
        match effect {
            AppEffect::ApplyWindowRect { pos, size_px } => {
                unsafe {
                    let flags = SWP_NOACTIVATE
                        | if rt.state.visible {
                            SWP_SHOWWINDOW
                        } else {
                            Default::default()
                        };
                    let _ = SetWindowPos(
                        rt.hwnd,
                        HWND_TOPMOST,
                        pos.x,
                        pos.y,
                        size_px.0.max(2),
                        size_px.1.max(2),
                        flags,
                    );
                }
                let _ = rt.renderer.resize(
                    size_px.0 as u32,
                    size_px.1 as u32,
                    rt.state.active_monitor.dpi,
                );
            }
            AppEffect::SetVisible(visible) => unsafe {
                let _ = ShowWindow(
                    rt.hwnd,
                    if visible {
                        SW_SHOWNOACTIVATE
                    } else {
                        SW_HIDE
                    },
                );
            },
            AppEffect::SetGhostMode(enabled) => {
                apply_ghost_mode(rt.hwnd, enabled);
            }
            AppEffect::ToggleMediaPlayPause => {
                rt.media.toggle_play_pause();
            }
            AppEffect::SkipPreviousTrack => {
                rt.media.prev_track();
            }
            AppEffect::SkipNextTrack => {
                rt.media.next_track();
            }
            AppEffect::SeekMediaSecs(secs) => {
                rt.media.seek_to_secs(secs);
            }
            AppEffect::SetSystemVolume(level) => {
                rt.audio.set_volume(level);
            }
            AppEffect::AdjustSystemVolume(delta) => {
                rt.audio.adjust_volume(delta);
            }
            AppEffect::ToggleSystemMute => {
                rt.audio.toggle_mute();
            }
            AppEffect::SaveConfig(cfg) => {
                let _ = rt.config_store.save(&cfg);
            }
            AppEffect::SaveShelf(items) => {
                let _ = rt.config_store.save_shelf(&items);
            }
            AppEffect::SaveClipboardTexts(items) => {
                let _ = rt.config_store.save_texts(&items);
            }
            AppEffect::SaveClipboardImages(items) => {
                let _ = rt.config_store.save_images(&items);
            }
            AppEffect::CopyTextToClipboard(text) => {
                let _ = rt.clipboard.copy_text(&text);
            }
            AppEffect::CopyImageToClipboard(path) => {
                let _ = rt.clipboard.copy_image_file(&path);
            }
            AppEffect::BeginFileDragOut(path) => {
                rt.pending_drag_out = Some(path);
            }
            AppEffect::RunRegionOcr(rect) => {
                if rt.state.visible && !rt.state.config.ghost_mode {
                    unsafe {
                        let _ = ShowWindow(rt.hwnd, SW_HIDE);
                    }
                }
                rt.lens_worker.spawn_ocr(rect);
            }
            AppEffect::RunRegionCapture(rect) => {
                if rt.state.visible && !rt.state.config.ghost_mode {
                    unsafe {
                        let _ = ShowWindow(rt.hwnd, SW_HIDE);
                    }
                }
                rt.lens_worker.spawn_capture(rect);
            }
            AppEffect::RequestRedraw => {
                rt.needs_redraw = true;
            }
            AppEffect::ExitApp => unsafe {
                PostQuitMessage(0);
            },
        }
    }
}

fn render_now() {
    with_ctx(|rt| {
        rt.needs_redraw = false;
        let size_px = rt.state.current_physical_size();
        let _ = rt.renderer.resize(
            size_px.0 as u32,
            size_px.1 as u32,
            rt.state.active_monitor.dpi,
        );
        let thumb = if rt.state.mode == BotMode::TopPill
            || rt.state.mode == BotMode::ExpandedIsland
            || rt.state.screen_morph.current > 0.08
            || rt.state.pill_morph.current > 0.25
        {
            rt.media.current_thumbnail()
        } else {
            None
        };
        let _ = paint_frame_with(&mut rt.renderer, &rt.state, thumb.as_ref());
    });
}

fn paint_frame_with(
    renderer: &mut GpuRenderer,
    state: &AppState,
    thumbnail: Option<&ThumbnailBitmap>,
) -> Result<(), String> {
    let logical = state.current_logical_size();
    let bounds = Rect::from_size(logical);
    let view = BotRootView::from_state(state);
    let ctx = PaintCtx {
        time_secs: state.time_secs,
        hovered_point: state.pointer_local,
    };

    {
        let mut canvas = renderer.begin_frame(thumbnail);
        view.paint(bounds, &mut canvas, &ctx);
    }
    renderer
        .end_frame()
        .map_err(|e| format!("renderer end_frame: {e}"))
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            let (local, screen) = pointer_coords(hwnd, lparam);
            with_ctx(|rt| {
                if !rt.tracking_leave {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                    rt.tracking_leave = true;
                }
                if !rt.state.is_dragging() {
                    let mut view = BotRootView::from_state(&rt.state);
                    let bounds = Rect::from_size(rt.state.current_logical_size());
                    let mut ctx = EventCtx::default();
                    view.on_event(bounds, &UiEvent::PointerMove(local), &mut ctx);
                }
                let eff = reduce(&mut rt.state, AppInput::PointerMoved { local, screen });
                apply_effects(rt, eff);
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with_ctx(|rt| {
                rt.tracking_leave = false;
            });
            dispatch_input(AppInput::PointerLeft);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (local, screen) = pointer_coords(hwnd, lparam);
            let _ = SetCapture(hwnd);
            with_ctx(|rt| {
                rt.last_tick = Instant::now();
                rt.last_down_local = Some(local);

                let mut view = BotRootView::from_state(&rt.state);
                let bounds = Rect::from_size(rt.state.current_logical_size());
                let mut ctx = EventCtx::default();
                let handled = view.on_event(bounds, &UiEvent::PointerDown(local), &mut ctx);
                rt.pointer_down_on_control = handled;

                for action in ctx.actions {
                    let eff = reduce(&mut rt.state, AppInput::Ui(action));
                    apply_effects(rt, eff);
                }
                if !handled {
                    let eff = reduce(&mut rt.state, AppInput::PointerDown { local, screen });
                    apply_effects(rt, eff);
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (local, screen) = pointer_coords(hwnd, lparam);
            with_ctx(|rt| {
                let down_pt = rt.last_down_local.take();
                let had_down_pt = down_pt.is_some();
                let was_dragging = rt.state.is_dragging();
                let was_control = rt.pointer_down_on_control;
                rt.pointer_down_on_control = false;
                let mut handled_control = was_control;

                if !was_dragging {
                    if let Some(dpt) = down_pt {
                        let mut view = BotRootView::from_state(&rt.state);
                        let bounds = Rect::from_size(rt.state.current_logical_size());
                        let _ = view.on_event(
                            bounds,
                            &UiEvent::PointerDown(dpt),
                            &mut EventCtx::default(),
                        );
                        let mut ctx = EventCtx::default();
                        let clicked = view.on_event(bounds, &UiEvent::PointerUp(local), &mut ctx);
                        if clicked {
                            handled_control = true;
                        }
                        if clicked || was_control {
                            for action in ctx.actions {
                                let eff = reduce(&mut rt.state, AppInput::Ui(action));
                                apply_effects(rt, eff);
                            }
                        }
                    }
                }
                let eff = reduce(&mut rt.state, AppInput::PointerUp { screen });
                apply_effects(rt, eff);

                if !was_dragging && !handled_control && had_down_pt {
                    let eff = reduce(&mut rt.state, AppInput::EmptyAreaClicked);
                    apply_effects(rt, eff);
                }
            });
            let _ = ReleaseCapture();
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let (local, _) = pointer_coords(hwnd, lparam);
            with_ctx(|rt| {
                rt.last_tick = Instant::now();
                rt.last_down_local = None;
                rt.pointer_down_on_control = false;

                let mut view = BotRootView::from_state(&rt.state);
                let bounds = Rect::from_size(rt.state.current_logical_size());
                let on_control =
                    view.on_event(bounds, &UiEvent::PointerDown(local), &mut EventCtx::default());
                if !on_control {
                    let eff = reduce(&mut rt.state, AppInput::DoubleClick);
                    apply_effects(rt, eff);
                }
            });
            let _ = ReleaseCapture();
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let raw = ((wparam.0 >> 16) & 0xFFFF) as u16 as i16;
            dispatch_input(AppInput::MouseWheel(raw as f32 / 120.0));
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            with_ctx(|rt| {
                rt.pending_menu = true;
            });
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            with_ctx(|rt| {
                rt.last_down_local = None;
                rt.pointer_down_on_control = false;
            });
            dispatch_input(AppInput::CaptureLost);
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam.0 & 0xFFFF) as u32;
            let pos_val = GetMessagePos();
            let pt = VirtualPoint::new(
                (pos_val & 0xFFFF) as i16 as i32,
                ((pos_val >> 16) & 0xFFFF) as i16 as i32,
            );
            let mon = monitor_from_point(pt);
            dispatch_input(AppInput::DpiChanged {
                dpi: new_dpi,
                refresh_hz: mon.refresh_hz,
            });
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            let monitors = Win32DisplayAdapter::query_monitors();
            dispatch_input(AppInput::DisplayChanged(monitors));
            LRESULT(0)
        }
        WM_APP_MEDIA_UPDATE => {
            with_ctx(|rt| {
                let info = rt.media.current_media();
                let has_thumb = rt.media.current_thumbnail().is_some();
                let eff1 = reduce(&mut rt.state, AppInput::MediaThumbnailUpdated(has_thumb));
                apply_effects(rt, eff1);
                let eff2 = reduce(&mut rt.state, AppInput::MediaChanged(info));
                apply_effects(rt, eff2);
            });
            LRESULT(0)
        }
        WM_APP_AUDIO_UPDATE => {
            with_ctx(|rt| {
                let audio = rt.audio.current_audio();
                let eff = reduce(&mut rt.state, AppInput::AudioChanged(audio));
                apply_effects(rt, eff);
            });
            LRESULT(0)
        }
        WM_APP_SYSTEM_STATUS => {
            with_ctx(|rt| {
                let sys = rt.audio.current_system_status();
                let eff = reduce(&mut rt.state, AppInput::SystemStatusChanged(sys));
                apply_effects(rt, eff);
            });
            LRESULT(0)
        }
        WM_APP_DROP_HOVER => {
            dispatch_input(AppInput::DropHoverChanged(wparam.0 != 0));
            LRESULT(0)
        }
        WM_APP_FILES_DROPPED => {
            with_ctx(|rt| {
                let items = rt.drop_target.take_dropped_items();
                let eff = reduce(&mut rt.state, AppInput::FilesDropped(items));
                apply_effects(rt, eff);
            });
            LRESULT(0)
        }
        WM_APP_DOWNLOAD_DONE => {
            with_ctx(|rt| {
                for done in rt.drop_target.take_completed_downloads() {
                    let eff = reduce(
                        &mut rt.state,
                        AppInput::DownloadCompleted {
                            temp_path: done.temp_path,
                            item: done.item,
                        },
                    );
                    apply_effects(rt, eff);
                }
            });
            LRESULT(0)
        }
        WM_CLIPBOARDUPDATE_MSG => {
            with_ctx(|rt| {
                if let Some(ext) = rt.clipboard.read_external_update() {
                    let input = match ext {
                        ExternalClipboardData::Text(t) => AppInput::ClipboardTextCaptured(t),
                        ExternalClipboardData::Image(i) => AppInput::ClipboardImageCaptured(i),
                    };
                    let eff = reduce(&mut rt.state, input);
                    apply_effects(rt, eff);
                }
            });
            LRESULT(0)
        }
        WM_APP_OCR_DONE => {
            with_ctx(|rt| {
                if rt.state.visible && !rt.state.config.ghost_mode {
                    unsafe {
                        let _ = ShowWindow(rt.hwnd, SW_SHOWNOACTIVATE);
                    }
                }
                for opt_text in rt.lens_worker.take_ocr_results() {
                    let eff = reduce(&mut rt.state, AppInput::OcrCompleted(opt_text));
                    apply_effects(rt, eff);
                }
            });
            LRESULT(0)
        }
        WM_APP_CAPTURE_DONE => {
            with_ctx(|rt| {
                if rt.state.visible && !rt.state.config.ghost_mode {
                    unsafe {
                        let _ = ShowWindow(rt.hwnd, SW_SHOWNOACTIVATE);
                    }
                }
                for opt_img in rt.lens_worker.take_capture_results() {
                    let eff = reduce(&mut rt.state, AppInput::RegionCaptureCompleted(opt_img));
                    apply_effects(rt, eff);
                }
            });
            LRESULT(0)
        }
        WM_APP_TRAY => {
            let tray_msg = (lparam.0 & 0xFFFF) as u32;
            if tray_msg == 0x0205 || tray_msg == 0x007B {
                with_ctx(|rt| {
                    rt.pending_menu = true;
                });
            } else if tray_msg == 0x0203 {
                dispatch_input(AppInput::Tray(TrayAction::ToggleVisible));
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn pointer_coords(hwnd: HWND, lparam: LPARAM) -> (Point, VirtualPoint) {
    let lx = (lparam.0 & 0xFFFF) as i16 as i32;
    let ly = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;

    let mut screen_pt = POINT { x: lx, y: ly };
    let _ = ClientToScreen(hwnd, &mut screen_pt);

    let scale = with_ctx(|rt| rt.state.active_monitor.scale_factor()).unwrap_or(1.0);
    (
        Point::new(lx as f32 / scale, ly as f32 / scale),
        VirtualPoint::new(screen_pt.x, screen_pt.y),
    )
}
