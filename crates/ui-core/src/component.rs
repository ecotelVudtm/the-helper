use helper_domain::geometry::{Point, Rect, Size};

use crate::canvas::RenderCanvas;

/// Layout constraints passed from parent to child components.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Constraints {
    pub min: Size,
    pub max: Size,
}

impl Constraints {
    pub fn tight(size: Size) -> Self {
        Self {
            min: size,
            max: size,
        }
    }

    pub fn loose(max: Size) -> Self {
        Self {
            min: Size::new(0.0, 0.0),
            max,
        }
    }
}

/// Pointer events routed down the component tree.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UiEvent {
    PointerMove(Point),
    PointerDown(Point),
    PointerUp(Point),
    PointerLeave,
    DoubleClick(Point),
}

/// Ambient render state passed down during `paint`.
#[derive(Debug, Clone, Copy)]
pub struct PaintCtx {
    pub time_secs: f32,
    pub hovered_point: Option<Point>,
}

/// Collects actions emitted by interactive components during event dispatch.
#[derive(Debug)]
pub struct EventCtx<A> {
    pub actions: Vec<A>,
}

impl<A> Default for EventCtx<A> {
    fn default() -> Self {
        Self {
            actions: Vec::new(),
        }
    }
}

impl<A> EventCtx<A> {
    pub fn emit(&mut self, action: A) {
        self.actions.push(action);
    }
}

/// Core UI component contract shared across Base (Lv0), Lv1, Lv2, and Lv3 layers.
pub trait Component {
    type Action;

    fn measure(&self, constraints: Constraints, canvas: &dyn RenderCanvas) -> Size;
    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx);
    fn on_event(
        &mut self,
        _bounds: Rect,
        _event: &UiEvent,
        _ctx: &mut EventCtx<Self::Action>,
    ) -> bool {
        false
    }
}
