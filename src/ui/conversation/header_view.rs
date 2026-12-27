//! The conversation header's elements: the identity block and the action
//! buttons. `conversation_header` decides what they show; these build it,
//! each in its own function, so no single frame holds every builder step
//! in a debug build (docs/decisions/main-thread-stack.md).

use super::*;
use qiro::lang::{keys, tr};
use qiro::premium_hub::premium_box::StatusOf;

/// Qiro `topBarHeight`.
pub(in crate::ui) const HEADER_HEIGHT: f32 = 54.;
/// Whether the header leads with the chat's photo. Off, as in mokaGram,
/// whose top bar shows only the name and the status line.
const HEADER_SHOWS_PHOTO: bool = false;
/// Qiro's top bar photo (`topBarInfoButton` 52 × 54 around it).
const HEADER_PHOTO: f32 = 42.;

/// What the header's identity block shows.
pub(super) struct HeaderIdentity {
    /// The chat whose photo leads the block, and whether it is Saved
    /// Messages (the bookmark instead of a photo).
    pub(super) avatar: Option<(ChatId, bool)>,
    pub(super) title: String,
    pub(super) verify_icon: Option<ImageSource>,
    pub(super) badges: Vec<qiro::peer_badge::TitleBadge>,
    /// The chat whose emoji status the badges draw.
    pub(super) status_owner: i64,
    pub(super) status_line: Option<String>,
    pub(super) status_accent: bool,
    pub(super) status_indicator: Option<qiro::state::ActivityIndicator>,
    /// The info panel a click on the block opens.
    pub(super) info_target: Option<InfoPanelTarget>,
}

impl QiroApp {
    /// The chat's photo, then the title with its badges over one status
    /// line; a click opens the chat's info when it has one.
    #[inline(never)]
    pub(super) fn conversation_identity(
        &self,
        identity: HeaderIdentity,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let HeaderIdentity {
            avatar,
            title,
            verify_icon,
            badges,
            status_owner,
            status_line,
            status_accent,
            status_indicator,
            info_target,
        } = identity;
        let avatar = avatar.map(|(chat_id, saved)| {
            if saved {
                return super::super::chat_row::saved_messages_avatar(HEADER_PHOTO);
            }
            let name = self
                .session()
                .and_then(|s| s.chats.get(&chat_id.0))
                .map_or_else(|| title.clone(), |chat| chat.title.clone());
            let photo = self.chat_photo_for_row(chat_id);
            super::super::chat_row::chat_avatar(&name, photo.as_deref(), HEADER_PHOTO)
                .into_any_element()
        });
        // The selection bar covers the header, but a playing status is drawn
        // on the animation layer over it: show the still frame meanwhile.
        let under_bar = self
            .session()
            .and_then(|s| s.open_chat_id())
            .is_some_and(|chat| self.selection_motion(chat, cx).1 > 0.);
        let qiro_badge = self
            .qiro_badge(
                crate::ui::status_emoji::StatusSurface::Header,
                status_owner,
                cx,
            )
            .map(|face| super::super::qiro_badge_ui::qiro_badge_element(face, None));
        let name = title.to_string();
        let title_row = div()
            .flex()
            .items_center()
            .gap_1()
            .min_w_0()
            .when_some(verify_icon, |this, path| {
                this.child(super::super::bot_verify_icon::bot_verify_icon(path))
            })
            .children(qiro_badge)
            .child(
                div()
                    .font_semibold()
                    .truncate()
                    .child(super::super::bidi_line::name_line(title)),
            )
            .children(badges.into_iter().map(|badge| {
                let emoji = match badge {
                    qiro::peer_badge::TitleBadge::EmojiStatus(id) if under_bar => {
                        self.status_still(id)
                    }
                    qiro::peer_badge::TitleBadge::EmojiStatus(id) => self.status_glyph(
                        super::super::status_emoji::StatusSurface::Header,
                        status_owner,
                        id,
                        cx,
                    ),
                    _ => None,
                };
                let element = super::super::chat_row::title_badge_element(badge, emoji, None, cx);
                match badge.premium_status() {
                    Some(emoji) => {
                        let of = StatusOf {
                            peer: status_owner,
                            name: name.clone(),
                            emoji,
                        };
                        self.status_click("header-status", element, of, cx)
                    }
                    None => element,
                }
            }));
        div()
            .id("conversation-identity")
            // mokaGram: the empty header beside the name opens the profile too.
            .flex_1()
            .self_stretch()
            .flex()
            .items_center()
            // Qiro: the 42 photo sits 2 into a 52 wide button, the
            // name 8 after it.
            .gap_2()
            .min_w_0()
            // mokaGram's top bar has no photo: the name leads it.
            .when(HEADER_SHOWS_PHOTO, |this| {
                this.children(avatar.map(|photo| div().flex_none().ml(px(2.)).child(photo)))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    // tdesktop `HistoryView::TopBarWidget`: name and status
                    // are both 13, their middles 22 apart.
                    .text_sm()
                    .line_height(px(22.))
                    .when_some(self.density().line_height, |identity, line| {
                        identity.line_height(px(line))
                    })
                    .child(title_row)
                    .when_some(status_line, |this, line| {
                        this.child(conversation_status_line(
                            line,
                            status_accent,
                            status_indicator,
                            cx,
                        ))
                    }),
            )
            .when_some(info_target, |this, target| {
                this.role(gpui_kit::Role::Button)
                    .aria_label(tr(keys::Q_CHAT_OPEN_CONVERSATION_INFORMATION))
                    .tab_index(0)
                    // No hover fill: the name opens the profile as plain
                    // text does in Qiro.
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_profile_modal_target(target, window, cx);
                    }))
            })
            .into_any_element()
    }

    /// The buttons at the header's end: View in Chat, call, search, voice
    /// chat, the info column toggle and the chat menu.
    #[inline(never)]
    pub(super) fn conversation_header_actions(
        &self,
        chat_id: ChatId,
        thread_header: Option<&(String, String, bool)>,
        call_user: Option<i64>,
        info_target: Option<InfoPanelTarget>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Phase C3a: voice-chat affordance for groups/channels — join the
        // live voice chat, or start one when none is live. Signaling only
        // (no audio transport yet).
        let (voice_ok, call) = self
            .session()
            .and_then(|s| s.chats.get(&chat_id.0))
            .map(|c| {
                let kind_ok = matches!(
                    c.kind,
                    ChatKind::BasicGroup { .. } | ChatKind::Supergroup { .. }
                );
                (kind_ok, qiro::state::ChatCall::of(c.video_chat.as_ref()))
            })
            .unwrap_or((false, qiro::state::ChatCall::None));
        let voice_ok =
            voice_ok && thread_header.is_none() && self.chat_call_button_visible(chat_id);
        let view_in_chat = thread_header.is_some_and(|(_, _, comments)| *comments);
        let chat_search_open = self.chat_search_is_open();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .when(view_in_chat, |this| {
                this.child(thread_view_in_chat_button(cx))
            })
            .when_some(call_user, |this, user_id| {
                this.child(chat_call_button(user_id, cx))
            })
            .child(chat_find_button(chat_search_open, cx))
            .when(voice_ok, |this| {
                this.child(self.chat_voice_chat_button(chat_id, call, cx))
            })
            // Telegram Desktop's third-column toggle: shows or hides the
            // chat's info panel.
            .when_some(info_target, |this, target| {
                let open = self
                    .session()
                    .is_some_and(|s| s.users_state.open_info_panel == Some(target))
                    && !self.profile_modal_active();
                this.child(chat_info_toggle(target, open, cx))
            })
            .children(self.header_menu(cx))
            .into_any_element()
    }
}

/// The status line under the title: activity, presence or a note.
#[inline(never)]
fn conversation_status_line(
    line: String,
    accent: bool,
    indicator: Option<qiro::state::ActivityIndicator>,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    div()
        .id("conversation-status")
        .flex()
        .items_center()
        .text_color(if accent {
            cx.theme().primary
        } else {
            cx.theme().muted_foreground
        })
        .when_some(indicator, |this, indicator| {
            this.child(super::super::activity_indicator::activity_indicator(
                indicator,
                cx.theme().primary,
                "header-activity".into(),
            ))
        })
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(super::super::bidi_line::one_line_plain(line)),
        )
        .into_any_element()
}

#[inline(never)]
fn thread_view_in_chat_button(cx: &mut Context<QiroApp>) -> AnyElement {
    Button::new("thread-view-in-chat")
        .label(tr(keys::Q_CHAT_VIEW_IN_CHAT))
        .ghost()
        .tooltip(tr(keys::Q_CHAT_SHOW_THE_POST_IN_THE))
        .accessibility_label(tr(keys::Q_CHAT_VIEW_IN_CHAT))
        .on_click(cx.listener(|this, _, _, cx| {
            this.view_thread_in_chat(cx);
        }))
        .into_any_element()
}

#[inline(never)]
fn chat_call_button(user_id: i64, cx: &mut Context<QiroApp>) -> AnyElement {
    top_bar_button(Button::new("chat-call").icon(IconName::Phone))
        .tooltip(tr(keys::Q_CHAT_CALL))
        .accessibility_label(tr(keys::Q_CHAT_CALL))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.start_call_for_user(user_id, false, cx);
        }))
        .into_any_element()
}

#[inline(never)]
fn chat_find_button(open: bool, cx: &mut Context<QiroApp>) -> AnyElement {
    top_bar_button(Button::new("chat-find").icon(if open { IconName::X } else { IconName::Search }))
        .tooltip(if open {
            tr(keys::Q_CHAT_CLOSE_SEARCH)
        } else {
            tr(keys::Q_CHAT_SEARCH_THIS_CHAT)
        })
        .accessibility_label(tr(keys::Q_CHAT_SEARCH_THIS_CHAT))
        .on_click(cx.listener(|this, _, window, cx| {
            if this.chat_search_is_open() {
                this.close_chat_search_ui(window, cx);
            } else {
                this.open_chat_search_ui(window, cx);
            }
        }))
        .into_any_element()
}

#[inline(never)]
fn chat_info_toggle(target: InfoPanelTarget, open: bool, cx: &mut Context<QiroApp>) -> AnyElement {
    top_bar_button(Button::new("chat-info-toggle").icon(IconName::PanelRight))
        // tdesktop `topBarInfoActive`: the open column tints the icon only.
        .when(open, |button| button.text_color(cx.theme().primary))
        .tooltip(if open {
            tr(keys::Q_CHAT_HIDE_INFO)
        } else {
            tr(keys::Q_CHAT_SHOW_INFO)
        })
        .accessibility_label(tr(keys::Q_CHAT_TOGGLE_CHAT_INFO))
        .on_click(cx.listener(move |this, _, window, cx| {
            if open {
                this.close_info_panel(cx);
            } else {
                // The centered card gives way to the column.
                this.dismiss_profile_modal();
                this.open_info_panel_target(target, window, cx);
            }
        }))
        .into_any_element()
}

/// A chat top bar icon button the size of tdesktop's (`topBarSearch`:
/// a 40 px round ripple), with a 20 px icon.
pub(in crate::ui) fn top_bar_button(button: Button) -> Button {
    button
        .ghost()
        .with_size(px(40.))
        .icon_size(px(20.))
        .rounded_full()
}
