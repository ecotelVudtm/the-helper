use std::fs;
use std::path::PathBuf;

use helper_application::ports::ConfigStorePort;
use helper_domain::config::{AppConfig, GlassPreset};
use helper_domain::geometry::{Size, VirtualPoint};
use serde::{Deserialize, Serialize};

fn default_island_width() -> f32 {
    408.0
}

fn default_island_height() -> f32 {
    224.0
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
    #[serde(default)]
    vault_dir: Option<String>,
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
            vault_dir: cfg.vault_dir.clone(),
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
                dto.island_width.clamp(340.0, 560.0),
                dto.island_height.clamp(195.0, 320.0),
            ),
            pill_size: defaults.pill_size,
            droplet_size: dto.droplet_size.clamp(108.0, 140.0),
            glass_preset,
            glass_opacity: dto.glass_opacity.clamp(0.35, 1.0),
            vault_dir: dto.vault_dir,
        }
    }
}

/// Persists `AppConfig` as JSON in `%LOCALAPPDATA%\the-helper\config.json` (MSIX & portable safe).
pub struct JsonConfigStore {
    path: PathBuf,
}

impl JsonConfigStore {
    pub fn new() -> Self {
        let base = std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("APPDATA"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            path: base.join("the-helper").join("config.json"),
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
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create config dir: {e}"))?;
        }
        let dto = ConfigDto::from(config);
        let json = serde_json::to_string_pretty(&dto).map_err(|e| format!("serialize: {e}"))?;
        fs::write(&self.path, json).map_err(|e| format!("write config: {e}"))
    }
}
