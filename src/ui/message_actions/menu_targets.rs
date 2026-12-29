//! A context menu points at a message or a chat by id and draws nothing
//! once that target is gone from the session. The open value must go with
//! it, or the menu is invisible yet open: the arrow keys are swallowed, the
//! sidebar stays peeked and only Escape clears it.

use super::*;

impl QiroApp {
    /// Frame upkeep, every window: a menu whose message or chat the session
    /// no longer holds is closed. The message menu is each window's own
    /// (the slot in place); the chat-row and top-person menus are the main
    /// window's.
    pub(in crate::ui) fn close_menus_of_gone_targets(&mut self) {
        self.close_left_pinned_page();
        let Some(session) = self.session() else {
            return;
        };
        let message_gone = self.message_ui.menu.at().is_some_and(|menu| {
            !session
                .loaded_message(menu.chat_id, menu.message_id)
                .is_some()
        });
        let chat_menu_gone = !self.windows.in_window()
            && self
                .message_ui
                .menu
                .row()
                .is_some_and(|menu| !session.chats.contains_key(&menu.chat_id.0));
        if message_gone {
            self.close_message_menu();
        }
        if chat_menu_gone {
            self.message_ui.menu.close_menu();
        }
    }
}
