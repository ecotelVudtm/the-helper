use helper_application::actions::UiAction;
use helper_application::state::AppState;
use helper_domain::bot::ToolId;
use helper_domain::geometry::{Rect, Size};
use helper_ui_core::base::Text;
use helper_ui_core::canvas::IconId;
use helper_ui_core::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};
use helper_ui_core::tokens::{ColorTokens, GlassMaterial, TextAlign, TextStyle};
use helper_ui_core::RenderCanvas;

use crate::lv1::{BotEyes, DropletShell, ToolChip};

/// Lv3 View: Single-click extensible Tools Launcher popup inside the undulating liquid membrane.
pub struct ToolDockView {
    pub tool_morph: f32,
    pub shell: DropletShell,
    pub eyes: BotEyes,
    pub chips: Vec<ToolChip<UiAction>>,
    pub status_message: String,
    pub content_alpha: f32,
}

impl ToolDockView {
    pub fn from_state(state: &AppState, material: GlassMaterial) -> Self {
        let tool_morph = state.tool_morph.current.clamp(0.0, 1.0);
        let pill_morph = state.pill_morph.current.clamp(0.0, 1.0);
        let content_alpha = ((tool_morph - 0.35) / 0.65).clamp(0.0, 1.0);

        let chips = state
            .available_tools()
            .into_iter()
            .map(|tool| match tool {
                ToolId::HtmlScanner => ToolChip::new(
                    IconId::CodeScan,
                    "Quét HTML",
                    content_alpha,
                    UiAction::LaunchTool(ToolId::HtmlScanner),
                ),
            })
            .collect();

        let status_message = state
            .tool_status_message
            .clone()
            .unwrap_or_else(|| "Nhấn công cụ để chạy • Nhấn ra ngoài để đóng".to_string());

        Self {
            tool_morph,
            shell: DropletShell::new(tool_morph, pill_morph, &state.water_physics, material),
            eyes: BotEyes::new(tool_morph, pill_morph, &state.water_physics),
            chips,
            status_message,
            content_alpha,
        }
    }

    fn chip_rects(&self, bounds: Rect) -> Vec<Rect> {
        let count = self.chips.len();
        if count == 0 {
            return Vec::new();
        }
        let chip_w = 76.0_f32;
        let chip_h = 64.0_f32;
        let gap = 10.0_f32;
        let total_w = count as f32 * chip_w + (count.saturating_sub(1) as f32) * gap;
        let start_x = bounds.x + (bounds.width - total_w) * 0.5;
        let y = bounds.y + 40.0;

        (0..count)
            .map(|i| Rect::new(start_x + i as f32 * (chip_w + gap), y, chip_w, chip_h))
            .collect()
    }
}

impl Component for ToolDockView {
    type Action = UiAction;

    fn measure(&self, constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        constraints.max
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        self.shell.paint(bounds, canvas, ctx);

        if self.tool_morph > 0.35 {
            Text::new(
                "Công cụ".to_string(),
                TextStyle {
                    size: 10.5,
                    weight: 600,
                    color: ColorTokens::TEXT_MUTED.with_alpha(self.content_alpha),
                    align: TextAlign::Center,
                },
            )
            .paint(
                Rect::new(
                    bounds.x + 28.0,
                    bounds.y + 20.0,
                    (bounds.width - 56.0).max(0.0),
                    16.0,
                ),
                canvas,
                ctx,
            );

            for (chip, rect) in self.chips.iter().zip(self.chip_rects(bounds)) {
                chip.paint(rect, canvas, ctx);
            }

            Text::new(
                self.status_message.clone(),
                TextStyle {
                    size: 9.5,
                    weight: 500,
                    color: ColorTokens::ACCENT_GLOW.with_alpha(0.88 * self.content_alpha),
                    align: TextAlign::Center,
                },
            )
            .paint(
                Rect::new(
                    bounds.x + 22.0,
                    bounds.bottom() - 24.0,
                    (bounds.width - 44.0).max(0.0),
                    16.0,
                ),
                canvas,
                ctx,
            );
        }

        // Tiny centered top-crown eyes stay visible on top of ToolDock.
        self.eyes.paint(bounds, canvas, ctx);
    }

    fn on_event(
        &mut self,
        bounds: Rect,
        event: &UiEvent,
        ctx: &mut EventCtx<Self::Action>,
    ) -> bool {
        if self.tool_morph <= 0.35 {
            return false;
        }
        let rects = self.chip_rects(bounds);
        for (chip, rect) in self.chips.iter_mut().zip(rects) {
            if chip.on_event(rect, event, ctx) {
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
