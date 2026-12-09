use helper_application::actions::UiAction;
use helper_application::state::AppState;
use helper_domain::bot::ShelfTab;
use helper_domain::geometry::{Rect, Size};
use helper_ui_core::base::{Interactive, Spacer, Text};
use helper_ui_core::canvas::IconId;
use helper_ui_core::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};
use helper_ui_core::tokens::{Color, ColorTokens, GlassMaterial, TextAlign, TextStyle};
use helper_ui_core::RenderCanvas;

use crate::lv1::{
    BotEyes, ClipboardImageRow, ClipboardTextRow, DropletShell, IconButton, ShelfFileRow,
};

const MAX_VISIBLE_ROWS: usize = 5;

enum HubRow {
    File(ShelfFileRow),
    Text(ClipboardTextRow),
    Image(ClipboardImageRow),
}

impl HubRow {
    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        match self {
            Self::File(r) => r.paint(bounds, canvas, ctx),
            Self::Text(r) => r.paint(bounds, canvas, ctx),
            Self::Image(r) => r.paint(bounds, canvas, ctx),
        }
    }

    fn on_event(
        &mut self,
        bounds: Rect,
        event: &UiEvent,
        ctx: &mut EventCtx<UiAction>,
    ) -> bool {
        match self {
            Self::File(r) => r.on_event(bounds, event, ctx),
            Self::Text(r) => r.on_event(bounds, event, ctx),
            Self::Image(r) => r.on_event(bounds, event, ctx),
        }
    }
}

struct TabButton {
    tab: ShelfTab,
    label: String,
    active: bool,
    accent: Color,
    opacity: f32,
    interactive: Interactive<Spacer, UiAction>,
}

impl TabButton {
    fn new(tab: ShelfTab, label: String, active: bool, accent: Color, opacity: f32) -> Self {
        Self {
            tab,
            label,
            active,
            accent,
            opacity,
            interactive: Interactive::new(Spacer::new(60.0, 22.0))
                .with_on_click(UiAction::SelectShelfTab(tab)),
        }
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        let hovered = ctx.hovered_point.is_some_and(|p| bounds.contains(p));
        let bg = if self.active {
            self.accent.with_alpha(0.36 * self.opacity)
        } else if hovered {
            Color::from_rgb_u8(255, 255, 255, 0.14 * self.opacity)
        } else {
            Color::from_rgb_u8(10, 24, 44, 0.24 * self.opacity)
        };
        canvas.fill_rounded_rect(bounds, 9.0, bg);
        if self.active {
            canvas.stroke_rounded_rect(bounds, 9.0, 1.0, self.accent.with_alpha(0.75 * self.opacity));
        }
        Text::new(
            self.label.clone(),
            TextStyle {
                size: 10.5,
                weight: if self.active { 700 } else { 500 },
                color: if self.active {
                    ColorTokens::TEXT_PRIMARY.with_alpha(0.96 * self.opacity)
                } else {
                    ColorTokens::TEXT_MUTED.with_alpha(0.86 * self.opacity)
                },
                align: TextAlign::Center,
            },
        )
        .paint(bounds, canvas, ctx);
    }

    fn on_event(
        &mut self,
        bounds: Rect,
        event: &UiEvent,
        ctx: &mut EventCtx<UiAction>,
    ) -> bool {
        let _ = self.tab;
        self.interactive.on_event(bounds, event, ctx)
    }
}

/// Lv3 View: Unified 3-tab Clipboard & File Hub (`Tệp` | `Chữ` | `Ảnh`) with quick OCR Lens & Screen Capture actions.
pub struct FileShelfView {
    pub shelf_morph: f32,
    pub shell: DropletShell,
    pub eyes: BotEyes,
    pub active_tab: ShelfTab,
    pub header_title: String,
    pub header_is_toast: bool,
    pub accent: Color,
    pub ocr_btn: IconButton<UiAction>,
    pub capture_btn: IconButton<UiAction>,
    pub clear_btn: Option<IconButton<UiAction>>,
    tabs: [TabButton; 3],
    rows: Vec<HubRow>,
    pub scroll_hint: Option<String>,
    pub is_drop_hover: bool,
    pub content_alpha: f32,
}

impl FileShelfView {
    pub fn from_state(state: &AppState, material: GlassMaterial) -> Self {
        let shelf_morph = state.shelf_morph.current.clamp(0.0, 1.0);
        let pill_morph = state.pill_morph.current.clamp(0.0, 1.0);
        let content_alpha = ((shelf_morph - 0.35) / 0.65).clamp(0.0, 1.0);
        let accent = Color::from_tint_accent(state.current_tint);

        let active_tab = state.active_shelf_tab;
        let active_count = state.active_tab_len();

        let (header_title, header_is_toast) = if let Some(toast) = &state.toast_text {
            (toast.clone(), true)
        } else {
            ("Kho giữ tạm & Clipboard".to_string(), false)
        };

        let ocr_btn = IconButton::new(
            IconId::OcrScan,
            ColorTokens::TEXT_PRIMARY,
            22.0,
            content_alpha,
            UiAction::StartOcrLens,
        );
        let capture_btn = IconButton::new(
            IconId::Camera,
            ColorTokens::TEXT_PRIMARY,
            22.0,
            content_alpha,
            UiAction::StartCaptureLens,
        );
        let clear_btn = if active_count > 0 {
            Some(IconButton::new(
                IconId::Trash,
                ColorTokens::TEXT_MUTED,
                22.0,
                content_alpha,
                UiAction::ClearShelf,
            ))
        } else {
            None
        };

        let tabs = [
            TabButton::new(
                ShelfTab::Files,
                format!("Tệp ({})", state.shelf_files.len()),
                active_tab == ShelfTab::Files,
                accent,
                content_alpha,
            ),
            TabButton::new(
                ShelfTab::Text,
                format!("Chữ ({})", state.clipboard_texts.len()),
                active_tab == ShelfTab::Text,
                accent,
                content_alpha,
            ),
            TabButton::new(
                ShelfTab::Images,
                format!("Ảnh ({})", state.clipboard_images.len()),
                active_tab == ShelfTab::Images,
                accent,
                content_alpha,
            ),
        ];

        let max_scroll = active_count.saturating_sub(MAX_VISIBLE_ROWS);
        let start = state.shelf_scroll_offset.min(max_scroll);
        let end = (start + MAX_VISIBLE_ROWS).min(active_count);

        let rows: Vec<HubRow> = match active_tab {
            ShelfTab::Files => (start..end)
                .map(|idx| {
                    HubRow::File(ShelfFileRow::new(
                        idx,
                        state.shelf_files[idx].clone(),
                        content_alpha,
                        accent,
                    ))
                })
                .collect(),
            ShelfTab::Text => (start..end)
                .map(|idx| {
                    HubRow::Text(ClipboardTextRow::new(
                        idx,
                        state.clipboard_texts[idx].clone(),
                        content_alpha,
                        accent,
                    ))
                })
                .collect(),
            ShelfTab::Images => (start..end)
                .map(|idx| {
                    HubRow::Image(ClipboardImageRow::new(
                        idx,
                        state.clipboard_images[idx].clone(),
                        content_alpha,
                        accent,
                    ))
                })
                .collect(),
        };

        let scroll_hint = if active_count > MAX_VISIBLE_ROWS {
            Some(format!("Cuộn để xem thêm ({}/{active_count})", end))
        } else {
            None
        };

        Self {
            shelf_morph,
            shell: DropletShell::new(shelf_morph, pill_morph, &state.water_physics, material),
            eyes: BotEyes::new(shelf_morph, pill_morph, &state.water_physics),
            active_tab,
            header_title,
            header_is_toast,
            accent,
            ocr_btn,
            capture_btn,
            clear_btn,
            tabs,
            rows,
            scroll_hint,
            is_drop_hover: state.is_drop_hover,
            content_alpha,
        }
    }

    fn header_rect(bounds: Rect) -> Rect {
        Rect::new(
            bounds.x + 24.0,
            bounds.y + 22.0,
            (bounds.width - 120.0).max(0.0),
            20.0,
        )
    }

    fn ocr_btn_rect(bounds: Rect) -> Rect {
        Rect::new(bounds.right() - 94.0, bounds.y + 21.0, 22.0, 22.0)
    }

    fn capture_btn_rect(bounds: Rect) -> Rect {
        Rect::new(bounds.right() - 69.0, bounds.y + 21.0, 22.0, 22.0)
    }

    fn clear_btn_rect(bounds: Rect) -> Rect {
        Rect::new(bounds.right() - 44.0, bounds.y + 21.0, 22.0, 22.0)
    }

    fn tab_rect(bounds: Rect, index: usize) -> Rect {
        let gap = 6.0;
        let inner_w = (bounds.width - 44.0).max(0.0);
        let tab_w = ((inner_w - gap * 2.0) / 3.0).max(20.0);
        let x = bounds.x + 22.0 + index as f32 * (tab_w + gap);
        Rect::new(x, bounds.y + 47.0, tab_w, 22.0)
    }

    fn row_rect(bounds: Rect, visible_slot: usize) -> Rect {
        let top = bounds.y + 76.0 + visible_slot as f32 * 38.0;
        Rect::new(
            bounds.x + 22.0,
            top,
            (bounds.width - 44.0).max(0.0),
            34.0,
        )
    }
}

impl Component for FileShelfView {
    type Action = UiAction;

    fn measure(&self, constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        constraints.max
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        self.shell.paint(bounds, canvas, ctx);

        if self.shelf_morph > 0.35 {
            let title_color = if self.header_is_toast {
                self.accent.with_alpha(0.98 * self.content_alpha)
            } else {
                ColorTokens::TEXT_PRIMARY.with_alpha(0.92 * self.content_alpha)
            };
            Text::new(
                self.header_title.clone(),
                TextStyle {
                    size: 11.0,
                    weight: 700,
                    color: title_color,
                    align: TextAlign::Start,
                },
            )
            .paint(Self::header_rect(bounds), canvas, ctx);

            self.ocr_btn.paint(Self::ocr_btn_rect(bounds), canvas, ctx);
            self.capture_btn
                .paint(Self::capture_btn_rect(bounds), canvas, ctx);
            if let Some(btn) = &self.clear_btn {
                btn.paint(Self::clear_btn_rect(bounds), canvas, ctx);
            }

            for (idx, tab) in self.tabs.iter().enumerate() {
                tab.paint(Self::tab_rect(bounds, idx), canvas, ctx);
            }

            if self.rows.is_empty() {
                let (line1, line2) = match self.active_tab {
                    ShelfTab::Files => {
                        if self.is_drop_hover {
                            ("Thả tệp / ảnh / link vào đây!", "để giữ tạm và kéo sang app khác")
                        } else {
                            (
                                "Kéo tệp, ảnh hoặc link vào giọt nước",
                                "hoặc kéo từ khay sang app khác",
                            )
                        }
                    }
                    ShelfTab::Text => (
                        "Chưa có chữ đã copy / quét OCR",
                        "Ctrl+C hoặc bấm nút quét chữ phía trên",
                    ),
                    ShelfTab::Images => (
                        "Chưa có ảnh đã copy / chụp vùng",
                        "Copy ảnh hoặc bấm nút máy ảnh phía trên",
                    ),
                };
                Text::new(
                    line1.to_string(),
                    TextStyle {
                        size: 11.5,
                        weight: 600,
                        color: ColorTokens::TEXT_PRIMARY.with_alpha(0.88 * self.content_alpha),
                        align: TextAlign::Center,
                    },
                )
                .paint(
                    Rect::new(
                        bounds.x + 24.0,
                        bounds.y + 84.0,
                        (bounds.width - 48.0).max(0.0),
                        18.0,
                    ),
                    canvas,
                    ctx,
                );
                Text::new(
                    line2.to_string(),
                    TextStyle {
                        size: 10.0,
                        weight: 500,
                        color: ColorTokens::TEXT_MUTED.with_alpha(0.80 * self.content_alpha),
                        align: TextAlign::Center,
                    },
                )
                .paint(
                    Rect::new(
                        bounds.x + 24.0,
                        bounds.y + 104.0,
                        (bounds.width - 48.0).max(0.0),
                        16.0,
                    ),
                    canvas,
                    ctx,
                );
            } else {
                for (slot, row) in self.rows.iter().enumerate() {
                    row.paint(Self::row_rect(bounds, slot), canvas, ctx);
                }
                if let Some(hint) = &self.scroll_hint {
                    Text::new(
                        hint.clone(),
                        TextStyle {
                            size: 9.5,
                            weight: 500,
                            color: ColorTokens::TEXT_MUTED.with_alpha(0.75 * self.content_alpha),
                            align: TextAlign::Center,
                        },
                    )
                    .paint(
                        Rect::new(
                            bounds.x + 24.0,
                            bounds.bottom() - 22.0,
                            (bounds.width - 48.0).max(0.0),
                            14.0,
                        ),
                        canvas,
                        ctx,
                    );
                }
            }
        }

        // Tiny centered top-crown eyes stay visible on top of FileShelf.
        self.eyes.paint(bounds, canvas, ctx);
    }

    fn on_event(
        &mut self,
        bounds: Rect,
        event: &UiEvent,
        ctx: &mut EventCtx<Self::Action>,
    ) -> bool {
        if self.shelf_morph <= 0.35 {
            return false;
        }
        if self.ocr_btn.on_event(Self::ocr_btn_rect(bounds), event, ctx) {
            return true;
        }
        if self
            .capture_btn
            .on_event(Self::capture_btn_rect(bounds), event, ctx)
        {
            return true;
        }
        if let Some(btn) = &mut self.clear_btn {
            if btn.on_event(Self::clear_btn_rect(bounds), event, ctx) {
                return true;
            }
        }
        for (idx, tab) in self.tabs.iter_mut().enumerate() {
            if tab.on_event(Self::tab_rect(bounds, idx), event, ctx) {
                return true;
            }
        }
        for (slot, row) in self.rows.iter_mut().enumerate() {
            if row.on_event(Self::row_rect(bounds, slot), event, ctx) {
                return true;
            }
        }
        if let UiEvent::DoubleClick(pt) = *event {
            if bounds.contains(pt) {
                ctx.emit(UiAction::CollapseToCompact);
                return true;
            }
        }
        false
    }
}
