use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use helper_domain::bot::ShelfFileItem;
use windows::core::{implement, HRESULT, PCWSTR};
use windows::Win32::Foundation::{
    BOOL, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, HWND, LPARAM, POINTL,
    S_OK, WPARAM,
};
use windows::Win32::System::Com::{IDataObject, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
use windows::Win32::System::Ole::{
    DoDragDrop, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop, IDropSource, IDropSource_Impl,
    IDropTarget, IDropTarget_Impl, CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK,
    DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::{
    DragQueryFileW, IShellItem, SHCreateItemFromParsingName, BHID_DataObject, HDROP,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::config_store::build_shelf_item_from_path;

pub const WM_APP_DROP_HOVER: u32 = WM_APP + 16;
pub const WM_APP_FILES_DROPPED: u32 = WM_APP + 17;

fn hdrop_format() -> FORMATETC {
    FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

/// Manages Win32 OLE `RegisterDragDrop` lifetime on the overlay HWND.
pub struct DropTargetRegistration {
    hwnd: HWND,
    dropped_paths: Arc<Mutex<Vec<String>>>,
    is_dragging_out: Arc<AtomicBool>,
}

impl DropTargetRegistration {
    pub fn register(hwnd: HWND) -> Self {
        let dropped_paths = Arc::new(Mutex::new(Vec::new()));
        let is_dragging_out = Arc::new(AtomicBool::new(false));
        let target: IDropTarget = BotDropTarget {
            notify_raw: hwnd.0 as isize,
            dropped_paths: Arc::clone(&dropped_paths),
            is_dragging_out: Arc::clone(&is_dragging_out),
            accept_current: AtomicBool::new(false),
        }
        .into();

        unsafe {
            let _ = RegisterDragDrop(hwnd, &target);
        }

        Self {
            hwnd,
            dropped_paths,
            is_dragging_out,
        }
    }

    pub fn dragging_out_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.is_dragging_out)
    }

    pub fn take_dropped_items(&self) -> Vec<ShelfFileItem> {
        let raw_paths = if let Ok(mut guard) = self.dropped_paths.lock() {
            std::mem::take(&mut *guard)
        } else {
            Vec::new()
        };
        raw_paths
            .into_iter()
            .filter_map(|p| build_shelf_item_from_path(&p))
            .collect()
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
    dropped_paths: Arc<Mutex<Vec<String>>>,
    is_dragging_out: Arc<AtomicBool>,
    accept_current: AtomicBool,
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
            && pdataobj.is_some_and(|obj| unsafe { obj.QueryGetData(&hdrop_format()).is_ok() });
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

        let mut extracted = Vec::new();
        if let Some(obj) = pdataobj {
            unsafe {
                if let Ok(mut medium) = obj.GetData(&hdrop_format()) {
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
        }

        unsafe {
            if !pdweffect.is_null() {
                *pdweffect = if extracted.is_empty() {
                    DROPEFFECT_NONE
                } else {
                    DROPEFFECT_COPY
                };
            }
        }

        if !extracted.is_empty() {
            if let Ok(mut guard) = self.dropped_paths.lock() {
                guard.extend(extracted);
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
        Ok(())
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
