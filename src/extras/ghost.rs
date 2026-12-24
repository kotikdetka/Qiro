//! Ghost (`qiro/ghost`): TDLib only reports what the client asks it to,
//! so hiding means not asking: no reading `viewMessages` (no read receipts;
//! the chat is read here only, `state::private_reads`, and fresh counts are
//! asked for without reading), no
//! `sendChatAction` (no "typing"), no `openStory` (no story view),
//! `online` kept false. A schedule turns parts on for some hours of the
//! day; chats in `read_chats` are read as usual.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

const DAY_MINUTES: u16 = 24 * 60;

/// Hours in which Ghost turns parts on by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GhostSchedule {
    pub on: bool,
    /// Minute of the day the hours start.
    pub from: u16,
    /// Minute of the day the hours end (may be past midnight: `to < from`).
    pub to: u16,
    pub read: bool,
    pub online: bool,
    pub typing: bool,
    pub stories: bool,
}

impl Default for GhostSchedule {
    fn default() -> Self {
        Self {
            on: false,
            from: 23 * 60,
            to: 7 * 60,
            read: true,
            online: true,
            typing: true,
            stories: false,
        }
    }
}

impl GhostSchedule {
    /// `minute` of the day falls inside the hours.
    pub fn covers(self, minute: u16) -> bool {
        if !self.on || self.from == self.to || self.from >= DAY_MINUTES || self.to >= DAY_MINUTES {
            return false;
        }
        if self.from < self.to {
            minute >= self.from && minute < self.to
        } else {
            minute >= self.from || minute < self.to
        }
    }
}

/// Ghost's switches; each part acts only while `enabled` (or the
/// schedule's hours).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GhostPrefs {
    pub enabled: bool,
    /// Don't send read receipts.
    pub read: bool,
    /// Don't show "online".
    pub online: bool,
    /// Don't send "typing" / "recording".
    pub typing: bool,
    /// Don't tell authors their story was seen.
    pub stories: bool,
    pub schedule: GhostSchedule,
    /// Chats read as usual even while reading is hidden.
    pub read_chats: BTreeSet<i64>,
}

impl Default for GhostPrefs {
    fn default() -> Self {
        Self {
            enabled: false,
            read: true,
            online: true,
            typing: true,
            stories: true,
            schedule: GhostSchedule::default(),
            read_chats: BTreeSet::new(),
        }
    }
}

/// What Ghost hides at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GhostHidden {
    pub read: bool,
    pub online: bool,
    pub typing: bool,
    pub stories: bool,
}

impl GhostPrefs {
    /// What is hidden at `minute` of the day: the switched-on parts, plus
    /// the schedule's parts inside its hours.
    pub fn hidden_at(&self, minute: u16) -> GhostHidden {
        let on = self.enabled;
        let mut hidden = GhostHidden {
            read: on && self.read,
            online: on && self.online,
            typing: on && self.typing,
            stories: on && self.stories,
        };
        let s = self.schedule;
        if s.covers(minute) {
            hidden.read |= s.read;
            hidden.online |= s.online;
            hidden.typing |= s.typing;
            hidden.stories |= s.stories;
        }
        hidden
    }

    /// Reading can be hidden at some hour: the chat menu offers exceptions.
    pub fn may_hide_read(&self) -> bool {
        (self.enabled && self.read) || (self.schedule.on && self.schedule.read)
    }

    /// Add or remove `chat_id` from the read exceptions.
    pub fn toggle_read_chat(&mut self, chat_id: i64) {
        if !self.read_chats.remove(&chat_id) {
            self.read_chats.insert(chat_id);
        }
    }
}

/// `minute` as "HH:MM".
pub fn ghost_clock(minute: u16) -> String {
    let minute = minute % DAY_MINUTES;
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

/// `minute` moved by `delta` minutes, around the day.
pub fn ghost_step(minute: u16, delta: i32) -> u16 {
    let day = i32::from(DAY_MINUTES);
    u16::try_from((i32::from(minute) + delta).rem_euclid(day)).unwrap_or(0)
}

static GHOST: Mutex<Option<GhostPrefs>> = Mutex::new(None);

/// Make `prefs` the Ghost in force (on load and on every change).
pub fn apply_ghost(prefs: &GhostPrefs) {
    *GHOST.lock().unwrap_or_else(PoisonError::into_inner) = Some(prefs.clone());
}

fn minute_now() -> u16 {
    let t = crate::local_time::civil_local(crate::local_time::now_unix());
    u16::from(t.hour) * 60 + u16::from(t.minute)
}

fn with_ghost<T: Default>(f: impl FnOnce(&GhostPrefs) -> T) -> T {
    GHOST
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .map(f)
        .unwrap_or_default()
}

/// What Ghost hides now.
pub fn ghost_hidden_now() -> GhostHidden {
    with_ghost(|g| g.hidden_at(minute_now()))
}

pub fn hides_read() -> bool {
    ghost_hidden_now().read
}

pub fn hides_online() -> bool {
    ghost_hidden_now().online
}

pub fn hides_typing() -> bool {
    ghost_hidden_now().typing
}

pub fn hides_stories() -> bool {
    ghost_hidden_now().stories
}

/// Read receipts may go to `chat_id` now: Ghost hides none, or the chat
/// is an exception.
pub fn read_allowed_in(chat_id: i64) -> bool {
    !with_ghost(|g| g.hidden_at(minute_now()).read && !g.read_chats.contains(&chat_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_act_only_when_enabled() {
        let mut g = GhostPrefs::default();
        assert_eq!(g.hidden_at(600), GhostHidden::default());
        g.enabled = true;
        g.typing = false;
        let h = g.hidden_at(600);
        assert!(h.read && h.online && h.stories && !h.typing);
    }

    #[test]
    fn schedule_wraps_past_midnight() {
        let s = GhostSchedule {
            on: true,
            ..GhostSchedule::default()
        };
        assert!(s.covers(23 * 60));
        assert!(s.covers(3 * 60));
        assert!(!s.covers(7 * 60));
        assert!(!s.covers(12 * 60));
        let day = GhostSchedule {
            from: 9 * 60,
            to: 18 * 60,
            ..s
        };
        assert!(day.covers(9 * 60) && !day.covers(18 * 60) && !day.covers(8 * 60));
        let same = GhostSchedule { to: s.from, ..s };
        assert!(!same.covers(s.from));
        assert!(!GhostSchedule::default().covers(23 * 60));
    }

    #[test]
    fn schedule_adds_its_parts_inside_its_hours() {
        let mut g = GhostPrefs::default();
        g.schedule.on = true;
        let night = g.hidden_at(0);
        assert!(night.read && night.online && night.typing && !night.stories);
        assert_eq!(g.hidden_at(12 * 60), GhostHidden::default());
        g.enabled = true;
        g.read = false;
        assert!(!g.hidden_at(12 * 60).read);
        assert!(g.hidden_at(0).read && g.hidden_at(0).stories);
    }

    #[test]
    fn read_exceptions_toggle() {
        let mut g = GhostPrefs::default();
        g.toggle_read_chat(5);
        assert!(g.read_chats.contains(&5));
        g.toggle_read_chat(5);
        assert!(g.read_chats.is_empty());
    }

    #[test]
    fn clock_steps_around_the_day() {
        assert_eq!(ghost_clock(23 * 60 + 5), "23:05");
        assert_eq!(ghost_step(0, -30), 23 * 60 + 30);
        assert_eq!(ghost_step(23 * 60 + 30, 30), 0);
    }
}
