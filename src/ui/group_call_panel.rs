//! The voice / video chat window (tdesktop `Calls::Group::Panel`): a dark
//! 380 × 520 window of its own (wider when there's video).
//! - The title and participant count sit at the top, the menu beside them.
//! - The members list sits on #2c333d: avatars, "speaking" in green,
//!   "listening" in blue, mic icons. Click a member for their actions.
//! - Video tiles go above the list.
//! - Along the bottom, over the list: `group_call_controls.rs`.
//!
//! The window itself is `group_call_window.rs`; a live stream (RTMP) gets
//! the wide layout of `group_call_stream_layout.rs` instead of this one.
//! The window renders a body the app builds (elements are window-agnostic),
//! so every existing action and helper works from here.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::call_panel_button::ported_icon;
use super::format_helpers::format_starts_in;
use super::group_call_controls::{CONTROLS_HEIGHT, MuteButtonView, breath_at, mute_state};
use super::group_call_members_view::{GroupCallMembers, ROW_HEIGHT, RowsPlace};
use super::pressable::PressableDiv;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::ui::app_theme::call_chrome;
use qiro::lang::{Key, keys, tr, tr_with, trn};

/// lib_ui `colors.palette`.
pub(super) const BG: u32 = call_chrome::GROUP_SURFACE;
pub(super) const MEMBERS_BG: u32 = call_chrome::GROUP_RAISED;
pub(super) const MEMBERS_BG_OVER: u32 = call_chrome::GROUP_RAISED_OVER;
pub(super) const ACTIVE_FG: u32 = 0x4db8ff;
pub(super) const MEMBER_ACTIVE: u32 = 0x8deb90;
pub(super) const MEMBER_INACTIVE_ICON: u32 = 0x84888f;
pub(super) const MEMBER_INACTIVE_STATUS: u32 = 0x61c0ff;
pub(super) const LEAVE_BG: u32 = 0xf75c5c7f;
pub(super) const MEMBER_MUTED_ICON: u32 = 0xed7372;
pub(super) const MEMBER_NOT_JOINED: u32 = call_chrome::GROUP_MUTED;

const CARD_PADDING: f32 = 4.;
const INVITE_ROW_HEIGHT: f32 = 50.;

/// A member menu entry's effect.
pub(super) type MemberAction = Box<dyn Fn(&mut QiroApp, &mut Context<QiroApp>)>;

impl QiroApp {
    /// The group call window's content, built with the app's context.
    pub(super) fn group_call_panel_body(
        &mut self,
        panel: EntityId,
        members: &Entity<GroupCallMembers>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(call) = self
            .session()
            .and_then(|s| s.calls.active_group_call.clone())
        else {
            return div()
                .size_full()
                .bg(call_chrome::group_surface())
                .into_any_element();
        };
        // A wish waits for its call's details before it joins.
        let state = mute_state(
            &call,
            call.transport.joining() || self.group_call_screen.stream_wish().is_some(),
        );
        let now = self.group_call_now_ms();
        let still = qiro::power_saving::on(qiro::power_saving::Flag::Calls);
        if !still {
            self.request_window_view_tick(panel, window, 30, cx);
        }
        let breath = (!still).then(|| breath_at(now, state));
        // Your own microphone: the ring follows the level while live.
        let (self_level, _) = self.group_call_self_level();
        let level = (state == MuteButtonView::Live).then(|| {
            // Aimed again each frame: an unchanged target is not a new move.
            self.group_call
                .level_anim
                .retarget(self_level.clamp(0.0, 1.0), now);
            self.group_call.level_anim.value(now)
        });
        let title = if call.title.is_empty() {
            if call.is_conference() {
                tr(keys::CONFCALL_JOIN_TITLE)
            } else if call.is_video_chat {
                tr(keys::MENU_START_GROUP_CALL_OPTIONS)
            } else {
                tr(keys::Q_AV_VOICE_CHAT_2)
            }
            .to_string()
        } else {
            call.title.clone()
        };
        let mut subtitle = match call.participant_count {
            1 => tr(keys::Q_AV_1_PARTICIPANT).to_string(),
            n => trn(keys::Q_AV_PARTICIPANTS, n),
        };
        if call.record_duration > 0 {
            subtitle.push_str(&tr_with(
                keys::Q_AV_RECORDING,
                &[(
                    "record_duration",
                    &(super::format_helpers::format_record_duration(call.record_duration))
                        .to_string(),
                )],
            ));
        }
        if state == MuteButtonView::Scheduled {
            subtitle = tr_with(
                keys::GROUP_CALL_STARTS_SHORT,
                &[(
                    "when",
                    &(format_starts_in(call.scheduled_start_date as i64)).to_string(),
                )],
            );
        }

        // Video tiles: every stream, yours included; one can be pinned.
        let tiles = self.group_call_tiles(&call, cx);

        let can_invite = call.is_joined && self.group_call_invite_row(&call).is_some();
        let invite_row = can_invite.then(|| {
            div()
                .id("group-call-invite")
                .role(Role::Button)
                .aria_label(tr(keys::GROUP_CALL_INVITE))
                .tab_index(0)
                .h(px(INVITE_ROW_HEIGHT))
                .px(px(16.))
                .rounded(px(12.))
                .flex()
                .items_center()
                .gap(px(15.))
                .cursor_pointer()
                .focus_ring_visible(cx.theme())
                .hover(|style| style.bg(call_chrome::group_raised_over()))
                .on_click(cx.listener(|this, _, _, cx| this.group_call_invite_row_clicked(cx)))
                .child(ported_icon("call-add-member").text_color(rgb(MEMBER_INACTIVE_ICON)))
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(call_chrome::group_muted())
                        .child(tr(keys::GROUP_CALL_INVITE)),
                )
        });

        self.group_call.rows_place = RowsPlace {
            card_child: usize::from(tiles.is_some()),
            rows_top: CARD_PADDING + if can_invite { INVITE_ROW_HEIGHT } else { 0. },
        };
        let rows_height = call.participants.len() as f32 * ROW_HEIGHT;

        let members = div()
            .id("group-call-members")
            .flex_1()
            .min_h_0()
            .mx(px(16.))
            .overflow_y_scroll()
            .track_scroll(&self.group_call.panel_scroll)
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(tiles)
            .child(
                div()
                    .flex_shrink_0()
                    .rounded(px(12.))
                    .bg(call_chrome::group_raised())
                    .overflow_hidden()
                    .py(px(CARD_PADDING))
                    .children(invite_row)
                    .child(
                        members
                            .clone()
                            .cached(StyleRefinement::default().w_full().h(px(rows_height))),
                    )
                    .when(
                        // The first page comes by itself; a refused one, or
                        // more of them, is asked for here.
                        call.is_joined
                            && !call.loaded_all_participants
                            && (call.participants.len() >= 100
                                || call.paging == qiro::state::ParticipantPaging::Failed),
                        |this| {
                            this.child(
                                div()
                                    .id("group-call-more")
                                    // A page is on its way: a click asks for nothing more.
                                    .when(
                                        matches!(
                                            call.paging,
                                            qiro::state::ParticipantPaging::Loading(_)
                                        ),
                                        |this| this.opacity(0.5),
                                    )
                                    .h(px(40.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .role(Role::Button)
                                    .tab_index(0)
                                    .rounded(px(20.))
                                    .pressable(cx.theme())
                                    .text_color(rgb(ACTIVE_FG))
                                    .text_size(px(13.))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.load_more_group_call_participants(cx)
                                    }))
                                    .child(tr(keys::Q_AV_SHOW_MORE)),
                            )
                        },
                    ),
            )
            .when(
                self.call_view().is_some_and(|view| view.chat_shown),
                |this| {
                    this.child(
                        self.group_call_messages_section(div().id("group-call-chat"), &call, cx)
                            .rounded(px(12.))
                            .bg(call_chrome::group_raised())
                            .p(px(10.)),
                    )
                },
            )
            // The last rows scroll clear of the buttons.
            .child(div().flex_none().h(px(CONTROLS_HEIGHT)));

        let header = div()
            .relative()
            .min_h(px(51.))
            .pt(px(7.))
            .pb(px(7.))
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(white())
                    .max_w(px(260.))
                    .truncate()
                    .child(title),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(call_chrome::group_muted())
                    .child(subtitle),
            )
            .children(super::call_conference_ui::e2e_badge(&call))
            .child(
                div()
                    .absolute()
                    .top(px(8.))
                    // Opposite the window's own buttons.
                    .map(|this| {
                        if cfg!(target_os = "macos") {
                            this.right(px(48.))
                        } else {
                            this.left(px(13.))
                        }
                    })
                    .child(self.group_call_menu(&call, cx)),
            );

        // A request that failed (invite, ban, volume, rejoin…).
        let error = self
            .session()
            .and_then(|s| s.calls.group_call_error.clone())
            .map(|error| {
                div()
                    .id("group-call-error")
                    .mx(px(16.))
                    .mb(px(8.))
                    .p(px(10.))
                    .rounded(px(10.))
                    .bg(call_chrome::danger_tint())
                    .text_size(px(13.))
                    .cursor_pointer()
                    .role(Role::Button)
                    .tab_index(0)
                    .pressable(cx.theme())
                    .on_click(cx.listener(|this, _, _, cx| this.dismiss_group_call_error(cx)))
                    .child(error)
            });
        let banner = call.offers_rejoin().then(|| {
            div()
                .id("group-call-rejoin")
                .mx(px(16.))
                .mb(px(8.))
                .p(px(10.))
                .rounded(px(10.))
                .bg(call_chrome::danger_tint())
                .text_size(px(13.))
                .text_color(white())
                .cursor_pointer()
                .role(Role::Button)
                .tab_index(0)
                .pressable(cx.theme())
                .on_click(cx.listener(|this, _, _, cx| this.rejoin_active_group_call(cx)))
                .child(tr(keys::Q_AV_CONNECTION_LOST_CLICK_TO_REJOIN))
        });

        // A conference made with "Create Call Link" opens on its link.
        let link_open = call.conference.as_ref().is_some_and(|c| c.link_open());
        let invite = ((self.invite_open() || link_open) && !self.account.passcode.is_locked())
            .then(|| {
                crate::ui::group_call_ui::call_box(
                    "group-call-invite-overlay",
                    self.group_call_invite_panel(&call, cx).into_any_element(),
                    cx.listener(|this, _, _, cx| {
                        this.close_call_box();
                        this.close_conference_link();
                        cx.notify();
                    }),
                    cx,
                )
            });

        // Rename (`setVideoChatTitle`).
        let rename = self.group_call_rename_overlay(tr(keys::Q_AV_EDIT_TITLE).into(), cx);
        // Streaming with an external app: the server URL and key.
        // The stream key is a secret: not drawn under the lock.
        let stream = call
            .rtmp
            .clone()
            .filter(|_| !self.refused_while_locked())
            .map(|qiro::calls::rtmp_start::RtmpInfo { url, key }| {
                let copy = |id: &'static str, label: &'static str, copied: Key, value: String| {
                    Button::new(id)
                        .label(label)
                        .ghost()
                        .xsmall()
                        .text_color(rgb(ACTIVE_FG))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.copy_rtmp_value(copied, &value, cx)
                        }))
                };
                div()
                    .mx(px(16.))
                    .mb(px(8.))
                    .p(px(10.))
                    .rounded(px(10.))
                    .bg(call_chrome::group_raised())
                    .text_size(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr(keys::Q_AV_STREAM_WITH_ANOTHER_APP)),
                    )
                    .child(
                        div()
                            .text_color(call_chrome::group_muted())
                            .truncate()
                            .child(url.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(4.))
                            .child(copy(
                                "group-call-rtmp-url",
                                tr(keys::GROUP_CALL_RTMP_URL_COPY),
                                keys::Q_AV_RTMP_URL_COPIED,
                                url,
                            ))
                            .child(copy(
                                "group-call-rtmp-key",
                                tr(keys::GROUP_CALL_RTMP_KEY_COPY),
                                keys::Q_AV_RTMP_KEY_COPIED,
                                key,
                            ))
                            .child(
                                Button::new("group-call-rtmp-revoke")
                                    .label(tr(keys::Q_AV_REVOKE_KEY))
                                    .ghost()
                                    .xsmall()
                                    .text_color(rgb(MEMBER_MUTED_ICON))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.replace_video_chat_rtmp_url(cx)
                                    })),
                            ),
                    )
            });
        div()
            .id("group-call-panel")
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(call_chrome::group_surface())
            .text_color(white())
            .child(header)
            .children(banner)
            .children(error)
            .children(self.conference_invite_toast(cx))
            .children(stream)
            .children(self.group_call_join_as_row(&call, cx))
            .child(members)
            .child(self.group_call_controls(&call, state, level, breath, cx))
            .children(invite)
            .children(self.group_call_share_overlay(&call, cx))
            .children(rename)
            .children(self.group_call_settings_overlay(cx))
            .children(self.screen_privacy_overlay(true, cx))
            .into_any_element()
    }

    /// The rename box (`setVideoChatTitle`) over the call window, with
    /// `heading` on top ("Edit live stream title" for a channel).
    pub(super) fn group_call_rename_overlay(
        &self,
        heading: SharedString,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let dialog = self.title_dialog()?;
        Some(crate::ui::group_call_ui::call_box(
            "group-call-title-overlay",
            div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(heading))
                .child(gpui_kit::component::input::Textarea::new(
                    &dialog.title_input,
                ))
                .child(crate::ui::shell::box_buttons(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.))
                        .child(
                            Button::new("group-call-title-cancel")
                                .label(tr(keys::CALL_CANCEL))
                                .ghost()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_group_call_title_dialog(cx)
                                })),
                        )
                        .child(
                            Button::new("group-call-title-save")
                                .label(tr(keys::SETTINGS_SAVE))
                                .primary()
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.save_group_call_title(cx)),
                                ),
                        ),
                ))
                .into_any_element(),
            cx.listener(|this, _, _, cx| this.close_group_call_title_dialog(cx)),
            cx,
        ))
    }
}
