use std::fs;
use std::mem::size_of;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use helper_domain::bot::ClipboardImageItem;
use helper_domain::geometry::VirtualRect;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS,
    SRCCOPY,
};
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::clipboard::{build_capture_item_from_path, captures_cache_dir};

pub const WM_APP_OCR_DONE: u32 = WM_APP + 19;
pub const WM_APP_CAPTURE_DONE: u32 = WM_APP + 21;

static CAPTURE_SEQ: AtomicU64 = AtomicU64::new(1);

pub struct LensWorker {
    hwnd: HWND,
    ocr_results: Arc<Mutex<Vec<Option<String>>>>,
    capture_results: Arc<Mutex<Vec<Option<ClipboardImageItem>>>>,
}

impl LensWorker {
    pub fn new(hwnd: HWND) -> Self {
        Self {
            hwnd,
            ocr_results: Arc::new(Mutex::new(Vec::new())),
            capture_results: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn spawn_ocr(&self, rect: VirtualRect) {
        let notify_raw = self.hwnd.0 as isize;
        let out_vec = Arc::clone(&self.ocr_results);
        std::thread::spawn(move || {
            let text = capture_screen_region_bgra(rect)
                .ok()
                .and_then(|(w, h, bgra)| recognize_bgra_ocr(w, h, bgra));
            if let Ok(mut guard) = out_vec.lock() {
                guard.push(text);
            }
            unsafe {
                let _ = PostMessageW(
                    HWND(notify_raw as *mut _),
                    WM_APP_OCR_DONE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        });
    }

    pub fn spawn_capture(&self, rect: VirtualRect) {
        let notify_raw = self.hwnd.0 as isize;
        let out_vec = Arc::clone(&self.capture_results);
        std::thread::spawn(move || {
            let captured = capture_screen_region_bgra(rect)
                .ok()
                .and_then(|(w, h, bgra)| save_bgra_as_bmp(w, h, &bgra).ok());
            if let Ok(mut guard) = out_vec.lock() {
                guard.push(captured);
            }
            unsafe {
                let _ = PostMessageW(
                    HWND(notify_raw as *mut _),
                    WM_APP_CAPTURE_DONE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        });
    }

    pub fn take_ocr_results(&self) -> Vec<Option<String>> {
        if let Ok(mut guard) = self.ocr_results.lock() {
            std::mem::take(&mut *guard)
        } else {
            Vec::new()
        }
    }

    pub fn take_capture_results(&self) -> Vec<Option<ClipboardImageItem>> {
        if let Ok(mut guard) = self.capture_results.lock() {
            std::mem::take(&mut *guard)
        } else {
            Vec::new()
        }
    }
}

pub fn capture_screen_region_bgra(rect: VirtualRect) -> Result<(u32, u32, Vec<u8>), String> {
    let w = rect.width().clamp(2, 4096);
    let h = rect.height().clamp(2, 4096);

    unsafe {
        let screen_dc = GetDC(HWND::default());
        if screen_dc.0.is_null() {
            return Err("GetDC failed".into());
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.0.is_null() {
            let _ = ReleaseDC(HWND::default(), screen_dc);
            return Err("CreateCompatibleDC failed".into());
        }
        let bmp = CreateCompatibleBitmap(screen_dc, w, h);
        if bmp.0.is_null() {
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(HWND::default(), screen_dc);
            return Err("CreateCompatibleBitmap failed".into());
        }

        let old = SelectObject(mem_dc, bmp);
        let blt_ok = BitBlt(
            mem_dc,
            0,
            0,
            w,
            h,
            screen_dc,
            rect.left,
            rect.top,
            SRCCOPY | CAPTUREBLT,
        );

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down BGRA rows
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
        let lines = if blt_ok.is_ok() {
            GetDIBits(
                mem_dc,
                bmp,
                0,
                h as u32,
                Some(bgra.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };

        let _ = SelectObject(mem_dc, old);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(HWND::default(), screen_dc);

        if lines == 0 {
            return Err("BitBlt/GetDIBits captured 0 scanlines".into());
        }
        Ok((w as u32, h as u32, bgra))
    }
}

fn save_bgra_as_bmp(w: u32, h: u32, bgra_top_down: &[u8]) -> Result<ClipboardImageItem, String> {
    let dir = captures_cache_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("create captures dir: {e}"))?;

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = CAPTURE_SEQ.fetch_add(1, Ordering::Relaxed);
    let dest = dir.join(format!("capture_{ts}_{seq}.bmp"));

    let row_bytes = (w as usize) * 4;
    let img_bytes = row_bytes * (h as usize);
    let total_size = 54u32.saturating_add(img_bytes as u32);

    let mut bmp = Vec::with_capacity(54 + img_bytes);
    // 14-byte BITMAPFILEHEADER
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&total_size.to_le_bytes());
    bmp.extend_from_slice(&0u16.to_le_bytes());
    bmp.extend_from_slice(&0u16.to_le_bytes());
    bmp.extend_from_slice(&54u32.to_le_bytes());
    // 40-byte BITMAPINFOHEADER (bottom-up 32bpp BI_RGB)
    bmp.extend_from_slice(&40u32.to_le_bytes());
    bmp.extend_from_slice(&(w as i32).to_le_bytes());
    bmp.extend_from_slice(&(h as i32).to_le_bytes());
    bmp.extend_from_slice(&1u16.to_le_bytes());
    bmp.extend_from_slice(&32u16.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&(img_bytes as u32).to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());

    for y in (0..h as usize).rev() {
        let start = y * row_bytes;
        bmp.extend_from_slice(&bgra_top_down[start..start + row_bytes]);
    }

    fs::write(&dest, &bmp).map_err(|e| format!("write capture bmp: {e}"))?;
    build_capture_item_from_path(&dest, w, h, bmp.len() as u64)
        .ok_or_else(|| "invalid capture path".into())
}

fn recognize_bgra_ocr(w: u32, h: u32, bgra: Vec<u8>) -> Option<String> {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let writer = DataWriter::new().ok()?;
    writer.WriteBytes(&bgra).ok()?;
    let buffer = writer.DetachBuffer().ok()?;
    let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &buffer,
        BitmapPixelFormat::Bgra8,
        w as i32,
        h as i32,
        BitmapAlphaMode::Premultiplied,
    )
    .ok()?;
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().ok()?;
    let result = engine.RecognizeAsync(&bitmap).ok()?.get().ok()?;
    let lines = result.Lines().ok()?;
    let count = lines.Size().ok()?;
    let mut out_lines = Vec::with_capacity(count as usize);
    for i in 0..count {
        if let Ok(line) = lines.GetAt(i) {
            if let Ok(t) = line.Text() {
                let s = t.to_string();
                if !s.trim().is_empty() {
                    out_lines.push(s);
                }
            }
        }
    }
    if out_lines.is_empty() {
        let whole = result.Text().ok()?.to_string();
        let trimmed = whole.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    } else {
        Some(out_lines.join("\n"))
    }
}
