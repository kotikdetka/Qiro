//! «История удалённых и правок» of the chat menu: what `qiro::kept_history`
//! holds of one chat, deleted messages on one tab and the texts before
//! edits on the other (mokaGram `mokagram_history_ui.cpp` `HistoryBox`).
#![deny(clippy::indexing_slicing)]

use super::super::QiroApp;
use super::super::settings_window::rows::card_note;
use super::deleted_page::{LISTED, holds};
use crate::ui::chrome::list_parts::search_field;
use crate::ui::media_panel::{segment_pill, segment_track};
use crate::ui::shell::{DialogKind, QiroShell, dialog_title, one_shot_dialog_content};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::*;
use gpui_kit::prelude::*;
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr};

/// What a kept copy's card stands for, and where it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kept {
    /// A deleted message on the settings page, where chats are mixed.
    AnyChat,
    /// A deleted message in the chat's own box.
    Deleted,
    /// A text before an edit, in the chat's own box.
    Edited,
}

/// The open box: whose history, which tab and how much of it is listed.
pub(in crate::ui) struct KeptBox {
    chat: ChatId,
    tab: Kept,
    listed: usize,
    search: Entity<InputState>,
}

impl QiroApp {
    pub(in crate::ui) fn open_kept_box(
        &mut self,
        chat: ChatId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(tr(keys::Q_EXTRAS_SECTION_SEARCH))
                .search_field()
        });
        let scope = self.windows.scope;
        cx.subscribe(&search, move |this, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                this.in_window_scope(scope, cx, |this, cx| {
                    if let Some(open) = this.message_ui.kept_box.as_mut() {
                        open.listed = LISTED;
                    }
                    cx.notify();
                });
            }
        })
        .detach();
        self.message_ui.kept_box = Some(KeptBox {
            chat,
            tab: Kept::Deleted,
            listed: LISTED,
            search,
        });
        cx.notify();
    }

    pub(super) fn close_kept_box(&mut self, cx: &mut Context<Self>) {
        self.message_ui.kept_box = None;
        cx.notify();
    }

    fn build_kept_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::KeptHistory, |this, _, cx| {
                this.close_kept_box(cx);
            });
        app.update(cx, |this, cx| {
            let Some(open) = this.message_ui.kept_box.as_ref() else {
                return dialog.on_close(on_close);
            };
            let (tab, listed) = (open.tab, open.listed);
            let search = open.search.clone();
            let query = search.read(cx).value().trim().to_lowercase();
            let mut copies = match tab {
                Kept::Edited => qiro::kept_history::edits_in(open.chat.0),
                Kept::AnyChat | Kept::Deleted => {
                    let mut copies = qiro::kept_history::deleted_copies();
                    copies.retain(|copy| copy.chat_id == open.chat.0);
                    copies
                }
            };
            copies.retain(|copy| {
                (query.is_empty() || holds(copy, &query))
                    && this
                        .session()
                        .is_some_and(|session| session.owns_copy(copy))
            });
            let more = copies.len() > listed;
            let empty = copies.is_empty();
            let cards: Vec<_> = copies
                .into_iter()
                .take(listed)
                .map(|copy| this.kept_card(copy, tab, cx))
                .collect();
            let mut tabs = segment_track(cx.theme()).flex_none();
            for (id, label, which) in [
                ("kept-deleted", keys::Q_EXTRAS_KEPT_DELETED, Kept::Deleted),
                ("kept-edited", keys::Q_EXTRAS_KEPT_EDITED, Kept::Edited),
            ] {
                tabs = tabs.child(
                    segment_pill(id, tr(label).into(), tab == which, cx.theme())
                        .flex_1()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(open) = this.message_ui.kept_box.as_mut() {
                                open.tab = which;
                                open.listed = LISTED;
                            }
                            cx.notify();
                        })),
                );
            }
            let body = div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(tabs)
                .child(search_field(
                    Input::new(&search)
                        .id("kept-search")
                        .cleanable(true)
                        .aria_label(tr(keys::Q_EXTRAS_SECTION_SEARCH)),
                    this.chrome_metrics(),
                ))
                .children(cards)
                .when(empty, |this| {
                    let note = if query.is_empty() {
                        keys::Q_EXTRAS_KEPT_NONE
                    } else {
                        keys::Q_MEDIA_NO_RESULTS
                    };
                    this.child(card_note(tr(note), cx))
                })
                .when(more, |this| {
                    this.child(
                        Button::new("kept-more")
                            .label(tr(keys::Q_CHAT_SHOW_MORE))
                            .ghost()
                            .rounded_full()
                            .self_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(open) = this.message_ui.kept_box.as_mut() {
                                    open.listed += LISTED;
                                }
                                cx.notify();
                            })),
                    )
                })
                .into_any_element();
            dialog
                .overlay(true)
                .title(dialog_title(tr(keys::Q_EXTRAS_KEPT_HISTORY)))
                .content(one_shot_dialog_content(body))
                .on_close(on_close)
        })
    }
}

crate::ui::shell::register_dialogs! {
    // Under «Прежние версии», which opens from its cards.
    KeptHistory => DialogSpec::new(
        5472,
        |app| app.message_ui.kept_box.is_some(),
        QiroApp::build_kept_dialog,
    )
    .per_window()
    .close(|app, _, cx| app.close_kept_box(cx)),
}
