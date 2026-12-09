use helper_application::actions::UiAction;
use helper_application::state::AppState;
use helper_domain::bot::LensKind;
use helper_domain::geometry::{Rect, Size};
use helper_ui_core::base::Text;
use helper_ui_core::canvas::IconId;
use helper_ui_core::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};
use helper_ui_core::tokens::{Color, ColorTokens, TextAlign, TextStyle};
use helper_ui_core::RenderCanvas;

use crate::lv1::{BotEyes, IconButton, ResizeHandle};

/// Lv3 View: Transparent Google Lens-style selection rectangle with floating top action pill and resize grip.
pub struct RegionLensView {
    pub lens_morph: f32,
    pub kind: LensKind,
    pub accent: Color,
    pub eyes: BotEyes,
    pub confirm_btn: IconButton<UiAction>,
    pub cancel_btn: IconButton<UiAction>,
    pub resize_handle: ResizeHandle,
}

impl RegionLensView {
    pub fn from_state(state: &AppState) -> Self {
        let lens_morph = state.lens_morph.current.clamp(0.0, 1.0);
        let alpha = ((lens_morph - 0.25) / 0.75).clamp(0.0, 1.0);
        let accent = Color::from_tint_accent(state.current_tint);

        Self {
            lens_morph,
            kind: state.lens_kind,
            accent,
            eyes: BotEyes::new(lens_morph, 0.0, &state.water_physics),
            confirm_btn: IconButton::new(
                IconId::Check,
                Color::from_rgb_u8(150, 255, 200, 1.0),
                22.0,
                alpha,
                UiAction::ConfirmLens,
            ),
            cancel_btn: IconButton::new(
                IconId::Close,
                ColorTokens::TEXT_PRIMARY,
                22.0,
                alpha,
                UiAction::CancelLens,
            ),
            resize_handle: ResizeHandle::new((alpha * 1.1).clamp(0.0, 1.0)),
        }
    }

    fn bar_rect(bounds: Rect) -> Rect {
        let w = (bounds.width - 24.0).clamp(150.0, 216.0);
        Rect::new(bounds.x + (bounds.width - w) * 0.5, bounds.y + 6.0, w, 28.0)
    }

    fn label_rect(bar: Rect) -> Rect {
        Rect::new(bar.x + 12.0, bar.y + 4.0, (bar.width - 72.0).max(0.0), 20.0)
    }

    fn confirm_rect(bar: Rect) -> Rect {
        Rect::new(bar.right() - 54.0, bar.y + 3.0, 22.0, 22.0)
    }

    fn cancel_rect(bar: Rect) -> Rect {
        Rect::new(bar.right() - 28.0, bar.y + 3.0, 22.0, 22.0)
    }

    fn viewport_rect(bounds: Rect) -> Rect {
        Rect::new(
            bounds.x + 8.0,
            bounds.y + 38.0,
            (bounds.width - 16.0).max(16.0),
            (bounds.height - 46.0).max(16.0),
        )
    }

    fn resize_handle_rect(bounds: Rect) -> Rect {
        Rect::new(bounds.right() - 34.0, bounds.bottom() - 32.0, 26.0, 24.0)
    }
}

impl Component for RegionLensView {
    type Action = UiAction;

    fn measure(&self, constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        constraints.max
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        let alpha = ((self.lens_morph - 0.15) / 0.85).clamp(0.0, 1.0);
        if alpha <= 0.02 {
            return;
        }

        let vp = Self::viewport_rect(bounds);
        // Ultra-clear glass pane so underlying text/UI stays sharp while mouse dragging hits cleanly
        canvas.fill_rounded_rect(vp, 12.0, Color::from_rgb_u8(255, 255, 255, 0.03 * alpha));
        canvas.stroke_rounded_rect(vp, 12.0, 1.8, self.accent.with_alpha(0.90 * alpha));

        // 4 subtle Google-Lens style luminous corner brackets
        let tick = 14.0_f32;
        let thick = 3.0_f32;
        let corner_c = Color::from_rgb_u8(230, 248, 255, 0.95 * alpha);
        canvas.fill_rounded_rect(Rect::new(vp.x - 1.0, vp.y - 1.0, tick, thick), 1.5, corner_c);
        canvas.fill_rounded_rect(Rect::new(vp.x - 1.0, vp.y - 1.0, thick, tick), 1.5, corner_c);

        canvas.fill_rounded_rect(
            Rect::new(vp.right() - tick + 1.0, vp.y - 1.0, tick, thick),
            1.5,
            corner_c,
        );
        canvas.fill_rounded_rect(
            Rect::new(vp.right() - thick + 1.0, vp.y - 1.0, thick, tick),
            1.5,
            corner_c,
        );

        canvas.fill_rounded_rect(
            Rect::new(vp.x - 1.0, vp.bottom() - thick + 1.0, tick, thick),
            1.5,
            corner_c,
        );
        canvas.fill_rounded_rect(
            Rect::new(vp.x - 1.0, vp.bottom() - tick + 1.0, thick, tick),
            1.5,
            corner_c,
        );

        canvas.fill_rounded_rect(
            Rect::new(vp.right() - tick + 1.0, vp.bottom() - thick + 1.0, tick, thick),
            1.5,
            corner_c,
        );
        canvas.fill_rounded_rect(
            Rect::new(vp.right() - thick + 1.0, vp.bottom() - tick + 1.0, thick, tick),
            1.5,
            corner_c,
        );

        // Floating top toolbar pill
        let bar = Self::bar_rect(bounds);
        canvas.fill_rounded_rect(bar, 14.0, Color::from_rgb_u8(10, 24, 46, 0.88 * alpha));
        canvas.stroke_rounded_rect(bar, 14.0, 1.2, self.accent.with_alpha(0.75 * alpha));

        let title = match self.kind {
            LensKind::Ocr => "Quét chữ (OCR)",
            LensKind::Capture => "Chụp vùng",
        };
        Text::new(
            title.to_string(),
            TextStyle {
                size: 10.5,
                weight: 700,
                color: ColorTokens::TEXT_PRIMARY.with_alpha(0.96 * alpha),
                align: TextAlign::Start,
            },
        )
        .paint(Self::label_rect(bar), canvas, ctx);

        self.confirm_btn
            .paint(Self::confirm_rect(bar), canvas, ctx);
        self.cancel_btn.paint(Self::cancel_rect(bar), canvas, ctx);

        self.resize_handle
            .paint(Self::resize_handle_rect(bounds), canvas, ctx);
        self.eyes.paint(bounds, canvas, ctx);
    }

    fn on_event(
        &mut self,
        bounds: Rect,
        event: &UiEvent,
        ctx: &mut EventCtx<Self::Action>,
    ) -> bool {
        if self.lens_morph <= 0.35 {
            return false;
        }
        let bar = Self::bar_rect(bounds);
        if self.confirm_btn.on_event(Self::confirm_rect(bar), event, ctx) {
            return true;
        }
        if self.cancel_btn.on_event(Self::cancel_rect(bar), event, ctx) {
            return true;
        }
        if self
            .resize_handle
            .on_event(Self::resize_handle_rect(bounds), event, ctx)
        {
            return true;
        }
        false
    }
}
