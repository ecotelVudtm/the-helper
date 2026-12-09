use helper_application::actions::UiAction;
use helper_application::state::AppState;
use helper_domain::geometry::{Rect, Size};
use helper_ui_core::base::{BoxContainer, MarqueeText, Spacer, Stack, Text};
use helper_ui_core::canvas::IconId;
use helper_ui_core::component::{Component, Constraints, EventCtx, PaintCtx, UiEvent};
use helper_ui_core::tokens::{Color, ColorTokens, Spacing, TextAlign, TextStyle};
use helper_ui_core::RenderCanvas;

use crate::lv1::{AlbumArtBadge, AudioVisualizer, IconButton, ProgressSlider};

/// Wrapper adapting stateless display-only components into `Component<Action = UiAction>`.
struct Actionless<C>(C);

impl<C: Component<Action = ()>> Component for Actionless<C> {
    type Action = UiAction;

    fn measure(&self, constraints: Constraints, canvas: &dyn RenderCanvas) -> Size {
        self.0.measure(constraints, canvas)
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        self.0.paint(bounds, canvas, ctx);
    }
}

/// Lv2 Molecule: Adaptive Dynamic Island top-pill bar supporting Volume HUD, Media HUD, and Idle Clock/Battery.
pub struct TopPillBar {
    pub opacity: f32,
    row: BoxContainer<Stack<UiAction>>,
}

impl TopPillBar {
    pub fn from_state(state: &AppState, opacity: f32) -> Self {
        let mut stack = Stack::row(Spacing::XS);
        let accent = Color::from_tint_accent(state.current_tint);

        if state.is_drop_hover {
            stack = stack
                .push_fixed(Actionless(Spacer::new(6.0, 6.0)), 6.0)
                .push_flex(Actionless(Text::new(
                    "Thả tài liệu vào đây để giữ tạm",
                    TextStyle {
                        size: 11.5,
                        weight: 600,
                        color: ColorTokens::TEXT_PRIMARY.with_alpha(opacity),
                        align: TextAlign::Center,
                    },
                )))
                .push_fixed(Actionless(Spacer::new(6.0, 6.0)), 6.0);
        } else if state.is_volume_hud_active() {
            let vol_icon = if state.audio.muted || state.audio.volume <= 0.01 {
                IconId::VolumeMuted
            } else {
                IconId::VolumeHigh
            };
            let pct_text = if state.audio.muted {
                "Tắt".to_string()
            } else {
                format!("{}%", (state.audio.volume * 100.0).round() as u32)
            };
            stack = stack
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
                    Actionless(Text::new(
                        pct_text,
                        TextStyle {
                            size: 11.5,
                            weight: 600,
                            color: ColorTokens::TEXT_PRIMARY.with_alpha(opacity),
                            align: TextAlign::End,
                        },
                    )),
                    36.0,
                );
        } else if state.media.has_session {
            let play_icon = if state.media.is_playing {
                IconId::Pause
            } else {
                IconId::Play
            };
            stack = stack
                .push_fixed(Actionless(AlbumArtBadge::new(13.0, opacity)), 26.0)
                .push_flex(Actionless(MarqueeText::new(
                    state.display_media_title(),
                    TextStyle {
                        size: 11.5,
                        weight: 600,
                        color: ColorTokens::TEXT_PRIMARY.with_alpha(opacity),
                        align: TextAlign::Start,
                    },
                )))
                .push_fixed(
                    Actionless(AudioVisualizer::new(
                        4,
                        state.audio_peak_smooth,
                        state.media.is_playing,
                        opacity,
                        accent,
                    )),
                    22.0,
                )
                .push_fixed(
                    IconButton::new(
                        IconId::PrevTrack,
                        ColorTokens::TEXT_PRIMARY,
                        24.0,
                        opacity,
                        UiAction::PrevTrack,
                    ),
                    24.0,
                )
                .push_fixed(
                    IconButton::new(
                        play_icon,
                        ColorTokens::TEXT_PRIMARY,
                        24.0,
                        opacity,
                        UiAction::TogglePlayPause,
                    ),
                    24.0,
                )
                .push_fixed(
                    IconButton::new(
                        IconId::NextTrack,
                        ColorTokens::TEXT_PRIMARY,
                        24.0,
                        opacity,
                        UiAction::NextTrack,
                    ),
                    24.0,
                );
        } else {
            // Clean Idle HUD: Clock • Battery / Audio Device • Volume button
            let status_label = match state.system.battery_percent {
                Some(pct) if state.system.is_charging => {
                    format!("{pct}% ⚡ • {}", state.audio.device_name)
                }
                Some(pct) => format!("{pct}% • {}", state.audio.device_name),
                None => state.audio.device_name.clone(),
            };
            stack = stack
                .push_fixed(
                    Actionless(Text::new(
                        state.system.formatted_time(),
                        TextStyle {
                            size: 13.0,
                            weight: 600,
                            color: ColorTokens::TEXT_PRIMARY.with_alpha(opacity),
                            align: TextAlign::Start,
                        },
                    )),
                    44.0,
                )
                .push_flex(Actionless(Text::new(
                    status_label,
                    TextStyle {
                        size: 11.0,
                        weight: 500,
                        color: ColorTokens::TEXT_MUTED.with_alpha(opacity),
                        align: TextAlign::Start,
                    },
                )))
                .push_fixed(Actionless(Spacer::new(2.0, 2.0)), 2.0)
                .push_fixed(
                    IconButton::new(
                        if state.audio.muted || state.audio.volume <= 0.01 {
                            IconId::VolumeMuted
                        } else {
                            IconId::VolumeHigh
                        },
                        ColorTokens::TEXT_PRIMARY,
                        24.0,
                        opacity,
                        UiAction::ToggleMute,
                    ),
                    24.0,
                );
        }

        Self {
            opacity,
            row: BoxContainer::new(Spacing::XS, 2.0, stack),
        }
    }
}

impl Component for TopPillBar {
    type Action = UiAction;

    fn measure(&self, constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        Size::new(constraints.max.width, 34.0)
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
