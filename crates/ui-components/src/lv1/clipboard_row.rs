use helper_application::actions::UiAction;
use helper_domain::bot::{format_file_size, ClipboardImageItem, ClipboardTextItem};
use helper_domain::geometry::{Rect, Size};
use helper_ui_core::base::{Icon, Interactive, Stack, Text};
use helper_ui_core::canvas::IconId;
use helper_ui_core::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};
use helper_ui_core::tokens::{Color, ColorTokens, Spacing, TextAlign, TextStyle};
use helper_ui_core::RenderCanvas;

use crate::lv1::shelf_file_row::truncate_with_ellipsis;
use crate::lv1::IconButton;

struct ClipSpacer;
impl Component for ClipSpacer {
    type Action = UiAction;
    fn measure(&self, constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        constraints.min
    }
    fn paint(&self, _bounds: Rect, _canvas: &mut dyn RenderCanvas, _ctx: &PaintCtx) {}
}

fn clipboard_row_rects(bounds: Rect, meta_w: f32) -> Vec<Rect> {
    Stack::<UiAction>::row(Spacing::XS)
        .push_fixed(ClipSpacer, 22.0)
        .push_flex(ClipSpacer)
        .push_fixed(ClipSpacer, meta_w)
        .push_fixed(ClipSpacer, 22.0)
        .layout_rects(bounds.inset(8.0, 2.0))
}

/// Lv1 Atom: Saved clipboard or OCR text row; clicking copies back to OS clipboard.
pub struct ClipboardTextRow {
    pub index: usize,
    pub item: ClipboardTextItem,
    pub opacity: f32,
    pub accent: Color,
    click_area: Interactive<ClipSpacer, UiAction>,
    remove_btn: IconButton<UiAction>,
}

impl ClipboardTextRow {
    pub fn new(index: usize, item: ClipboardTextItem, opacity: f32, accent: Color) -> Self {
        Self {
            index,
            item,
            opacity,
            accent,
            click_area: Interactive::new(ClipSpacer).with_on_click(UiAction::CopyTextItem(index)),
            remove_btn: IconButton::new(
                IconId::Close,
                ColorTokens::TEXT_MUTED,
                20.0,
                opacity,
                UiAction::RemoveTextItem(index),
            ),
        }
    }
}

impl Component for ClipboardTextRow {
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

        let rects = clipboard_row_rects(bounds, 54.0);
        if rects.len() == 4 {
            Icon::new(IconId::CopyText, self.accent.with_alpha(self.opacity), 16.0)
                .paint(rects[0], canvas, ctx);

            let style = TextStyle {
                size: 11.5,
                weight: 600,
                color: ColorTokens::TEXT_PRIMARY.with_alpha(self.opacity),
                align: TextAlign::Start,
            };
            let display = truncate_with_ellipsis(&self.item.preview, rects[1].width - 2.0, &style, canvas);
            canvas.push_clip_rect(rects[1]);
            Text::new(display, style).paint(rects[1], canvas, ctx);
            canvas.pop_clip_rect();

            let char_len = self.item.text.chars().count();
            Text::new(
                format!("{char_len} ch"),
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
        let rects = clipboard_row_rects(bounds, 54.0);
        if rects.len() == 4 && self.remove_btn.on_event(rects[3], event, ctx) {
            return true;
        }
        self.click_area.on_event(bounds, event, ctx)
    }
}

/// Lv1 Atom: Saved screenshot / clipboard image row supporting both click-to-copy and drag-out as file.
pub struct ClipboardImageRow {
    pub index: usize,
    pub item: ClipboardImageItem,
    pub opacity: f32,
    pub accent: Color,
    remove_btn: IconButton<UiAction>,
}

impl ClipboardImageRow {
    pub fn new(index: usize, item: ClipboardImageItem, opacity: f32, accent: Color) -> Self {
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
                UiAction::RemoveImageItem(index),
            ),
        }
    }
}

impl Component for ClipboardImageRow {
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

        let rects = clipboard_row_rects(bounds, 62.0);
        if rects.len() == 4 {
            Icon::new(IconId::Image, self.accent.with_alpha(self.opacity), 16.0)
                .paint(rects[0], canvas, ctx);

            let style = TextStyle {
                size: 11.5,
                weight: 600,
                color: ColorTokens::TEXT_PRIMARY.with_alpha(self.opacity),
                align: TextAlign::Start,
            };
            let display =
                truncate_with_ellipsis(&self.item.file_name, rects[1].width - 2.0, &style, canvas);
            canvas.push_clip_rect(rects[1]);
            Text::new(display, style).paint(rects[1], canvas, ctx);
            canvas.pop_clip_rect();

            let meta = if self.item.width > 0 && self.item.height > 0 {
                format!("{}×{}", self.item.width, self.item.height)
            } else {
                format_file_size(self.item.size_bytes, false)
            };
            Text::new(
                meta,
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
        let rects = clipboard_row_rects(bounds, 62.0);
        if rects.len() == 4 && self.remove_btn.on_event(rects[3], event, ctx) {
            return true;
        }
        match *event {
            UiEvent::PointerDown(pt) if bounds.contains(pt) => {
                ctx.emit(UiAction::ArmImageDrag {
                    index: self.index,
                    local: pt,
                });
                true
            }
            UiEvent::PointerUp(pt) if bounds.contains(pt) => {
                ctx.emit(UiAction::CopyImageItem(self.index));
                true
            }
            _ => false,
        }
    }
}
