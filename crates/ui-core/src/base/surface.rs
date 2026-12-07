use helper_domain::geometry::{Rect, Size};

use crate::canvas::RenderCanvas;
use crate::component::{Component, Constraints, PaintCtx};
use crate::tokens::Color;

/// Base Lv0 rounded rectangle container with optional fill and stroke.
#[derive(Debug, Clone)]
pub struct Surface {
    pub background: Color,
    pub border: Option<(Color, f32)>,
    pub radius: f32,
}

impl Surface {
    pub const fn new(background: Color, radius: f32) -> Self {
        Self {
            background,
            border: None,
            radius,
        }
    }

    pub const fn with_border(mut self, color: Color, width: f32) -> Self {
        self.border = Some((color, width));
        self
    }
}

impl Component for Surface {
    type Action = ();

    fn measure(&self, constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        constraints.max
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, _ctx: &PaintCtx) {
        if self.background.a > 0.001 {
            canvas.fill_rounded_rect(bounds, self.radius, self.background);
        }
        if let Some((color, width)) = self.border {
            if color.a > 0.001 && width > 0.0 {
                canvas.stroke_rounded_rect(bounds, self.radius, width, color);
            }
        }
    }
}
