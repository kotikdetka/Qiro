//! "Lock when the window is not in focus" (mokaGram `passguard.lock_inactive`,
//! `mokagram_passcode_guard.cpp`): Qiro locks with its passcode once no Qiro
//! window has been active for the chosen delay. Off by default.

use super::*;
use gpui_kit::component::switch_row::SwitchRowExt as _;
use qiro::lang::{keys, tr};

/// How often the check runs while it is on: a switch to another app is
/// noticed within this.
const POLL: Duration = Duration::from_secs(1);

/// The setting and where its countdown is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum InactiveLock {
    #[default]
    Off,
    /// On, and a Qiro window is active.
    Watching { secs: u32 },
    /// On, and no Qiro window has been active since `since`.
    Away { secs: u32, since: Instant },
}

/// mokaGram's passcode-guard settings of the passcode box, kept together:
/// the two "away" locks and the wipe after wrong tries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct AwayLocks {
    pub(crate) inactive: InactiveLock,
    /// "Lock with the computer" (mokaGram `passguard.lock_screen`).
    pub(crate) with_screen: bool,
    /// Wrong tries before the wipe, 0 off (mokaGram `passguard.wipe`).
    pub(crate) wipe_after: u32,
    pub(crate) wipe_action: passcode::WipeAction,
}

impl AwayLocks {
    pub(crate) fn from_config(config: Option<&passcode::PasscodeConfig>) -> Self {
        Self {
            inactive: InactiveLock::from_secs(config.and_then(|c| c.lock_inactive_secs)),
            with_screen: config.is_some_and(|c| c.lock_with_screen),
            wipe_after: config.map_or(0, |c| c.wipe_after),
            wipe_action: config.map(|c| c.wipe_action).unwrap_or_default(),
        }
    }

    /// One check: the focus countdown, then the computer's screen lock.
    pub(super) fn step(&mut self, active: bool, screen_locked: bool, now: Instant) -> InactiveStep {
        if self.with_screen && screen_locked {
            return InactiveStep::Lock;
        }
        match self.inactive.step(active, now) {
            InactiveStep::Off if self.with_screen => InactiveStep::CheckIn(POLL),
            step => step,
        }
    }
}

/// What one check asks of the auto-lock task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum InactiveStep {
    Off,
    Lock,
    CheckIn(Duration),
}

impl InactiveLock {
    pub(crate) fn from_secs(secs: Option<u32>) -> Self {
        secs.map_or(Self::Off, |secs| Self::Watching { secs })
    }

    pub(crate) fn secs(self) -> Option<u32> {
        match self {
            Self::Off => None,
            Self::Watching { secs } | Self::Away { secs, .. } => Some(secs),
        }
    }

    /// One check: `active` is whether any Qiro window has focus now.
    pub(super) fn step(&mut self, active: bool, now: Instant) -> InactiveStep {
        let Some(secs) = self.secs() else {
            return InactiveStep::Off;
        };
        if active {
            *self = Self::Watching { secs };
            return InactiveStep::CheckIn(POLL);
        }
        let since = match *self {
            Self::Away { since, .. } => since,
            _ => now,
        };
        let delay = Duration::from_secs(secs.into());
        let gone = now.saturating_duration_since(since);
        if gone >= delay {
            *self = Self::Watching { secs };
            return InactiveStep::Lock;
        }
        *self = Self::Away { secs, since };
        InactiveStep::CheckIn(delay.saturating_sub(gone).min(POLL))
    }
}

impl InactiveStep {
    /// The auto-lock task's sleep, shortened so this check runs in time.
    pub(super) fn cap(self, wait_ms: Option<u64>) -> Option<u64> {
        match self {
            Self::CheckIn(d) => {
                let d = u64::try_from(d.as_millis()).unwrap_or(u64::MAX);
                Some(wait_ms.map_or(d, |w| w.min(d)))
            }
            Self::Off | Self::Lock => wait_ms,
        }
    }
}

fn choice_label(secs: Option<u32>) -> String {
    match secs {
        None => tr(keys::Q_PREFS_LOCK_INACTIVE_OFF).to_string(),
        Some(0) => tr(keys::Q_PREFS_LOCK_INACTIVE_AT_ONCE).to_string(),
        Some(secs) => passcode::autolock_label(secs),
    }
}

impl QiroApp {
    pub(super) fn lock_inactive_step(&mut self, cx: &App) -> InactiveStep {
        let active = cx.active_window().is_some();
        let locks = &mut self.account.passcode.lock_inactive;
        // Asked only when the setting is on: it is a system call a second.
        let screen = locks.with_screen && passcode::screen_locked() == Some(true);
        locks.step(active, screen, Instant::now())
    }

    fn set_lock_inactive(&mut self, secs: Option<u32>, cx: &mut Context<Self>) {
        // A running job saves the config it loaded before hashing.
        if self.account.passcode.job.is_running() {
            return;
        }
        if self.save_passcode_setting(|root| passcode::set_lock_inactive(root, secs)) {
            self.account.passcode.lock_inactive.inactive = InactiveLock::from_secs(secs);
            qiro::wake::PASSCODE.poke();
        }
        cx.notify();
    }

    fn set_lock_with_screen(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.account.passcode.job.is_running() {
            return;
        }
        if self.save_passcode_setting(|root| passcode::set_lock_with_screen(root, on)) {
            self.account.passcode.lock_inactive.with_screen = on;
            qiro::wake::PASSCODE.poke();
        }
        cx.notify();
    }

    /// The setting's title, choices and note in the passcode box.
    pub(super) fn lock_inactive_section(&mut self, busy: bool, cx: &mut Context<Self>) -> Div {
        let current = self.account.passcode.lock_inactive.inactive.secs();
        let screen = passcode::screen_lock_known().then(|| self.lock_with_screen_row(busy, cx));
        let mut choices = div().flex().flex_wrap().gap_1();
        for secs in passcode::LOCK_INACTIVE_CHOICES {
            let id = secs.map_or(-1, i64::from);
            choices = choices.child(
                Button::new(SharedString::from(format!("lock-inactive-{id}")))
                    .label(choice_label(secs))
                    .outline()
                    .selected(secs == current)
                    .disabled(busy)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.account.passcode.set_error(None);
                        this.set_lock_inactive(secs, cx)
                    })),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_sm()
                    .font_semibold()
                    .child(tr(keys::Q_PREFS_LOCK_INACTIVE)),
            )
            .child(choices)
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(keys::Q_PREFS_LOCK_INACTIVE_NOTE)),
            )
            .children(screen)
    }

    fn lock_with_screen_row(
        &mut self,
        busy: bool,
        cx: &mut Context<Self>,
    ) -> gpui_kit::component::switch_row::SwitchRow {
        let label = tr(keys::Q_PREFS_LOCK_WITH_SCREEN);
        div()
            .pt_2()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().text_sm().font_semibold().child(label))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(tr(keys::Q_PREFS_LOCK_WITH_SCREEN_NOTE)),
                    ),
            )
            .child(
                Switch::new("passcode-lock-with-screen")
                    .checked(self.account.passcode.lock_inactive.with_screen)
                    .disabled(busy)
                    .accessibility_label(label)
                    .on_click(cx.listener(|this, &on, _, cx| this.set_lock_with_screen(on, cx))),
            )
            .switch_row()
    }
}

#[cfg(test)]
mod tests {
    use super::{AwayLocks, InactiveLock, InactiveStep, POLL};
    use std::time::{Duration, Instant};

    #[test]
    fn locks_only_after_the_delay_away_and_an_activation_resets_it() {
        let t0 = Instant::now();
        let mut lock = InactiveLock::from_secs(Some(60));
        assert_eq!(lock.step(true, t0), InactiveStep::CheckIn(POLL));
        assert_eq!(lock.step(false, t0), InactiveStep::CheckIn(POLL));
        let t30 = t0 + Duration::from_secs(30);
        assert_eq!(lock.step(false, t30), InactiveStep::CheckIn(POLL));
        // Back in Qiro: the countdown starts over.
        assert_eq!(lock.step(true, t30), InactiveStep::CheckIn(POLL));
        assert_eq!(lock.step(false, t30), InactiveStep::CheckIn(POLL));
        assert_eq!(
            lock.step(false, t0 + Duration::from_secs(89)),
            InactiveStep::CheckIn(POLL)
        );
        assert_eq!(
            lock.step(false, t30 + Duration::from_secs(60)),
            InactiveStep::Lock
        );
    }

    #[test]
    fn a_locked_screen_locks_only_with_the_setting_on() {
        let now = Instant::now();
        let mut off = AwayLocks::default();
        assert_eq!(off.step(true, true, now), InactiveStep::Off);
        let mut on = AwayLocks {
            with_screen: true,
            ..Default::default()
        };
        assert_eq!(on.step(true, false, now), InactiveStep::CheckIn(POLL));
        assert_eq!(on.step(true, true, now), InactiveStep::Lock);
    }

    #[test]
    fn at_once_locks_on_the_first_check_away_and_off_never_does() {
        let now = Instant::now();
        assert_eq!(
            InactiveLock::from_secs(Some(0)).step(false, now),
            InactiveStep::Lock
        );
        assert_eq!(InactiveLock::Off.step(false, now), InactiveStep::Off);
        assert_eq!(InactiveStep::CheckIn(POLL).cap(Some(5000)), Some(1000));
        assert_eq!(InactiveStep::CheckIn(POLL).cap(None), Some(1000));
        assert_eq!(InactiveStep::Off.cap(None), None);
    }
}
