use helper_domain::geometry::{Point, Rect, Size};

use crate::canvas::{DropletParams, MembraneMedia, RenderCanvas};
use crate::component::{Component, Constraints, PaintCtx};
use crate::tokens::GlassMaterial;

/// Base Lv0 morphable Liquid Glass water orb / pill / frameless video membrane silhouette.
#[derive(Debug, Clone)]
pub struct DropletShape {
    pub screen_morph: f32,
    pub pill_morph: f32,
    pub ceiling_stick: f32,
    pub corner_stick: f32,
    pub corner_side: f32,
    pub lean: Point,
    pub slosh_energy: f32,
    pub wave_phase: f32,
    pub material: GlassMaterial,
    pub media: MembraneMedia,
    pub media_alpha: f32,
}

impl DropletShape {
    pub fn new(
        screen_morph: f32,
        pill_morph: f32,
        lean: Point,
        slosh_energy: f32,
        wave_phase: f32,
        material: GlassMaterial,
    ) -> Self {
        Self {
            screen_morph,
            pill_morph,
            ceiling_stick: 0.0,
            corner_stick: 0.0,
            corner_side: 0.0,
            lean,
            slosh_energy,
            wave_phase,
            material,
            media: MembraneMedia::None,
            media_alpha: 0.0,
        }
    }

    pub fn with_media(mut self, media: MembraneMedia, media_alpha: f32) -> Self {
        self.media = media;
        self.media_alpha = media_alpha;
        self
    }

    pub fn with_ceiling_stick(mut self, stick: f32) -> Self {
        self.ceiling_stick = stick.clamp(0.0, 1.0);
        self
    }

    pub fn with_corner_stick(mut self, stick: f32, side: f32) -> Self {
        self.corner_stick = stick.clamp(0.0, 1.0);
        self.corner_side = side.clamp(-1.0, 1.0);
        self
    }
}

impl Component for DropletShape {
    type Action = ();

    fn measure(&self, constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        constraints.max
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, _ctx: &PaintCtx) {
        canvas.draw_droplet_glass(&DropletParams {
            rect: bounds,
            screen_morph: self.screen_morph,
            pill_morph: self.pill_morph,
            ceiling_stick: self.ceiling_stick,
            corner_stick: self.corner_stick,
            corner_side: self.corner_side,
            lean: self.lean,
            slosh_energy: self.slosh_energy,
            wave_phase: self.wave_phase,
            material: self.material,
            media: self.media.clone(),
            media_alpha: self.media_alpha,
        });
    }
}
