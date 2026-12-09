/// Active visual mode of the assistant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotMode {
    Droplet,
    TopPill,
    ExpandedIsland,
    FileShelf,
    RegionLens,
}

/// Active tab inside the unified Clipboard & File Hub (`FileShelf`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShelfTab {
    #[default]
    Files,
    Text,
    Images,
}

/// Operating mode for the Google Lens-style resizable viewport overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LensKind {
    Ocr,
    Capture,
}

/// Copied or OCR-scanned text entry stored in the Clipboard Hub.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardTextItem {
    pub id: u64,
    pub text: String,
    pub preview: String,
}

impl ClipboardTextItem {
    pub fn new(id: u64, text: String) -> Self {
        let collapsed: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut chars = collapsed.chars();
        let preview: String = chars.by_ref().take(120).collect();
        let preview = if chars.next().is_some() {
            format!("{preview}...")
        } else {
            preview
        };
        Self { id, text, preview }
    }
}

/// Captured or clipboard image entry backed by a `.bmp` file on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardImageItem {
    pub id: u64,
    pub path: String,
    pub file_name: String,
    pub width: u32,
    pub height: u32,
    pub size_bytes: u64,
}

/// Spatial placement zone controlling whether the compact bot is a floating orb, a top-docked pill,
/// or a water bubble tucked into the bottom-left / bottom-right screen corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementZone {
    Floating,
    TopDock,
    BottomLeftCorner,
    BottomRightCorner,
}

impl PlacementZone {
    pub fn is_bottom_corner(self) -> bool {
        matches!(self, Self::BottomLeftCorner | Self::BottomRightCorner)
    }

    /// Returns `-1.0` for `BottomLeftCorner`, `+1.0` for `BottomRightCorner`, `0.0` otherwise.
    pub fn corner_side(self) -> f32 {
        match self {
            Self::BottomLeftCorner => -1.0,
            Self::BottomRightCorner => 1.0,
            Self::Floating | Self::TopDock => 0.0,
        }
    }
}

/// Expressive state of the water-orb mascot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropletEmotion {
    Idle,
    Hover,
    Dragging,
    PlayingMedia,
    HoldingFiles,
    DropHover,
}

/// Opaque OS window handle wrapper (safe across clean domain/application layers).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowHandle(pub isize);

/// A document or folder held temporarily inside the water-orb shelf for cross-app drag-and-drop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShelfFileItem {
    pub path: String,
    pub file_name: String,
    pub size_bytes: u64,
    pub is_dir: bool,
    pub is_downloading: bool,
}

/// Formats file size cleanly for display inside the shelf list.
pub fn format_file_size(bytes: u64, is_dir: bool) -> String {
    if is_dir {
        return "Thư mục".to_string();
    }
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// Dominant luminous theme tint extracted from the currently playing track's artwork (`0.0..=1.0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemeTint {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl Default for ThemeTint {
    fn default() -> Self {
        Self {
            r: 0.22,
            g: 0.74,
            b: 0.97,
        }
    }
}

impl ThemeTint {
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let f = t.clamp(0.0, 1.0);
        Self {
            r: self.r + (other.r - self.r) * f,
            g: self.g + (other.g - self.g) * f,
            b: self.b + (other.b - self.b) * f,
        }
    }

    pub fn distance_sq(self, other: Self) -> f32 {
        let dr = self.r - other.r;
        let dg = self.g - other.g;
        let db = self.b - other.b;
        dr * dr + dg * dg + db * db
    }
}

/// Extracts a clean, vibrant liquid theme tint from premultiplied `BGRA` artwork pixels.
pub fn extract_dominant_tint_bgra(bgra: &[u8], width: u32, height: u32) -> Option<ThemeTint> {
    if width == 0 || height == 0 {
        return None;
    }
    let expected = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
    if bgra.len() < expected {
        return None;
    }

    let step = (width.max(height) / 48).max(1) as usize;
    let mut sum_r = 0.0_f64;
    let mut sum_g = 0.0_f64;
    let mut sum_b = 0.0_f64;
    let mut weight_sum = 0.0_f64;

    let mut y = 0usize;
    while y < height as usize {
        let mut x = 0usize;
        while x < width as usize {
            let idx = (y * width as usize + x) * 4;
            let a = bgra[idx + 3] as f32 / 255.0;
            if a >= 0.3 {
                let r = ((bgra[idx + 2] as f32 / 255.0) / a).clamp(0.0, 1.0);
                let g = ((bgra[idx + 1] as f32 / 255.0) / a).clamp(0.0, 1.0);
                let b = ((bgra[idx] as f32 / 255.0) / a).clamp(0.0, 1.0);

                let max_c = r.max(g).max(b);
                let min_c = r.min(g).min(b);
                let lum = (max_c + min_c) * 0.5;
                if (0.08..=0.93).contains(&lum) {
                    let d = max_c - min_c;
                    let sat = if d <= 0.0001 {
                        0.0
                    } else {
                        d / (1.0 - (2.0 * lum - 1.0).abs()).max(0.05)
                    };
                    let mid_pref = (1.0 - (lum - 0.50).abs() * 1.5).max(0.08);
                    let w = (sat * sat * 2.5 + 0.06) * mid_pref;
                    sum_r += r as f64 * w as f64;
                    sum_g += g as f64 * w as f64;
                    sum_b += b as f64 * w as f64;
                    weight_sum += w as f64;
                }
            }
            x += step;
        }
        y += step;
    }

    if weight_sum <= 0.0001 {
        return None;
    }

    let mut r = (sum_r / weight_sum) as f32;
    let mut g = (sum_g / weight_sum) as f32;
    let mut b = (sum_b / weight_sum) as f32;

    let avg = (r + g + b) / 3.0;
    r = (avg + (r - avg) * 1.25).clamp(0.0, 1.0);
    g = (avg + (g - avg) * 1.25).clamp(0.0, 1.0);
    b = (avg + (b - avg) * 1.25).clamp(0.0, 1.0);

    let lum = 0.299 * r + 0.587 * g + 0.114 * b;
    if lum > 0.001 {
        let target_lum = lum.clamp(0.42, 0.68);
        let gain = target_lum / lum;
        r = (r * gain).clamp(0.05, 0.96);
        g = (g * gain).clamp(0.05, 0.96);
        b = (b * gain).clamp(0.05, 0.96);
    }

    Some(ThemeTint { r, g, b })
}

/// Rich media playback snapshot detected from OS media sessions (SMTC).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MediaPlaybackInfo {
    pub has_session: bool,
    pub is_playing: bool,
    pub title: String,
    pub artist: String,
    pub app_name: String,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub can_skip_prev: bool,
    pub can_skip_next: bool,
    pub theme_tint: Option<ThemeTint>,
}

/// Formats seconds as `M:SS` or `H:MM:SS`.
pub fn format_mm_ss(secs: f64) -> String {
    if !secs.is_finite() || secs <= 0.0 {
        return "0:00".to_string();
    }
    let total = secs.round() as u64;
    let hours = total / 3600;
    let mins = (total % 3600) / 60;
    let rem_secs = total % 60;
    if hours > 0 {
        format!("{hours}:{mins:02}:{rem_secs:02}")
    } else {
        format!("{mins}:{rem_secs:02}")
    }
}

/// Master system audio status from Win32 WASAPI.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioStatus {
    pub volume: f32,
    pub muted: bool,
    pub peak_level: f32,
    pub device_name: String,
}

impl Default for AudioStatus {
    fn default() -> Self {
        Self {
            volume: 0.5,
            muted: false,
            peak_level: 0.0,
            device_name: "Audio".to_string(),
        }
    }
}

/// Local clock and battery telemetry.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SystemStatus {
    pub hour: u8,
    pub minute: u8,
    pub battery_percent: Option<u8>,
    pub is_charging: bool,
}

impl SystemStatus {
    pub fn formatted_time(&self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_mm_ss_handles_edge_cases() {
        assert_eq!(format_mm_ss(-5.0), "0:00");
        assert_eq!(format_mm_ss(0.0), "0:00");
        assert_eq!(format_mm_ss(84.2), "1:24");
        assert_eq!(format_mm_ss(3661.0), "1:01:01");
    }

    #[test]
    fn format_file_size_handles_dirs_and_units() {
        assert_eq!(format_file_size(0, true), "Thư mục");
        assert_eq!(format_file_size(512, false), "512 B");
        assert_eq!(format_file_size(2048, false), "2 KB");
        assert_eq!(format_file_size(3 * 1024 * 1024, false), "3.0 MB");
    }

    #[test]
    fn extract_dominant_tint_prefers_vibrant_color_over_black_bars() {
        let w = 16u32;
        let h = 16u32;
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let idx = ((y * w + x) * 4) as usize;
                if !(4..12).contains(&y) {
                    bgra[idx] = 4;
                    bgra[idx + 1] = 4;
                    bgra[idx + 2] = 4;
                    bgra[idx + 3] = 255;
                } else {
                    bgra[idx] = 60;
                    bgra[idx + 1] = 45;
                    bgra[idx + 2] = 235;
                    bgra[idx + 3] = 255;
                }
            }
        }

        let tint = extract_dominant_tint_bgra(&bgra, w, h).expect("extracts tint");
        assert!(tint.r > tint.g && tint.r > tint.b);

        let empty = vec![0u8; (w * h * 4) as usize];
        assert!(extract_dominant_tint_bgra(&empty, w, h).is_none());

        let a = ThemeTint { r: 0.0, g: 0.2, b: 0.8 };
        let b = ThemeTint { r: 1.0, g: 0.6, b: 0.2 };
        let mid = a.lerp(b, 0.5);
        assert!((mid.r - 0.5).abs() < 0.001);
        assert!((mid.g - 0.4).abs() < 0.001);
        assert!((mid.b - 0.5).abs() < 0.001);

        let item = ClipboardTextItem::new(1, "  hello\n\tworld   clip  ".to_string());
        assert_eq!(item.preview, "hello world clip");
    }
}
