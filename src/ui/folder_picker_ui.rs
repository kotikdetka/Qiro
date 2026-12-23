//! The folder editor's "Included chats" / "Excluded chats" sections and the
//! chat picker with search (tdesktop `boxes/filters/edit_filter_box.cpp`
//! and `edit_filter_chats_list.cpp`).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::chat_row::chat_avatar;
use crate::ui::chrome::person_row::{PERSON_AVATAR, tick_row};
use crate::ui::settings_window::rows::{
    ROW_CAPTION_SIZE, ROW_ICON_X, ROW_TITLE_SIZE, ROW_TITLE_X, card, card_note, link_row_icon,
    section_heading,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::input::Textarea;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::folder_limits::FolderLimitKind;
use qiro::folder_picker::{PickerMode, chats_count_text, filter_chats, may_tick, picker_counter};
use qiro::lang::{keys, tr, tr_with};
use qiro::local_path::sandboxed_display_path;

/// tdesktop `windowFilterSmallItem`: a chosen chat's photo and row.
const AVATAR: f32 = 34.;
const CHOSEN_ROW: f32 = 44.;

impl QiroApp {
    /// Every chat the picker can offer, A to Z.
    fn folder_picker_chats(&self) -> Vec<(i64, String)> {
        let mut chats: Vec<(i64, String)> = self
            .session()
            .map(|s| {
                s.chats
                    .values()
                    .map(|c| (c.id.0, c.title.clone()))
                    .collect()
            })
            .unwrap_or_default();
        chats.sort_by_key(|a| a.1.to_lowercase());
        chats
    }

    fn folder_chat_limit(&self, mode: PickerMode) -> i32 {
        let kind = match mode {
            PickerMode::Include => FolderLimitKind::ChatsIncluded,
            PickerMode::Exclude => FolderLimitKind::ChatsExcluded,
        };
        self.session().map_or(0, |s| {
            s.chat_list.folder_limits.current(kind, s.my_is_premium())
        })
    }

    pub(super) fn folder_avatar(&self, chat_id: i64, title: &str, size: f32) -> AnyElement {
        let roots = self.media_display_roots();
        let photo = self
            .session()
            .and_then(|s| s.chat_photo_path(qiro::ids::ChatId(chat_id)))
            .and_then(|path| sandboxed_display_path(path, &roots));
        chat_avatar(title, photo.as_deref(), size).into_any_element()
    }

    /// One list of the editor: title with its "N chats" counter, what it
    /// does, the chosen chats (each can be removed) and the add button.
    pub(super) fn folder_chat_section(
        &self,
        mode: PickerMode,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(dialog) = self.folders.editor.as_ref() else {
            return div().into_any_element();
        };
        let muted = cx.theme().muted_foreground;
        let chosen: Vec<i64> = {
            let set = match mode {
                PickerMode::Include => &dialog.editor.included,
                PickerMode::Exclude => &dialog.editor.excluded,
            };
            let mut ids: Vec<i64> = set.iter().copied().collect();
            ids.sort_unstable();
            ids
        };
        let titles = self.folder_picker_chats();
        let title_of = |id: i64| {
            titles.iter().find(|(chat, _)| *chat == id).map_or_else(
                || tr_with(keys::Q_CHATLIST_CHAT, &[("id", &id.to_string())]),
                |(_, title)| title.clone(),
            )
        };
        let key = match mode {
            PickerMode::Include => "include",
            PickerMode::Exclude => "exclude",
        };
        let section = div()
            .id(format!("folder-section-{key}"))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .justify_between()
                    .pr_4()
                    .child(section_heading(mode.section_title(), cx))
                    .child(
                        div()
                            .id(format!("folder-count-{key}"))
                            .text_size(ROW_CAPTION_SIZE)
                            .text_color(muted)
                            .child(chats_count_text(chosen.len())),
                    ),
            );
        let mut rows = card(cx);
        for chat_id in chosen {
            let title = title_of(chat_id);
            rows = rows.child(
                div()
                    .flex()
                    .items_center()
                    .h(px(CHOSEN_ROW))
                    // The photo stands over the icons, the name over the
                    // titles of the card's other rows.
                    .pl(px(ROW_ICON_X + 12. - AVATAR / 2.))
                    .gap(px(ROW_TITLE_X - ROW_ICON_X - 12. - AVATAR / 2.))
                    .pr_2()
                    .child(self.folder_avatar(chat_id, &title, AVATAR))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(ROW_TITLE_SIZE)
                            .truncate()
                            .child(super::bidi_line::name_line(title.clone())),
                    )
                    .child(
                        Button::new((
                            if mode == PickerMode::Include {
                                "folder-include-remove"
                            } else {
                                "folder-exclude-remove"
                            },
                            chat_id as u64,
                        ))
                        .icon(IconName::X)
                        .ghost()
                        .tooltip(tr(keys::FILTERS_REMOVE_YES))
                        .accessibility_label(tr_with(
                            keys::Q_CHATLIST_REMOVE,
                            &[("title", &title.to_string())],
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(dialog) = this.folders.editor.as_mut() {
                                match mode {
                                    PickerMode::Include => dialog.editor.included.remove(&chat_id),
                                    PickerMode::Exclude => dialog.editor.excluded.remove(&chat_id),
                                };
                            }
                            cx.notify();
                        })),
                    ),
            );
        }
        section
            .child(rows.child(link_row_icon(
                format!("folder-add-{key}"),
                Some(IconName::Plus),
                mode.add_label(),
                None,
                cx.listener(move |this, _, window, cx| {
                    if let Some(dialog) = this.folders.editor.as_mut() {
                        dialog.picker = Some(mode);
                        dialog.picker_search.update(cx, |input, cx| {
                            input.set_value("", window, cx);
                        });
                    }
                    cx.notify();
                }),
                cx,
            )))
            .child(card_note(mode.about(), cx))
            .into_any_element()
    }

    /// The picker's title: what is picked and "N / limit" beside it.
    pub(super) fn folder_picker_title(&self, mode: PickerMode, cx: &App) -> AnyElement {
        div()
            .flex()
            .items_baseline()
            .gap_2()
            .child(crate::ui::shell::dialog_heading(mode.picker_title()))
            .child(
                div()
                    .id("folder-picker-counter")
                    .text_size(ROW_CAPTION_SIZE)
                    .font_normal()
                    .text_color(cx.theme().muted_foreground)
                    .child(picker_counter(
                        self.folder_picked(mode),
                        self.folder_chat_limit(mode),
                    )),
            )
            .into_any_element()
    }

    /// How many chats the list holds against its limit.
    fn folder_picked(&self, mode: PickerMode) -> usize {
        self.folders.editor.as_ref().map_or(0, |dialog| match mode {
            PickerMode::Include => dialog.editor.included.len() + dialog.editor.pinned.len(),
            PickerMode::Exclude => dialog.editor.excluded.len(),
        })
    }

    /// Back from the picker to the folder's own page.
    pub(super) fn close_folder_picker(&mut self, cx: &mut Context<Self>) {
        if let Some(dialog) = self.folders.editor.as_mut() {
            dialog.picker = None;
        }
        cx.notify();
    }

    /// The picker page: a search field over the chats, each chosen by a
    /// click on its row. Ticking past the limit opens the limit box.
    pub(super) fn folder_chat_picker(
        &self,
        mode: PickerMode,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(dialog) = self.folders.editor.as_ref() else {
            return div().into_any_element();
        };
        let limit = self.folder_chat_limit(mode);
        let selected_count = self.folder_picked(mode);
        let query = dialog.picker_search.read(cx).value().to_string();
        let rows = filter_chats(&self.folder_picker_chats(), &query);
        let (list_id, row_id) = match mode {
            PickerMode::Include => ("folder-picker-list-include", "folder-pick-include"),
            PickerMode::Exclude => ("folder-picker-list-exclude", "folder-pick-exclude"),
        };
        let mut list = div()
            .id(list_id)
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        if rows.is_empty() {
            list = list.child(
                div()
                    .id("folder-picker-empty")
                    .py_3()
                    .text_size(ROW_CAPTION_SIZE)
                    .text_center()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(keys::Q_CHATLIST_NO_CHATS_FOUND)),
            );
        }
        for (chat_id, title) in rows {
            let ticked = match mode {
                PickerMode::Include => dialog.editor.included.contains(&chat_id),
                PickerMode::Exclude => dialog.editor.excluded.contains(&chat_id),
            };
            list = list.child(tick_row(
                (row_id, chat_id as u64),
                self.folder_avatar(chat_id, &title, PERSON_AVATAR),
                title,
                ticked,
                cx.listener(move |this, _: &bool, _, cx| {
                    if !may_tick(selected_count, limit, ticked) {
                        let kind = match mode {
                            PickerMode::Include => FolderLimitKind::ChatsIncluded,
                            PickerMode::Exclude => FolderLimitKind::ChatsExcluded,
                        };
                        this.show_folder_limit(kind, cx);
                        return;
                    }
                    if let Some(dialog) = this.folders.editor.as_mut() {
                        match mode {
                            PickerMode::Include => dialog.editor.toggle_included(chat_id),
                            PickerMode::Exclude => dialog.editor.toggle_excluded(chat_id),
                        }
                    }
                    cx.notify();
                }),
                cx,
            ));
        }
        div()
            .id("folder-picker")
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                Textarea::new(&dialog.picker_search).aria_label(tr(keys::Q_CHATLIST_SEARCH_CHATS)),
            )
            .child(list)
            .into_any_element()
    }
}
