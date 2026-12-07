use helper_application::actions::UiAction;
use helper_application::state::AppState;
use helper_domain::geometry::{Rect, Size};
use helper_ui_core::base::Text;
use helper_ui_core::component::{Component, Constraints, PaintCtx};
use helper_ui_core::tokens::{ColorTokens, TextAlign, TextStyle};
use helper_ui_core::RenderCanvas;

/// Lv2 Molecule: Centered top telemetry bar (`HH:MM • Battery • Audio Device`) inside `ExpandedIsland`.
pub struct IslandHeaderBar {
    pub opacity: f32,
    label: Text,
}

impl IslandHeaderBar {
    pub fn from_state(state: &AppState, opacity: f32) -> Self {
        let mut parts = vec![state.system.formatted_time()];
        if let Some(pct) = state.system.battery_percent {
            if state.system.is_charging {
                parts.push(format!("{pct}% ⚡"));
            } else {
                parts.push(format!("{pct}%"));
            }
        }
        if !state.audio.device_name.trim().is_empty() {
            parts.push(state.audio.device_name.trim().to_string());
        }
        let info = parts.join("  •  ");

        Self {
            opacity,
            label: Text::new(
                info,
                TextStyle {
                    size: 10.5,
                    weight: 600,
                    color: ColorTokens::TEXT_MUTED.with_alpha(opacity),
                    align: TextAlign::Center,
                },
            ),
        }
    }
}

impl Component for IslandHeaderBar {
    type Action = UiAction;

    fn measure(&self, constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        Size::new(constraints.max.width, 20.0)
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        if self.opacity <= 0.05 {
            return;
        }
        self.label.paint(bounds, canvas, ctx);
    }
}
