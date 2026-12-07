use crate::geometry::{Size, VirtualPoint};

/// Liquid Glass visual preset for the bot shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlassPreset {
    Liquid,
    Crystal,
    Frosted,
}

/// Persistent user configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct AppConfig {
    pub position: Option<VirtualPoint>,
    pub island_size: Size,
    pub pill_size: Size,
    pub droplet_size: f32,
    pub glass_preset: GlassPreset,
    pub glass_opacity: f32,
    /// Reserved for Phase 2 C:\ capture vault directory override.
    pub vault_dir: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            position: None,
            island_size: Size::new(408.0, 224.0),
            pill_size: Size::new(388.0, 68.0),
            droplet_size: 112.0,
            glass_preset: GlassPreset::Liquid,
            glass_opacity: 0.88,
            vault_dir: None,
        }
    }
}
