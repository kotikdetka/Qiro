//! The main window's bar for a joined voice chat (tdesktop
//! `Calls::TopBar`): your microphone, the chat's title and count, Leave.
//! Its colour says what your microphone does.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::call_panel_button::ported_icon;
use super::group_call_controls::{MuteButtonView, mute_state};
use super::nested_click::SwallowPress;
use crate::ui::app_theme::call_chrome;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr, trn};

/// tdesktop's bar gradients; an admin's mute has its own pair here.
fn bar_colors(state: MuteButtonView) -> (Hsla, Hsla) {
    let (from, to) = match state {
        MuteButtonView::ForceMuted | MuteButtonView::HandRaised | MuteButtonView::Scheduled => {
            (0xc65493, 0x5f95e8)
        }
        _ => state.colors(),
    };
    (rgb(from).into(), rgb(to).into())
}

impl QiroApp {
    /// The main window's bar for a joined voice chat: mute, the chat's
    /// title and count, leave; a click brings the window back.
    pub(super) fn group_call_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.session()?.calls.active_group_call.as_ref()?;
        self.group_call_bar_body(cx)
    }

    /// `group_call_bar` past its cheap check. A debug build reserves this
    /// builder's whole frame on entry, so frames that show nothing skip
    /// it (docs/decisions/main-thread-stack.md).
    /// The outer function repeats this body's first check; keep the two in step.
    #[inline(never)]
    fn group_call_bar_body(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let call = self.session()?.calls.active_group_call.as_ref()?;
        // A live story plays in the story viewer, without the call bar.
        if !call.is_joined || call.is_live_story {
            return None;
        }
        let title = if call.title.is_empty() {
            tr(keys::MENU_START_GROUP_CALL_OPTIONS).to_string()
        } else {
            call.title.clone()
        };
        let muted = call.is_muted_self;
        let (from, to) = bar_colors(mute_state(call, false));
        let mute_label = if muted {
            tr(keys::GROUP_CALL_UNMUTE)
        } else {
            tr(keys::CALL_MUTE_AUDIO)
        };
        // A live stream's viewer has no microphone (tdesktop's top bar
        // hides the mute button for RTMP); a spacer keeps the title
        // centered.
        let stream = super::group_call_stream_layout::uses_stream_layout(call);
        let count = if stream {
            let viewers = i64::from(call.viewer_count.max(1));
            qiro::lang::trn_with(
                qiro::lang::keys::GROUP_CALL_RTMP_VIEWERS,
                viewers,
                &[("count", &qiro::premium_hub::group_digits(viewers))],
            )
        } else {
            trn(keys::Q_AV_PARTICIPANTS, call.participant_count)
        };
        Some(
            div()
                .id("group-call-bar")
                .h(px(38.))
                .map(|this| self.tinted_tile_frame(this, cx))
                .flex_none()
                .flex()
                .items_center()
                .text_color(white())
                .bg(linear_gradient(
                    90.,
                    linear_color_stop(from, 0.),
                    linear_color_stop(to, 1.),
                ))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| this.show_group_call_window(cx)))
                .when(stream, |this| this.child(div().w(px(41.)).flex_none()))
                .when(!stream, |this| {
                    this.child(
                        div()
                            .id("group-call-bar-mute")
                            .role(Role::Button)
                            .aria_label(mute_label)
                            .tab_index(0)
                            .cursor_pointer()
                            .tooltip(move |window, cx| Tooltip::new(mute_label).build(window, cx))
                            .w(px(41.))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .hover(|style| style.bg(call_chrome::wash()))
                            .swallow_press()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_group_call_self_mute(cx);
                            }))
                            .child(
                                ported_icon(if muted { "call-mic-off" } else { "call-mic" })
                                    .text_color(white()),
                            ),
                    )
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .justify_center()
                        .gap(px(8.))
                        .text_size(px(13.))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .truncate()
                                .child(title),
                        )
                        .child(div().opacity(0.85).child(count)),
                )
                .child(
                    div()
                        .id("group-call-bar-leave")
                        .role(Role::Button)
                        .aria_label(tr(keys::GROUP_CALL_LEAVE))
                        .tab_index(0)
                        .cursor_pointer()
                        .tooltip(move |window, cx| {
                            Tooltip::new(tr(keys::GROUP_CALL_LEAVE)).build(window, cx)
                        })
                        .w(px(41.))
                        .h_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .hover(|style| style.bg(call_chrome::wash()))
                        .swallow_press()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.leave_active_group_call(cx);
                        }))
                        .child(ported_icon("call-discard").text_color(white())),
                )
                .into_any_element(),
        )
    }
}
