use helper_domain::geometry::{Rect, Size};

use crate::canvas::{IconId, RenderCanvas};
use crate::component::{Component, Constraints, PaintCtx};
use crate::tokens::Color;

/// Base Lv0 vector icon component.
#[derive(Debug, Clone, Copy)]
pub struct Icon {
    pub id: IconId,
    pub color: Color,
    pub size: f32,
}

impl Icon {
    pub const fn new(id: IconId, color: Color, size: f32) -> Self {
        Self { id, color, size }
    }
}

impl Component for Icon {
    type Action = ();

    fn measure(&self, _constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        Size::new(self.size, self.size)
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, _ctx: &PaintCtx) {
        let icon_rect = Rect::new(
            bounds.x + (bounds.width - self.size) * 0.5,
            bounds.y + (bounds.height - self.size) * 0.5,
            self.size,
            self.size,
        );
        canvas.draw_icon(icon_rect, self.id, self.color);
    }
}
