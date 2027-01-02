//! Runs a dot command typed in the composer (`qiro::dot_commands`)
//! instead of sending it: `.mute 2h`, `.ban` as a reply, `.id`, …

use super::app::QiroApp;
use crate::ui::status_note::StatusNote;
use gpui_kit::*;
use qiro::dot_commands::DotCommand;
use qiro::ids::{ChatId, MessageId};
use qiro::lang::{keys, tr};
use qiro::telegram::envelope::{ChatKind, MUTE_FOREVER, MessageSender};

/// What a command needs from the open chat.
enum Done {
    Ran,
    NeedsReply,
    Failed,
    /// The command left its own note or text.
    Quiet,
}

impl QiroApp {
    /// `text` was a command and was handled: the caller sends nothing.
    pub(in crate::ui) fn run_dot_command(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !qiro::dot_commands::enabled() || self.chat_ui.rich.editor_open() {
            return false;
        }
        let Some(command) = qiro::dot_commands::parse(text) else {
            return false;
        };
        let Some(chat_id) = self.open_chat_id() else {
            return false;
        };
        let reply = self.chat_ui.reply().map(|reply| reply.message_id);
        let done = match command {
            DotCommand::Calc(expr) => {
                let prefs = qiro::inline_calc::InlinePrefs {
                    enabled: true,
                    ..qiro::inline_calc::current()
                };
                match qiro::inline_calc::evaluate(&expr, prefs, qiro::local_time::now_unix()) {
                    Some(answer) => {
                        self.set_composer_to(&format!("{expr} = {answer}"), window, cx);
                        return true;
                    }
                    None => Done::Failed,
                }
            }
            DotCommand::Del(count) => match reply {
                Some(id) => self.delete_by_command(chat_id, vec![id]),
                None => {
                    let ids = self.own_last_messages(chat_id, count);
                    self.delete_by_command(chat_id, ids)
                }
            },
            DotCommand::Id => {
                let sender = reply.and_then(|id| self.reply_sender(chat_id, id));
                let mut line = format!("chat {}", chat_id.0);
                if let Some(id) = reply {
                    line.push_str(&format!(" · message {}", id.0));
                }
                if let Some(user) = sender {
                    line.push_str(&format!(" · user {user}"));
                }
                cx.write_to_clipboard(ClipboardItem::new_string(line.clone()));
                self.set_note(StatusNote::silent(line));
                Done::Quiet
            }
            command => self.drive_command(chat_id, reply, command),
        };
        match done {
            Done::Ran => self.set_note(StatusNote::silent(tr(keys::BOX_DONE))),
            Done::NeedsReply => {
                self.set_note(StatusNote::silent(tr(keys::Q_EXTRAS_CMD_NEED_REPLY)));
                cx.notify();
                return true;
            }
            Done::Failed => {
                self.set_note(StatusNote::error(tr(keys::Q_EXTRAS_CMD_FAILED)));
                cx.notify();
                return true;
            }
            Done::Quiet => {}
        }
        self.chat_ui.set_reply(None);
        self.set_composer_to("", window, cx);
        true
    }

    fn set_composer_to(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let len = self.composer.read(cx).value().len();
        self.replace_composer_text(0..len, text, window, cx);
        cx.notify();
    }

    fn reply_sender(&self, chat_id: ChatId, id: MessageId) -> Option<i64> {
        match self.session()?.loaded_message(chat_id, id)?.sender {
            Some(MessageSender::User { user_id }) => Some(user_id),
            _ => None,
        }
    }

    fn own_last_messages(&self, chat_id: ChatId, count: usize) -> Vec<MessageId> {
        let Some(history) = self.session().and_then(|s| s.histories.get(&chat_id.0)) else {
            return Vec::new();
        };
        history
            .messages
            .values()
            .rev()
            .filter(|message| message.is_outgoing && message.id.0 > 0)
            .take(count)
            .map(|message| message.id)
            .collect()
    }

    fn delete_by_command(&mut self, chat_id: ChatId, ids: Vec<MessageId>) -> Done {
        if ids.is_empty() {
            return Done::NeedsReply;
        }
        if self.delete_messages(chat_id, &ids, true) {
            Done::Quiet
        } else {
            Done::Failed
        }
    }

    /// The commands that are one driver call.
    fn drive_command(
        &mut self,
        chat_id: ChatId,
        reply: Option<MessageId>,
        command: DotCommand,
    ) -> Done {
        let sender = reply.and_then(|id| self.reply_sender(chat_id, id));
        let my_id = self.session().and_then(|s| s.my_user_id);
        let peer = self
            .session()
            .and_then(|s| match s.chats.get(&chat_id.0)?.kind {
                ChatKind::Private { user_id } => Some(user_id.0),
                _ => None,
            });
        let Some(live) = self.live.as_mut() else {
            return Done::Failed;
        };
        let undo = match (&command, sender, peer, reply) {
            (DotCommand::Ban, Some(user), None, _) => {
                Some(super::undo::restricted_note(chat_id, user, true, None))
            }
            (DotCommand::Unpin, _, _, Some(id)) => {
                Some(super::undo::unpinned_note(chat_id, vec![id]))
            }
            _ => None,
        };
        let driver = &mut live.driver;
        let ok = match command {
            DotCommand::Mute(secs) => driver
                .set_chat_mute_for(chat_id, secs.unwrap_or(MUTE_FOREVER))
                .is_ok(),
            DotCommand::Unmute => driver.unmute_chat(chat_id).is_ok(),
            DotCommand::Ban => match (sender, peer) {
                (Some(user), None) => {
                    matches!(driver.ban_chat_member(chat_id, user, 0), Ok(Some(_)))
                }
                (_, Some(user)) => driver
                    .block_sender(user, qiro::state::BlockOrigin::ChatBar)
                    .is_ok(),
                (None, None) => return Done::NeedsReply,
            },
            DotCommand::Unban => match sender {
                Some(user) => matches!(driver.unban_chat_member(chat_id, user), Ok(Some(_))),
                None => return Done::NeedsReply,
            },
            // Kick: ban, then let back in, so they may rejoin.
            DotCommand::Kick => match sender {
                Some(user) => {
                    matches!(driver.ban_chat_member(chat_id, user, 0), Ok(Some(_)))
                        && matches!(driver.unban_chat_member(chat_id, user), Ok(Some(_)))
                }
                None => return Done::NeedsReply,
            },
            DotCommand::Pin | DotCommand::Unpin | DotCommand::Save => {
                let Some(id) = reply else {
                    return Done::NeedsReply;
                };
                match command {
                    DotCommand::Pin => driver.pin_chat_message(chat_id, id, false).is_ok(),
                    DotCommand::Unpin => driver.unpin_chat_message(chat_id, id).is_ok(),
                    _ => {
                        let draft = qiro::composer::ForwardDraft::from_message(
                            chat_id,
                            Default::default(),
                            id,
                            false,
                        );
                        match (my_id, draft) {
                            (Some(me), Some(draft)) => {
                                driver.forward_messages(ChatId(me), &draft).is_ok()
                            }
                            _ => false,
                        }
                    }
                }
            }
            DotCommand::Calc(_) | DotCommand::Del(_) | DotCommand::Id => false,
        };
        match (ok, undo) {
            (true, Some(note)) => {
                self.set_note(note);
                Done::Quiet
            }
            (true, None) => Done::Ran,
            (false, _) => Done::Failed,
        }
    }
}
