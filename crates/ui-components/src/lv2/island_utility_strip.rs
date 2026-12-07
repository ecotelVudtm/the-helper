use helper_application::actions::UiAction;
use helper_application::state::AppState;
use helper_domain::geometry::{Rect, Size};
use helper_ui_core::base::{Stack, Text};
use helper_ui_core::canvas::IconId;
use helper_ui_core::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};
use helper_ui_core::tokens::{Color, ColorTokens, Spacing, TextAlign, TextStyle};
use helper_ui_core::RenderCanvas;

use crate::lv1::{IconButton, ProgressSlider};

struct UtilityText(Text);

impl Component for UtilityText {
    type Action = UiAction;

    fn measure(&self, constraints: Constraints, canvas: &dyn RenderCanvas) -> Size {
        self.0.measure(constraints, canvas)
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        self.0.paint(bounds, canvas, ctx);
    }
}

/// Lv2 Molecule: Sleek centered bottom volume strip inside `ExpandedIsland` (Mute + Volume Slider + `%`).
pub struct IslandUtilityStrip {
    pub opacity: f32,
    row: Stack<UiAction>,
}

impl IslandUtilityStrip {
    pub fn from_state(state: &AppState, opacity: f32) -> Self {
        let accent = Color::from_tint_accent(state.current_tint);
        let vol_icon = if state.audio.muted || state.audio.volume <= 0.01 {
            IconId::VolumeMuted
        } else {
            IconId::VolumeHigh
        };
        let vol_pct = if state.audio.muted {
            "Tắt".to_string()
        } else {
            format!("{}%", (state.audio.volume * 100.0).round() as u32)
        };

        let row = Stack::row(Spacing::SM)
            .push_fixed(
                IconButton::new(
                    vol_icon,
                    ColorTokens::TEXT_PRIMARY,
                    24.0,
                    opacity,
                    UiAction::ToggleMute,
                ),
                24.0,
            )
            .push_flex(ProgressSlider::new(
                if state.audio.muted {
                    0.0
                } else {
                    state.audio.volume
                },
                opacity,
                accent,
                UiAction::SetVolume,
            ))
            .push_fixed(
                UtilityText(Text::new(
                    vol_pct,
                    TextStyle {
                        size: 10.5,
                        weight: 600,
                        color: ColorTokens::TEXT_MUTED.with_alpha(opacity),
                        align: TextAlign::End,
                    },
                )),
                34.0,
            );

        Self { opacity, row }
    }
}

impl Component for IslandUtilityStrip {
    type Action = UiAction;

    fn measure(&self, constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        Size::new(constraints.max.width, 26.0)
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        if self.opacity <= 0.05 {
            return;
        }
        self.row.paint(bounds, canvas, ctx);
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
        self.row.on_event(bounds, event, ctx)
    }
}
