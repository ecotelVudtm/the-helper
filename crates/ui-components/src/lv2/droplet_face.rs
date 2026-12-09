use helper_domain::bot::DropletEmotion;
use helper_domain::geometry::{Rect, Size};
use helper_domain::physics::WaterBodyPhysics;
use helper_ui_core::component::{Component, Constraints, PaintCtx};
use helper_ui_core::tokens::GlassMaterial;
use helper_ui_core::RenderCanvas;

use crate::lv1::{BotEyes, DropletShell};

/// Lv2 Molecule: Composes `DropletShell` + `BotEyes` (ONLY 2 big eyes, smooth continuous tracking).
#[derive(Debug, Clone)]
pub struct DropletFace {
    pub shell: DropletShell,
    pub eyes: BotEyes,
}

impl DropletFace {
    pub fn new(
        screen_morph: f32,
        pill_morph: f32,
        physics: &WaterBodyPhysics,
        material: GlassMaterial,
        _emotion: DropletEmotion,
    ) -> Self {
        Self {
            shell: DropletShell::new(screen_morph, pill_morph, physics, material),
            eyes: BotEyes::new(screen_morph, pill_morph, physics),
        }
    }

    pub fn with_ceiling_stick(mut self, stick: f32) -> Self {
        self.shell = self.shell.with_ceiling_stick(stick);
        self
    }

    pub fn with_corner_stick(mut self, stick: f32, side: f32) -> Self {
        self.shell = self.shell.with_corner_stick(stick, side);
        self.eyes = self.eyes.with_corner_stick(stick, side);
        self
    }
}

impl Component for DropletFace {
    type Action = ();

    fn measure(&self, constraints: Constraints, canvas: &dyn RenderCanvas) -> Size {
        self.shell.measure(constraints, canvas)
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        self.shell.paint(bounds, canvas, ctx);
        self.eyes.paint(bounds, canvas, ctx);
    }
}
