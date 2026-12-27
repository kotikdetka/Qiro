//! Choosing one of your chats in a box (tdesktop `PeerListBox`,
//! `AddBotToGroupBoxController`): the search field stays on top, the rows
//! scroll under it, each with the photo, the name and what the chat is.
#![deny(clippy::indexing_slicing)]

use super::person_row::{PERSON_AVATAR, Pick, avatar_with_check, person_row, pick_row};
use crate::ui::app::QiroApp;
use crate::ui::chat_row::{chat_avatar, saved_messages_avatar};
use crate::ui::pressable::{PressableDiv, row_icon};
use crate::ui::search_ui::peer_status;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu};
use gpui_kit::component::{ActiveTheme, StyledExt, v_virtual_list};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr, tr_with};
use qiro::telegram::envelope::ChatKind;
use std::rc::Rc;

/// The heights of a section's heading and of a chat's row.
const HEADING: f32 = 28.;
const ROW: f32 = 56.;
/// The search field and the air under it.
const FIELD: f32 = 40.;
const FIELD_GAP: f32 = 8.;

/// What a row says about its chat besides the name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::ui) enum Mark {
    #[default]
    None,
    /// Chosen: the check on the photo.
    Chosen,
    /// Verified by the bot the box is about.
    Verified,
    /// Pinned over the others.
    Pinned,
}

/// One chat of the list. Rows of one `section` stand together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) struct PickChat {
    pub id: i64,
    pub title: String,
    pub section: Option<&'static str>,
    pub mark: Mark,
}

impl PickChat {
    pub(in crate::ui) fn new(id: i64, title: String) -> Self {
        Self {
            id,
            title,
            section: None,
            mark: Mark::None,
        }
    }
}

/// One line of the drawn list.
enum Line {
    Heading(&'static str),
    Chat(PickChat),
}

type OnPick = Rc<dyn Fn(&mut QiroApp, i64, &mut Window, &mut Context<QiroApp>)>;
type RowMenu = Rc<dyn Fn(i64, PopupMenu) -> PopupMenu>;

/// The list with its search field. `row_id` names the rows.
#[derive(IntoElement)]
pub(in crate::ui) struct ChatPicker {
    app: Entity<QiroApp>,
    row_id: &'static str,
    chats: Vec<PickChat>,
    none: &'static str,
    not_found: &'static str,
    on_pick: OnPick,
    menu: Option<RowMenu>,
}

impl ChatPicker {
    pub(in crate::ui) fn new(
        app: Entity<QiroApp>,
        row_id: &'static str,
        chats: Vec<PickChat>,
        on_pick: impl Fn(&mut QiroApp, i64, &mut Window, &mut Context<QiroApp>) + 'static,
    ) -> Self {
        Self {
            app,
            row_id,
            chats,
            none: tr(keys::BOT_NO_CHATS),
            not_found: tr(keys::BOT_CHATS_NOT_FOUND),
            on_pick: Rc::new(on_pick),
            menu: None,
        }
    }

    /// What a right click on a chat offers.
    pub(in crate::ui) fn menu(
        mut self,
        menu: impl Fn(i64, PopupMenu) -> PopupMenu + 'static,
    ) -> Self {
        self.menu = Some(Rc::new(menu));
        self
    }

    /// What the list says with no chats, and with none that match.
    pub(in crate::ui) fn texts(mut self, none: &'static str, not_found: &'static str) -> Self {
        self.none = none;
        self.not_found = not_found;
        self
    }
}

/// The chats `query` finds, each with the heading that opens its section.
fn found<'a>(chats: &'a [PickChat], query: &str) -> Vec<(Option<&'static str>, &'a PickChat)> {
    let mut last = None;
    chats
        .iter()
        .filter(|chat| qiro::lang::search::matches(query, &[&chat.title]))
        .map(|chat| {
            let heading = chat.section.filter(|_| chat.section != last);
            last = chat.section;
            (heading, chat)
        })
        .collect()
}

impl RenderOnce for ChatPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let input = window.use_keyed_state(
            SharedString::from(format!("{}-search", self.row_id)),
            cx,
            |window, cx| {
                let state = TextareaState::new(window, cx)
                    .placeholder(tr(keys::PARTICIPANT_FILTER))
                    .auto_grow(1, 1)
                    .submit_on_enter(false);
                state.focus(window, cx);
                state
            },
        );
        let query = input.read(cx).value().to_string();
        let rows = found(&self.chats, &query);
        let muted = cx.theme().muted_foreground;
        // The box's own bound (`scrollable_dialog_content`) less the field,
        // so the field stays while the rows scroll.
        let room = (window.viewport_size().height - px(188. + FIELD + FIELD_GAP)).max(px(80.));
        let empty = rows.is_empty().then(|| {
            let text = if self.chats.is_empty() {
                self.none
            } else {
                self.not_found
            };
            div()
                .h(px(100.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.))
                .text_color(muted)
                .child(text)
        });
        let lines: Vec<Line> = rows
            .into_iter()
            .flat_map(|(heading, chat)| {
                [heading.map(Line::Heading), Some(Line::Chat(chat.clone()))]
            })
            .flatten()
            .collect();
        let heights = lines.iter().map(|line| match line {
            Line::Heading(_) => size(px(0.), px(HEADING)),
            Line::Chat(_) => size(px(0.), px(ROW)),
        });
        let heights = Rc::new(heights.collect::<Vec<_>>());
        let all = heights.iter().fold(px(0.), |sum, line| sum + line.height);
        let (row_id, on_pick, menu) = (self.row_id, self.on_pick, self.menu);
        // Only the rows in sight are made: people have thousands of chats.
        let list = (!lines.is_empty()).then(|| {
            v_virtual_list(
                self.app,
                SharedString::from(format!("{row_id}-list")),
                heights,
                move |this: &mut QiroApp, range, _, cx| {
                    lines
                        .get(range)
                        .unwrap_or_default()
                        .iter()
                        .map(|line| match line {
                            Line::Heading(text) => div()
                                .h(px(HEADING))
                                .flex()
                                .items_center()
                                .px_2()
                                .text_size(px(13.))
                                .font_semibold()
                                .text_color(cx.theme().muted_foreground)
                                .child(*text)
                                .into_any_element(),
                            Line::Chat(chat) => {
                                let (id, on_pick) = (chat.id, on_pick.clone());
                                let row = this
                                    .chat_pick_row((row_id, id.unsigned_abs()), chat, cx)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        on_pick(this, id, window, cx)
                                    }));
                                match menu.clone() {
                                    Some(items) => row
                                        .context_menu(move |menu, _, _| items(id, menu))
                                        .into_any_element(),
                                    None => row.into_any_element(),
                                }
                            }
                        })
                        .collect::<Vec<_>>()
                },
            )
            .w_full()
            .h(all.min(room))
        });
        div()
            .flex()
            .flex_col()
            .gap(px(FIELD_GAP))
            .child(
                Textarea::new(&input)
                    .aria_label(tr(keys::PARTICIPANT_FILTER))
                    .h(px(FIELD)),
            )
            .children(empty)
            .children(list)
    }
}

impl QiroApp {
    /// The photo and the status line of a chat, or of a person there is no
    /// chat with yet (a private chat has its person's id).
    fn peer_face(&self, id: i64, title: &str) -> (AnyElement, String) {
        let session = self.session();
        let Some((session, chat)) = session.and_then(|s| Some((s, s.chats.get(&id)?))) else {
            let status = session
                .and_then(|s| s.user(id))
                .map(qiro::profile_cover::status_line)
                .unwrap_or_default();
            return (self.user_avatar(id, title, PERSON_AVATAR), status);
        };
        let status = match chat.kind {
            ChatKind::Supergroup { is_channel, .. } => tr(if is_channel {
                keys::CHANNEL_STATUS
            } else {
                keys::GROUP_STATUS
            })
            .to_string(),
            _ => peer_status(session, chat).0,
        };
        if session.is_saved_messages(chat.id) {
            return (saved_messages_avatar(PERSON_AVATAR), status);
        }
        let photo = self.chat_photo_for_row(chat.id);
        let avatar = chat_avatar(title, photo.as_deref(), PERSON_AVATAR);
        (avatar.into_any_element(), status)
    }

    /// A chat or a person in a list that is not itself a button; the caller
    /// adds what stands at the end.
    pub(in crate::ui) fn peer_row(
        &self,
        row: (&'static str, u64),
        id: i64,
        title: String,
        cx: &App,
    ) -> Stateful<Div> {
        let (avatar, status) = self.peer_face(id, &title);
        person_row(row, avatar, title, status, cx)
    }

    /// A chat or a person of a list where several are ticked: a click
    /// anywhere on the row flips the check on the avatar.
    pub(in crate::ui) fn peer_pick_row(
        &self,
        row: (&'static str, u64),
        id: i64,
        title: String,
        ticked: bool,
        on_click: impl Fn(&bool, &mut Window, &mut App) + 'static,
        cx: &App,
    ) -> Stateful<Div> {
        let (avatar, status) = self.peer_face(id, &title);
        let pick = Pick {
            name: title.into(),
            status: status.into(),
            ticked,
            ..Pick::default()
        };
        pick_row(row, row.1, avatar, pick, on_click, cx)
    }

    /// [`Self::peer_row`] with a line of its own instead of the status.
    pub(in crate::ui) fn peer_row_with(
        &self,
        row: (&'static str, u64),
        id: i64,
        title: String,
        line: impl Into<SharedString>,
        cx: &App,
    ) -> Stateful<Div> {
        let (avatar, _) = self.peer_face(id, &title);
        person_row(row, avatar, title, line, cx)
    }

    /// One chat of a picker (`peerListBoxItem`); the caller adds `on_click`.
    pub(in crate::ui) fn chat_pick_row(
        &self,
        row: (&'static str, u64),
        chat: &PickChat,
        cx: &App,
    ) -> Stateful<Div> {
        let (avatar, status) = self.peer_face(chat.id, &chat.title);
        let chosen = chat.mark == Mark::Chosen;
        let avatar = avatar_with_check(("pick-check", row.1), avatar, PERSON_AVATAR, chosen, cx);
        let label = match chat.mark {
            Mark::Verified => tr_with(keys::Q_MEDIA_VERIFIED, &[("name", &chat.title)]),
            Mark::Chosen => format!("{}, {}", chat.title, tr(keys::Q_OPS_SELECTED)),
            Mark::Pinned | Mark::None => chat.title.clone(),
        };
        person_row(
            row,
            avatar.into_any_element(),
            chat.title.clone(),
            status,
            cx,
        )
        .role(Role::Button)
        .aria_label(label)
        .tab_index(0)
        .pressable(cx.theme())
        .when(chat.mark == Mark::Verified, |row| {
            row.child(row_icon(IconName::BadgeCheck).text_color(cx.theme().primary))
        })
        .when(chat.mark == Mark::Pinned, |row| {
            row.child(row_icon(IconName::Pin).text_color(cx.theme().muted_foreground))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // gpui brings its own `test` attribute; this one is plain.
    use core::prelude::v1::test;

    #[test]
    fn a_heading_opens_each_section_that_has_a_match() {
        let chat = |id, title: &str, section| PickChat {
            section: Some(section),
            ..PickChat::new(id, title.into())
        };
        let chats = [
            chat(1, "News", "channels"),
            chat(2, "Family", "groups"),
            chat(3, "Football news", "groups"),
        ];
        let shown = |query| -> Vec<(Option<&str>, i64)> {
            found(&chats, query)
                .into_iter()
                .map(|(heading, chat)| (heading, chat.id))
                .collect()
        };
        assert_eq!(
            shown(""),
            [(Some("channels"), 1), (Some("groups"), 2), (None, 3)]
        );
        assert_eq!(shown("foot"), [(Some("groups"), 3)]);
        assert!(shown("zzz").is_empty());
    }
}
