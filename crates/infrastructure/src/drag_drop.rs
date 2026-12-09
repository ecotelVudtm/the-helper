use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use helper_domain::bot::ShelfFileItem;
use windows::core::{implement, HRESULT, PCWSTR};
use windows::Win32::Foundation::{
    BOOL, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, HWND, LPARAM, POINTL,
    S_OK, WPARAM,
};
use windows::Win32::System::Com::Urlmon::URLDownloadToFileW;
use windows::Win32::System::Com::{
    IDataObject, DVASPECT_CONTENT, FORMATETC, STREAM_SEEK_SET, TYMED_HGLOBAL, TYMED_ISTREAM,
};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::{
    DoDragDrop, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop, IDropSource, IDropSource_Impl,
    IDropTarget, IDropTarget_Impl, CF_DIB, CF_HDROP, CF_UNICODETEXT, DROPEFFECT, DROPEFFECT_COPY,
    DROPEFFECT_LINK, DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::{
    DragQueryFileW, IShellItem, SHCreateItemFromParsingName, BHID_DataObject, FILEDESCRIPTORW,
    FILEGROUPDESCRIPTORW, HDROP,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::config_store::build_shelf_item_from_path;

pub const WM_APP_DROP_HOVER: u32 = WM_APP + 16;
pub const WM_APP_FILES_DROPPED: u32 = WM_APP + 17;
pub const WM_APP_DOWNLOAD_DONE: u32 = WM_APP + 18;

const MAX_VIRTUAL_FILES: usize = 32;
const MAX_VIRTUAL_BYTES: usize = 128 * 1024 * 1024;
static DOWNLOAD_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone)]
pub struct CompletedDownload {
    pub temp_path: String,
    pub item: Option<ShelfFileItem>,
}

fn hglobal_format(cf: u16, lindex: i32) -> FORMATETC {
    FORMATETC {
        cfFormat: cf,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

fn stream_or_hglobal_format(cf: u16, lindex: i32) -> FORMATETC {
    FORMATETC {
        cfFormat: cf,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex,
        tymed: (TYMED_ISTREAM.0 | TYMED_HGLOBAL.0) as u32,
    }
}

fn register_format(name: &str) -> u16 {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let id = unsafe { RegisterClipboardFormatW(PCWSTR(wide.as_ptr())) };
    id as u16
}

fn cf_file_group_descriptor_w() -> u16 {
    static CF: OnceLock<u16> = OnceLock::new();
    *CF.get_or_init(|| register_format("FileGroupDescriptorW"))
}

fn cf_file_contents() -> u16 {
    static CF: OnceLock<u16> = OnceLock::new();
    *CF.get_or_init(|| register_format("FileContents"))
}

fn cf_png() -> u16 {
    static CF: OnceLock<u16> = OnceLock::new();
    *CF.get_or_init(|| register_format("PNG"))
}

fn cf_url_w() -> u16 {
    static CF: OnceLock<u16> = OnceLock::new();
    *CF.get_or_init(|| register_format("UniformResourceLocatorW"))
}

fn cf_html() -> u16 {
    static CF: OnceLock<u16> = OnceLock::new();
    *CF.get_or_init(|| register_format("HTML Format"))
}

/// Manages Win32 OLE `RegisterDragDrop` lifetime on the overlay HWND.
pub struct DropTargetRegistration {
    hwnd: HWND,
    dropped_items: Arc<Mutex<Vec<ShelfFileItem>>>,
    completed_downloads: Arc<Mutex<Vec<CompletedDownload>>>,
    is_dragging_out: Arc<AtomicBool>,
}

impl DropTargetRegistration {
    pub fn register(hwnd: HWND) -> Self {
        let dropped_items = Arc::new(Mutex::new(Vec::new()));
        let completed_downloads = Arc::new(Mutex::new(Vec::new()));
        let is_dragging_out = Arc::new(AtomicBool::new(false));
        let target: IDropTarget = BotDropTarget {
            notify_raw: hwnd.0 as isize,
            dropped_items: Arc::clone(&dropped_items),
            completed_downloads: Arc::clone(&completed_downloads),
            is_dragging_out: Arc::clone(&is_dragging_out),
            accept_current: AtomicBool::new(false),
        }
        .into();

        unsafe {
            let _ = RegisterDragDrop(hwnd, &target);
        }

        Self {
            hwnd,
            dropped_items,
            completed_downloads,
            is_dragging_out,
        }
    }

    pub fn dragging_out_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.is_dragging_out)
    }

    pub fn take_dropped_items(&self) -> Vec<ShelfFileItem> {
        if let Ok(mut guard) = self.dropped_items.lock() {
            std::mem::take(&mut *guard)
        } else {
            Vec::new()
        }
    }

    pub fn take_completed_downloads(&self) -> Vec<CompletedDownload> {
        if let Ok(mut guard) = self.completed_downloads.lock() {
            std::mem::take(&mut *guard)
        } else {
            Vec::new()
        }
    }
}

impl Drop for DropTargetRegistration {
    fn drop(&mut self) {
        unsafe {
            let _ = RevokeDragDrop(self.hwnd);
        }
    }
}

#[implement(IDropTarget)]
struct BotDropTarget {
    notify_raw: isize,
    dropped_items: Arc<Mutex<Vec<ShelfFileItem>>>,
    completed_downloads: Arc<Mutex<Vec<CompletedDownload>>>,
    is_dragging_out: Arc<AtomicBool>,
    accept_current: AtomicBool,
}

impl BotDropTarget {
    fn accepts_data_object(obj: &IDataObject) -> bool {
        let candidates = [
            hglobal_format(CF_HDROP.0, -1),
            hglobal_format(cf_file_group_descriptor_w(), -1),
            hglobal_format(cf_png(), -1),
            hglobal_format(CF_DIB.0, -1),
            hglobal_format(cf_url_w(), -1),
            hglobal_format(cf_html(), -1),
            hglobal_format(CF_UNICODETEXT.0, -1),
        ];
        unsafe { candidates.iter().any(|fmt| obj.QueryGetData(fmt).is_ok()) }
    }
}

impl IDropTarget_Impl for BotDropTarget_Impl {
    fn DragEnter(
        &self,
        pdataobj: Option<&IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let valid = !self.is_dragging_out.load(Ordering::SeqCst)
            && pdataobj.is_some_and(BotDropTarget::accepts_data_object);
        self.accept_current.store(valid, Ordering::SeqCst);

        unsafe {
            if !pdweffect.is_null() {
                *pdweffect = if valid { DROPEFFECT_COPY } else { DROPEFFECT_NONE };
            }
            if valid {
                let _ = PostMessageW(
                    HWND(self.notify_raw as *mut _),
                    WM_APP_DROP_HOVER,
                    WPARAM(1),
                    LPARAM(0),
                );
            }
        }
        Ok(())
    }

    fn DragOver(
        &self,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let valid = !self.is_dragging_out.load(Ordering::SeqCst)
            && self.accept_current.load(Ordering::SeqCst);
        unsafe {
            if !pdweffect.is_null() {
                *pdweffect = if valid { DROPEFFECT_COPY } else { DROPEFFECT_NONE };
            }
        }
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        self.accept_current.store(false, Ordering::SeqCst);
        unsafe {
            let _ = PostMessageW(
                HWND(self.notify_raw as *mut _),
                WM_APP_DROP_HOVER,
                WPARAM(0),
                LPARAM(0),
            );
        }
        Ok(())
    }

    fn Drop(
        &self,
        pdataobj: Option<&IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        self.accept_current.store(false, Ordering::SeqCst);
        unsafe {
            let _ = PostMessageW(
                HWND(self.notify_raw as *mut _),
                WM_APP_DROP_HOVER,
                WPARAM(0),
                LPARAM(0),
            );
        }

        if self.is_dragging_out.load(Ordering::SeqCst) {
            unsafe {
                if !pdweffect.is_null() {
                    *pdweffect = DROPEFFECT_NONE;
                }
            }
            return Ok(());
        }

        let mut immediate_items = Vec::new();
        let mut async_jobs = Vec::new();

        if let Some(obj) = pdataobj {
            // 1. Standard OS file paths (Explorer, Desktop, local saves)
            for path in extract_hdrop_paths(obj) {
                if let Some(item) = build_shelf_item_from_path(&path) {
                    immediate_items.push(item);
                }
            }

            // 2. Virtual OLE files (Zalo, Messenger attachments, Outlook, archives)
            if immediate_items.is_empty() {
                let virtual_files = extract_virtual_files(obj);
                for (file_name, bytes) in virtual_files {
                    let temp_key = next_placeholder_key();
                    immediate_items.push(ShelfFileItem {
                        path: temp_key.clone(),
                        file_name: file_name.clone(),
                        size_bytes: 0,
                        is_dir: false,
                        is_downloading: true,
                    });
                    async_jobs.push(AsyncMaterializeJob::WriteBytes {
                        temp_key,
                        file_name,
                        bytes,
                    });
                }
            }

            // 3. Direct clipboard/dragged images (browsers / chat apps dragging PNG or DIB)
            if immediate_items.is_empty() {
                if let Some((file_name, bytes)) = extract_image_payload(obj) {
                    let temp_key = next_placeholder_key();
                    immediate_items.push(ShelfFileItem {
                        path: temp_key.clone(),
                        file_name: file_name.clone(),
                        size_bytes: 0,
                        is_dir: false,
                        is_downloading: true,
                    });
                    async_jobs.push(AsyncMaterializeJob::WriteBytes {
                        temp_key,
                        file_name,
                        bytes,
                    });
                }
            }

            // 4. Web image or file URLs (Chrome / Edge / Zalo web / Google Drive links)
            if immediate_items.is_empty() {
                if let Some(url) = extract_drop_url(obj) {
                    let file_name = filename_from_url(&url);
                    let temp_key = next_placeholder_key();
                    immediate_items.push(ShelfFileItem {
                        path: temp_key.clone(),
                        file_name: file_name.clone(),
                        size_bytes: 0,
                        is_dir: false,
                        is_downloading: true,
                    });
                    async_jobs.push(AsyncMaterializeJob::DownloadUrl {
                        temp_key,
                        file_name,
                        url,
                    });
                }
            }
        }

        unsafe {
            if !pdweffect.is_null() {
                *pdweffect = if immediate_items.is_empty() {
                    DROPEFFECT_NONE
                } else {
                    DROPEFFECT_COPY
                };
            }
        }

        if !immediate_items.is_empty() {
            if let Ok(mut guard) = self.dropped_items.lock() {
                guard.extend(immediate_items);
            }
            unsafe {
                let _ = PostMessageW(
                    HWND(self.notify_raw as *mut _),
                    WM_APP_FILES_DROPPED,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }

        for job in async_jobs {
            spawn_materialize_job(
                job,
                self.notify_raw,
                Arc::clone(&self.completed_downloads),
            );
        }

        Ok(())
    }
}

enum AsyncMaterializeJob {
    WriteBytes {
        temp_key: String,
        file_name: String,
        bytes: Vec<u8>,
    },
    DownloadUrl {
        temp_key: String,
        file_name: String,
        url: String,
    },
}

fn spawn_materialize_job(
    job: AsyncMaterializeJob,
    notify_raw: isize,
    completed: Arc<Mutex<Vec<CompletedDownload>>>,
) {
    std::thread::spawn(move || {
        let dir = downloads_cache_dir();
        let _ = fs::create_dir_all(&dir);

        let (temp_key, ready_item) = match job {
            AsyncMaterializeJob::WriteBytes {
                temp_key,
                file_name,
                bytes,
            } => {
                let dest = unique_download_path(&dir, &file_name);
                let item = if fs::write(&dest, &bytes).is_ok() {
                    dest.to_str().and_then(build_shelf_item_from_path)
                } else {
                    None
                };
                (temp_key, item)
            }
            AsyncMaterializeJob::DownloadUrl {
                temp_key,
                file_name,
                url,
            } => {
                let dest = unique_download_path(&dir, &file_name);
                let url_w: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
                let dest_w: Vec<u16> = dest
                    .to_string_lossy()
                    .encode_utf16()
                    .chain(std::iter::once(0))
                    .collect();
                let ok = unsafe {
                    URLDownloadToFileW(None, PCWSTR(url_w.as_ptr()), PCWSTR(dest_w.as_ptr()), 0, None)
                        .is_ok()
                };
                let item = if ok
                    && fs::metadata(&dest)
                        .map(|m| m.is_file() && m.len() > 0)
                        .unwrap_or(false)
                {
                    dest.to_str().and_then(build_shelf_item_from_path)
                } else {
                    let _ = fs::remove_file(&dest);
                    None
                };
                (temp_key, item)
            }
        };

        if let Ok(mut guard) = completed.lock() {
            guard.push(CompletedDownload {
                temp_path: temp_key,
                item: ready_item,
            });
        }
        unsafe {
            let _ = PostMessageW(
                HWND(notify_raw as *mut _),
                WM_APP_DOWNLOAD_DONE,
                WPARAM(0),
                LPARAM(0),
            );
        }
    });
}

fn next_placeholder_key() -> String {
    let seq = DOWNLOAD_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("download://{seq}")
}

fn downloads_cache_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("APPDATA"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("the-helper").join("downloads")
}

fn unique_download_path(dir: &Path, raw_name: &str) -> PathBuf {
    let clean = sanitize_filename(raw_name);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = DOWNLOAD_SEQ.fetch_add(1, Ordering::Relaxed);
    let stem = Path::new(&clean)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("file");
    let ext = Path::new(&clean)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let final_name = if ext.is_empty() {
        format!("{stem}_{ts}_{seq}")
    } else {
        format!("{stem}_{ts}_{seq}.{ext}")
    };
    dir.join(final_name)
}

fn sanitize_filename(name: &str) -> String {
    let leaf = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(name)
        .trim();
    let cleaned: String = leaf
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
                || c.is_control()
            {
                '_'
            } else {
                c
            }
        })
        .take(120)
        .collect();
    let trimmed = cleaned.trim_matches(['.', ' ']);
    if trimmed.is_empty() {
        "dropped_file.bin".to_string()
    } else {
        trimmed.to_string()
    }
}

fn extract_hdrop_paths(obj: &IDataObject) -> Vec<String> {
    let mut extracted = Vec::new();
    unsafe {
        if let Ok(mut medium) = obj.GetData(&hglobal_format(CF_HDROP.0, -1)) {
            let hdrop = HDROP(medium.u.hGlobal.0);
            if !hdrop.0.is_null() {
                let count = DragQueryFileW(hdrop, u32::MAX, None);
                for i in 0..count {
                    let len = DragQueryFileW(hdrop, i, None);
                    if len > 0 {
                        let mut buf = vec![0u16; (len + 1) as usize];
                        let copied = DragQueryFileW(hdrop, i, Some(&mut buf));
                        if copied > 0 {
                            extracted.push(String::from_utf16_lossy(&buf[..copied as usize]));
                        }
                    }
                }
            }
            ReleaseStgMedium(&mut medium);
        }
    }
    extracted
}

fn read_hglobal_bytes(obj: &IDataObject, cf: u16, lindex: i32) -> Option<Vec<u8>> {
    unsafe {
        let mut medium = obj.GetData(&hglobal_format(cf, lindex)).ok()?;
        let mut out = None;
        if medium.tymed == TYMED_HGLOBAL.0 as u32 && !medium.u.hGlobal.0.is_null() {
            let size = GlobalSize(medium.u.hGlobal);
            if size > 0 && size <= MAX_VIRTUAL_BYTES {
                let ptr = GlobalLock(medium.u.hGlobal) as *const u8;
                if !ptr.is_null() {
                    let slice = std::slice::from_raw_parts(ptr, size);
                    out = Some(slice.to_vec());
                    let _ = GlobalUnlock(medium.u.hGlobal);
                }
            }
        }
        ReleaseStgMedium(&mut medium);
        out
    }
}

fn read_file_contents_bytes(obj: &IDataObject, lindex: i32) -> Option<Vec<u8>> {
    unsafe {
        let mut medium = obj
            .GetData(&stream_or_hglobal_format(cf_file_contents(), lindex))
            .ok()?;
        let mut out = None;
        if medium.tymed == TYMED_ISTREAM.0 as u32 {
            if let Some(stm) = medium.u.pstm.as_ref() {
                let _ = stm.Seek(0, STREAM_SEEK_SET, None);
                let mut data = Vec::new();
                let mut chunk = vec![0u8; 64 * 1024];
                loop {
                    let mut read_count = 0u32;
                    let hr = stm.Read(
                        chunk.as_mut_ptr() as *mut _,
                        chunk.len() as u32,
                        Some(&mut read_count),
                    );
                    if hr.is_err() || read_count == 0 {
                        break;
                    }
                    let take = (read_count as usize).min(MAX_VIRTUAL_BYTES.saturating_sub(data.len()));
                    data.extend_from_slice(&chunk[..take]);
                    if data.len() >= MAX_VIRTUAL_BYTES {
                        break;
                    }
                }
                if !data.is_empty() {
                    out = Some(data);
                }
            }
        } else if medium.tymed == TYMED_HGLOBAL.0 as u32 && !medium.u.hGlobal.0.is_null() {
            let size = GlobalSize(medium.u.hGlobal);
            if size > 0 && size <= MAX_VIRTUAL_BYTES {
                let ptr = GlobalLock(medium.u.hGlobal) as *const u8;
                if !ptr.is_null() {
                    out = Some(std::slice::from_raw_parts(ptr, size).to_vec());
                    let _ = GlobalUnlock(medium.u.hGlobal);
                }
            }
        }
        ReleaseStgMedium(&mut medium);
        out
    }
}

fn extract_virtual_files(obj: &IDataObject) -> Vec<(String, Vec<u8>)> {
    let mut results = Vec::new();
    let names = unsafe {
        let Ok(mut medium) = obj
            .GetData(&hglobal_format(cf_file_group_descriptor_w(), -1))
        else {
            return results;
        };
        let mut list = Vec::new();
        if medium.tymed == TYMED_HGLOBAL.0 as u32 && !medium.u.hGlobal.0.is_null() {
            let total_size = GlobalSize(medium.u.hGlobal);
            let fgd_base_offset = std::mem::offset_of!(FILEGROUPDESCRIPTORW, fgd);
            let desc_size = std::mem::size_of::<FILEDESCRIPTORW>();
            if total_size >= fgd_base_offset + desc_size {
                let ptr = GlobalLock(medium.u.hGlobal) as *const u8;
                if !ptr.is_null() {
                    let raw_count = *(ptr as *const u32) as usize;
                    let max_fit = (total_size - fgd_base_offset) / desc_size;
                    let count = raw_count.min(max_fit).min(MAX_VIRTUAL_FILES);
                    let first_desc = ptr.add(fgd_base_offset) as *const FILEDESCRIPTORW;
                    for i in 0..count {
                        let desc = std::ptr::read_unaligned(first_desc.add(i));
                        let wide_name = desc.cFileName;
                        let end = wide_name
                            .iter()
                            .position(|&c| c == 0)
                            .unwrap_or(wide_name.len());
                        let name = String::from_utf16_lossy(&wide_name[..end]);
                        list.push(sanitize_filename(&name));
                    }
                    let _ = GlobalUnlock(medium.u.hGlobal);
                }
            }
        }
        ReleaseStgMedium(&mut medium);
        list
    };

    for (idx, name) in names.into_iter().enumerate() {
        if let Some(bytes) = read_file_contents_bytes(obj, idx as i32) {
            results.push((name, bytes));
        }
    }
    results
}

fn extract_image_payload(obj: &IDataObject) -> Option<(String, Vec<u8>)> {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);

    if let Some(png_bytes) = read_hglobal_bytes(obj, cf_png(), -1) {
        if !png_bytes.is_empty() {
            return Some((format!("image_{ts}.png"), png_bytes));
        }
    }

    if let Some(dib_bytes) = read_hglobal_bytes(obj, CF_DIB.0, -1) {
        if let Some(bmp) = wrap_dib_as_bmp(&dib_bytes) {
            return Some((format!("image_{ts}.bmp"), bmp));
        }
    }

    None
}

pub(crate) fn wrap_dib_as_bmp(dib: &[u8]) -> Option<Vec<u8>> {
    if dib.len() < 40 {
        return None;
    }
    let bi_size = u32::from_le_bytes(dib[0..4].try_into().ok()?);
    if (bi_size as usize) < 40 || (bi_size as usize) > dib.len() {
        return None;
    }
    let bi_bit_count = u16::from_le_bytes(dib[14..16].try_into().ok()?);
    let bi_compression = u32::from_le_bytes(dib[16..20].try_into().ok()?);
    let bi_clr_used = u32::from_le_bytes(dib[32..36].try_into().ok()?);

    let palette_entries = if bi_clr_used > 0 {
        bi_clr_used
    } else if bi_bit_count <= 8 {
        1u32 << bi_bit_count
    } else {
        0
    };
    let bitfields_bytes = if bi_size == 40 && bi_compression == 3 {
        12u32
    } else {
        0
    };
    let off_bits = 14u32
        .saturating_add(bi_size)
        .saturating_add(bitfields_bytes)
        .saturating_add(palette_entries.saturating_mul(4));
    let total_size = 14u32.saturating_add(dib.len() as u32);

    let mut bmp = Vec::with_capacity(14 + dib.len());
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&total_size.to_le_bytes());
    bmp.extend_from_slice(&0u16.to_le_bytes());
    bmp.extend_from_slice(&0u16.to_le_bytes());
    bmp.extend_from_slice(&off_bits.to_le_bytes());
    bmp.extend_from_slice(dib);
    Some(bmp)
}

fn read_utf16_string(bytes: &[u8]) -> String {
    let mut units = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        let u = u16::from_le_bytes([pair[0], pair[1]]);
        if u == 0 {
            break;
        }
        units.push(u);
    }
    String::from_utf16_lossy(&units)
}

fn extract_drop_url(obj: &IDataObject) -> Option<String> {
    if let Some(bytes) = read_hglobal_bytes(obj, cf_url_w(), -1) {
        let raw = read_utf16_string(&bytes);
        let trimmed = raw.trim();
        if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            return Some(trimmed.to_string());
        }
    }

    if let Some(bytes) = read_hglobal_bytes(obj, cf_html(), -1) {
        let html = String::from_utf8_lossy(&bytes);
        if let Some(url) = extract_url_from_html(&html) {
            return Some(url);
        }
    }

    if let Some(bytes) = read_hglobal_bytes(obj, CF_UNICODETEXT.0, -1) {
        let raw = read_utf16_string(&bytes);
        let trimmed = raw.trim();
        if (trimmed.starts_with("http://") || trimmed.starts_with("https://"))
            && !trimmed.contains(char::is_whitespace)
        {
            return Some(trimmed.to_string());
        }
    }

    None
}

fn extract_url_from_html(html: &str) -> Option<String> {
    for needle in ["src=\"http", "src='http", "href=\"http", "href='http"] {
        if let Some(idx) = html.find(needle) {
            let quote = needle.chars().last().unwrap_or('"');
            let url_start = idx + needle.len() - 4;
            let rest = &html[url_start..];
            if let Some(end) = rest.find(quote) {
                let candidate = rest[..end].replace("&amp;", "&");
                if candidate.starts_with("http://") || candidate.starts_with("https://") {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

fn filename_from_url(url: &str) -> String {
    let without_frag = url.split(['?', '#']).next().unwrap_or(url);
    let last_seg = without_frag.rsplit('/').next().unwrap_or("");
    if !last_seg.is_empty() && last_seg.contains('.') {
        sanitize_filename(last_seg)
    } else {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        format!("web_file_{ts}.bin")
    }
}

#[implement(IDropSource)]
struct SimpleDropSource;

impl IDropSource_Impl for SimpleDropSource_Impl {
    fn QueryContinueDrag(
        &self,
        fescapepressed: BOOL,
        grfkeystate: MODIFIERKEYS_FLAGS,
    ) -> HRESULT {
        if fescapepressed.as_bool() {
            DRAGDROP_S_CANCEL
        } else if (grfkeystate.0 & MK_LBUTTON.0) == 0 {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }

    fn GiveFeedback(&self, _dweffect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

struct DragOutGuard(Arc<AtomicBool>);

impl Drop for DragOutGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// Starts a native Windows OLE `DoDragDrop` session for a held file/folder so any app or browser tab accepts it.
/// MUST be invoked on the UI STA thread completely OUTSIDE any `RefCell` borrow!
pub fn start_file_drag_out(path: &str, is_dragging_out: &Arc<AtomicBool>) -> Result<(), String> {
    if !Path::new(path).exists() {
        return Err(format!("Path does not exist: {path}"));
    }
    is_dragging_out.store(true, Ordering::SeqCst);
    let _guard = DragOutGuard(Arc::clone(is_dragging_out));

    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None)
            .map_err(|e| format!("SHCreateItemFromParsingName: {e}"))?;
        let data_obj: IDataObject = item
            .BindToHandler(None, &BHID_DataObject)
            .map_err(|e| format!("BindToHandler BHID_DataObject: {e}"))?;
        let source: IDropSource = SimpleDropSource.into();
        let mut performed = DROPEFFECT_NONE;
        let _hr = DoDragDrop(
            &data_obj,
            &source,
            DROPEFFECT_COPY | DROPEFFECT_LINK,
            &mut performed,
        );
    }
    Ok(())
}
