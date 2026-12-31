//! The link box's «Send» (mokaGram `mokagram_saveinator.cpp`): the box
//! closes and the text leaves the composer at once; the file is downloaded
//! in the background and goes by itself to the chat, topic and reply fixed
//! at the press, whichever chat, window or account is on screen by then.
//!
//! The sends are the app's (`ComposerSends::links`), several at once. Each
//! ends with its answer, or unsent when its account logs out.
#![deny(clippy::indexing_slicing)]

use super::super::QiroApp;
use super::super::audio::CancelOnDrop;
use super::super::composer_sends::{SendOnce, SendSlot};
use super::super::send_prep::prepare_snapshots;
use super::super::user_error::user_error;
use super::link_box::error_note;
use crate::ui::status_note::StatusNote;
use gpui_kit::*;
use qiro::composer::SendOptions;
use qiro::composer::{
    AttachmentKind, ComposerAttachment, ComposerReplyTo, ComposerScheduling, ComposerSnapshot,
    DraftContent, MediaSendOptions, PreparedMedia,
};
use qiro::connect::SendPlace;
use qiro::ids::{AccountKey, ChatId, ViewGeneration};
use qiro::lang::{keys, tr};
use qiro::link_media::Media;
use qiro::telegram::envelope::ChatDraft;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// The links being downloaded and sent.
#[derive(Default)]
pub(in crate::ui) struct LinkSends {
    next_id: u64,
    jobs: Vec<LinkSend>,
}

/// One of them. Dropping it stops the download, and nothing is sent.
struct LinkSend {
    id: u64,
    target: LinkGoal,
    _cancel: CancelOnDrop,
    task: Task<()>,
}

/// Where the file goes, fixed at the press.
#[derive(Clone)]
pub(super) struct LinkGoal {
    slot: SendSlot,
    chat_id: ChatId,
    place: SendPlace,
    reply: Option<ComposerReplyTo>,
    options: SendOptions,
    /// The composer's text the press took; `None` from a message's menu.
    typed: Option<String>,
}

impl LinkSends {
    fn start(&mut self, target: LinkGoal, cancel: CancelOnDrop, task: Task<()>) {
        self.jobs.push(LinkSend {
            id: self.next_id,
            target,
            _cancel: cancel,
            task,
        });
    }

    /// The number of the next send.
    fn number(&mut self) -> u64 {
        self.next_id = self.next_id.wrapping_add(1);
        self.next_id
    }

    /// Send `id` has its answer: what it was for, or `None` when it was
    /// cancelled meanwhile and must not go.
    fn finish(&mut self, id: u64) -> Option<LinkGoal> {
        let at = self.jobs.iter().position(|job| job.id == id)?;
        let job = self.jobs.remove(at);
        // This runs inside the task: let it finish, not drop mid-poll.
        job.task.detach();
        Some(job.target)
    }

    /// The account logged out or was removed: its sends end unsent.
    pub(in crate::ui) fn cancel_account(&mut self, account: &AccountKey) {
        self.jobs.retain(|job| &job.target.slot.account != account);
    }
}

/// One message per run of files that go together, the reply on the first.
fn snapshots(files: &[PathBuf], target: &LinkGoal) -> Result<Vec<ComposerSnapshot>, String> {
    let mut list = Vec::new();
    ComposerAttachment::append_dropped_files(&mut list, files)?;
    let mut reply = target.reply.clone();
    Ok(ComposerAttachment::split_for_send(&list, true)
        .into_iter()
        .map(|group| {
            // The driver sends by the chat, not by the view it was made in.
            let view = ViewGeneration(0);
            let snap = if group.len() >= 2 {
                ComposerSnapshot::capture_album(target.chat_id, view, "", group)
            } else {
                let only = group.into_iter().next();
                ComposerSnapshot::capture_with_attachment(target.chat_id, view, "", only)
            };
            snap.with_reply(reply.take())
                .with_send_options(target.options.clone())
                .with_media_options(MediaSendOptions {
                    hd_photos: true,
                    paid_stars: 0,
                })
        })
        .collect())
}

impl QiroApp {
    /// The press: fixes the target, empties the composer when the link was
    /// typed there (`typed`, with how it was being sent) and starts the
    /// download. False when this chat refuses the file now; a note says why.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn send_link_media(
        &mut self,
        link: &str,
        media: Media,
        height: u16,
        typed: Option<(String, SendOnce)>,
        reply: Option<ComposerReplyTo>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let (Some(chat_id), Some(slot)) = (self.open_chat_id(), self.send_slot()) else {
            return false;
        };
        if self.session().is_some_and(|session| session.is_frozen()) {
            self.set_note(StatusNote::error(tr(
                keys::Q_CHAT_YOUR_ACCOUNT_IS_FROZEN_AND,
            )));
            cx.notify();
            return false;
        }
        let kind = match media {
            Media::Video => AttachmentKind::Video,
            Media::Audio => AttachmentKind::Document,
        };
        if self.deny_attachments([kind], cx) || self.slow_mode_blocked(chat_id, cx) {
            return false;
        }
        let once = typed.as_ref().map(|(_, once)| *once).unwrap_or_default();
        let mut options = self.composer_post_options(once);
        let (typed, reply) = match typed {
            Some((text, _)) => {
                let reply = self.reply_for_send(cx);
                (Some(text), reply)
            }
            None => {
                // The schedule belongs to what is being written.
                options.scheduling = ComposerScheduling::None;
                (None, reply)
            }
        };
        let place = self
            .live
            .as_ref()
            .map(|live| live.driver.send_place(chat_id));
        if typed.is_some() {
            self.take_link_from_composer(&slot, chat_id, window, cx);
        }
        self.set_note(StatusNote::info(tr(keys::Q_EXTRAS_LINK_SENDING)));
        cx.notify();
        // The demo has nowhere to send to.
        let Some(place) = place else {
            return true;
        };
        let target = LinkGoal {
            slot,
            chat_id,
            place,
            reply,
            options,
            typed,
        };
        let dir = qiro::scratch::temp_work_dir("qiro-links");
        let stop = Arc::new(AtomicBool::new(false));
        let (stopped, link, making) = (stop.clone(), link.to_string(), target.clone());
        let work = cx.background_spawn(async move {
            let files = qiro::link_media::fetch(&link, media, height, &dir, &stopped)
                .map_err(error_note)?;
            let snaps = snapshots(&files, &making).map_err(StatusNote::error)?;
            prepare_snapshots(snaps, PreparedMedia::prepare)
                .map_err(|err| StatusNote::error(user_error(&err)))
        });
        let id = self.composer_sends.links.number();
        // screen-scope: the send names its account and goes through that client.
        let task = Self::spawn_app(cx, async move |this, cx| {
            let got = work.await;
            let _ = this.update(cx, |this, cx| this.finish_link_send(id, got, cx));
        });
        self.composer_sends
            .links
            .start(target, CancelOnDrop(stop), task);
        true
    }

    /// The link leaves the field with its reply and options, as a sent text
    /// does.
    fn take_link_from_composer(
        &mut self,
        slot: &SendSlot,
        chat_id: ChatId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.composer
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.chat_ui.set_reply(None);
        self.composer_sends.finish(slot);
        self.forget_local_draft(chat_id);
        // `set_value` sends no change event.
        self.note_open_draft(false, cx);
        self.sync_composer_suggestions("", cx);
    }

    fn finish_link_send(
        &mut self,
        id: u64,
        got: Result<Vec<ComposerSnapshot>, StatusNote>,
        cx: &mut Context<Self>,
    ) {
        let Some(target) = self.composer_sends.links.finish(id) else {
            return;
        };
        let account = target.slot.account.clone();
        let sent = got.and_then(|snaps| {
            let refused = || StatusNote::error(tr(keys::Q_CHAT_COULD_NOT_SEND_MESSAGE));
            let live = self.live_of(&account).ok_or_else(refused)?;
            let mut sent = 0usize;
            for snap in &snaps {
                if live.driver.send_snapshot_to(&target.place, snap).is_err() {
                    break;
                }
                sent += 1;
            }
            match sent {
                0 => Err(refused()),
                sent if sent < snaps.len() => {
                    Ok(super::super::send_prep::partly_sent_note(sent, snaps.len()))
                }
                _ => {
                    Ok(self.send_started_note(target.options.scheduling, tr(keys::Q_CHAT_SENDING)))
                }
            }
        });
        let note = match sent {
            Ok(note) => note,
            Err(note) => {
                self.give_link_back(target, cx);
                note
            }
        };
        // Notes are the screen's: an account in the background has none.
        if self.session().is_some_and(|s| s.account == account) {
            self.set_note(note);
        }
        cx.notify();
    }

    /// Nothing went out: the typed link returns to its chat, unless
    /// something else was written there since.
    fn give_link_back(&mut self, target: LinkGoal, cx: &mut Context<Self>) {
        let Some(text) = target.typed else {
            return;
        };
        let (chat, topic) = (target.chat_id, target.slot.draft.topic);
        let slot = target.slot;
        let shown = self
            .window_where(cx, |app| app.send_slot().as_ref() == Some(&slot))
            .map(|(scope, _)| scope);
        let free = match shown {
            Some(scope) => self
                .in_window_scope(scope, cx, |this, cx| {
                    this.composer.read(cx).value().is_empty()
                        && this.chat_ui.reply().is_none()
                        && !this.chat_ui.is_editing()
                })
                .unwrap_or(false),
            None => self
                .live_of(&slot.account)
                .is_some_and(|live| live.driver.session.draft_for(chat, topic).is_none()),
        };
        if !free {
            return;
        }
        let reply = target
            .reply
            .as_ref()
            .and_then(|reply| reply.send_reply(chat));
        let draft = ChatDraft::of(&DraftContent::Text(text), reply.as_ref(), None);
        if let Some(live) = self.live_of(&slot.account) {
            live.driver
                .session
                .store_composer_draft(chat, topic, Some(draft));
        }
        if let Some(scope) = shown {
            self.in_window_scope(scope, cx, |this, _| this.request_draft_restore());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Arc, AtomicBool, CancelOnDrop, ComposerReplyTo, LinkGoal, LinkSends, SendOptions,
        SendPlace, SendSlot, Task, snapshots,
    };
    use qiro::composer::DraftTopic;
    use qiro::ids::{AccountKey, ChatId, MessageId};

    fn target(account: &str, chat: i64) -> LinkGoal {
        LinkGoal {
            slot: SendSlot {
                account: AccountKey(account.to_string()),
                draft: DraftTopic::Chat.key(chat),
            },
            chat_id: ChatId(chat),
            place: SendPlace::default(),
            reply: Some(ComposerReplyTo::new(ChatId(chat), MessageId(5))),
            options: SendOptions::default(),
            typed: None,
        }
    }

    #[test]
    fn a_logged_out_account_stops_its_links_and_the_others_go() {
        let mut links = LinkSends::default();
        let mut start = |account| {
            let id = links.number();
            let stop = Arc::new(AtomicBool::new(false));
            links.start(
                target(account, 11),
                CancelOnDrop(stop.clone()),
                Task::ready(()),
            );
            (id, stop)
        };
        let (gone, stopped) = start("a");
        let (kept, runs) = start("b");
        links.cancel_account(&AccountKey("a".to_string()));
        assert!(stopped.load(std::sync::atomic::Ordering::Relaxed));
        assert!(!runs.load(std::sync::atomic::Ordering::Relaxed));
        assert!(links.finish(gone).is_none(), "nothing is sent for it");
        assert_eq!(links.finish(kept).map(|to| to.chat_id), Some(ChatId(11)));
        assert!(links.finish(kept).is_none(), "a send ends once");
    }

    #[test]
    fn the_file_goes_to_the_chat_and_reply_of_the_press() {
        let dir = qiro::scratch::temp_work_dir("qiro-links-test");
        std::fs::create_dir_all(&dir).unwrap();
        let files = [dir.join("a.mp3"), dir.join("b.zip")];
        for file in &files {
            std::fs::write(file, b"x").unwrap();
        }
        let snaps = snapshots(&files, &target("a", 11)).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(snaps.iter().all(|snap| snap.chat_id == 11));
        let replies: Vec<_> = snaps.iter().map(|snap| snap.reply_to.is_some()).collect();
        assert_eq!(replies.first(), Some(&true));
        assert!(replies.iter().skip(1).all(|reply| !reply));
    }
}
