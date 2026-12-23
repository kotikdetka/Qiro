//! "Add to folder" for the checked chats: the select bar's submenu of
//! folders and what a click on one does.
#![deny(clippy::indexing_slicing)]

use crate::ui::app::QiroApp;
use crate::ui::status_note::StatusNote;
use crate::ui::user_error::user_error_for;
use gpui_kit::Context;
use qiro::ids::ChatId;
use qiro::lang::{keys, trn_with};

/// A folder in the submenu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct FolderChoice {
    pub id: i32,
    pub name: String,
    /// Every checked chat is in it already: nothing to add.
    pub holds_all: bool,
}

impl QiroApp {
    /// The folders the checked chats can go to. Empty without folders.
    pub(super) fn selected_folder_choices(&self) -> Vec<FolderChoice> {
        let Some(session) = self.session() else {
            return Vec::new();
        };
        session
            .chat_list
            .chat_folders
            .iter()
            .map(|folder| FolderChoice {
                id: folder.id,
                name: folder.name.clone(),
                holds_all: self.selected_outside_folder(folder.id).is_empty(),
            })
            .collect()
    }

    /// The checked chats that can be added to the folder: not in it yet.
    fn selected_outside_folder(&self, folder_id: i32) -> Vec<ChatId> {
        let Some(session) = self.session() else {
            return Vec::new();
        };
        self.selected_chat_ids()
            .into_iter()
            .filter(|id| {
                session.chats.get(&id.0).is_some_and(|chat| {
                    chat.supported() && !chat.folder_positions.contains_key(&folder_id)
                })
            })
            .collect()
    }

    /// Adds every checked chat the folder lacks, then leaves select mode.
    /// Stops at the first request that could not be sent and keeps the
    /// checks, so the rest can be tried again.
    pub(super) fn add_selected_to_folder(&mut self, folder_id: i32, cx: &mut Context<Self>) {
        let ids = self.selected_outside_folder(folder_id);
        let Some(&first) = ids.first() else {
            return;
        };
        if let Some(live) = self.live.as_mut() {
            for &id in &ids {
                if let Err(err) = live.driver.add_chat_to_folder(id, folder_id) {
                    self.set_note(StatusNote::error(user_error_for(
                        keys::Q_NOTES_FAILED_ADD_TO_FOLDER,
                        &err,
                    )));
                    cx.notify();
                    return;
                }
            }
        }
        let toast = if ids.len() == 1 {
            self.membership_toast(first, folder_id, true)
        } else {
            let folder = self
                .session()
                .and_then(|s| s.chat_list.chat_folders.iter().find(|f| f.id == folder_id))
                .map(|f| f.name.clone())
                .unwrap_or_default();
            trn_with(
                keys::Q_CHATLIST_CHATS_ADDED_TO_FOLDER,
                ids.len(),
                &[("folder", &folder)],
            )
        };
        self.set_note(StatusNote::info(toast));
        self.exit_select_mode(cx);
    }
}
