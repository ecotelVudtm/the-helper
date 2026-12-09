use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use helper_domain::bot::ClipboardImageItem;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData,
    GetClipboardSequenceNumber, OpenClipboard, RemoveClipboardFormatListener, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::{CF_DIB, CF_UNICODETEXT};

use crate::drag_drop::wrap_dib_as_bmp;

pub const WM_CLIPBOARDUPDATE_MSG: u32 = 0x031D;
const MAX_CLIP_TEXT_CHARS: usize = 16_384;
const MAX_CLIP_DIB_BYTES: usize = 64 * 1024 * 1024;
static CLIP_IMG_SEQ: AtomicU64 = AtomicU64::new(1);

pub enum ExternalClipboardData {
    Text(String),
    Image(ClipboardImageItem),
}

pub struct ClipboardMonitor {
    hwnd: HWND,
    last_seq: AtomicU32,
}

impl ClipboardMonitor {
    pub fn register(hwnd: HWND) -> Self {
        let seq = unsafe {
            let _ = AddClipboardFormatListener(hwnd);
            GetClipboardSequenceNumber()
        };
        Self {
            hwnd,
            last_seq: AtomicU32::new(seq),
        }
    }

    pub fn copy_text(&self, text: &str) -> Result<(), String> {
        let mut units: Vec<u16> = text.encode_utf16().collect();
        units.push(0);
        let byte_len = units.len() * 2;

        unsafe {
            OpenClipboard(self.hwnd).map_err(|e| format!("OpenClipboard: {e}"))?;
            let _ = EmptyClipboard();
            let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, byte_len) else {
                let _ = CloseClipboard();
                return Err("GlobalAlloc failed".into());
            };
            let ptr = GlobalLock(hmem) as *mut u16;
            if ptr.is_null() {
                let _ = GlobalFree(hmem);
                let _ = CloseClipboard();
                return Err("GlobalLock failed".into());
            }
            std::ptr::copy_nonoverlapping(units.as_ptr(), ptr, units.len());
            let _ = GlobalUnlock(hmem);

            if SetClipboardData(CF_UNICODETEXT.0 as u32, HANDLE(hmem.0)).is_err() {
                let _ = GlobalFree(hmem);
                let _ = CloseClipboard();
                return Err("SetClipboardData CF_UNICODETEXT failed".into());
            }
            let _ = CloseClipboard();
            self.last_seq
                .store(GetClipboardSequenceNumber(), Ordering::SeqCst);
        }
        Ok(())
    }

    pub fn copy_image_file(&self, path: &str) -> Result<(), String> {
        let bytes = fs::read(path).map_err(|e| format!("read image: {e}"))?;
        if bytes.len() <= 14 || &bytes[0..2] != b"BM" {
            return Err("Only BMP captures can be pushed directly as CF_DIB".into());
        }
        let dib = &bytes[14..];

        unsafe {
            OpenClipboard(self.hwnd).map_err(|e| format!("OpenClipboard: {e}"))?;
            let _ = EmptyClipboard();
            let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, dib.len()) else {
                let _ = CloseClipboard();
                return Err("GlobalAlloc failed".into());
            };
            let ptr = GlobalLock(hmem) as *mut u8;
            if ptr.is_null() {
                let _ = GlobalFree(hmem);
                let _ = CloseClipboard();
                return Err("GlobalLock failed".into());
            }
            std::ptr::copy_nonoverlapping(dib.as_ptr(), ptr, dib.len());
            let _ = GlobalUnlock(hmem);

            if SetClipboardData(CF_DIB.0 as u32, HANDLE(hmem.0)).is_err() {
                let _ = GlobalFree(hmem);
                let _ = CloseClipboard();
                return Err("SetClipboardData CF_DIB failed".into());
            }
            let _ = CloseClipboard();
            self.last_seq
                .store(GetClipboardSequenceNumber(), Ordering::SeqCst);
        }
        Ok(())
    }

    pub fn read_external_update(&self) -> Option<ExternalClipboardData> {
        let seq = unsafe { GetClipboardSequenceNumber() };
        let prev = self.last_seq.swap(seq, Ordering::SeqCst);
        if seq == prev {
            return None;
        }

        unsafe {
            if OpenClipboard(self.hwnd).is_err() {
                return None;
            }
            let out = read_open_clipboard();
            let _ = CloseClipboard();
            out
        }
    }
}

impl Drop for ClipboardMonitor {
    fn drop(&mut self) {
        unsafe {
            let _ = RemoveClipboardFormatListener(self.hwnd);
        }
    }
}

unsafe fn read_open_clipboard() -> Option<ExternalClipboardData> {
    if let Ok(handle) = GetClipboardData(CF_DIB.0 as u32) {
        if !handle.0.is_null() {
            let hglobal = HGLOBAL(handle.0);
            let size = GlobalSize(hglobal);
            if (40..=MAX_CLIP_DIB_BYTES).contains(&size) {
                let ptr = GlobalLock(hglobal) as *const u8;
                if !ptr.is_null() {
                    let dib = std::slice::from_raw_parts(ptr, size);
                    let w = i32::from_le_bytes([dib[4], dib[5], dib[6], dib[7]]).unsigned_abs();
                    let h = i32::from_le_bytes([dib[8], dib[9], dib[10], dib[11]]).unsigned_abs();
                    let bmp_opt = wrap_dib_as_bmp(dib);
                    let _ = GlobalUnlock(hglobal);
                    if let Some(bmp) = bmp_opt {
                        if let Some(item) = save_clipboard_bmp(w, h, &bmp) {
                            return Some(ExternalClipboardData::Image(item));
                        }
                    }
                }
            }
        }
    }

    if let Ok(handle) = GetClipboardData(CF_UNICODETEXT.0 as u32) {
        if !handle.0.is_null() {
            let hglobal = HGLOBAL(handle.0);
            let size = GlobalSize(hglobal);
            if size >= 2 {
                let ptr = GlobalLock(hglobal) as *const u16;
                if !ptr.is_null() {
                    let max_units = (size / 2).min(MAX_CLIP_TEXT_CHARS + 1);
                    let slice = std::slice::from_raw_parts(ptr, max_units);
                    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
                    let text = String::from_utf16_lossy(&slice[..end]);
                    let _ = GlobalUnlock(hglobal);
                    if !text.trim().is_empty() {
                        return Some(ExternalClipboardData::Text(text));
                    }
                }
            }
        }
    }

    None
}

pub fn captures_cache_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("APPDATA"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("the-helper").join("captures")
}

fn save_clipboard_bmp(width: u32, height: u32, bmp: &[u8]) -> Option<ClipboardImageItem> {
    let dir = captures_cache_dir();
    fs::create_dir_all(&dir).ok()?;
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = CLIP_IMG_SEQ.fetch_add(1, Ordering::Relaxed);
    let file_name = format!("clip_{ts}_{seq}.bmp");
    let dest = dir.join(&file_name);
    fs::write(&dest, bmp).ok()?;
    let path_str = dest.to_str()?.to_string();
    Some(ClipboardImageItem {
        id: 0,
        path: path_str,
        file_name,
        width,
        height,
        size_bytes: bmp.len() as u64,
    })
}

pub fn build_capture_item_from_path(dest: &Path, width: u32, height: u32, size_bytes: u64) -> Option<ClipboardImageItem> {
    let file_name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("capture.bmp")
        .to_string();
    Some(ClipboardImageItem {
        id: 0,
        path: dest.to_str()?.to_string(),
        file_name,
        width,
        height,
        size_bytes,
    })
}
