use std::fs;
use std::path::{Path, PathBuf};

use helper_application::ports::{ClipboardStorePort, ConfigStorePort, FileShelfStorePort};
use helper_domain::bot::{ClipboardImageItem, ClipboardTextItem, ShelfFileItem};
use helper_domain::config::{AppConfig, GlassPreset};
use helper_domain::geometry::{Size, VirtualPoint};
use serde::{Deserialize, Serialize};

fn default_island_width() -> f32 {
    420.0
}

fn default_island_height() -> f32 {
    168.0
}

fn default_ghost_mode() -> bool {
    true
}

#[derive(Debug, Serialize, Deserialize)]
struct ConfigDto {
    position_x: Option<i32>,
    position_y: Option<i32>,
    #[serde(alias = "video_width", default = "default_island_width")]
    island_width: f32,
    #[serde(alias = "video_height", default = "default_island_height")]
    island_height: f32,
    droplet_size: f32,
    glass_preset: String,
    glass_opacity: f32,
    #[serde(default = "default_ghost_mode")]
    ghost_mode: bool,
}

impl From<&AppConfig> for ConfigDto {
    fn from(cfg: &AppConfig) -> Self {
        Self {
            position_x: cfg.position.map(|p| p.x),
            position_y: cfg.position.map(|p| p.y),
            island_width: cfg.island_size.width,
            island_height: cfg.island_size.height,
            droplet_size: cfg.droplet_size,
            glass_preset: match cfg.glass_preset {
                GlassPreset::Liquid => "liquid".to_string(),
                GlassPreset::Crystal => "crystal".to_string(),
                GlassPreset::Frosted => "frosted".to_string(),
            },
            glass_opacity: cfg.glass_opacity,
            ghost_mode: cfg.ghost_mode,
        }
    }
}

impl From<ConfigDto> for AppConfig {
    fn from(dto: ConfigDto) -> Self {
        let position = match (dto.position_x, dto.position_y) {
            (Some(x), Some(y)) => Some(VirtualPoint::new(x, y)),
            _ => None,
        };
        let glass_preset = match dto.glass_preset.as_str() {
            "crystal" => GlassPreset::Crystal,
            "frosted" => GlassPreset::Frosted,
            _ => GlassPreset::Liquid,
        };
        let defaults = Self::default();
        Self {
            position,
            island_size: Size::new(
                dto.island_width.clamp(360.0, 560.0),
                dto.island_height.clamp(150.0, 280.0),
            ),
            pill_size: defaults.pill_size,
            lens_size: defaults.lens_size,
            droplet_size: dto.droplet_size.clamp(108.0, 140.0),
            corner_size: defaults.corner_size,
            glass_preset,
            glass_opacity: dto.glass_opacity.clamp(0.35, 1.0),
            ghost_mode: dto.ghost_mode,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct ShelfDto {
    items: Vec<ShelfItemDto>,
}

#[derive(Debug, Serialize, Deserialize)]
struct ShelfItemDto {
    path: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct ClipboardTextsDto {
    items: Vec<ClipboardTextDto>,
}

#[derive(Debug, Serialize, Deserialize)]
struct ClipboardTextDto {
    id: u64,
    text: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct ClipboardImagesDto {
    items: Vec<ClipboardImageDto>,
}

#[derive(Debug, Serialize, Deserialize)]
struct ClipboardImageDto {
    id: u64,
    path: String,
    width: u32,
    height: u32,
}

/// Persists `AppConfig`, held `FileShelf` items, and Clipboard Hub history in `%LOCALAPPDATA%\the-helper\`.
pub struct JsonConfigStore {
    dir: PathBuf,
    path: PathBuf,
    shelf_path: PathBuf,
    clip_texts_path: PathBuf,
    clip_images_path: PathBuf,
}

impl JsonConfigStore {
    pub fn new() -> Self {
        let base = std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("APPDATA"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let dir = base.join("the-helper");
        Self {
            path: dir.join("config.json"),
            shelf_path: dir.join("shelf.json"),
            clip_texts_path: dir.join("clipboard_text.json"),
            clip_images_path: dir.join("clipboard_images.json"),
            dir,
        }
    }
}

impl Default for JsonConfigStore {
    fn default() -> Self {
        Self::new()
    }
}

impl ConfigStorePort for JsonConfigStore {
    fn load(&self) -> AppConfig {
        let Ok(raw) = fs::read_to_string(&self.path) else {
            return AppConfig::default();
        };
        serde_json::from_str::<ConfigDto>(&raw)
            .map(AppConfig::from)
            .unwrap_or_default()
    }

    fn save(&self, config: &AppConfig) -> Result<(), String> {
        fs::create_dir_all(&self.dir).map_err(|e| format!("create config dir: {e}"))?;
        let dto = ConfigDto::from(config);
        let json = serde_json::to_string_pretty(&dto).map_err(|e| format!("serialize: {e}"))?;
        fs::write(&self.path, json).map_err(|e| format!("write config: {e}"))
    }
}

impl FileShelfStorePort for JsonConfigStore {
    fn load_shelf(&self) -> Vec<ShelfFileItem> {
        let Ok(raw) = fs::read_to_string(&self.shelf_path) else {
            return Vec::new();
        };
        let Ok(dto) = serde_json::from_str::<ShelfDto>(&raw) else {
            return Vec::new();
        };
        dto.items
            .into_iter()
            .filter_map(|item| build_shelf_item_from_path(&item.path))
            .collect()
    }

    fn save_shelf(&self, items: &[ShelfFileItem]) -> Result<(), String> {
        fs::create_dir_all(&self.dir).map_err(|e| format!("create shelf dir: {e}"))?;
        let dto = ShelfDto {
            items: items
                .iter()
                .map(|i| ShelfItemDto {
                    path: i.path.clone(),
                })
                .collect(),
        };
        let json = serde_json::to_string_pretty(&dto).map_err(|e| format!("serialize shelf: {e}"))?;
        fs::write(&self.shelf_path, json).map_err(|e| format!("write shelf: {e}"))
    }
}

impl ClipboardStorePort for JsonConfigStore {
    fn load_texts(&self) -> Vec<ClipboardTextItem> {
        let Ok(raw) = fs::read_to_string(&self.clip_texts_path) else {
            return Vec::new();
        };
        let Ok(dto) = serde_json::from_str::<ClipboardTextsDto>(&raw) else {
            return Vec::new();
        };
        dto.items
            .into_iter()
            .filter(|t| !t.text.trim().is_empty())
            .map(|t| ClipboardTextItem::new(t.id, t.text))
            .collect()
    }

    fn save_texts(&self, items: &[ClipboardTextItem]) -> Result<(), String> {
        fs::create_dir_all(&self.dir).map_err(|e| format!("create clip dir: {e}"))?;
        let dto = ClipboardTextsDto {
            items: items
                .iter()
                .map(|i| ClipboardTextDto {
                    id: i.id,
                    text: i.text.clone(),
                })
                .collect(),
        };
        let json = serde_json::to_string_pretty(&dto).map_err(|e| format!("serialize texts: {e}"))?;
        fs::write(&self.clip_texts_path, json).map_err(|e| format!("write texts: {e}"))
    }

    fn load_images(&self) -> Vec<ClipboardImageItem> {
        let Ok(raw) = fs::read_to_string(&self.clip_images_path) else {
            return Vec::new();
        };
        let Ok(dto) = serde_json::from_str::<ClipboardImagesDto>(&raw) else {
            return Vec::new();
        };
        dto.items
            .into_iter()
            .filter_map(|i| {
                let p = Path::new(&i.path);
                let meta = fs::metadata(p).ok()?;
                if !meta.is_file() || meta.len() == 0 {
                    return None;
                }
                let file_name = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|s| s.to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| i.path.clone());
                Some(ClipboardImageItem {
                    id: i.id,
                    path: i.path,
                    file_name,
                    width: i.width,
                    height: i.height,
                    size_bytes: meta.len(),
                })
            })
            .collect()
    }

    fn save_images(&self, items: &[ClipboardImageItem]) -> Result<(), String> {
        fs::create_dir_all(&self.dir).map_err(|e| format!("create clip dir: {e}"))?;
        let dto = ClipboardImagesDto {
            items: items
                .iter()
                .map(|i| ClipboardImageDto {
                    id: i.id,
                    path: i.path.clone(),
                    width: i.width,
                    height: i.height,
                })
                .collect(),
        };
        let json =
            serde_json::to_string_pretty(&dto).map_err(|e| format!("serialize images: {e}"))?;
        fs::write(&self.clip_images_path, json).map_err(|e| format!("write images: {e}"))
    }
}

pub fn build_shelf_item_from_path(raw_path: &str) -> Option<ShelfFileItem> {
    let path = Path::new(raw_path);
    let meta = fs::metadata(path).ok()?;
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| raw_path.to_string());
    Some(ShelfFileItem {
        path: raw_path.to_string(),
        file_name,
        size_bytes: if meta.is_dir() { 0 } else { meta.len() },
        is_dir: meta.is_dir(),
        is_downloading: false,
    })
}
