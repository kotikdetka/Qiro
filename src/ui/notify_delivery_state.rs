//! Notification delivery: OS clicks, in-flight workers, reply targets,
//! photo waits, sounds, the poll's redraw batching and Qiro's own
//! notification windows. All of it is the app's: each item names the
//! account it is for, which need not be the one on screen. The mute, sound
//! and auto-delete menus a person opens for the account on screen are
//! `notify_state::NotifyUi`, on `OnScreen`.
#![deny(clippy::indexing_slicing)]

use qiro::ids::ChatId;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicUsize;

pub(crate) struct NotifyDelivery {
    /// Phase 8.1: clicks on notifications of the account on screen, waiting
    /// for the next render to open the chat. Each names the account it was
    /// shown for; one whose account is no longer on screen goes back to
    /// `background.clicks` instead of running here.
    pub(super) notify_clicks: Arc<Mutex<Vec<qiro::notify_accounts::ChatClick>>>,
    /// Phase 8.1: in-flight OS notification workers; capped so a message
    /// burst cannot stack threads.
    pub(super) notify_inflight: Arc<AtomicUsize>,
    /// The message each shown notification announces, by the account it
    /// was shown for and the chat: an inline reply typed into it answers
    /// that message (`qiro::notify::plan_inline_reply`).
    pub(super) reply_targets:
        std::collections::HashMap<(qiro::ids::AccountKey, ChatId), qiro::ids::MessageId>,
    /// A reply typed into a notification that could not be sent (no
    /// rights, a closed topic, a channel), by the account it was typed
    /// for and the chat. The chat opens instead and the text goes into its
    /// composer there (`QiroApp::compose_unsent_reply`).
    pub(super) unsent_replies: std::collections::HashMap<(qiro::ids::AccountKey, ChatId), String>,
    /// Notifications waiting for their photo (`notifications::photo_preview`),
    /// by the account they are for and the chat. A newer notification for
    /// the chat, or its dismissal, removes the entry and the wait ends
    /// without showing.
    pub(super) preview_waits: std::collections::HashMap<
        (qiro::ids::AccountKey, ChatId),
        super::notifications::PreviewWait,
    >,
    /// Avatar decodes in flight, by photo path, each holding its task and
    /// the notifications waiting on it (`notifications::avatar_icon`).
    pub(super) avatar_decodes:
        std::collections::HashMap<std::path::PathBuf, super::notifications::AvatarDecode>,
    pub(super) notification_sounds: super::audio::NotificationSounds,
    /// Redraws the TDLib poll asked for, batched by urgency
    /// (`notifications::PolledRedraw`).
    pub(super) polled_redraw: super::notifications::PolledRedraw,
    /// Qiro's own notification windows (`notify_windows`).
    pub(super) windows: super::notify_windows::NotifyWindows,
    /// Supergroup and channel messages already announced: their ids are
    /// the same on every account, so one message in a group two signed-in
    /// accounts share is announced once, not once per account.
    pub(super) announced: std::collections::VecDeque<(ChatId, qiro::ids::MessageId)>,
}

/// How many announced messages `first_announcement` keeps.
const ANNOUNCED_KEEP: usize = 64;

/// Whether `message_id` in `chat_id` is announced for the first time;
/// records it. Only supergroups and channels (`-100…` ids) share ids across
/// accounts; anything else always counts as first.
fn first_announcement(
    announced: &mut std::collections::VecDeque<(ChatId, qiro::ids::MessageId)>,
    chat_id: ChatId,
    message_id: Option<qiro::ids::MessageId>,
) -> bool {
    let Some(message_id) = message_id.filter(|_| chat_id.0 < -1_000_000_000_000) else {
        return true;
    };
    let seen = (chat_id, message_id);
    if announced.contains(&seen) {
        return false;
    }
    if announced.len() >= ANNOUNCED_KEEP {
        announced.pop_front();
    }
    announced.push_back(seen);
    true
}

impl NotifyDelivery {
    /// Whether `message_id` in `chat_id` is announced for the first time
    /// ([`first_announcement`]).
    pub(super) fn first_announcement(
        &mut self,
        chat_id: ChatId,
        message_id: Option<qiro::ids::MessageId>,
    ) -> bool {
        first_announcement(&mut self.announced, chat_id, message_id)
    }

    /// `account` logged out or was removed: what its notifications kept
    /// goes with it.
    pub(super) fn forget_account(&mut self, account: &qiro::ids::AccountKey) {
        self.reply_targets.retain(|(owner, _), _| owner != account);
        self.unsent_replies.retain(|(owner, _), _| owner != account);
        self.preview_waits.retain(|(owner, _), _| owner != account);
        for decode in self.avatar_decodes.values_mut() {
            decode.forget_account(account);
        }
    }

    pub(super) fn new(audio_output: &super::audio::SharedOutput) -> Self {
        Self {
            notify_clicks: Arc::new(Mutex::new(Vec::new())),
            notify_inflight: Arc::new(AtomicUsize::new(0)),
            reply_targets: std::collections::HashMap::new(),
            unsent_replies: std::collections::HashMap::new(),
            preview_waits: std::collections::HashMap::new(),
            avatar_decodes: std::collections::HashMap::new(),
            notification_sounds: super::audio::NotificationSounds::new(audio_output.clone()),
            polled_redraw: super::notifications::PolledRedraw::new(std::time::Instant::now()),
            windows: super::notify_windows::NotifyWindows::new(),
            announced: std::collections::VecDeque::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qiro::ids::MessageId;

    #[test]
    fn a_shared_group_message_is_announced_once() {
        let mut seen = std::collections::VecDeque::new();
        let mut first =
            |chat: i64, id: i64| first_announcement(&mut seen, ChatId(chat), Some(MessageId(id)));
        assert!(first(-1_001_234_567_890, 7));
        assert!(!first(-1_001_234_567_890, 7));
        assert!(first(-1_001_234_567_890, 8));
        // Private and basic-group ids are per account.
        assert!(first(42, 7));
        assert!(first(42, 7));
    }
}
