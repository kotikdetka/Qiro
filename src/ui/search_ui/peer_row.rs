//! The short chat rows of the search (tdesktop `recentPeersItem`,
//! dialogs/dialogs.style:725): Recent, the Channels tab and the Apps tab.
//! 56 high with a 42 photo; the name over what the chat is (last seen, the
//! members), or alone in the middle when there is nothing to say.

use super::super::chat_row::{
    BadgeInk, chat_avatar, chat_unread_indicator,
    row_badges::{open_app_button, row_badges},
    saved_messages_avatar, title_badge_element, with_presence_dot,
};
use super::super::status_emoji::StatusSurface;
use super::*;
use qiro::peer_badge::TitleBadge;
use qiro::state::ChatSummary;
use qiro::telegram::envelope::ChatKind;

/// `recentPeersItem.height`.
const ROW: f32 = 56.;
/// `recentPeersItem.photoSize`.
const PHOTO: f32 = 42.;

/// A results section's title (`searchedBarLabel`): 13 regular, grey, 14
/// from the column's edge, in a 28 bar.
pub(in crate::ui) fn search_section_heading(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .h(px(28.))
        .flex()
        .items_center()
        .px(px(14.))
        .text_size(px(13.))
        .text_color(cx.theme().muted_foreground)
        .child(div().min_w_0().truncate().child(text.into()))
}

/// The grey text link at the right of a section's title (`searchedBarLink`).
pub(in crate::ui) fn search_section_link(
    id: &'static str,
    label: impl Into<SharedString>,
    cx: &App,
) -> Button {
    let grey = cx.theme().muted_foreground;
    Button::new(id)
        .custom(
            ButtonCustomVariant::new(cx)
                .foreground(grey)
                .hover_foreground(grey),
        )
        .flex_none()
        .h(px(28.))
        .px(px(14.))
        .text_size(px(13.))
        .child(label.into())
}

/// What a chat is, under its name (`RecentRow`): the people of a group or
/// channel, or when a user was last seen. Empty for Saved Messages and
/// Replies. The flag is "online", drawn in the accent.
pub(in crate::ui) fn peer_status(session: &Session, chat: &ChatSummary) -> (String, bool) {
    if session.is_saved_messages(chat.id) || session.is_replies_chat(chat.id) {
        return (String::new(), false);
    }
    match chat.kind {
        ChatKind::Private { user_id } | ChatKind::Secret { user_id, .. } => session
            .user(user_id.0)
            .map(|user| {
                (
                    qiro::profile_cover::status_line(user),
                    session.chat_peer_online(chat),
                )
            })
            .unwrap_or_default(),
        ChatKind::BasicGroup { .. } | ChatKind::Supergroup { .. } => {
            let line = match session.group_member_counts(chat) {
                Some((count, _)) if count > 0 => {
                    qiro::inline_members::member_status_line(count, chat.is_channel(), 0)
                }
                _ if chat.is_channel() => tr(keys::Q_MEDIA_NOUN_CHANNEL).to_string(),
                _ => tr(keys::GROUP_STATUS).to_string(),
            };
            (line, false)
        }
        ChatKind::Unknown => (String::new(), false),
    }
}

/// The second line of a chat found by its public name: "@name, 1 200
/// subscribers" (`paintPeerSearchResult`). `None` without a public name.
pub(super) fn public_line(session: &Session, chat: &ChatSummary) -> Option<String> {
    let name = match chat.kind {
        ChatKind::Private { user_id } => Some(session.user(user_id.0)?.username.as_str()),
        ChatKind::Supergroup { supergroup_id, .. } => session.supergroup_username(supergroup_id),
        _ => None,
    }
    .filter(|name| !name.is_empty())?;
    Some(match session.group_member_counts(chat) {
        Some((count, _)) if count > 0 => {
            let people = qiro::inline_members::member_status_line(count, chat.is_channel(), 0);
            format!("@{name}, {people}")
        }
        _ => format!("@{name}"),
    })
}

impl QiroApp {
    /// One short row of a chat. `status` replaces what the row says under
    /// the name by itself.
    pub(in crate::ui) fn search_peer_row(
        &self,
        id: impl Into<ElementId>,
        chat_id: ChatId,
        title: String,
        status: Option<String>,
        cx: &mut Context<Self>,
        on_pick: impl Fn(&mut QiroApp, &mut Window, &mut Context<QiroApp>) + 'static,
    ) -> Stateful<Div> {
        let session = self.session();
        let chat = session.and_then(|s| s.chats.get(&chat_id.0));
        let (status, online) = match (status, session.zip(chat)) {
            (Some(status), _) => (status, false),
            (None, Some((session, chat))) => peer_status(session, chat),
            (None, None) => (String::new(), false),
        };
        let avatar = if session.is_some_and(|s| s.is_saved_messages(chat_id)) {
            saved_messages_avatar(PHOTO)
        } else {
            let photo = self.chat_photo_for_row(chat_id);
            chat_avatar(&title, photo.as_deref(), PHOTO).into_any_element()
        };
        let badge = session
            .zip(chat)
            .and_then(|(session, chat)| session.chat_title_badge(chat))
            .map(|badge| {
                let emoji = match badge {
                    TitleBadge::EmojiStatus(emoji) => {
                        self.status_glyph(StatusSurface::ListRow, chat_id.0, emoji, cx)
                    }
                    _ => None,
                };
                title_badge_element(badge, emoji, None, cx)
            });
        let qiro_badge = self.list_qiro_badge(chat_id, cx);
        let muted = cx.theme().muted_foreground;
        let unread = chat
            .and_then(|chat| chat_unread_indicator(chat).map(|unread| (unread, chat.is_muted())));
        // The unread counter, else the button of a bot's mini app
        // (`RecentRow::rightActionPaint`).
        let trailing = match (unread, chat.map(|chat| &chat.kind)) {
            (Some((unread, is_muted)), _) => Some(
                row_badges(
                    ("search-peer-unread", chat_id.0 as u64).into(),
                    false,
                    BadgeInk::Own,
                    muted,
                    is_muted,
                    Some(unread),
                    false,
                    false,
                    1.,
                )
                .into_any_element(),
            ),
            (None, Some(ChatKind::Private { user_id })) => {
                let bot = user_id.0;
                session
                    .and_then(|s| s.user(bot))
                    .is_some_and(|user| user.has_main_web_app)
                    .then(|| {
                        open_app_button(("search-peer-open-app", chat_id.0 as u64), None)
                            .mr(px(6.))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.open_main_web_app(bot, "", cx);
                            }))
                            .into_any_element()
                    })
            }
            _ => None,
        };
        let status_ink = if online {
            Hsla::from(crate::ui::accent_strong())
        } else {
            muted
        };
        div()
            .id(id)
            .group(crate::ui::chat_row::PRESENCE_ROW)
            .flex()
            .items_center()
            .flex_none()
            .h(px(ROW))
            .gap(px(12.))
            .px(px(10.))
            .role(gpui_kit::Role::Button)
            .aria_label(if status.is_empty() {
                title.clone()
            } else {
                format!("{title} · {status}")
            })
            .tab_index(0)
            .cursor_pointer()
            .rounded(px(18.))
            .pressable(cx.theme())
            .on_click(cx.listener(move |this, _, window, cx| on_pick(this, window, cx)))
            .child(with_presence_dot(avatar, online, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .children(qiro_badge)
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_semibold()
                                    .child(super::super::bidi_line::name_line(title)),
                            )
                            .children(badge),
                    )
                    .when(!status.is_empty(), |this| {
                        this.child(
                            div()
                                .truncate()
                                .text_color(status_ink)
                                .child(super::super::bidi_line::one_line_plain(status)),
                        )
                    }),
            )
            .children(trailing)
    }

    /// [`Self::search_peer_row`] of a chat that opens it.
    pub(super) fn search_chat_peer_row(
        &self,
        id: impl Into<ElementId>,
        chat_id: ChatId,
        title: String,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.search_peer_row(id, chat_id, title, None, cx, move |this, window, cx| {
            this.select_search_chat(chat_id, window, cx);
            this.focus_clicked_chat(chat_id, window, cx);
        })
    }
}
