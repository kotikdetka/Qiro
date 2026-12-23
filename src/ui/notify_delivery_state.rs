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
use std::time::{Duration, Instant};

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
    /// The run of message alerts going on now, over every chat and
    /// account: it rings once ([`rings`]).
    burst: Option<AlertBurst>,
    /// Redraws the TDLib poll asked for, batched by urgency
    /// (`notifications::PolledRedraw`).
    pub(super) polled_redraw: super::notifications::PolledRedraw,
    /// Qiro's own notification windows (`notify_windows`).
    pub(super) windows: super::notify_windows::NotifyWindows,
    /// Messages already announced, by the user who got them (`None` for
    /// supergroups and channels, whose ids are the same on every account):
    /// a group two signed-in accounts share, or one user signed in twice,
    /// announces a message once, not once per account.
    pub(super) announced: std::collections::VecDeque<(Option<i64>, ChatId, qiro::ids::MessageId)>,
}

/// A run of message alerts that follow each other closely.
#[derive(Debug, Clone, Copy)]
struct AlertBurst {
    /// When it last made a sound.
    rang: Instant,
    /// When its newest alert came.
    latest: Instant,
}

/// An alert this soon after the one before it belongs to the same burst.
const BURST_GAP: Duration = Duration::from_secs(10);
/// A burst that goes on rings again this long after its last sound.
const BURST_RING_EACH: Duration = Duration::from_secs(60);

/// Whether an alert at `now` makes a sound; records it in `burst`. The first
/// alert of a burst rings, the rest only show their banners.
fn rings(burst: &mut Option<AlertBurst>, now: Instant) -> bool {
    let quiet = burst.filter(|burst| {
        now.saturating_duration_since(burst.latest) < BURST_GAP
            && now.saturating_duration_since(burst.rang) < BURST_RING_EACH
    });
    *burst = Some(AlertBurst {
        rang: quiet.map_or(now, |burst| burst.rang),
        latest: now,
    });
    quiet.is_none()
}

/// How many announced messages `first_announcement` keeps.
const ANNOUNCED_KEEP: usize = 64;

/// Whether `message_id` in `chat_id` is announced for the first time;
/// records it. Supergroups and channels (`-100…` ids) share ids across
/// accounts; any other chat's ids are the same only for one `owner` (the
/// user signed in on two accounts). A notification with no message (a
/// reaction) always counts as first.
fn first_announcement(
    announced: &mut std::collections::VecDeque<(Option<i64>, ChatId, qiro::ids::MessageId)>,
    owner: Option<i64>,
    chat_id: ChatId,
    message_id: Option<qiro::ids::MessageId>,
) -> bool {
    let Some(message_id) = message_id else {
        return true;
    };
    let shared = chat_id.0 < -1_000_000_000_000;
    let owner = if shared { None } else { owner };
    if !shared && owner.is_none() {
        return true;
    }
    let seen = (owner, chat_id, message_id);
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
        owner: Option<i64>,
        chat_id: ChatId,
        message_id: Option<qiro::ids::MessageId>,
    ) -> bool {
        first_announcement(&mut self.announced, owner, chat_id, message_id)
    }

    /// Play a message alert's sound, unless its burst already rang. A chat
    /// turned down to 0 % stays out of it, so it never uses up the sound of
    /// the next chat.
    pub(super) fn ring(
        &mut self,
        sound: super::audio::NotificationSound,
        volume_percent: Option<u8>,
        now: Instant,
    ) {
        if volume_percent != Some(0) && rings(&mut self.burst, now) {
            self.notification_sounds.play_at(sound, volume_percent);
        }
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
            burst: None,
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

    /// Messages in a row, from any chats, make one sound; a long run rings
    /// once a minute, and a message after a pause rings at once.
    #[test]
    fn a_burst_of_alerts_rings_once() {
        let start = Instant::now();
        let mut burst = None;
        let mut rang = |secs: u64| rings(&mut burst, start + Duration::from_secs(secs));
        assert!(rang(0));
        assert!(!rang(0));
        assert!(!rang(9));
        assert!(!rang(18));
        assert!(rang(28));
        let run: Vec<u64> = (29..=100).filter(|secs| rang(*secs)).collect();
        assert_eq!(run, [88]);
    }

    #[test]
    fn a_shared_group_message_is_announced_once() {
        let mut seen = std::collections::VecDeque::new();
        let mut first = |owner: i64, chat: i64, id: i64| {
            first_announcement(&mut seen, Some(owner), ChatId(chat), Some(MessageId(id)))
        };
        assert!(first(1, -1_001_234_567_890, 7));
        assert!(!first(2, -1_001_234_567_890, 7));
        assert!(first(1, -1_001_234_567_890, 8));
        // Private and basic-group ids are per user: two users' chat 42 are
        // different chats.
        assert!(first(1, 42, 7));
        assert!(first(2, 42, 7));
    }

    /// One user signed in on two accounts: both queue the same private
    /// message, which pops up once.
    #[test]
    fn one_user_on_two_accounts_hears_a_message_once() {
        let mut seen = std::collections::VecDeque::new();
        assert!(first_announcement(
            &mut seen,
            Some(5),
            ChatId(42),
            Some(MessageId(7))
        ));
        assert!(!first_announcement(
            &mut seen,
            Some(5),
            ChatId(42),
            Some(MessageId(7))
        ));
        // A reaction has no message to match.
        assert!(first_announcement(&mut seen, Some(5), ChatId(42), None));
        assert!(first_announcement(&mut seen, Some(5), ChatId(42), None));
    }
}
