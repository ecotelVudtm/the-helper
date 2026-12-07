use helper_domain::geometry::{Point, Rect, Size};

use crate::canvas::RenderCanvas;
use crate::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};

/// Base Lv0 interaction wrapper tracking hover/press and emitting actions on click or press.
pub struct Interactive<C, A: Clone> {
    pub child: C,
    pub on_click: Option<A>,
    pub on_press: Option<Box<dyn Fn(Point) -> A>>,
    pub hovered: bool,
    pub pressed: bool,
}

impl<C, A: Clone> Interactive<C, A> {
    pub fn new(child: C) -> Self {
        Self {
            child,
            on_click: None,
            on_press: None,
            hovered: false,
            pressed: false,
        }
    }

    pub fn with_on_click(mut self, action: A) -> Self {
        self.on_click = Some(action);
        self
    }

    pub fn with_on_press<F: Fn(Point) -> A + 'static>(mut self, f: F) -> Self {
        self.on_press = Some(Box::new(f));
        self
    }
}

impl<C: Component, A: Clone> Component for Interactive<C, A> {
    type Action = A;

    fn measure(&self, constraints: Constraints, canvas: &dyn RenderCanvas) -> Size {
        self.child.measure(constraints, canvas)
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        self.child.paint(bounds, canvas, ctx);
    }

    fn on_event(
        &mut self,
        bounds: Rect,
        event: &UiEvent,
        ctx: &mut EventCtx<Self::Action>,
    ) -> bool {
        match *event {
            UiEvent::PointerMove(pt) => {
                self.hovered = bounds.contains(pt);
                false
            }
            UiEvent::PointerLeave => {
                self.hovered = false;
                self.pressed = false;
                false
            }
            UiEvent::PointerDown(pt) => {
                if bounds.contains(pt) {
                    self.pressed = true;
                    if let Some(f) = &self.on_press {
                        ctx.emit(f(pt));
                        return true;
                    }
                    return self.on_click.is_some();
                }
                false
            }
            UiEvent::PointerUp(pt) => {
                let was_pressed = self.pressed;
                self.pressed = false;
                if was_pressed && bounds.contains(pt) {
                    if let Some(action) = &self.on_click {
                        ctx.emit(action.clone());
                        return true;
                    }
                }
                false
            }
            UiEvent::DoubleClick(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::Spacer;

    #[test]
    fn interactive_emits_click_only_inside_bounds() {
        let mut btn = Interactive::new(Spacer::new(24.0, 24.0)).with_on_click(42u8);
        let bounds = Rect::new(10.0, 10.0, 24.0, 24.0);
        let mut ctx = EventCtx::default();

        assert!(!btn.on_event(bounds, &UiEvent::PointerDown(Point::new(2.0, 2.0)), &mut ctx));
        assert!(ctx.actions.is_empty());

        assert!(btn.on_event(bounds, &UiEvent::PointerDown(Point::new(20.0, 20.0)), &mut ctx));
        assert!(btn.on_event(bounds, &UiEvent::PointerUp(Point::new(20.0, 20.0)), &mut ctx));
        assert_eq!(ctx.actions, vec![42u8]);
    }
}
