use helper_domain::geometry::{Rect, Size};

use crate::canvas::RenderCanvas;
use crate::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

/// Base Lv0 fixed-size or flexible spacer.
#[derive(Debug, Clone, Copy)]
pub struct Spacer {
    pub size: Size,
}

impl Spacer {
    pub const fn new(width: f32, height: f32) -> Self {
        Self {
            size: Size::new(width, height),
        }
    }
}

impl Component for Spacer {
    type Action = ();

    fn measure(&self, _constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        self.size
    }

    fn paint(&self, _bounds: Rect, _canvas: &mut dyn RenderCanvas, _ctx: &PaintCtx) {}
}

/// Base Lv0 padded single-child container.
pub struct BoxContainer<C> {
    pub padding_x: f32,
    pub padding_y: f32,
    pub child: C,
}

impl<C> BoxContainer<C> {
    pub fn new(padding_x: f32, padding_y: f32, child: C) -> Self {
        Self {
            padding_x,
            padding_y,
            child,
        }
    }

    fn inner_rect(&self, bounds: Rect) -> Rect {
        bounds.inset(self.padding_x, self.padding_y)
    }
}

impl<C: Component> Component for BoxContainer<C> {
    type Action = C::Action;

    fn measure(&self, constraints: Constraints, canvas: &dyn RenderCanvas) -> Size {
        let inner_max = Size::new(
            (constraints.max.width - self.padding_x * 2.0).max(0.0),
            (constraints.max.height - self.padding_y * 2.0).max(0.0),
        );
        let child_size = self
            .child
            .measure(Constraints::loose(inner_max), canvas);
        Size::new(
            child_size.width + self.padding_x * 2.0,
            child_size.height + self.padding_y * 2.0,
        )
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        self.child.paint(self.inner_rect(bounds), canvas, ctx);
    }

    fn on_event(
        &mut self,
        bounds: Rect,
        event: &UiEvent,
        ctx: &mut EventCtx<Self::Action>,
    ) -> bool {
        self.child.on_event(self.inner_rect(bounds), event, ctx)
    }
}

/// Base Lv0 linear layout container (`Row` or `Column`).
pub struct Stack<A> {
    pub axis: Axis,
    pub gap: f32,
    pub children: Vec<(Box<dyn Component<Action = A>>, Option<f32>)>,
}

impl<A> Stack<A> {
    pub fn row(gap: f32) -> Self {
        Self {
            axis: Axis::Horizontal,
            gap,
            children: Vec::new(),
        }
    }

    pub fn column(gap: f32) -> Self {
        Self {
            axis: Axis::Vertical,
            gap,
            children: Vec::new(),
        }
    }

    pub fn push_fixed<C: Component<Action = A> + 'static>(mut self, child: C, fixed: f32) -> Self {
        self.children.push((Box::new(child), Some(fixed)));
        self
    }

    pub fn push_flex<C: Component<Action = A> + 'static>(mut self, child: C) -> Self {
        self.children.push((Box::new(child), None));
        self
    }

    pub fn layout_rects(&self, bounds: Rect) -> Vec<Rect> {
        let n = self.children.len();
        if n == 0 {
            return Vec::new();
        }
        let total_gap = self.gap * (n.saturating_sub(1) as f32);
        let total_main = match self.axis {
            Axis::Horizontal => (bounds.width - total_gap).max(0.0),
            Axis::Vertical => (bounds.height - total_gap).max(0.0),
        };

        let mut fixed_sum = 0.0_f32;
        let mut flex_count = 0usize;
        for (_, fixed) in &self.children {
            match fixed {
                Some(v) => fixed_sum += *v,
                None => flex_count += 1,
            }
        }
        let flex_each = if flex_count > 0 {
            ((total_main - fixed_sum).max(0.0)) / flex_count as f32
        } else {
            0.0
        };

        let mut cursor = match self.axis {
            Axis::Horizontal => bounds.x,
            Axis::Vertical => bounds.y,
        };
        let mut rects = Vec::with_capacity(n);
        for (_, fixed) in &self.children {
            let extent = fixed.unwrap_or(flex_each);
            let rect = match self.axis {
                Axis::Horizontal => Rect::new(cursor, bounds.y, extent, bounds.height),
                Axis::Vertical => Rect::new(bounds.x, cursor, bounds.width, extent),
            };
            rects.push(rect);
            cursor += extent + self.gap;
        }
        rects
    }
}

impl<A> Component for Stack<A> {
    type Action = A;

    fn measure(&self, constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        constraints.max
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        let rects = self.layout_rects(bounds);
        for ((child, _), rect) in self.children.iter().zip(rects.into_iter()) {
            child.paint(rect, canvas, ctx);
        }
    }

    fn on_event(
        &mut self,
        bounds: Rect,
        event: &UiEvent,
        ctx: &mut EventCtx<Self::Action>,
    ) -> bool {
        let rects = self.layout_rects(bounds);
        for ((child, _), rect) in self.children.iter_mut().zip(rects.into_iter()) {
            if child.on_event(rect, event, ctx) {
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::Spacer;

    #[test]
    fn stack_row_distributes_fixed_and_flex_rects() {
        let stack: Stack<()> = Stack::row(8.0)
            .push_flex(Spacer::new(0.0, 0.0))
            .push_fixed(Spacer::new(28.0, 28.0), 28.0)
            .push_fixed(Spacer::new(28.0, 28.0), 28.0);
        let rects = stack.layout_rects(Rect::new(0.0, 0.0, 200.0, 32.0));
        assert_eq!(rects.len(), 3);
        // Remaining flex = 200 - 16(gaps) - 56(fixed) = 128
        assert!((rects[0].width - 128.0).abs() < 0.01);
        assert!((rects[1].x - 136.0).abs() < 0.01);
        assert!((rects[2].x - 172.0).abs() < 0.01);
    }
}
