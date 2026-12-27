//! «Источник музыки»: the search «Из чатов» kept to one chat, with the
//! chats used most pinned on top (Mokagram's `music_source_picker`).
use super::rows::{pill_button, spinner};
use super::*;
use crate::ui::chrome::chat_picker::{ChatPicker, Mark, PickChat};
use crate::ui::history::fast_share::VERIFY_CODES_USER_ID;
use crate::ui::scroll_load::NEAR_END_PX;
use crate::ui::shell::{DialogKind, QiroShell, dialog_title, one_shot_dialog_content};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::menu::PopupMenuItem;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use qiro::ids::{AccountKey, ChatId};
use qiro::music_sources::MusicSources;
use qiro::settings::{AccountPaths, safe_app_root};
use qiro::state::{SearchStateView, Session, SharedMediaTab};
use qiro::telegram::envelope::ChatKind;

/// The open box: whose pins it shows.
pub(in crate::ui) struct MusicSourceBox {
    account: AccountKey,
    sources: MusicSources,
}

#[cfg(feature = "demo-capture")]
impl MusicSourceBox {
    /// A pin that is not written to the disk.
    pub(super) fn pin_for_demo(&mut self, chat: i64) {
        self.sources.toggle(chat);
    }
}

fn source_paths(account: &AccountKey) -> Option<AccountPaths> {
    safe_app_root().map(|root| AccountPaths::for_root(&root, account))
}

fn source_title(session: &Session, id: ChatId) -> Option<String> {
    if session.is_saved_messages(id) {
        return Some(tr(keys::SAVED_MESSAGES).into());
    }
    Some(session.chats.get(&id.0)?.title.clone())
}

/// The pinned chats, then the chat list; without those that hold no music
/// or cannot be searched on the server.
fn source_chats(session: &Session, pinned: &[i64]) -> Vec<PickChat> {
    let current = session.search.search.within;
    let listed = session.ordered_chats().into_iter().map(|chat| chat.id.0);
    pinned
        .iter()
        .copied()
        .chain(listed.filter(|id| !pinned.contains(id)))
        .filter_map(|id| {
            let chat = session.chats.get(&id)?;
            let searched = match &chat.kind {
                ChatKind::Secret { .. } => false,
                ChatKind::Private { user_id } => user_id.0 != VERIFY_CODES_USER_ID,
                _ => true,
            };
            if !searched || session.is_replies_chat(chat.id) {
                return None;
            }
            let mark = if current == Some(chat.id) {
                Mark::Chosen
            } else if pinned.contains(&id) {
                Mark::Pinned
            } else {
                Mark::None
            };
            Some(PickChat {
                mark,
                ..PickChat::new(id, source_title(session, chat.id)?)
            })
        })
        .collect()
}

impl QiroApp {
    /// The chip under the field: which chat is searched, and the way back
    /// to all of them.
    pub(super) fn music_source_chip(&self, cx: &mut Context<Self>) -> AnyElement {
        let look = self.music_theme(cx);
        let theme = &*look;
        let over = theme.secondary_hover;
        let chosen = self.session().and_then(|session| {
            let id = session.search.search.within?;
            source_title(session, id)
        });
        let on = chosen.is_some();
        let label: SharedString = match &chosen {
            Some(name) => tr_with(keys::Q_MUSIC_SOURCE_CHAT, &[("name", name)]).into(),
            None => tr(keys::Q_MUSIC_SOURCE_PICK).into(),
        };
        let chip = div()
            .id("music-source-chip")
            .h(px(32.))
            .px(px(12.))
            .min_w_0()
            .max_w(px(360.))
            .rounded(px(16.))
            .flex()
            .items_center()
            .text_size(px(14.))
            .cursor_pointer()
            .role(Role::Button)
            .aria_label(label.clone())
            .tab_index(0)
            .bg(if on { theme.secondary } else { theme.popover })
            .when(on, |chip| chip.text_color(theme.primary))
            .hover(move |s| s.bg(over))
            .on_click(cx.listener(|this, _, _, cx| this.open_music_source(cx)))
            .child(div().min_w_0().truncate().child(label));
        let clear = on.then(|| {
            div()
                .id("music-source-all")
                .size(px(32.))
                .flex_none()
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .role(Role::Button)
                .aria_label(tr(keys::Q_MUSIC_SOURCE_ALL))
                .tab_index(0)
                .text_color(theme.muted_foreground)
                .hover(move |s| s.bg(over))
                .on_click(cx.listener(|this, _, _, cx| this.pick_music_source(None, cx)))
                .child(Icon::new(IconName::X).size(px(16.)))
        });
        div()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(chip)
            .children(clear)
            .into_any_element()
    }

    pub(super) fn open_music_source(&mut self, cx: &mut Context<Self>) {
        let Some(account) = self.session().map(|session| session.account.clone()) else {
            return;
        };
        let sources = source_paths(&account)
            .map(|paths| MusicSources::load(&paths))
            .unwrap_or_default();
        self.message_ui.music_source = Some(MusicSourceBox { account, sources });
        cx.notify();
    }

    fn close_music_source(&mut self, cx: &mut Context<Self>) {
        self.message_ui.music_source = None;
        cx.notify();
    }

    fn pin_music_source(&mut self, chat: i64, cx: &mut Context<Self>) {
        if let Some(open) = self.message_ui.music_source.as_mut() {
            open.sources.toggle(chat);
            if let Some(paths) = source_paths(&open.account) {
                open.sources.save(&paths);
            }
        }
        cx.notify();
    }

    /// Search `chat` only, or every chat.
    pub(super) fn pick_music_source(&mut self, chat: Option<ChatId>, cx: &mut Context<Self>) {
        let failed = if let Some(live) = self.live.as_mut() {
            live.driver.search_within(chat).is_err()
        } else {
            if let Some(session) = self.demo_session.as_mut() {
                session.search.search.within = chat;
            }
            false
        };
        if failed {
            self.set_note(StatusNote::error(tr(keys::Q_NOTES_FAILED_SEARCH_FILTERS)));
        }
        self.rebuild_music(cx);
    }

    /// What the search «Из чатов» found.
    pub(super) fn music_chat_finds(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.music_theme(cx);
        let muted = theme.muted_foreground;
        let Some((status, within)) = self.session().map(|session| {
            let search = &session.search.search;
            (search.messages_status(), search.within)
        }) else {
            return div().into_any_element();
        };
        let body = match status {
            SearchStateView::Searching => pages::note(tr(keys::Q_MUSIC_SEARCHING).into(), muted)
                .child(div().mt(px(12.)).child(spinner(24., muted))),
            SearchStateView::Failed => {
                let retry = pill_button("music-retry", tr(keys::STORY_UPLOAD_RETRY), 140., &theme);
                pages::note(tr(keys::Q_CHAT_COULD_NOT_LOAD_MORE_RESULTS).into(), muted).child(
                    retry.mt(px(12.)).on_click(
                        cx.listener(move |this, _, _, cx| this.pick_music_source(within, cx)),
                    ),
                )
            }
            SearchStateView::Empty => {
                let query = self.music_query(cx);
                let text = if query.is_empty() {
                    tr(keys::Q_MUSIC_NO_TRACKS).into()
                } else {
                    tr_with(keys::Q_MUSIC_NOTHING_FOUND, &[("query", &query)]).into()
                };
                pages::note(text, muted)
            }
            _ => {
                // Look again once this frame is laid out: near the end, or
                // when the page left the list short of the view.
                self.defer_screen(cx, |this, cx| this.page_music_finds(cx));
                div()
                    .px(px(cards::SIDE))
                    .children(self.search_media_block(SharedMediaTab::Music, cx))
                    .children(self.search_load_more_row(cx))
            }
        };
        body.into_any_element()
    }

    fn page_music_finds(&mut self, cx: &mut Context<Self>) {
        let near = self
            .music
            .list
            .estimated_distance_to_edges()
            .is_some_and(|(_, below, _)| below <= px(NEAR_END_PX));
        let due = self.session().is_some_and(|session| {
            let tabs = &session.search.search.tabs;
            tabs.has_more() && !tabs.loading_more() && !tabs.more_failed()
        });
        // A demo has nobody to ask, and asking would draw it again for ever.
        if near && due && self.live.is_some() {
            self.load_more_search_ui(cx);
        }
    }

    fn build_music_source_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::MusicSource, |this, _, cx| {
                this.close_music_source(cx);
            });
        app.update(cx, |this, cx| {
            let Some(open) = &this.message_ui.music_source else {
                return dialog.on_close(on_close);
            };
            let pinned = open.sources.pinned.clone();
            let chats = this
                .session()
                .map(|session| source_chats(session, &pinned))
                .unwrap_or_default();
            let owner = cx.weak_entity();
            let picker = ChatPicker::new(
                cx.entity(),
                "music-source",
                chats,
                |this, id, window, cx| {
                    this.close_music_source(cx);
                    this.pick_music_source(Some(ChatId(id)), cx);
                    this.close_kit_dialog_if_done(DialogKind::MusicSource, window, cx);
                },
            )
            .menu(move |id, menu| {
                let owner = owner.clone();
                let label = if pinned.contains(&id) {
                    keys::Q_MUSIC_SOURCE_UNPIN
                } else {
                    keys::Q_MUSIC_SOURCE_PIN
                };
                menu.item(PopupMenuItem::new(tr(label)).icon(IconName::Pin).on_click(
                    move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                        let _ = owner.update(cx, |this, cx| this.pin_music_source(id, cx));
                    },
                ))
            });
            let footer = div().flex().justify_end().child(
                Button::new("music-source-cancel")
                    .label(tr(keys::CANCEL))
                    .ghost()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.close_music_source(cx);
                        this.close_kit_dialog_if_done(DialogKind::MusicSource, window, cx);
                    })),
            );
            dialog
                .overlay(true)
                .title(dialog_title(tr(keys::Q_MUSIC_SOURCE)))
                .content(one_shot_dialog_content(picker.into_any_element()))
                .footer(footer)
                .on_close(on_close)
        })
    }
}

crate::ui::shell::register_dialogs! {
    MusicSource => DialogSpec::new(
        5468,
        |app| app.message_ui.music_source.is_some(),
        QiroApp::build_music_source_dialog,
    )
    .per_window()
    .close(|app, _, cx| app.close_music_source(cx)),
}
