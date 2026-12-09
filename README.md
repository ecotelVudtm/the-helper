# The Helper 💧

> **A liquid-orb Dynamic Island, Cross-App File Shelf & Clipboard Lens for Windows 10/11 — written 100% in Pure Native Rust (~484 KB).**  
> No Electron, no WebView2, no embedded Chromium. Just a single native `.exe` rendered directly on Windows GPU.

[![Language](https://img.shields.io/badge/Rust-Pure%20Native-orange.svg)](#)
[![Platform](https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-0078D6.svg)](#)
[![License](https://img.shields.io/badge/License-GPL--3.0-blue.svg)](#license--attribution)

---

## ✨ What You Can Do with The Helper

Instead of holding down a dragged file while hitting `Alt+Tab` to find the right app, or breaking your flow to switch browser tabs just to skip a song — **The Helper** floats gently like a water droplet on your screen, always ready right under your cursor:

1. **🎵 Background Music & YouTube Dynamic Island:**
   - Automatically detects what's playing from **YouTube (Chrome/Edge/Firefox/Brave/Cốc Cốc), Spotify, VLC, Media Player…** — **without touching or focusing those tabs**.
   - Compact **Expanded Island** places **Prev / Play-Pause / Next**, **mute & volume slider**, **interactive seek bar**, marquee title, album artwork, clock, and battery cleanly in one streamlined view.
   - **Adaptive Song Color:** The water orb, top pill, sliders, and file badge smoothly shift hue to match the dominant color of the current track's artwork.
2. **📁 Unified 3-Tab File Shelf & Clipboard Hub (`Files` | `Text` | `Images`):**
   - **Files:** Drag any local file/folder, **Zalo / Messenger attachment (`FileGroupDescriptorW`), dragged browser image (`PNG` / `DIB`), or web file/image URL** directly onto the droplet → it **swells up**, caches remote/virtual payloads automatically into `%LOCALAPPDATA%\the-helper\downloads\` with a **3-dot orbiting download spinner**, and keeps an **always-visible file count badge** across every mode (`Droplet`, `TopPill`, `ExpandedIsland`, and bottom-corner bubbles). Drag any ready item straight out into Gmail, Discord, Zalo, Explorer, or VS Code.
   - **Text & Images (`Win+V` replacement):** Automatically captures text and images you copy across Windows (`Ctrl+C`), storing them separately from files — click any text or image row to re-copy it instantly, or drag any saved image out as a real `.bmp` file!
3. **🔍 Google Lens-Style OCR & Region Screen Capture (`Region Lens`):**
   - Trigger **OCR Scan** or **Region Capture** from the Hub header or right-click tray menu → a crystal-clear, resizable Google Lens frame opens over your screen.
   - Place & resize the frame over unselectable text (video subtitles, images, PDFs, UI labels) and click **Confirm (`✓`)** to extract text offline using Windows native **WinRT OCR** (`Windows.Media.Ocr`) and copy it straight to your clipboard + Text Hub, or **Capture Region** (`BitBlt`) straight to your clipboard + Images Hub!
4. **💧 Fluid Liquid Physics, Ceiling Pill & Realistic Bottom-Corner Tuck:**
   - Two borderless eyes track your pointer smoothly with zero jitter and blink naturally, while dragging tilts and sloshes the water body.
   - Drag near the **top edge** to morph into a **ceiling-clinging Dynamic Island pill** with a flared liquid meniscus; pull down to return smoothly to the round orb right under your cursor.
   - Drag right up against the **bottom-left or bottom-right corner walls** (`≤ 14 px`) to tuck cleanly into a compact **quarter-circle water bubble** clinging flush to the corner edges — stays round until genuinely touching the corner, keeps the file badge peeking inside the arc, ignores accidental clicks, and expands smoothly when dragged back out.
5. **👻 Ghost Mode Enabled by Default:**
   - Automatically hidden from screenshots, screen recordings, screen sharing (Discord, Zoom, Google Meet, Teams, OBS), and virtual cameras — you see it, your viewers don't. You can toggle this anytime via right-click or the System Tray menu.

---

## 🎮 Quick Controls

| Action | Result |
| :--- | :--- |
| **Drag & drop files, images, or web links onto the orb** | Orb swells up; remote/virtual items download cleanly with an orbiting spinner and open **File Shelf** |
| **Single-click** the orb, pill empty space, or the **count badge** | Opens or closes the 3-tab **Clipboard & File Hub** (`Tệp \| Chữ \| Ảnh`) |
| **Click OCR (`[T]`) or Camera** button in Hub / tray menu | Opens resizable Google Lens viewport to extract screen text offline (`WinRT OCR`) or capture screen region (`✓` confirms, `×` cancels) |
| **Click any saved Text/Image row** (or **drag** an Image row) | Re-copies text/image to OS clipboard instantly, or drags saved image out into another app |
| **Drag any File item row** out of the shelf | Drops that file directly into Chrome, Gmail, Discord, Zalo, Explorer, IDE… |
| **Double-click** the orb or pill | Expands into full **Dynamic Island** (double-click again to collapse) |
| **Drag to the top screen edge** | Morphs into the **Top Pill** (glides flush onto the ceiling meniscus on release) |
| **Drag into bottom-left / bottom-right corner** | Tucks into a passive **quarter-circle corner bubble** to stay out of the way; drag out to restore |
| **Scroll mouse wheel** on the orb / pill | Adjusts master system volume (`±4%` per notch) + shows `1.8s` Volume HUD |
| **Scroll mouse wheel** inside File Shelf (> 5 items) | Scrolls through held files |
| **Drag the curved bottom-right inner shadow** (Expanded Island) | Resizes the Dynamic Island cleanly (auto-saves size & position) |
| **Right-click** bot or System Tray icon | Hide/Show bot, Expand/Collapse, Toggle **Ghost Mode**, Reset Position, or Quit |

---

## 🔍 Full Transparency: What It Touches on Windows

100% transparent — here is everything `the-helper` interacts with on your system:

| Feature | Windows API Used | Impact on Your System |
| :--- | :--- | :--- |
| **Media reading & controls** | `WinRT SMTC` (`GlobalSystemMediaTransportControls`) | Reads active media title, artist, artwork, and timeline, and sends Play/Pause/Prev/Next/Seek commands. **Never** touches, resizes, or steals focus from your browser tabs or windows. |
| **Volume & audio waves** | `Win32 WASAPI` (`IAudioEndpointVolume`, `IAudioMeterInformation`, `IPropertyStore`) | Reads master volume, mute state, output device name, and live peak amplitude for the visualizer; updates master volume only when you scroll or drag the slider. |
| **File Shelf drag-and-drop** | `Win32 OLE` (`RegisterDragDrop`, `DoDragDrop`, `FileGroupDescriptorW`), `URLDownloadToFileW` | Local files stay **reference-only** (never copied/deleted). Virtual attachments, dragged images, and dropped URLs are cached safely under `%LOCALAPPDATA%\the-helper\downloads\` so target apps receive real local files on drag-out. |
| **Clipboard Hub & OCR / Region Capture** | `AddClipboardFormatListener`, `Win32 BitBlt` (`CAPTUREBLT`), `WinRT Windows.Media.Ocr` | Listens locally to clipboard text/DIB updates when active, runs offline OCR via installed Windows OCR language packs, and stores captured `.bmp` snippets under `%LOCALAPPDATA%\the-helper\captures\`. |
| **Ghost Mode (Capture Protection)** | `Win32 SetWindowDisplayAffinity` (`WDA_EXCLUDEFROMCAPTURE` / `WDA_NONE`) | Enabled by default so the overlay stays 100% visible on your monitor while completely invisible to screenshots, OBS, screen shares, and virtual cameras. |
| **Clock & battery** | `GetLocalTime`, `GetSystemPowerStatus` | Polls local clock and battery percentage/charging status once per second. |
| **Local storage** | `%LOCALAPPDATA%\the-helper\` (`config.json`, `shelf.json`, `clipboard_*.json`) | Stores window coordinates, dimensions, Ghost Mode preference, shelf paths, and clipboard history only. **Zero Registry edits**, **zero background services**, MSIX clean-uninstall compatible. |
| **Network & telemetry** | **None** | **0 Internet connections**, **0 telemetry**, **0 data collection**. Works 100% offline. |

---

## 📊 Measured Benchmarks

Measured on **Windows 11 x64** (`target\release\the-helper.exe`, size-optimized release profile `opt-level = "s"`, `lto = true`, `strip = true`):

| Metric | Measured Result | Notes |
| :--- | :--- | :--- |
| **`.exe` binary size** | **484.0 KB** (`495,616` bytes) | Single standalone native executable, zero external runtime required |
| **`.msix` installer size** | **270.9 KB** (`277,457` bytes) | Includes executable + Microsoft Store PNG icon set |
| **Private Memory (RAM)** | **~36.8 MB** | Dedicated process memory while visible and animating |
| **Working Set (incl. Windows GPU DLLs)** | **~58.5 MB** | Includes shared `Direct3D 11` / `Direct2D` / `DirectComposition` system DLLs |
| **Threads** | **5 threads** | UI STA + GPU renderer, SMTC monitor, WASAPI/System monitor |
| **Active CPU usage** | **~0.34%** | 5-second average on a 12-logical-core CPU while visible & animating |
| **Idle CPU when hidden (`Hide Bot`)** | **0%** | Pauses render loop (`INFINITE` wait) + calls `IDXGIDevice3::Trim()` to trim VRAM |
| **Automated verification** | **25/25 unit tests** + `--self-test` | Covers domain physics/placement, reducer state machine, async downloads, OCR/Clipboard Hub, UI views, Win32/D2D/DComp & OLE DragDrop |

> *Comparison: typical Electron-based desktop widgets consume 150–350 MB RAM and tens of MBs on disk. Writing in pure Rust directly against Windows GPU APIs keeps The Helper at ~1/10th the memory footprint with instant startup.*

---

## 🚀 Install & Build from Source

### Option 1: Prebuilt Binary or MSIX
- Install the packaged `the-helper_0.1.0.0_x64.msix` (or build from source below), or run `the-helper.exe` directly.

### Option 2: Build from Source (Windows + Rust Toolchain)
```powershell
git clone https://github.com/ecotelVudtm/the-helper.git
cd the-helper

# Run all workspace unit tests & Clippy lints
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

# Build optimized release binary
cargo build --release -p the-helper

# Verify Win32 + DirectComposition + Direct2D + OLE DragDrop pipeline
.\target\release\the-helper.exe --self-test

# Package as Microsoft Store MSIX (requires Windows SDK MakeAppx)
.\packaging\msix\build-msix.ps1
```

---

<details>
<summary><b>🛠️ Technical Architecture (for developers reading or extending the codebase)</b></summary>

The project enforces **Clean Architecture** across a 6-crate Cargo Workspace with strict inward dependencies (`app` → `infrastructure` / `ui-components` / `application` → `ui-core` → `domain`):

| Crate | Layer | Safety | Responsibility |
| :--- | :--- | :--- | :--- |
| `crates/domain` | Domain | 0 deps, 0 `unsafe` | Multi-monitor geometry, corner/top-dock hysteresis, second-order spring & water physics, artwork color extraction, `FileShelf` models |
| `crates/application` | Application | 0 `unsafe` | `AppState`, trait ports, pure state reducer handling animations, SMTC, WASAPI, Ghost Mode, and file shelf drags |
| `crates/ui-core` | UI Core | 0 `unsafe` | Design tokens, `RenderCanvas` + `MockCanvas`, Base Lv0 primitives (`DropletShape`, `MarqueeText`, `Stack`, `Interactive`…) |
| `crates/ui-components` | UI Components | 0 `unsafe` | Strict hierarchy: `Lv1 Atoms` (`BotEyes`, `CountBubble`, `ShelfFileRow`, `ClipboardTextRow`, `ClipboardImageRow`, `ProgressSlider`) → `Lv2 Molecules` (`TopPillBar`, `IslandMediaDeck`) → `Lv3 Views` (`DropletBotView`, `TopPillView`, `ExpandedIslandView`, `FileShelfView`, `RegionLensView`) |
| `crates/infrastructure` | Infrastructure | Win32 / GPU | `Direct3D 11`, `Direct2D`, `DirectWrite`, `DirectComposition`, `IDropTarget` / `DoDragDrop`, `ClipboardMonitor`, `LensWorker` (`BitBlt` + `Windows.Media.Ocr`), `SetWindowDisplayAffinity`, WinRT SMTC, WASAPI, Tray, JSON Store |
| `crates/app` | Composition Root | Entrypoint | Wires adapters and runs the `MsgWaitForMultipleObjectsEx` event loop |

</details>

---

## 📜 License & Attribution

Released under the **GNU General Public License v3.0 (GPL-3.0)** — see [LICENSE](./LICENSE) for full terms.

### ⚠️ Note on Cloning, Forking, or Adapting
Under **GNU GPL-3.0**, you are free to inspect, study, modify, and redistribute this software, provided that any redistributed binary or derivative work **is also licensed under GNU GPL-3.0**, includes its **full corresponding source code**, preserves all copyright notices, and gives clear attribution to the original author:

```text
Original Author: Đặng Thái Minh Vũ (@ecotelVudtm)
Original Repository: https://github.com/ecotelVudtm/the-helper
License: GNU GPL-3.0
```

Thank you for respecting the work behind this project! 💧
