//! Clicks on the edit and reply bars (tdesktop `FieldHeader`): the rules
//! are `qiro::composer::bar_click_action`; this runs what they pick.

use super::*;
use crate::ui::composer_ui::BarClicks;
use qiro::composer::{BarAction, BarKind};
use std::rc::Rc;

impl QiroApp {
    /// Click handling for a bar. `jump_to` is the message a jump scrolls to
    /// (none for a scheduled edit, which is not in the history).
    pub(in crate::ui) fn bar_clicks(
        &self,
        kind: BarKind,
        jump_to: Option<MessageId>,
        cx: &mut Context<Self>,
    ) -> BarClicks {
        let owner = cx.entity().downgrade();
        BarClicks {
            kind,
            run: Rc::new(move |action, window, cx| {
                let _ = owner.update(cx, |this, cx| match action {
                    BarAction::JumpToMessage => {
                        if let Some(message_id) = jump_to {
                            this.jump_to_replied_message(message_id, cx);
                        }
                    }
                    BarAction::OpenOptions => this.open_reply_options(window, cx),
                    BarAction::Nothing => {}
                });
            }),
        }
    }

    /// What a click on the reply bar can do for `reply`.
    pub(in crate::ui) fn reply_bar_kind(&self, reply: &ComposerReplyTo) -> BarKind {
        BarKind::Reply {
            same_chat: reply.target_chat.is_none() && self.open_chat_id() == Some(reply.chat_id),
        }
    }
}
