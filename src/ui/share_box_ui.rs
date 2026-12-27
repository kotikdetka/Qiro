//! Share box logic (the box itself is `forward_box`), forward bar and
//! "send as" picker.
//!
//! Mirrors tdesktop's `ShareBox` (boxes/share_box.cpp), `ForwardPanel`
//! (history/view/controls/history_view_forward_panel.cpp) and
//! `ChooseSendAsBox` (ui/chat/choose_send_as.cpp); see
//! `docs/decisions/codex-share-box.md`.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use crate::ui::composer_sends::SendOnce;
use crate::ui::status_note::StatusNote;
use gpui_kit::*;
use qiro::composer::{ComposerSnapshot, ForwardDraft};
use qiro::ids::ChatId;
use qiro::lang::{keys, tr, tr_with};
use qiro::share_box::{ChatSend, ShareSend, share_done_label};
use qiro::state::{ChatSummary, Session};
use qiro::telegram::envelope::ChatKind;

use super::forward_stage::ForwardStage;
use super::reply_options_ui::ReplyPanel;
use super::shell::DialogKind;

impl QiroApp {
    pub(super) fn toggle_share_destination(&mut self, id: ChatId, cx: &mut Context<Self>) {
        self.share.toggle_tick(id);
        cx.notify();
    }

    /// The typed query changed: ask the server too (`searchChatsOnServer`).
    pub(super) fn sync_share_search(&mut self, text: &str, cx: &mut Context<Self>) {
        if !self.share.forward.picker_open()
            && !matches!(self.chat_ui.reply_panel(), ReplyPanel::Chooser(_))
        {
            return;
        }
        if let Some(live) = self.live.as_mut() {
            let _ = live.driver.search_share_chats(text);
        }
        cx.notify();
    }

    /// A click on a row (`rowClicked` in `ShowForwardMessagesBox`): with
    /// nothing ticked the chat is taken at once, Saved Messages by sending
    /// there and any other chat by opening it with the forward bar. With
    /// something ticked it ticks or unticks the row.
    pub(super) fn pick_share_destination(
        &mut self,
        id: ChatId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.share.tick_count() > 0 {
            self.toggle_share_destination(id, cx);
            return;
        }
        self.share.toggle_tick(id);
        if self.session().is_some_and(|s| s.is_saved_messages(id)) {
            // A comment typed before everything was unticked is out of
            // sight, so it must not go along.
            self.share
                .comment_input
                .update(cx, |input, cx| input.set_value("", window, cx));
            self.submit_share(ShareSend::Normal, window, cx);
        } else {
            self.share_continue_in_chat(window, cx);
        }
        // Refused: the box stays as it was, with nothing ticked.
        if self.share.is_ticked(id) {
            self.share.toggle_tick(id);
        }
        self.close_kit_dialog_if_done(DialogKind::ForwardBox, window, cx);
    }

    /// Enter in the share box search does what a click on the first row
    /// does. Ctrl/Cmd+Enter sends instead (`setSubmittedCallback`), see
    /// `submit_share_from_search`.
    pub(super) fn activate_first_forward_destination(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = self.share.search_input.read(cx).value().to_string();
        let first = self
            .session()
            .and_then(|session| self.share_box_chats(session, &query).into_iter().next())
            .map(|chat| chat.id);
        if let Some(first) = first {
            self.pick_share_destination(first, window, cx);
        }
    }

    /// The chats the box lists: the search's while something is typed,
    /// else the folder tab's.
    pub(super) fn share_box_chats<'a>(
        &self,
        session: &'a Session,
        query: &str,
    ) -> Vec<&'a ChatSummary> {
        match self.share.forward.folder() {
            Some(folder) if query.trim().is_empty() => session.share_folder_destinations(folder),
            _ => session.share_destinations(query),
        }
    }

    /// Ctrl/Cmd+Enter in the share box search, Enter in its comment: send
    /// to the ticked chats.
    pub(super) fn submit_share_from_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.share.tick_count() > 0 {
            self.submit_share(ShareSend::Normal, window, cx);
            self.close_kit_dialog_if_done(DialogKind::ForwardBox, window, cx);
        }
    }

    /// Why the draft cannot go to `dest` right now, if it cannot.
    pub(in crate::ui) fn share_dest_refusal(
        &mut self,
        dest: ChatId,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        // Phase S1: messages cannot be forwarded to secret chats (TGX
        // `SecretChatForwardError`, verbatim).
        let dest_is_secret = self
            .session()
            .and_then(|s| s.chats.get(&dest.0))
            .is_some_and(|chat| matches!(chat.kind, ChatKind::Secret { .. }));
        if dest_is_secret {
            return Some(tr(keys::Q_OPS_THIS_MESSAGE_CANNOT_BE_FORWARDED).into());
        }
        // Phase A1: slow-mode gate applies to forwards — forwarding sends
        // messages to the destination chat.
        if self.slow_mode_blocked(dest, cx) {
            return Some(self.connection.status_note().to_string());
        }
        None
    }

    /// Send the draft to every ticked chat: the comment first (a plain
    /// message), then the forwards with the chosen sound / schedule.
    pub(super) fn submit_share(
        &mut self,
        mode: ShareSend,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(draft) = self.forward_draft() else {
            return;
        };
        let entries: Vec<(ChatId, ChatSend)> = self
            .share
            .forward
            .ticks()
            .map(|ticks| ticks.entries().to_vec())
            .unwrap_or_default();
        let dests: Vec<ChatId> = entries.iter().map(|(id, _)| *id).collect();
        if dests.is_empty() {
            self.set_note(StatusNote::silent(tr(keys::Q_OPS_CHOOSE_A_CHAT_TO_FORWARD)));
            cx.notify();
            return;
        }
        for dest in &dests {
            if let Some(note) = self.share_dest_refusal(*dest, cx) {
                self.set_note(StatusNote::error(note));
                cx.notify();
                return;
            }
        }
        let options = mode.options();
        let comment = self.share.comment_input.read(cx).value().trim().to_string();
        let titles: Vec<String> = dests
            .iter()
            .map(|dest| {
                self.session()
                    .and_then(|s| s.chats.get(&dest.0).map(|chat| chat.title.clone()))
                    .unwrap_or_else(|| {
                        tr_with(keys::Q_CORE_CHAT_4, &[("dest", &dest.0.to_string())])
                    })
            })
            .collect();
        // The destinations the send did not finish, each at the stage it
        // reached: a retry from the box owes only what is missing.
        let mut unfinished: Vec<(ChatId, ChatSend)> = Vec::new();
        if let Some(live) = self.live.as_mut() {
            let view_generation = live.driver.session.view_generation;
            for (dest, stage) in &entries {
                let mut reached = *stage;
                if !comment.is_empty() && reached == ChatSend::Due {
                    let snap = ComposerSnapshot::capture(*dest, view_generation, comment.clone())
                        .with_send_options(options);
                    if live.driver.send_snapshot(&snap).is_err() {
                        unfinished.push((*dest, reached));
                        continue;
                    }
                    reached = ChatSend::CommentSent;
                }
                if live
                    .driver
                    .forward_messages_with_options(*dest, &draft, &options)
                    .is_err()
                {
                    unfinished.push((*dest, reached));
                }
            }
            let failed = unfinished.len();
            self.set_note(if failed == 0 {
                StatusNote::info(share_done_label(draft.count(), &titles))
            } else {
                StatusNote::error(tr_with(
                    keys::Q_OPS_COULD_NOT_FORWARD_TO_CHAT,
                    &[("failed", &failed.to_string())],
                ))
            });
        } else if self.demo_session.is_none() {
            // No client to send through (the connection closed, a remote
            // log-out, between accounts): nothing was queued, so the box and
            // the ticked chats stay for a retry.
            unfinished = entries.clone();
            self.set_note(StatusNote::error(tr_with(
                keys::Q_OPS_COULD_NOT_FORWARD_TO_CHAT,
                &[("failed", &dests.len().to_string())],
            )));
        } else {
            for dest in &dests {
                self.apply_demo_forward(*dest, &draft);
            }
            if let Some(result) = self
                .demo_session
                .as_mut()
                .and_then(|session| session.messages.forwards.take_result())
            {
                self.present_forward_result(result, cx);
            }
        }
        if unfinished.is_empty() {
            self.share.forward = ForwardStage::None;
        } else {
            // Only the unfinished chats stay ticked. A chat whose comment
            // went out is marked, so the retry sends it only the forward.
            if let Some(ticks) = self.share.forward.ticks_mut() {
                ticks.keep_unfinished(&unfinished);
            }
            if unfinished
                .iter()
                .all(|(_, stage)| *stage == ChatSend::CommentSent)
            {
                self.share
                    .comment_input
                    .update(cx, |input, cx| input.set_value("", window, cx));
            }
        }
        cx.notify();
    }

    /// Copy the t.me link of the single selected message
    /// (`getMessageProperties` then `getMessageLink`).
    pub(super) fn share_copy_link(&mut self, cx: &mut Context<Self>) {
        let Some((chat_id, message_id)) = self
            .forward_draft()
            .filter(|draft| draft.count() == 1)
            .and_then(|draft| Some((draft.from_chat_id, *draft.message_ids.first()?)))
        else {
            return;
        };
        if !self.share_viewer_link_at_time(chat_id, message_id, cx) {
            self.share_message_link(chat_id, message_id, cx);
        }
    }

    /// One destination chosen: open it with the forward bar above its
    /// composer (the typed comment moves into the composer). The forward
    /// and the comment ride with the open to the window that shows the
    /// chat; the box's window keeps none of it.
    pub(super) fn share_continue_in_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dest) = self.share.single_tick() else {
            return;
        };
        if let Some(note) = self.share_dest_refusal(dest, cx) {
            self.set_note(StatusNote::error(note));
            cx.notify();
            return;
        }
        let comment = self.share.comment_input.read(cx).value().trim().to_string();
        let draft = self.share.forward.take_draft();
        let mut open = super::chat_window::ChatOpen::new(dest);
        if let Some(draft) = draft {
            open = open.forwarding(draft);
        }
        if !comment.is_empty() {
            open = open.compose(comment);
        }
        self.select_chat_request(open, window, cx);
        cx.notify();
    }

    /// The forward bar is showing in the open chat.
    pub(super) fn forward_bar_here(&self) -> bool {
        let Some(dest) = self.share.forward.bar_shown() else {
            return false;
        };
        !self.chat_ui.is_editing()
            && self.forward_draft().is_some()
            && self.session().and_then(|s| s.open_chat_id()) == Some(dest)
    }

    /// What the bar's Send forwards: into the forum topic open now, whichever
    /// was open when the messages were picked.
    pub(super) fn forward_bar_draft(&self, dest: ChatId) -> Option<ForwardDraft> {
        let mut draft = self.forward_draft()?;
        if let qiro::ids::TopicId::Forum { forum_topic_id } = self.open_topic_id(dest) {
            draft.topic_id = i32::try_from(forum_topic_id).ok();
        }
        Some(draft)
    }

    /// Composer Send with the forward bar up: the typed text goes first as a
    /// normal message, then the forward (tdesktop sends the comment before
    /// the forwarded messages).
    pub(super) fn submit_forward_bar(
        &mut self,
        text: String,
        once: SendOnce,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(dest) = self.share.forward.bar_shown() else {
            return;
        };
        let Some(draft) = self.forward_bar_draft(dest) else {
            return;
        };
        if let Some(note) = self.share_dest_refusal(dest, cx) {
            self.set_note(StatusNote::error(note));
            cx.notify();
            return;
        }
        let options = self.composer_send_options(once);
        if !text.trim().is_empty() || !self.pending_attachments().is_empty() {
            // The comment goes as a plain message: the bar is lowered to
            // the selection while it does, so the composer does not route
            // it back here.
            self.share.forward.drop_bar();
            self.submit_composer(text, once, window, cx);
            self.share.forward = match self.share.forward.take_draft() {
                Some(draft) => ForwardStage::Bar {
                    draft,
                    dest,
                    options: crate::ui::forward_stage::BarOptions::Shut,
                },
                None => ForwardStage::None,
            };
            // The comment did not go out (the composer keeps it): stop.
            if !self.composer.read(cx).value().trim().is_empty()
                || !self.pending_attachments().is_empty()
            {
                return;
            }
        }
        if let Some(live) = self.live.as_mut() {
            let result = live
                .driver
                .forward_messages_with_options(dest, &draft, &options);
            match result {
                Ok(_) => {
                    self.set_note(StatusNote::silent(tr(keys::Q_OPS_FORWARDING)));
                    self.share.forward = ForwardStage::None;
                    self.update_pending_send(|send| {
                        send.scheduling = qiro::composer::ComposerScheduling::None
                    });
                }
                Err(_) => self.set_note(StatusNote::error(tr(
                    keys::Q_OPS_COULD_NOT_FORWARD_MESSAGES,
                ))),
            }
        } else if self.demo_session.is_some() {
            self.apply_demo_forward(dest, &draft);
            self.share.forward = ForwardStage::None;
            if let Some(result) = self
                .demo_session
                .as_mut()
                .and_then(|session| session.messages.forwards.take_result())
            {
                self.present_forward_result(result, cx);
            }
        }
        cx.notify();
    }

    /// "Hide sender name": forward as copies (`forwardMessages.send_copy`);
    /// showing names again shows captions too.
    pub(super) fn set_forward_send_copy(&mut self, on: bool, cx: &mut Context<Self>) {
        if let Some(draft) = self.share.forward.draft_mut() {
            draft.send_copy = on;
            if !on {
                draft.remove_caption = false;
            }
        }
        cx.notify();
    }

    /// "Hide captions" (`remove_caption`). Only copies can drop them, so
    /// hiding them hides the names too; showing them leaves the names.
    pub(super) fn toggle_forward_remove_caption(&mut self, cx: &mut Context<Self>) {
        if let Some(draft) = self.share.forward.draft_mut() {
            draft.remove_caption = !draft.remove_caption;
            draft.send_copy |= draft.remove_caption;
        }
        cx.notify();
    }

    /// "Change recipient": reopen the share box; Cancel there returns to
    /// the bar.
    pub(super) fn change_forward_recipient(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_forward_picker(window, cx);
        cx.notify();
    }
}
