//! Qiro's own switches that need no UI: Ghost (`qiro/ghost`) and
//! Private mode (`qiro/misc`, "privacy.lock_all"). Both are app-wide
//! and live in `chat_prefs.json` (`settings::ChatPrefs::extras`).
//!
//! Ghost: TDLib only reports what the client asks it to, so hiding means
//! not asking: no `viewMessages` (no read receipts), no `sendChatAction`
//! (no "typing"), `online` kept false. Story views are not covered.
//!
//! Private mode: a set of privacy rules closed in one step. The old base
//! choice of each rule is remembered per account and given back when the
//! mode is turned off; exceptions are left as they are.
#![deny(clippy::indexing_slicing)]

use crate::lang::{Key, keys};
use crate::telegram::requests::PrivacyWho;
use crate::telegram::requests_privacy::PrivacySettingKey;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};

/// Ghost's switches; each part acts only while `enabled`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GhostPrefs {
    pub enabled: bool,
    /// Don't send read receipts.
    pub read: bool,
    /// Don't show "online".
    pub online: bool,
    /// Don't send "typing" / "recording".
    pub typing: bool,
}

impl Default for GhostPrefs {
    fn default() -> Self {
        Self {
            enabled: false,
            read: true,
            online: true,
            typing: true,
        }
    }
}

impl GhostPrefs {
    /// `(read, online, typing)` hidden now.
    pub fn hidden(self) -> (bool, bool, bool) {
        (
            self.enabled && self.read,
            self.enabled && self.online,
            self.enabled && self.typing,
        )
    }
}

static HIDE_READ: AtomicBool = AtomicBool::new(false);
static HIDE_ONLINE: AtomicBool = AtomicBool::new(false);
static HIDE_TYPING: AtomicBool = AtomicBool::new(false);

/// Make `prefs` the Ghost in force (on load and on every change).
pub fn apply_ghost(prefs: GhostPrefs) {
    let (read, online, typing) = prefs.hidden();
    HIDE_READ.store(read, Ordering::Relaxed);
    HIDE_ONLINE.store(online, Ordering::Relaxed);
    HIDE_TYPING.store(typing, Ordering::Relaxed);
}

pub fn hides_read() -> bool {
    HIDE_READ.load(Ordering::Relaxed)
}

pub fn hides_online() -> bool {
    HIDE_ONLINE.load(Ordering::Relaxed)
}

pub fn hides_typing() -> bool {
    HIDE_TYPING.load(Ordering::Relaxed)
}

/// Qiro's Chats switches that change how messages show
/// (`time.showSeconds`, `chats.edited_pencil`, `chats.reveal_spoilers`,
/// `adblock.hideSponsored`), with Qiro's defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatsPrefs {
    /// Message times as `12:34:56`.
    pub show_seconds: bool,
    /// «изм.» instead of «изменено» in the footer.
    pub short_edited: bool,
    /// Text and media spoilers open without a click.
    pub reveal_spoilers: bool,
    /// No sponsored messages in channels.
    pub hide_sponsored: bool,
}

impl Default for ChatsPrefs {
    fn default() -> Self {
        Self {
            show_seconds: false,
            short_edited: true,
            reveal_spoilers: false,
            hide_sponsored: false,
        }
    }
}

static SHOW_SECONDS: AtomicBool = AtomicBool::new(false);
static SHORT_EDITED: AtomicBool = AtomicBool::new(true);
static REVEAL_SPOILERS: AtomicBool = AtomicBool::new(false);
static HIDE_SPONSORED: AtomicBool = AtomicBool::new(false);

/// Make `prefs` the Chats switches in force (on load and on every change).
pub fn apply_chats(prefs: ChatsPrefs) {
    SHOW_SECONDS.store(prefs.show_seconds, Ordering::Relaxed);
    SHORT_EDITED.store(prefs.short_edited, Ordering::Relaxed);
    REVEAL_SPOILERS.store(prefs.reveal_spoilers, Ordering::Relaxed);
    HIDE_SPONSORED.store(prefs.hide_sponsored, Ordering::Relaxed);
}

pub fn shows_seconds() -> bool {
    SHOW_SECONDS.load(Ordering::Relaxed)
}

pub fn short_edited() -> bool {
    SHORT_EDITED.load(Ordering::Relaxed)
}

pub fn reveals_spoilers() -> bool {
    REVEAL_SPOILERS.load(Ordering::Relaxed)
}

pub fn hides_sponsored() -> bool {
    HIDE_SPONSORED.load(Ordering::Relaxed)
}

/// One rule Private mode closes: the rule, the choice it is set to, the
/// row's title, and whether it is picked until the user picks.
pub struct LockRow {
    pub key: PrivacySettingKey,
    pub target: PrivacyWho,
    pub title: Key,
    pub preset: bool,
}

/// Qiro's list, in its order.
pub const LOCK_ROWS: [LockRow; 11] = {
    use PrivacySettingKey as K;
    use PrivacyWho as W;
    const fn row(key: K, target: W, title: Key, preset: bool) -> LockRow {
        LockRow {
            key,
            target,
            title,
            preset,
        }
    }
    [
        row(K::ShowPhoneNumber, W::Nobody, keys::Q_EXTRAS_LOCK_PHONE, true),
        row(
            K::AllowFindingByPhoneNumber,
            W::Contacts,
            keys::Q_EXTRAS_LOCK_FIND_BY_PHONE,
            true,
        ),
        row(K::ShowStatus, W::Nobody, keys::Q_EXTRAS_LOCK_LAST_SEEN, true),
        row(
            K::AllowChatInvites,
            W::Nobody,
            keys::Q_EXTRAS_LOCK_INVITES,
            true,
        ),
        row(K::PeerToPeer, W::Nobody, keys::Q_EXTRAS_LOCK_P2P, true),
        row(K::AllowCalls, W::Contacts, keys::Q_EXTRAS_LOCK_CALLS, true),
        row(
            K::ShowProfilePhoto,
            W::Contacts,
            keys::Q_EXTRAS_LOCK_PHOTO,
            true,
        ),
        row(K::ShowBio, W::Contacts, keys::Q_EXTRAS_LOCK_BIO, true),
        row(
            K::ShowBirthdate,
            W::Contacts,
            keys::Q_EXTRAS_LOCK_BIRTHDAY,
            true,
        ),
        row(
            K::ShowLinkInForwardedMessages,
            W::Nobody,
            keys::Q_EXTRAS_LOCK_FORWARDS,
            true,
        ),
        row(
            K::AllowVoiceMessages,
            W::Contacts,
            keys::Q_EXTRAS_LOCK_VOICES,
            false,
        ),
    ]
};

/// Private mode's stored state. Accounts are keyed by user id.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrivateModePrefs {
    /// Picked rows (`td_type`s); `None` = the presets.
    pub selection: Option<BTreeSet<String>>,
    /// Accounts the switch is on for.
    pub locked: BTreeSet<String>,
    /// Accounts whose rules still have to be changed (survives a restart).
    pub pending: BTreeSet<String>,
    /// Per account: each closed rule's choice before.
    pub backup: BTreeMap<String, BTreeMap<String, PrivacyWho>>,
}

impl PrivateModePrefs {
    pub fn is_picked(&self, row: &LockRow) -> bool {
        self.selection
            .as_ref()
            .map_or(row.preset, |s| s.contains(row.key.td_type()))
    }

    pub fn set_picked(&mut self, key: PrivacySettingKey, on: bool) {
        let mut set = self.selection.take().unwrap_or_else(|| {
            LOCK_ROWS
                .iter()
                .filter(|r| r.preset)
                .map(|r| r.key.td_type().to_string())
                .collect()
        });
        if on {
            set.insert(key.td_type().to_string());
        } else {
            set.remove(key.td_type());
        }
        self.selection = Some(set);
    }

    /// Flip the switch for `account`; the rules change on the next
    /// [`Self::step`]s.
    pub fn set_locked(&mut self, account: &str, on: bool) {
        if on {
            self.locked.insert(account.to_string());
        } else {
            self.locked.remove(account);
        }
        self.pending.insert(account.to_string());
    }

    /// One pass for `account`: what to send now. `state` says where each
    /// rule stands. Returns `None` when nothing is left (the account
    /// leaves `pending`).
    pub fn step(
        &mut self,
        account: &str,
        state: impl Fn(PrivacySettingKey) -> RuleState,
    ) -> Option<Vec<LockAction>> {
        if !self.pending.contains(account) {
            return None;
        }
        let mut actions = Vec::new();
        let mut waiting = false;
        if self.locked.contains(account) {
            let picked: Vec<&LockRow> = LOCK_ROWS.iter().filter(|r| self.is_picked(r)).collect();
            let backup = self.backup.entry(account.to_string()).or_default();
            for row in picked {
                match state(row.key) {
                    RuleState::Absent => {
                        actions.push(LockAction::Fetch(row.key));
                        waiting = true;
                    }
                    RuleState::Busy => waiting = true,
                    RuleState::Gone => {}
                    RuleState::Ready(who) => {
                        backup.entry(row.key.td_type().to_string()).or_insert(who);
                        if who != row.target {
                            actions.push(LockAction::Set(row.key, row.target));
                        }
                    }
                }
            }
        } else {
            let backup = self.backup.entry(account.to_string()).or_default();
            let mut given_back = Vec::new();
            for (td, &was) in backup.iter() {
                let Some(row) = LOCK_ROWS.iter().find(|r| r.key.td_type() == td) else {
                    given_back.push(td.clone());
                    continue;
                };
                match state(row.key) {
                    RuleState::Absent => {
                        actions.push(LockAction::Fetch(row.key));
                        waiting = true;
                    }
                    RuleState::Busy => waiting = true,
                    RuleState::Gone => given_back.push(td.clone()),
                    RuleState::Ready(now) => {
                        if now != was {
                            actions.push(LockAction::Set(row.key, was));
                        }
                        given_back.push(td.clone());
                    }
                }
            }
            for td in given_back {
                backup.remove(&td);
            }
        }
        if self.backup.get(account).is_some_and(BTreeMap::is_empty) {
            self.backup.remove(account);
        }
        if !waiting {
            self.pending.remove(account);
        }
        Some(actions)
    }
}

/// Where one rule stands for [`PrivateModePrefs::step`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleState {
    /// Never loaded: fetch it.
    Absent,
    /// Loading or saving: wait.
    Busy,
    /// Failed to load or save: leave it.
    Gone,
    /// Loaded, with this base choice.
    Ready(PrivacyWho),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockAction {
    Fetch(PrivacySettingKey),
    Set(PrivacySettingKey, PrivacyWho),
}

/// Qiro's date in Message Info: `d.MM.yyyy HH:mm:ss`, local time.
pub fn full_date(unix: i32) -> String {
    let t = crate::local_time::civil_local(i64::from(unix));
    format!(
        "{}.{:02}.{} {:02}:{:02}:{:02}",
        t.day,
        t.month,
        t.year,
        t.hour,
        t.minute,
        unix.rem_euclid(60)
    )
}

/// Qiro's feed card date: `09.12 · 22:27`.
pub fn feed_date(unix: i32) -> String {
    let t = crate::local_time::civil_local(i64::from(unix));
    format!(
        "{:02}.{:02} · {:02}:{:02}",
        t.day, t.month, t.hour, t.minute
    )
}

/// What Message Info shows about one message.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MessageInfo {
    pub message_id: i64,
    pub chat_title: String,
    pub chat_id: i64,
    pub date: i32,
    pub edit_date: i32,
    pub forward_from: Option<String>,
    pub forward_date: i32,
    pub views: i32,
}

impl MessageInfo {
    /// Qiro's rows (`qiro_message_info.cpp` `Collect`), empty
    /// values left out. Ids are TDLib's (server message id × 2^20).
    pub fn rows(&self) -> Vec<(Key, String)> {
        let mut rows = vec![
            (keys::Q_EXTRAS_INFO_ID, self.message_id.to_string()),
            (
                keys::Q_EXTRAS_INFO_CHAT,
                format!("{} ({})", self.chat_title, self.chat_id),
            ),
        ];
        let mut date = |key, unix: i32| {
            if unix > 0 {
                rows.push((key, full_date(unix)));
            }
        };
        date(keys::Q_EXTRAS_INFO_SENT, self.date);
        date(keys::Q_EXTRAS_INFO_EDITED, self.edit_date);
        if let Some(from) = self.forward_from.clone().filter(|f| !f.is_empty()) {
            rows.push((keys::Q_EXTRAS_INFO_FORWARDED_FROM, from));
            if self.forward_date > 0 {
                rows.push((
                    keys::Q_EXTRAS_INFO_ORIGINAL_DATE,
                    full_date(self.forward_date),
                ));
            }
        }
        if self.views > 0 {
            rows.push((keys::Q_EXTRAS_INFO_VIEWS, self.views.to_string()));
        }
        rows
    }
}

/// The rows as Copy puts them on the clipboard: `label: value` lines.
pub fn info_text(rows: &[(&str, String)]) -> String {
    rows.iter()
        .map(|(label, value)| format!("{label}: {value}"))
        .collect::<Vec<_>>()
        .join(
            "
",
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use PrivacySettingKey as K;
    use PrivacyWho as W;

    #[test]
    fn ghost_parts_act_only_when_enabled() {
        let mut g = GhostPrefs::default();
        assert_eq!(g.hidden(), (false, false, false));
        g.enabled = true;
        g.typing = false;
        assert_eq!(g.hidden(), (true, true, false));
    }

    #[test]
    fn lock_fetches_then_closes_and_unlock_gives_back() {
        let mut p = PrivateModePrefs::default();
        p.selection = Some(["userPrivacySettingShowStatus".to_string()].into());
        p.set_locked("1", true);
        // Not loaded yet: fetch and keep waiting.
        assert_eq!(
            p.step("1", |_| RuleState::Absent),
            Some(vec![LockAction::Fetch(K::ShowStatus)])
        );
        assert!(p.pending.contains("1"));
        // Loaded as Everybody: close it, remember Everybody.
        assert_eq!(
            p.step("1", |_| RuleState::Ready(W::Everybody)),
            Some(vec![LockAction::Set(K::ShowStatus, W::Nobody)])
        );
        assert!(!p.pending.contains("1"));
        assert_eq!(p.step("1", |_| RuleState::Ready(W::Nobody)), None);
        // Off: Everybody comes back, the backup empties.
        p.set_locked("1", false);
        assert_eq!(
            p.step("1", |_| RuleState::Ready(W::Nobody)),
            Some(vec![LockAction::Set(K::ShowStatus, W::Everybody)])
        );
        assert!(p.backup.is_empty() && p.pending.is_empty());
    }

    #[test]
    fn already_closed_rule_is_remembered_and_not_resent() {
        let mut p = PrivateModePrefs::default();
        p.selection = Some(["userPrivacySettingShowStatus".to_string()].into());
        p.set_locked("1", true);
        assert_eq!(p.step("1", |_| RuleState::Ready(W::Nobody)), Some(vec![]));
        p.set_locked("1", false);
        assert_eq!(p.step("1", |_| RuleState::Ready(W::Nobody)), Some(vec![]));
        assert!(p.backup.is_empty());
    }

    #[test]
    fn message_info_leaves_out_empty_rows() {
        let info = MessageInfo {
            message_id: 1_048_576,
            chat_title: "Ann".into(),
            chat_id: 7,
            views: 3,
            ..Default::default()
        };
        let rows = info.rows();
        let keys: Vec<Key> = rows.iter().map(|(k, _)| *k).collect();
        assert_eq!(
            keys,
            vec![
                keys::Q_EXTRAS_INFO_ID,
                keys::Q_EXTRAS_INFO_CHAT,
                keys::Q_EXTRAS_INFO_VIEWS
            ]
        );
        assert_eq!(rows.get(1).map(|(_, v)| v.as_str()), Some("Ann (7)"));
        assert_eq!(
            info_text(&[("A", "1".into()), ("B", "2".into())]),
            "A: 1
B: 2"
        );
    }

    #[test]
    fn presets_until_picked() {
        let mut p = PrivateModePrefs::default();
        let voices = LOCK_ROWS.iter().find(|r| r.key == K::AllowVoiceMessages);
        let phone = LOCK_ROWS.iter().find(|r| r.key == K::ShowPhoneNumber);
        assert!(voices.is_some_and(|r| !p.is_picked(r)));
        p.set_picked(K::AllowVoiceMessages, true);
        assert!(voices.is_some_and(|r| p.is_picked(r)));
        assert!(phone.is_some_and(|r| p.is_picked(r)), "presets kept");
    }
}
