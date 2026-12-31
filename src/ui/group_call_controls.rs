//! The voice chat window's bottom row (tdesktop `Calls::Group::Panel`'s
//! buttons and `Ui::CallMuteButton`): Screen and Video (or Settings), the
//! microphone, Message and Leave. Every button is 68 × 79 with a round disc
//! and an 11 px label; the side buttons take the microphone's colour: green
//! when you're live, blue when muted, purple when an admin muted you.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::call_panel_backdrop::connecting_arc;
use super::call_panel_button::ported_icon;
use super::pressable::PressableDiv;
use super::record_button::{LEVEL_MS, WAVE_ALPHA, Wave, paint_wave, toward};
use crate::ui::app_theme::call_chrome;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::state::ActiveGroupCall;
use std::time::{Duration, Instant};

const BUTTON_WIDTH: f32 = 68.;
const BUTTON_HEIGHT: f32 = 79.;
/// The buttons' top, from the window's bottom edge.
pub(super) const CONTROLS_HEIGHT: f32 = 113.;
/// The list fades out over this much of the window's bottom.
const SHADE_HEIGHT: f32 = 160.;
/// tdesktop `kOverrideActiveColorBgAlpha`: a side button that is on.
const ON_ALPHA: f32 = 172. / 255.;
/// tdesktop `kOverrideColorBgAlpha`: one that is off.
const OFF_ALPHA: f32 = 76. / 255.;
const MUTE_DISC: f32 = 42.;

/// What the microphone button says and does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MuteButtonView {
    /// Not in the call yet.
    Join,
    Connecting,
    Live,
    Muted,
    /// An admin muted you; a click raises your hand.
    ForceMuted,
    HandRaised,
    /// A scheduled chat that hasn't started.
    Scheduled,
}

impl MuteButtonView {
    /// tdesktop's button gradients (`groupCallLive*`, `groupCallMuted*`,
    /// `groupCallForceMuted*`).
    pub(super) fn colors(self) -> (u32, u32) {
        match self {
            MuteButtonView::Live => (0x0dcc39, 0x0bb6bd),
            MuteButtonView::Muted | MuteButtonView::Join => (0x0992ef, 0x16ccfb),
            MuteButtonView::ForceMuted | MuteButtonView::HandRaised | MuteButtonView::Scheduled => {
                (0x9b52e9, 0xeb5353)
            }
            MuteButtonView::Connecting => (0x5b6570, 0x5b6570),
        }
    }

    fn label(self) -> &'static str {
        match self {
            MuteButtonView::Join => tr(keys::GROUP_CALL_JOIN),
            MuteButtonView::Connecting => tr(keys::GROUP_CALL_CONNECTING),
            MuteButtonView::Live => tr(keys::GROUP_CALL_YOU_ARE_LIVE),
            MuteButtonView::Muted => tr(keys::GROUP_CALL_UNMUTE),
            MuteButtonView::ForceMuted => tr(keys::GROUP_CALL_FORCE_MUTED),
            MuteButtonView::HandRaised => tr(keys::GROUP_CALL_RAISED_HAND),
            MuteButtonView::Scheduled => tr(keys::Q_AV_STARTS_SOON),
        }
    }

    /// What else there is to know, on hover.
    fn hint(self) -> Option<&'static str> {
        match self {
            MuteButtonView::ForceMuted => Some(tr(keys::GROUP_CALL_FORCE_MUTED_SUB)),
            MuteButtonView::HandRaised => Some(tr(keys::Q_AV_WE_LET_THE_SPEAKERS_KNOW)),
            _ => None,
        }
    }

    fn icon(self) -> &'static str {
        match self {
            MuteButtonView::Live => "call-mic",
            MuteButtonView::ForceMuted | MuteButtonView::HandRaised => "call-raised-hand",
            MuteButtonView::Join | MuteButtonView::Scheduled => "call-answer",
            MuteButtonView::Muted | MuteButtonView::Connecting => "call-mic-off",
        }
    }
}

/// `joining`: the join request is out (the Join press was taken), so the
/// button reads Connecting instead of inviting another press.
pub(super) fn mute_state(call: &ActiveGroupCall, joining: bool) -> MuteButtonView {
    if call.scheduled_start_date > 0 && !call.is_joined {
        return MuteButtonView::Scheduled;
    }
    if !call.is_joined {
        return if joining {
            MuteButtonView::Connecting
        } else {
            MuteButtonView::Join
        };
    }
    let me = call.participants.iter().find(|p| p.is_current_user);
    let Some(me) = me.filter(|_| !call.reconnecting()) else {
        return MuteButtonView::Connecting;
    };
    if me.is_muted_for_all_users && !me.can_unmute_self {
        return if me.is_hand_raised {
            MuteButtonView::HandRaised
        } else {
            MuteButtonView::ForceMuted
        };
    }
    if call.is_muted_self {
        MuteButtonView::Muted
    } else {
        MuteButtonView::Live
    }
}

/// How far round the connecting arc has turned at `now_ms`, 0 to 1.
pub(super) fn connecting_turn(now_ms: u64) -> f32 {
    (now_ms % 1400) as f32 / 1400.
}

/// `MuteBlobs`: the two waves around the disc, at tdesktop's 100 px disc.
/// Quiet, they lie at its edge; a loud voice takes them to twice its size.
const BLOBS: [Wave; 2] = [
    Wave {
        segments: 9,
        min_scale: 0.926 / 1.53,
        radius: (64. * 1.53 * 50. / 57., 74. * 1.53 * 50. / 57.),
    },
    Wave {
        segments: 12,
        min_scale: 0.878 / 1.585,
        radius: (67. * 1.585 * 50. / 57., 77. * 1.585 * 50. / 57.),
    },
];

/// The waves around the mute button. Only your voice moves them: in
/// silence they stand still.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct MuteHalo {
    at: Option<Instant>,
    level: f32,
    turns: f32,
}

impl MuteHalo {
    /// The next frame, at `now`, heading for `level`.
    pub(super) fn step(self, now: Instant, level: f32, animate: bool) -> Self {
        if !animate {
            return Self::default();
        }
        let dt = self
            .at
            .map_or(0., |at| now.saturating_duration_since(at).as_secs_f32())
            .min(0.1)
            * 1000.;
        let level = toward(self.level, level.clamp(0., 1.), dt, LEVEL_MS);
        Self {
            at: Some(now),
            level,
            // `kMaxSpeed` · level.
            turns: self.turns + 8.2 * level * dt / 16.67,
        }
    }

    /// Whether the waves are still away from the disc.
    pub(super) fn moving(&self) -> bool {
        self.level > 0.
    }
}

/// The gap between `count` buttons: they share what a 380 px window leaves,
/// 40 px at most.
fn button_gap(count: usize) -> f32 {
    let count = count as f32;
    ((380. - BUTTON_WIDTH * count) / (count + 1.)).clamp(4., 40.)
}

/// The 11 px line under a disc. It may be wider than its button.
fn button_label(label: &'static str) -> Div {
    div()
        .absolute()
        .bottom(px(3.))
        .left(px(-10.))
        .right(px(-10.))
        .flex()
        .justify_center()
        .text_size(px(11.))
        .whitespace_nowrap()
        .child(label)
}

/// A side button: a 44 px disc with a ported icon on it.
fn side_button(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    bg: Hsla,
    cx: &App,
) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .flex_none()
        .w(px(BUTTON_WIDTH))
        .h(px(BUTTON_HEIGHT))
        .pt(px(12.))
        .flex()
        .flex_col()
        .items_center()
        .rounded(px(16.))
        .cursor_pointer()
        .role(Role::Button)
        .aria_label(label)
        .tab_index(0)
        .focus_ring_visible(cx.theme())
        .child(
            div()
                .size(px(44.))
                .rounded_full()
                .bg(bg)
                .flex()
                .items_center()
                .justify_center()
                .hover(|style| style.opacity(0.85))
                .child(ported_icon(icon).text_color(call_chrome::text())),
        )
        .child(button_label(label))
}

impl QiroApp {
    /// The row over the window's bottom edge, with the list fading under it.
    /// `halo` follows your own voice; `turn` is `None` when
    /// animations are off.
    pub(super) fn group_call_controls(
        &self,
        call: &ActiveGroupCall,
        state: MuteButtonView,
        halo: MuteHalo,
        turn: Option<f32>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let joined = call.is_joined;
        let tint = |on: bool| match state {
            MuteButtonView::Connecting => call_chrome::wash(),
            _ => Hsla::from(rgb(state.colors().0)).opacity(if on { ON_ALPHA } else { OFF_ALPHA }),
        };
        let screen_source = self
            .live
            .as_ref()
            .is_some_and(|live| live.driver.group_call_screen_source_available())
            || self.uses_screen_chooser();
        let mut before: Vec<AnyElement> = Vec::new();
        let video = joined && call.can_enable_video;
        if joined && screen_source {
            let on = call.screen_share.is_on();
            before.push(
                side_button(
                    "group-call-screen",
                    "call-present",
                    tr(keys::Q_AV_SCREEN_SHORT),
                    tint(on),
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_group_call_screen_share(cx)))
                .into_any_element(),
            );
        }
        if video {
            let on = call.my_video.is_enabled();
            let icon = if on { "call-camera" } else { "call-camera-off" };
            before.push(
                side_button(
                    "group-call-video",
                    icon,
                    tr(keys::GROUP_CALL_VIDEO),
                    tint(on),
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_group_call_video(cx)))
                .into_any_element(),
            );
        }
        if before.is_empty() {
            before.push(
                if state == MuteButtonView::Scheduled && self.group_call_can_share_link(call) {
                    side_button(
                        "group-call-share",
                        "call-share",
                        tr(keys::GROUP_CALL_SHARE),
                        tint(false),
                        cx,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.open_group_call_share_links(cx)))
                } else {
                    side_button(
                        "group-call-settings",
                        "call-settings",
                        tr(keys::GROUP_CALL_SETTINGS),
                        tint(false),
                        cx,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.open_group_call_settings(cx)))
                }
                .into_any_element(),
            );
        }
        let mut after: Vec<AnyElement> = Vec::new();
        if joined && (call.are_messages_allowed || !call.messages.is_empty()) {
            let shown = self.call_view().is_some_and(|view| view.chat_shown);
            after.push(
                side_button(
                    "group-call-message",
                    "call-message",
                    tr(keys::GROUP_CALL_MESSAGE),
                    tint(shown),
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_group_call_messages(cx)))
                .into_any_element(),
            );
        }
        let (leave_icon, leave_label) = if joined {
            ("call-discard", tr(keys::GROUP_CALL_LEAVE))
        } else {
            ("call-cancel", tr(keys::GROUP_CALL_CLOSE))
        };
        after.push(
            side_button(
                "group-call-leave",
                leave_icon,
                leave_label,
                call_chrome::danger_fill(),
                cx,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if joined {
                    this.leave_active_group_call(cx);
                } else {
                    this.close_group_call_window(cx);
                }
            }))
            .into_any_element(),
        );
        let ground = call_chrome::group_surface();
        let gap = button_gap(before.len() + 1 + after.len());
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(SHADE_HEIGHT))
            .bg(linear_gradient(
                0.,
                linear_color_stop(ground, 0.4),
                linear_color_stop(ground.opacity(0.), 1.),
            ))
            .flex()
            .flex_col()
            .justify_end()
            .child(
                div()
                    .id("group-call-controls")
                    .h(px(CONTROLS_HEIGHT))
                    .occlude()
                    .flex()
                    .justify_center()
                    .gap(px(gap))
                    .children(before)
                    .child(self.group_call_mute_button(call, state, halo, turn, cx))
                    .children(after),
            )
    }

    fn group_call_mute_button(
        &self,
        call: &ActiveGroupCall,
        state: MuteButtonView,
        halo: MuteHalo,
        turn: Option<f32>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (from, to) = state.colors();
        let scheduled_admin = state == MuteButtonView::Scheduled && call.can_be_managed;
        let label = match state {
            MuteButtonView::Scheduled if scheduled_admin => tr(keys::GROUP_CALL_START_NOW),
            MuteButtonView::Scheduled if call.enabled_start_notification => {
                tr(keys::GROUP_CALL_CANCEL_REMINDER)
            }
            MuteButtonView::Scheduled => tr(keys::Q_AV_NOTIFY_ME),
            _ => state.label(),
        };
        let hint: Option<SharedString> = match state {
            MuteButtonView::Live | MuteButtonView::Muted => self.ptt_hint().map(Into::into),
            _ => state.hint().map(Into::into),
        };
        let muted_hint = (state == MuteButtonView::Muted && self.group_call_muted_hint_shown())
            .then(|| {
                div()
                    .absolute()
                    .bottom(px(BUTTON_HEIGHT - 8.))
                    .left(px(-160.))
                    .right(px(-160.))
                    .flex()
                    .justify_center()
                    .child(super::group_call_speaker::muted_speech_hint(cx.listener(
                        |this, _, _, cx| {
                            cx.stop_propagation();
                            this.dismiss_group_call_muted_hint(cx);
                        },
                    )))
            });
        let connecting = state == MuteButtonView::Connecting;
        let disc = div()
            .relative()
            .size(px(MUTE_DISC))
            .when(!connecting, |this| {
                this.child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, (), window, _| {
                            let color = Hsla::from(rgb(to)).opacity(WAVE_ALPHA);
                            for blob in &BLOBS {
                                paint_wave(
                                    blob,
                                    bounds.center(),
                                    halo.level,
                                    MUTE_DISC / 100.,
                                    halo.turns,
                                    color,
                                    window,
                                );
                            }
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
            })
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded_full()
                    .bg(linear_gradient(
                        45.,
                        linear_color_stop(rgb(from), 0.),
                        linear_color_stop(rgb(to), 1.),
                    ))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        ported_icon(state.icon())
                            // A new state's icon fades in.
                            .with_animation(
                                ("group-call-mute-icon", state as usize),
                                Animation::new(Duration::from_millis(180)),
                                |icon, delta| icon.text_color(white().opacity(delta)),
                            ),
                    ),
            )
            .when(connecting, |this| {
                // With animations off it holds still.
                this.child(
                    div()
                        .absolute()
                        .inset(px(-5.))
                        .child(connecting_arc(turn.unwrap_or(0.))),
                )
            });
        div()
            .id("group-call-mute")
            .relative()
            .flex_none()
            .w(px(BUTTON_WIDTH))
            .h(px(BUTTON_HEIGHT))
            .pt(px(13.))
            .flex()
            .flex_col()
            .items_center()
            .rounded(px(16.))
            .cursor_pointer()
            .role(Role::Button)
            .aria_label(label)
            .tab_index(0)
            .focus_ring_visible(cx.theme())
            .when_some(hint, |this, hint| {
                this.tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
            })
            .on_click(cx.listener(move |this, _, _, cx| match state {
                MuteButtonView::Join => this.join_active_group_call(cx),
                MuteButtonView::Live | MuteButtonView::Muted => {
                    this.toggle_group_call_self_mute(cx)
                }
                MuteButtonView::ForceMuted => this.toggle_group_call_self_hand(true, cx),
                MuteButtonView::Scheduled if scheduled_admin => this.start_scheduled_video_chat(cx),
                MuteButtonView::Scheduled => this.toggle_video_chat_start_notification(cx),
                MuteButtonView::Connecting | MuteButtonView::HandRaised => {}
            }))
            .children(muted_hint)
            .child(disc)
            .child(button_label(label))
    }
}

#[cfg(test)]
mod tests {
    use super::{BLOBS, Duration, Instant, MuteButtonView, MuteHalo, button_gap, mute_state};
    use crate::ui::group_call_members::me;
    use qiro::state::ActiveGroupCall;

    #[test]
    fn the_mute_button_follows_tdesktop_states() {
        let mut call = ActiveGroupCall::fresh(1);
        assert_eq!(mute_state(&call, false), MuteButtonView::Join);
        assert_eq!(
            mute_state(&call, true),
            MuteButtonView::Connecting,
            "the join is out: no second invitation to press"
        );
        call.is_joined = true;
        assert_eq!(mute_state(&call, false), MuteButtonView::Connecting);
        call.participants = vec![me(false, true, false)].into();
        assert_eq!(
            mute_state(&call, false),
            MuteButtonView::Muted,
            "a voice chat is joined with the microphone closed"
        );
        call.is_muted_self = false;
        assert_eq!(mute_state(&call, false), MuteButtonView::Live);
        call.is_muted_self = true;
        assert_eq!(mute_state(&call, false), MuteButtonView::Muted);
        call.participants = vec![me(true, false, false)].into();
        assert_eq!(mute_state(&call, false), MuteButtonView::ForceMuted);
        call.participants = vec![me(true, false, true)].into();
        assert_eq!(mute_state(&call, false), MuteButtonView::HandRaised);
        call.is_joined = false;
        call.scheduled_start_date = 2_000_000_000;
        assert_eq!(mute_state(&call, false), MuteButtonView::Scheduled);
    }

    #[test]
    fn the_buttons_fit_the_narrowest_window() {
        for count in 3..=5 {
            let gap = button_gap(count);
            assert!(gap * (count as f32 - 1.) + 68. * count as f32 <= 380.);
        }
    }

    #[test]
    fn only_the_voice_moves_the_halo() {
        let start = Instant::now();
        let run = |mut halo: MuteHalo, from: u64, level: f32| {
            for frame in from..from + 20 {
                halo = halo.step(start + Duration::from_millis(frame * 33), level, true);
            }
            halo
        };
        let quiet = run(MuteHalo::default(), 0, 0.);
        assert_eq!((quiet.level, quiet.turns), (0., 0.));
        let loud = run(quiet, 20, 5.);
        assert!(loud.level == 1. && loud.turns > 0.);
        let after = run(loud, 40, 0.);
        assert!(!after.moving());
        assert_eq!(
            run(after, 60, 0.).turns,
            after.turns,
            "silence stands still"
        );
        // Quiet, the waves lie at the disc's edge (50 of 100).
        for blob in &BLOBS {
            assert!((50. ..54.).contains(&(blob.radius.0 * blob.min_scale)));
        }
    }
}
