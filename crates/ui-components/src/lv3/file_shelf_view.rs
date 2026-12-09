use helper_application::actions::UiAction;
use helper_application::state::AppState;
use helper_domain::geometry::{Rect, Size};
use helper_ui_core::base::Text;
use helper_ui_core::canvas::IconId;
use helper_ui_core::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};
use helper_ui_core::tokens::{Color, ColorTokens, GlassMaterial, TextAlign, TextStyle};
use helper_ui_core::RenderCanvas;

use crate::lv1::{BotEyes, DropletShell, IconButton, ShelfFileRow};

const MAX_VISIBLE_ROWS: usize = 5;

/// Lv3 View: Single-click cross-app Drag-and-Drop File Shelf inside the undulating liquid membrane.
pub struct FileShelfView {
    pub shelf_morph: f32,
    pub shell: DropletShell,
    pub eyes: BotEyes,
    pub header_title: String,
    pub clear_btn: Option<IconButton<UiAction>>,
    pub rows: Vec<ShelfFileRow>,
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

        let count = state.shelf_files.len();
        let header_title = if count == 0 {
            "Tài liệu đang giữ".to_string()
        } else {
            format!("Tài liệu đang giữ ({count})")
        };

        let clear_btn = if count > 0 {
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

        let max_scroll = count.saturating_sub(MAX_VISIBLE_ROWS);
        let start = state.shelf_scroll_offset.min(max_scroll);
        let end = (start + MAX_VISIBLE_ROWS).min(count);

        let rows = (start..end)
            .map(|idx| {
                ShelfFileRow::new(
                    idx,
                    state.shelf_files[idx].clone(),
                    content_alpha,
                    accent,
                )
            })
            .collect();

        let scroll_hint = if count > MAX_VISIBLE_ROWS {
            Some(format!("Cuộn để xem thêm ({}/{count})", end))
        } else {
            None
        };

        Self {
            shelf_morph,
            shell: DropletShell::new(shelf_morph, pill_morph, &state.water_physics, material),
            eyes: BotEyes::new(shelf_morph, pill_morph, &state.water_physics),
            header_title,
            clear_btn,
            rows,
            scroll_hint,
            is_drop_hover: state.is_drop_hover,
            content_alpha,
        }
    }

    fn header_rect(bounds: Rect) -> Rect {
        Rect::new(
            bounds.x + 48.0,
            bounds.y + 24.0,
            (bounds.width - 96.0).max(0.0),
            20.0,
        )
    }

    fn clear_btn_rect(bounds: Rect) -> Rect {
        Rect::new(bounds.right() - 44.0, bounds.y + 23.0, 22.0, 22.0)
    }

    fn row_rect(bounds: Rect, visible_slot: usize) -> Rect {
        let top = bounds.y + 52.0 + visible_slot as f32 * 38.0;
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
            Text::new(
                self.header_title.clone(),
                TextStyle {
                    size: 11.0,
                    weight: 700,
                    color: ColorTokens::TEXT_PRIMARY.with_alpha(0.92 * self.content_alpha),
                    align: TextAlign::Center,
                },
            )
            .paint(Self::header_rect(bounds), canvas, ctx);

            if let Some(btn) = &self.clear_btn {
                btn.paint(Self::clear_btn_rect(bounds), canvas, ctx);
            }

            if self.rows.is_empty() {
                let line1 = if self.is_drop_hover {
                    "Thả tệp vào đây ngay!"
                } else {
                    "Kéo thả tài liệu vào giọt nước"
                };
                let line2 = "để giữ tạm và kéo sang tab / app khác";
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
                    Rect::new(bounds.x + 24.0, bounds.y + 58.0, (bounds.width - 48.0).max(0.0), 18.0),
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
                    Rect::new(bounds.x + 24.0, bounds.y + 78.0, (bounds.width - 48.0).max(0.0), 16.0),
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
        if let Some(btn) = &mut self.clear_btn {
            if btn.on_event(Self::clear_btn_rect(bounds), event, ctx) {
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
