# The Helper 💧

> **Giọt nước Dynamic Island & Khay giữ tệp kéo-thả cho Windows 10/11 — viết hoàn toàn bằng Rust thuần (~394 KB).**  
> Không Electron, không WebView2, không Chromium nhúng. Chỉ 1 file `.exe` duy nhất chạy thẳng trên GPU Windows.

[![Language](https://img.shields.io/badge/Rust-Pure%20Native-orange.svg)](#)
[![Platform](https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-0078D6.svg)](#)
[![License](https://img.shields.io/badge/License-MIT%20%2B%20Credit-2ea44f.svg)](#gi%E1%BA%A5y-ph%C3%A9p--y%C3%AAu-c%E1%BA%A7u-ghi-ngu%E1%BB%93n-license--credit)

---

## ✨ Bạn làm được gì với The Helper?

Thay vì phải vừa giữ chuột kéo file rồi bấm `Alt+Tab` chuyển qua lại giữa các cửa sổ, hay đang code lại phải chuyển tab để bấm qua bài nhạc — **The Helper** nổi nhẹ như một giọt nước trên màn hình, luôn sẵn sàng ngay dưới con trỏ của bạn:

1. **🎵 Điều khiển nhạc & YouTube chạy ngầm (Dynamic Island):**
   - Tự bắt bài đang phát từ **YouTube (Chrome/Edge/Firefox/Brave/Cốc Cốc), Spotify, VLC, Media Player…** mà **không cần bấm vào tab đó**.
   - Hiện ảnh bìa, tên bài tự cuộn mượt, nút **Prev / Play-Pause / Next**, **thanh tua nhạc trực tiếp**, đồng hồ, phần trăm pin, và cột sóng nhạc nhảy theo âm lượng thật.
   - **Tự đổi màu theo bài nhạc:** Màu giọt nước, thanh viên thuốc và thanh điều khiển tự đổi êm sang gam màu chủ đạo của ảnh bìa bài hát đang phát.
2. **📁 Giữ tạm & kéo-thả tài liệu giữa mọi ứng dụng (File Shelf):**
   - Kéo bất kỳ tệp hay thư mục nào thả thẳng lên giọt nước → giọt nước **phình to lên**, mở danh sách giữ hộ và hiện một **bong bóng số đếm** nhỏ ở góc trên phải.
   - Mở sẵn Gmail, Zalo, Discord, Google Drive, Explorer hoặc VS Code → bấm mở khay và **kéo thẳng tài liệu ra thả vào nơi cần gửi**.
3. **💧 Chuyển động lỏng & dính trần mượt mà:**
   - Hai mắt liếc theo chuột liên tục không giật, chớp mắt tự nhiên, kéo qua lại có độ nghiêng và gợn sóng nước.
   - Kéo sát mép trên màn hình sẽ biến thành **thanh viên thuốc bám dính trần** với hai vai loe tự nhiên; kéo xuống dưới lại thu tròn về giọt nước ngay dưới tay bạn.

---

## 🎮 Hướng dẫn thao tác nhanh

| Thao tác | Kết quả |
| :--- | :--- |
| **Kéo thả tệp / thư mục vào giọt nước** | Giọt nước phình to đón tệp, thả tay tự mở danh sách giữ tạm & hiện bong bóng số góc trên phải |
| **Click 1 lần** vào giọt nước / khoảng trống thanh viên thuốc | Mở hoặc đóng **Khay giữ tài liệu** (`FileShelf`) |
| **Giữ & kéo 1 dòng tệp** ra ngoài khỏi khay | Kéo thả thẳng tài liệu đó sang Chrome, Zalo, Gmail, Explorer, IDE… |
| **Double-click** vào giọt nước / thanh viên thuốc | Bung rộng **Dynamic Island** (hoặc double-click lần nữa để thu gọn) |
| **Kéo lên sát mép trên màn hình** | Biến thành thanh **viên thuốc dính trần** (khi thả gần trần sẽ lướt êm lên bám sát mép trên) |
| **Cuộn con lăn chuột** trên giọt nước / viên thuốc | Chỉnh âm lượng hệ thống (`±4%` mỗi nấc) + hiện thanh Volume HUD trong `1.8s` |
| **Cuộn con lăn chuột** trong Khay tài liệu (> 5 tệp) | Cuộn xem thêm các tệp đang giữ |
| **Kéo góc cong dưới phải** (khi bung Dynamic Island) | Đổi kích thước khung (tự lưu lại vị trí & cỡ cho lần sau) |
| **Click chuột phải** (hoặc biểu tượng System Tray) | Ẩn/hiện bot, thu gọn/mở rộng, đưa về vị trí mặc định hoặc thoát |

---

## 🔍 App chạm vào gì trên Windows & ảnh hưởng thế nào?

Minh bạch 100% — dưới đây là mọi thứ `the-helper` tương tác trên máy bạn:

| Thành phần | Windows API sử dụng | Tác động lên máy của bạn |
| :--- | :--- | :--- |
| **Đọc & điều khiển nhạc** | `WinRT SMTC` (`GlobalSystemMediaTransportControls`) | Chỉ đọc tiêu đề, nghệ sĩ, ảnh bìa, timeline đang phát và gửi lệnh Play/Pause/Prev/Next/Seek. **Không bao giờ** đụng vào cửa sổ, tab hay thu nhỏ trình duyệt của bạn. |
| **Âm lượng & sóng nhạc** | `Win32 WASAPI` (`IAudioEndpointVolume`, `IAudioMeterInformation`, `IPropertyStore`) | Đọc mức âm lượng, trạng thái tắt tiếng, tên loa/tai nghe và biên độ âm thanh thời gian thực để vẽ cột sóng; chỉnh âm lượng khi bạn lăn chuột hoặc kéo thanh slider. |
| **Giữ & kéo-thả tệp** | `Win32 OLE` (`RegisterDragDrop`, `DoDragDrop`, `DROPEFFECT_COPY \| DROPEFFECT_LINK`) | **Không sao chép hay di chuyển vật lý** tệp gốc của bạn. Khay chỉ lưu **đường dẫn tham chiếu** tới tệp. Bấm xóa (`×`) hoặc thùng rác chỉ bỏ khỏi danh sách tạm, **tệp gốc trên ổ cứng hoàn toàn nguyên vẹn**. |
| **Giờ & Pin** | `GetLocalTime`, `GetSystemPowerStatus` | Đọc giờ máy và % pin / trạng thái sạc mỗi 1 giây. |
| **Dữ liệu lưu trên đĩa** | `%LOCALAPPDATA%\the-helper\config.json` & `shelf.json` | Chỉ lưu vị trí, kích thước cửa sổ và danh sách đường dẫn tệp đang giữ. **Không ghi Registry**, **không chạy dịch vụ nền**, tương thích sạch sẽ với Microsoft Store MSIX. |
| **Mạng & Theo dõi** | **Không có** | **0 kết nối Internet**, **0 telemetry**, **0 thu thập dữ liệu**. Hoạt động offline hoàn toàn. |

---

## 📊 Đo đạc thực tế

Đo trực tiếp trên **Windows 11 x64** (`target\release\the-helper.exe`, profile tối ưu dung lượng `opt-level = "s"`, `lto = true`, `strip = true`):

| Chỉ số | Kết quả đo thực tế | Ghi chú |
| :--- | :--- | :--- |
| **Dung lượng file `.exe`** | **394.5 KB** (`403,968` bytes) | Chạy độc lập 1 file, không cần runtime cài thêm |
| **Gói cài đặt `.msix`** | **226.8 KB** (`232,289` bytes) | Đã bao gồm exe + bộ icon PNG chuẩn Microsoft Store |
| **RAM sử dụng riêng (Private)** | **~36.8 MB** | Bộ nhớ riêng của tiến trình khi đang hiển thị trên desktop |
| **Working Set (gồm DLL GPU Windows)** | **~58.5 MB** | Bao gồm các DLL đồ họa dùng chung `Direct3D 11` / `Direct2D` / `DirectComposition` |
| **Số luồng (Threads)** | **5 luồng** | UI STA + GPU renderer, SMTC monitor, WASAPI/System monitor |
| **CPU khi đang hiển thị & có chuyển động** | **~0.34%** | Đo trung bình 5 giây trên CPU 12 luồng logic |
| **CPU khi ẩn (`Hide Bot` ở Tray)** | **0%** | Dừng render (`INFINITE` wait) + gọi `IDXGIDevice3::Trim()` giải phóng VRAM |
| **Kiểm thử tự động** | **21/21 unit tests** + `--self-test` | Đã kiểm tra qua cả pipeline Win32, Direct2D, DirectComposition và OLE `RegisterDragDrop` |

> *So sánh nhanh: một app desktop phổ biến nền Electron thường chiếm 150–350 MB RAM và hàng chục MB dung lượng đĩa. Việc viết thuần Rust + Win32 GPU giúp The Helper gọn bằng ~1/10 bộ nhớ và mở lên gần như tức thì.*

---

## 🚀 Cài đặt & Tự Build

### Cách 1: Chạy trực tiếp hoặc cài MSIX
- Tải file đóng gói `the-helper_0.1.0.0_x64.msix` (hoặc build từ mã nguồn bên dưới) để cài chuẩn Windows 10/11, hoặc chạy thẳng `the-helper.exe`.

### Cách 2: Tự build từ mã nguồn (Windows + Rust toolchain)
```powershell
git clone https://github.com/ecotelVudtm/the-helper.git
cd the-helper

# Chạy toàn bộ unit test thuần Rust & kiểm tra Clippy
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

# Build bản release (tối ưu dung lượng & tốc độ)
cargo build --release -p the-helper

# Kiểm tra pipeline Win32 + DirectComposition + Direct2D + OLE DragDrop
.\target\release\the-helper.exe --self-test

# Đóng gói thành Microsoft Store MSIX (cần Windows SDK MakeAppx)
.\packaging\msix\build-msix.ps1
```

---

<details>
<summary><b>🛠️ Kiến trúc kỹ thuật (dành cho lập trình viên muốn đọc hoặc mở rộng code)</b></summary>

Dự án áp dụng **Clean Architecture** qua Cargo Workspace 6 crate, chiều phụ thuộc hướng vào lõi (`app` → `infrastructure` / `ui-components` / `application` → `ui-core` → `domain`):

| Crate | Tầng | Độ an toàn | Vai trò |
| :--- | :--- | :--- | :--- |
| `crates/domain` | Domain | 0 deps, 0 `unsafe` | Hình học đa màn hình, vật lý lò xo 2 bậc, trích xuất màu nhạc, model `FileShelf` |
| `crates/application` | Application | 0 `unsafe` | `AppState`, ports, reducer thuần xử lý chuyển động, SMTC, WASAPI, kéo-thả tệp |
| `crates/ui-core` | UI Core | 0 `unsafe` | Design tokens, trait `RenderCanvas` + `MockCanvas`, Base Lv0 (`DropletShape`, `MarqueeText`, `Stack`, `Interactive`…) |
| `crates/ui-components` | UI Components | 0 `unsafe` | Phân tầng chặt `Lv1 Atoms` (`BotEyes`, `CountBubble`, `ShelfFileRow`, `ProgressSlider`, `AudioVisualizer`) → `Lv2 Molecules` (`TopPillBar`, `IslandMediaDeck`, `IslandUtilityStrip`) → `Lv3 Views` (`DropletBotView`, `TopPillView`, `ExpandedIslandView`, `FileShelfView`) |
| `crates/infrastructure` | Infrastructure | Win32 / GPU | `Direct3D 11`, `Direct2D`, `DirectWrite`, `DirectComposition`, `IDropTarget` / `DoDragDrop`, WinRT SMTC, WASAPI, Tray, JSON Store |
| `crates/app` | Composition Root | Entrypoint | Kết nối các thành phần và chạy vòng lặp `MsgWaitForMultipleObjectsEx` |

</details>

---

## 📜 Giấy phép & Yêu cầu ghi nguồn (License & Credit)

Dự án được phát hành theo giấy phép **MIT License** — xem chi tiết trong file [LICENSE](./LICENSE).

### ⚠️ Lưu ý khi clone, fork hoặc sao chép lại
Bạn **hoàn toàn được phép** tải về, học hỏi, chỉnh sửa, đóng gói hoặc phát triển sản phẩm mới từ mã nguồn này theo điều khoản MIT. **Tuy nhiên**, nếu bạn **clone, fork, sao chép ý tưởng/mã nguồn hoặc làm lại dưới bất kỳ hình thức nào**, vui lòng **giữ lại thông báo bản quyền và ghi nguồn (Credit) cho tác giả** trong phần giới thiệu / `README.md` / mục *About* của dự án bạn:

```text
Tác giả gốc (Original Author): Đặng Thái Minh Vũ (@ecotelVudtm)
Kho lưu trữ gốc: https://github.com/ecotelVudtm/the-helper
```

Cảm ơn bạn đã tôn trọng công sức xây dựng dự án! 💧
