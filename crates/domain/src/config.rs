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
    pub lens_size: Size,
    pub droplet_size: f32,
    pub corner_size: f32,
    pub glass_preset: GlassPreset,
    pub glass_opacity: f32,
    pub ghost_mode: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            position: None,
            island_size: Size::new(420.0, 168.0),
            pill_size: Size::new(416.0, 68.0),
            lens_size: Size::new(340.0, 170.0),
            droplet_size: 112.0,
            corner_size: 72.0,
            glass_preset: GlassPreset::Liquid,
            glass_opacity: 0.88,
            ghost_mode: true,
        }
    }
}
