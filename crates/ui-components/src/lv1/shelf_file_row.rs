use helper_application::actions::UiAction;
use helper_domain::bot::{format_file_size, ShelfFileItem};
use helper_domain::geometry::{Point, Rect, Size};
use helper_ui_core::base::{Icon, Stack, Text};
use helper_ui_core::canvas::IconId;
use helper_ui_core::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};
use helper_ui_core::tokens::{Color, ColorTokens, Spacing, TextAlign, TextStyle};
use helper_ui_core::RenderCanvas;

use crate::lv1::IconButton;

/// Lv1 Atom: Interactive document/folder row inside `FileShelf` supporting drag-out and removal.
pub struct ShelfFileRow {
    pub index: usize,
    pub item: ShelfFileItem,
    pub opacity: f32,
    pub accent: Color,
    remove_btn: IconButton<UiAction>,
}

impl ShelfFileRow {
    pub fn new(index: usize, item: ShelfFileItem, opacity: f32, accent: Color) -> Self {
        Self {
            index,
            item,
            opacity,
            accent,
            remove_btn: IconButton::new(
                IconId::Close,
                ColorTokens::TEXT_MUTED,
                20.0,
                opacity,
                UiAction::RemoveShelfFile(index),
            ),
        }
    }

    fn row_rects(&self, bounds: Rect) -> Vec<Rect> {
        let mut s: Stack<UiAction> = Stack::row(Spacing::XS)
            .push_fixed(RowSpacer, 22.0)
            .push_flex(RowSpacer)
            .push_fixed(RowSpacer, 52.0)
            .push_fixed(RowSpacer, 22.0);
        // Inset slightly horizontally for rounded row comfort
        let _ = &mut s;
        s.layout_rects(bounds.inset(8.0, 2.0))
    }
}

struct RowSpacer;
impl Component for RowSpacer {
    type Action = UiAction;
    fn measure(&self, constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        constraints.min
    }
    fn paint(&self, _bounds: Rect, _canvas: &mut dyn RenderCanvas, _ctx: &PaintCtx) {}
}

impl Component for ShelfFileRow {
    type Action = UiAction;

    fn measure(&self, constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        Size::new(constraints.max.width, 34.0)
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        if self.opacity <= 0.04 {
            return;
        }
        let hovered = ctx.hovered_point.is_some_and(|p| bounds.contains(p));
        let bg = if hovered {
            Color::from_rgb_u8(255, 255, 255, 0.14 * self.opacity)
        } else {
            Color::from_rgb_u8(10, 24, 44, 0.30 * self.opacity)
        };
        canvas.fill_rounded_rect(bounds, 10.0, bg);

        let rects = self.row_rects(bounds);
        if rects.len() == 4 {
            if self.item.is_downloading {
                let center = rects[0].center();
                let orbit_r = 5.5;
                for k in 0..3 {
                    let angle =
                        ctx.time_secs * 5.4 + (k as f32) * std::f32::consts::TAU / 3.0;
                    let dot = Point::new(
                        center.x + angle.cos() * orbit_r,
                        center.y + angle.sin() * orbit_r,
                    );
                    canvas.fill_circle(
                        dot,
                        1.8,
                        self.accent.with_alpha((0.95 - k as f32 * 0.24) * self.opacity),
                    );
                }
            } else {
                let icon_id = if self.item.is_dir {
                    IconId::Folder
                } else {
                    IconId::File
                };
                Icon::new(icon_id, self.accent.with_alpha(self.opacity), 16.0)
                    .paint(rects[0], canvas, ctx);
            }

            let name_style = TextStyle {
                size: 11.5,
                weight: 600,
                color: ColorTokens::TEXT_PRIMARY.with_alpha(self.opacity),
                align: TextAlign::Start,
            };
            let display_name = truncate_with_ellipsis(
                &self.item.file_name,
                rects[1].width - 2.0,
                &name_style,
                canvas,
            );
            canvas.push_clip_rect(rects[1]);
            Text::new(display_name, name_style).paint(rects[1], canvas, ctx);
            canvas.pop_clip_rect();

            let right_label = if self.item.is_downloading {
                "Đang tải...".to_string()
            } else {
                format_file_size(self.item.size_bytes, self.item.is_dir)
            };
            Text::new(
                right_label,
                TextStyle {
                    size: 10.0,
                    weight: 500,
                    color: ColorTokens::TEXT_MUTED.with_alpha(0.85 * self.opacity),
                    align: TextAlign::End,
                },
            )
            .paint(rects[2], canvas, ctx);

            self.remove_btn.paint(rects[3], canvas, ctx);
        }
    }

    fn on_event(
        &mut self,
        bounds: Rect,
        event: &UiEvent,
        ctx: &mut EventCtx<Self::Action>,
    ) -> bool {
        if self.opacity <= 0.15 {
            return false;
        }
        let rects = self.row_rects(bounds);
        if rects.len() == 4 && self.remove_btn.on_event(rects[3], event, ctx) {
            return true;
        }
        match *event {
            UiEvent::PointerDown(pt) if bounds.contains(pt) => {
                if !self.item.is_downloading {
                    ctx.emit(UiAction::ArmFileDrag {
                        index: self.index,
                        local: pt,
                    });
                }
                true
            }
            UiEvent::PointerUp(pt) if bounds.contains(pt) => true,
            _ => false,
        }
    }
}

pub fn truncate_with_ellipsis(
    text: &str,
    max_width: f32,
    style: &TextStyle,
    canvas: &dyn RenderCanvas,
) -> String {
    if max_width <= 8.0 || canvas.measure_text(text, style).width <= max_width {
        return text.to_string();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let mut candidate: String = chars.iter().collect();
        candidate.push_str("...");
        if canvas.measure_text(&candidate, style).width <= max_width {
            return candidate;
        }
    }
    "...".to_string()
}
