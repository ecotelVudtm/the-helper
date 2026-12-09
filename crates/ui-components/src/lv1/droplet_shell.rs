use helper_domain::geometry::{Rect, Size};
use helper_domain::physics::WaterBodyPhysics;
use helper_ui_core::base::DropletShape;
use helper_ui_core::canvas::MembraneMedia;
use helper_ui_core::component::{Component, Constraints, PaintCtx};
use helper_ui_core::tokens::GlassMaterial;
use helper_ui_core::RenderCanvas;

/// Lv1 Atom: Liquid Glass round water orb / top pill / frameless video membrane built on Base `DropletShape`.
#[derive(Debug, Clone)]
pub struct DropletShell {
    pub shape: DropletShape,
}

impl DropletShell {
    pub fn new(
        screen_morph: f32,
        pill_morph: f32,
        physics: &WaterBodyPhysics,
        material: GlassMaterial,
    ) -> Self {
        Self {
            shape: DropletShape::new(
                screen_morph,
                pill_morph,
                physics.lean,
                physics.slosh_energy,
                physics.wave_phase,
                material,
            ),
        }
    }

    pub fn with_media(mut self, media: MembraneMedia, media_alpha: f32) -> Self {
        self.shape = self.shape.with_media(media, media_alpha);
        self
    }

    pub fn with_ceiling_stick(mut self, stick: f32) -> Self {
        self.shape = self.shape.with_ceiling_stick(stick);
        self
    }

    pub fn with_corner_stick(mut self, stick: f32, side: f32) -> Self {
        self.shape = self.shape.with_corner_stick(stick, side);
        self
    }
}

impl Component for DropletShell {
    type Action = ();

    fn measure(&self, constraints: Constraints, canvas: &dyn RenderCanvas) -> Size {
        self.shape.measure(constraints, canvas)
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        self.shape.paint(bounds, canvas, ctx);
    }
}
