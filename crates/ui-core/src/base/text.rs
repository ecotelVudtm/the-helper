use helper_domain::geometry::{Rect, Size};

use crate::canvas::RenderCanvas;
use crate::component::{Component, Constraints, PaintCtx};
use crate::tokens::TextStyle;

/// Base Lv0 text renderer component.
#[derive(Debug, Clone)]
pub struct Text {
    pub content: String,
    pub style: TextStyle,
}

impl Text {
    pub fn new(content: impl Into<String>, style: TextStyle) -> Self {
        Self {
            content: content.into(),
            style,
        }
    }
}

impl Component for Text {
    type Action = ();

    fn measure(&self, _constraints: Constraints, canvas: &dyn RenderCanvas) -> Size {
        canvas.measure_text(&self.content, &self.style)
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, _ctx: &PaintCtx) {
        canvas.draw_text(bounds, &self.content, &self.style);
    }
}
