use helper_application::actions::UiAction;
use helper_application::state::AppState;
use helper_domain::bot::format_mm_ss;
use helper_domain::geometry::{Rect, Size};
use helper_ui_core::base::{MarqueeText, Spacer, Stack, Text};
use helper_ui_core::canvas::IconId;
use helper_ui_core::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};
use helper_ui_core::tokens::{Color, ColorTokens, Spacing, TextAlign, TextStyle};
use helper_ui_core::RenderCanvas;

use crate::lv1::{AlbumArtBadge, IconButton, ProgressSlider};

struct DeckActionless<C>(C);

impl<C: Component<Action = ()>> Component for DeckActionless<C> {
    type Action = UiAction;

    fn measure(&self, constraints: Constraints, canvas: &dyn RenderCanvas) -> Size {
        self.0.measure(constraints, canvas)
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        self.0.paint(bounds, canvas, ctx);
    }
}

/// Lv2 Molecule: Main Expanded Dynamic Island media deck (Album Art + Marquee Title/Subtitle + Transport + EQ + Seek Bar).
pub struct IslandMediaDeck {
    pub opacity: f32,
    layout: Stack<UiAction>,
}

impl IslandMediaDeck {
    pub fn from_state(state: &AppState, opacity: f32) -> Self {
        let accent = Color::from_tint_accent(state.current_tint);
        let play_icon = if state.media.is_playing {
            IconId::Pause
        } else {
            IconId::Play
        };

        let vol_icon = if state.audio.muted || state.audio.volume <= 0.01 {
            IconId::VolumeMuted
        } else {
            IconId::VolumeHigh
        };
        let vol_value = if state.audio.muted {
            0.0
        } else {
            state.audio.volume
        };

        let controls_row = Stack::row(Spacing::SM)
            .push_fixed(
                IconButton::new(
                    IconId::PrevTrack,
                    ColorTokens::TEXT_PRIMARY,
                    26.0,
                    opacity,
                    UiAction::PrevTrack,
                ),
                26.0,
            )
            .push_fixed(
                IconButton::new(
                    play_icon,
                    Color::from_rgb_u8(215, 248, 255, 1.0),
                    32.0,
                    opacity,
                    UiAction::TogglePlayPause,
                ),
                32.0,
            )
            .push_fixed(
                IconButton::new(
                    IconId::NextTrack,
                    ColorTokens::TEXT_PRIMARY,
                    26.0,
                    opacity,
                    UiAction::NextTrack,
                ),
                26.0,
            )
            .push_fixed(DeckActionless(Spacer::new(6.0, 4.0)), 6.0)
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
                vol_value,
                opacity,
                accent,
                UiAction::SetVolume,
            ));

        let info_col = Stack::column(3.0)
            .push_fixed(
                DeckActionless(MarqueeText::new(
                    state.display_media_title(),
                    TextStyle {
                        size: 13.5,
                        weight: 700,
                        color: ColorTokens::TEXT_PRIMARY.with_alpha(opacity),
                        align: TextAlign::Start,
                    },
                )),
                20.0,
            )
            .push_fixed(
                DeckActionless(Text::new(
                    state.display_media_subtitle(),
                    TextStyle {
                        size: 10.5,
                        weight: 500,
                        color: ColorTokens::TEXT_MUTED.with_alpha(opacity),
                        align: TextAlign::Start,
                    },
                )),
                16.0,
            )
            .push_flex(controls_row);

        let top_row = Stack::row(Spacing::MD)
            .push_fixed(DeckActionless(AlbumArtBadge::new(14.0, opacity)), 68.0)
            .push_flex(info_col);

        let elapsed = if state.media.duration_secs > 1.0 {
            format_mm_ss(state.media_position_display_secs)
        } else {
            "0:00".to_string()
        };
        let total = if state.media.duration_secs > 1.0 {
            format_mm_ss(state.media.duration_secs)
        } else {
            "--:--".to_string()
        };

        let seek_row = Stack::row(Spacing::SM)
            .push_fixed(
                DeckActionless(Text::new(
                    elapsed,
                    TextStyle {
                        size: 10.0,
                        weight: 500,
                        color: ColorTokens::TEXT_MUTED.with_alpha(opacity),
                        align: TextAlign::Start,
                    },
                )),
                34.0,
            )
            .push_flex(ProgressSlider::new(
                state.media_progress(),
                opacity,
                accent,
                UiAction::SeekMedia,
            ))
            .push_fixed(
                DeckActionless(Text::new(
                    total,
                    TextStyle {
                        size: 10.0,
                        weight: 500,
                        color: ColorTokens::TEXT_MUTED.with_alpha(opacity),
                        align: TextAlign::End,
                    },
                )),
                34.0,
            );

        let layout = Stack::column(Spacing::SM)
            .push_fixed(top_row, 74.0)
            .push_fixed(seek_row, 18.0);

        Self { opacity, layout }
    }
}

impl Component for IslandMediaDeck {
    type Action = UiAction;

    fn measure(&self, constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        Size::new(constraints.max.width, 100.0)
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        if self.opacity <= 0.05 {
            return;
        }
        self.layout.paint(bounds, canvas, ctx);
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
        self.layout.on_event(bounds, event, ctx)
    }
}
