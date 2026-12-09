use std::mem::size_of;
use std::sync::atomic::{AtomicBool, Ordering};

use helper_application::actions::TrayAction;
use helper_domain::bot::BotMode;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIcon, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    PostMessageW, SetForegroundWindow, TrackPopupMenu, HICON, MENU_ITEM_FLAGS, MF_CHECKED,
    MF_SEPARATOR, MF_STRING, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, WM_APP,
    WM_NULL,
};

pub const WM_APP_TRAY: u32 = WM_APP + 20;

const CMD_TOGGLE_VISIBLE: u32 = 1001;
const CMD_TOGGLE_SCREEN: u32 = 1002;
const CMD_RESET_POS: u32 = 1003;
const CMD_TOGGLE_GHOST: u32 = 1004;
const CMD_QUIT: u32 = 1005;
const CMD_OCR_LENS: u32 = 1006;
const CMD_CAPTURE_LENS: u32 = 1007;

static MENU_OPEN: AtomicBool = AtomicBool::new(false);

pub struct SystemTray {
    hwnd: HWND,
    hicon: HICON,
    added: bool,
}

impl SystemTray {
    pub fn create(hwnd: HWND) -> Self {
        let hicon = create_droplet_hicon();
        let mut nid = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_APP_TRAY,
            hIcon: hicon,
            ..Default::default()
        };
        let tip: Vec<u16> = "The Helper — Water-Orb Assistant".encode_utf16().collect();
        let len = tip.len().min(nid.szTip.len() - 1);
        nid.szTip[..len].copy_from_slice(&tip[..len]);

        let added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid).as_bool() };
        Self { hwnd, hicon, added }
    }
}

impl Drop for SystemTray {
    fn drop(&mut self) {
        unsafe {
            if self.added {
                let nid = NOTIFYICONDATAW {
                    cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: self.hwnd,
                    uID: 1,
                    ..Default::default()
                };
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            if !self.hicon.is_invalid() {
                let _ = DestroyIcon(self.hicon);
            }
        }
    }
}

/// Shows the tray popup menu safely OUTSIDE any `RefCell` borrow, following Microsoft KB135788.
pub fn show_context_menu(
    hwnd: HWND,
    visible: bool,
    mode: BotMode,
    ghost_mode: bool,
) -> Option<TrayAction> {
    if MENU_OPEN
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return None;
    }

    let result = unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            MENU_OPEN.store(false, Ordering::SeqCst);
            return None;
        };

        let visible_label = if visible { "Hide Bot" } else { "Show Bot" };
        append_item(menu, MF_STRING, CMD_TOGGLE_VISIBLE as usize, visible_label);

        let screen_label = if mode == BotMode::ExpandedIsland {
            "Collapse to Bot"
        } else {
            "Expand Dynamic Island"
        };
        append_item(menu, MF_STRING, CMD_TOGGLE_SCREEN as usize, screen_label);
        append_item(
            menu,
            MF_STRING,
            CMD_OCR_LENS as usize,
            "Quét chữ màn hình (OCR)",
        );
        append_item(
            menu,
            MF_STRING,
            CMD_CAPTURE_LENS as usize,
            "Chụp vùng màn hình",
        );
        append_item(menu, MF_STRING, CMD_RESET_POS as usize, "Reset Position");
        let ghost_flags = MF_STRING
            | if ghost_mode {
                MF_CHECKED
            } else {
                MENU_ITEM_FLAGS(0)
            };
        append_item(
            menu,
            ghost_flags,
            CMD_TOGGLE_GHOST as usize,
            "Ghost Mode (Ẩn chụp/quay màn hình)",
        );

        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        append_item(menu, MF_STRING, CMD_QUIT as usize, "Quit The Helper");

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_LEFTALIGN | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            None,
        );
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);

        match cmd.0 as u32 {
            CMD_TOGGLE_VISIBLE => Some(TrayAction::ToggleVisible),
            CMD_TOGGLE_SCREEN => Some(TrayAction::ToggleExpandedIsland),
            CMD_OCR_LENS => Some(TrayAction::StartOcrLens),
            CMD_CAPTURE_LENS => Some(TrayAction::StartCaptureLens),
            CMD_RESET_POS => Some(TrayAction::ResetPosition),
            CMD_TOGGLE_GHOST => Some(TrayAction::ToggleGhostMode),
            CMD_QUIT => Some(TrayAction::Quit),
            _ => None,
        }
    };

    MENU_OPEN.store(false, Ordering::SeqCst);
    result
}

unsafe fn append_item(
    menu: windows::Win32::UI::WindowsAndMessaging::HMENU,
    flags: windows::Win32::UI::WindowsAndMessaging::MENU_ITEM_FLAGS,
    id: usize,
    text: &str,
) {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let _ = AppendMenuW(menu, flags, id, PCWSTR(wide.as_ptr()));
}

/// Generates a clean 32x32 ARGB round aqua water-orb icon with 2 big cute eyes.
fn create_droplet_hicon() -> HICON {
    const W: usize = 32;
    const H: usize = 32;
    let mut xor_mask = vec![0u8; W * H * 4];
    let and_mask = [0u8; (W / 8) * H];

    for y in 0..H {
        for x in 0..W {
            let nx = (x as f32 + 0.5) / W as f32 * 2.0 - 1.0;
            let ny = (y as f32 + 0.5) / H as f32 * 2.0 - 1.0;
            let dist = (nx * nx + ny * ny).sqrt();
            let orb_r = 0.84;

            let idx = (y * W + x) * 4;
            if dist <= orb_r {
                let edge = (orb_r - dist).max(0.0);
                let alpha = (edge * 12.0).clamp(0.0, 1.0);
                let t = ((ny + orb_r) / (2.0 * orb_r)).clamp(0.0, 1.0);

                let lx = (nx + 0.28) / 0.16;
                let ly = ny / 0.22;
                let rx = (nx - 0.28) / 0.16;
                let ry = ny / 0.22;
                let in_eye = (lx * lx + ly * ly) <= 1.0 || (rx * rx + ry * ry) <= 1.0;

                if in_eye {
                    xor_mask[idx] = 255;
                    xor_mask[idx + 1] = 252;
                    xor_mask[idx + 2] = 248;
                    xor_mask[idx + 3] = (alpha * 255.0) as u8;
                } else {
                    let b = (252.0 - t * 28.0).clamp(0.0, 255.0) as u8;
                    let g = (228.0 - t * 98.0).clamp(0.0, 255.0) as u8;
                    let r = (128.0 - t * 105.0).clamp(0.0, 255.0) as u8;
                    xor_mask[idx] = b;
                    xor_mask[idx + 1] = g;
                    xor_mask[idx + 2] = r;
                    xor_mask[idx + 3] = (alpha * 245.0) as u8;
                }
            }
        }
    }

    unsafe {
        CreateIcon(
            None,
            W as i32,
            H as i32,
            1,
            32,
            and_mask.as_ptr(),
            xor_mask.as_ptr(),
        )
        .unwrap_or_default()
    }
}
