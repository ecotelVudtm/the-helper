use helper_domain::geometry::{Rect, Size};

use crate::canvas::RenderCanvas;
use crate::component::{Component, Constraints, PaintCtx};
use crate::tokens::{TextAlign, TextStyle};

const PAUSE_SECS: f32 = 2.8;
const SPEED_DIP_PER_SEC: f32 = 36.0;
const LOOP_GAP: f32 = 48.0;

/// Computes horizontal scroll `(offset, cycle_travel)` for overflowing billboard text.
/// Returns `None` when the text already fits inside `viewport_width`.
pub fn compute_marquee_offset(
    time_secs: f32,
    text_width: f32,
    viewport_width: f32,
) -> Option<(f32, f32)> {
    if text_width <= viewport_width + 1.0 || viewport_width <= 4.0 {
        return None;
    }
    let travel = text_width + LOOP_GAP;
    let scroll_dur = travel / SPEED_DIP_PER_SEC;
    let cycle = PAUSE_SECS + scroll_dur;
    let t_in_cycle = time_secs.max(0.0) % cycle;

    if t_in_cycle < PAUSE_SECS {
        Some((0.0, travel))
    } else {
        let offset = (t_in_cycle - PAUSE_SECS) * SPEED_DIP_PER_SEC;
        Some((offset, travel))
    }
}

/// Base Lv0 billboard text component that pauses at the start, then smoothly scrolls overflowing titles.
#[derive(Debug, Clone)]
pub struct MarqueeText {
    pub content: String,
    pub style: TextStyle,
}

impl MarqueeText {
    pub fn new(content: impl Into<String>, style: TextStyle) -> Self {
        Self {
            content: content.into(),
            style,
        }
    }
}

impl Component for MarqueeText {
    type Action = ();

    fn measure(&self, _constraints: Constraints, canvas: &dyn RenderCanvas) -> Size {
        canvas.measure_text(&self.content, &self.style)
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        if bounds.width <= 2.0 || bounds.height <= 2.0 {
            return;
        }
        let text_width = canvas.measure_text(&self.content, &self.style).width;
        canvas.push_clip_rect(bounds);

        if let Some((offset, travel)) =
            compute_marquee_offset(ctx.time_secs, text_width, bounds.width)
        {
            let mut scroll_style = self.style.clone();
            scroll_style.align = TextAlign::Start;
            let draw_w = text_width + 8.0;

            let primary = Rect::new(bounds.x - offset, bounds.y, draw_w, bounds.height);
            canvas.draw_text(primary, &self.content, &scroll_style);

            let second_x = bounds.x - offset + travel;
            if second_x < bounds.right() {
                let secondary = Rect::new(second_x, bounds.y, draw_w, bounds.height);
                canvas.draw_text(secondary, &self.content, &scroll_style);
            }
        } else {
            canvas.draw_text(bounds, &self.content, &self.style);
        }

        canvas.pop_clip_rect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marquee_fits_without_scrolling_and_long_text_pauses_then_scrolls() {
        assert_eq!(compute_marquee_offset(5.0, 100.0, 150.0), None);

        // Long text stays paused at 0.0 during [0.0 .. 2.8s]
        let (off0, travel) = compute_marquee_offset(0.0, 300.0, 180.0).expect("overflows");
        assert_eq!(off0, 0.0);
        let (off2, _) = compute_marquee_offset(2.5, 300.0, 180.0).expect("overflows");
        assert_eq!(off2, 0.0);

        // Scrolls at 36 DIP/s after 2.8s
        let (off_scroll, _) = compute_marquee_offset(3.8, 300.0, 180.0).expect("overflows");
        assert!((off_scroll - 36.0).abs() < 0.1);

        // Wraps cleanly back to pause at 0.0 after full cycle
        let cycle = PAUSE_SECS + travel / SPEED_DIP_PER_SEC;
        let (off_next, _) =
            compute_marquee_offset(cycle + 0.5, 300.0, 180.0).expect("overflows");
        assert_eq!(off_next, 0.0);
    }
}
