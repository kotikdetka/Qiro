//! Handing out what the account on screen queued for the OS, from the poll
//! (`QiroApp::poll_live`) or the main window's render.
#![deny(clippy::indexing_slicing)]

use super::super::app::QiroApp;
use super::super::audio::NotificationSound;
use gpui_kit::*;
use qiro::locks::LockExt;

impl QiroApp {
    /// Hand out what the account on screen queued for the OS: withdrawn
    /// notifications, banners, sounds, the Dock bounce, the incoming-call
    /// toast and ringtone, and a settled tone upload. Each poll runs this, because a
    /// hidden, minimized or covered main window does not draw (tdesktop's
    /// notification manager runs on data events too). `window`: the main
    /// window, when its render runs this.
    pub(super) fn deliver_notifications(
        &mut self,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        // Before its first notification: a second sign-in of one user.
        self.refuse_duplicate_sign_in(cx);
        self.keep_account_names();
        let picker_open = self.notify.sound_picker_open();
        if let Some(drain) = self.live.as_mut().map(|live| {
            if !picker_open {
                live.driver.session.settings.forget_sound_previews();
            }
            qiro::notify_accounts::drain_on_screen(&mut live.driver.session)
        }) {
            self.hand_out_notifications(drain, window, cx);
        }
        // The call windows follow the call from here too, not from the
        // main window's frame alone, which a hidden main window never draws.
        self.sync_call_windows(cx);
        self.announce_ringing_call(cx);
        // The ringtone follows the call's state, as tdesktop's
        // `Calls::Instance` does, not a paint; the call tick keeps it looping.
        self.ensure_call_tick(cx);
        self.sync_call_sounds();
        self.settle_tone_upload(cx);
    }

    /// Show one drain of the account on screen (`deliver_notifications`).
    pub(in crate::ui) fn hand_out_notifications(
        &mut self,
        drain: qiro::notify_accounts::NotifyDrain,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        // Notifications whose chat was read elsewhere (or removed by TDLib)
        // are withdrawn from the OS notification center.
        for chat_id in drain.clears {
            self.dismiss_os_notification(chat_id, cx);
        }
        // tdesktop skips its own sound and the Dock bounce / taskbar flash
        // while the system is in Do Not Disturb; the OS banner is the OS's.
        // Only probe the OS when there is something to decide about.
        let dnd = qiro::notify_focus::needs_probe(drain.attention, drain.notifications.len())
            && qiro::notify_focus::dnd_active();
        if drain.attention {
            self.request_message_attention(window, dnd, cx);
        }
        for queued in drain.notifications {
            // A group message another signed-in account already announced.
            if !self
                .delivery
                .first_announcement(drain.owner, queued.chat_id, queued.message_id)
            {
                continue;
            }
            let plan = qiro::notify_focus::plan_alert(qiro::notify_focus::AlertInput {
                flash_enabled: false,
                sound_wanted: queued.sound.is_some(),
                dnd,
            });
            if let (true, Some(kind)) = (plan.sound, queued.sound) {
                self.play_notification_sound(kind, queued.chat_id);
            }
            self.spawn_os_notification(queued, cx);
        }
        // Parity slice: custom sounds whose downloads just completed.
        for path in drain.sound_plays {
            self.delivery
                .notification_sounds
                .play(NotificationSound::File(path));
        }
    }

    /// The taskbar flash / Dock bounce a new message asked for, on any
    /// account, unless Do Not Disturb is on. With no `window` it goes
    /// through the main window's handle at once: a hidden or minimized
    /// window draws no frame to do it from.
    pub(in crate::ui) fn request_message_attention(
        &self,
        window: Option<&mut Window>,
        dnd: bool,
        cx: &mut Context<Self>,
    ) {
        #[cfg(test)]
        attention_asks::note();
        let plan = qiro::notify_focus::plan_alert(qiro::notify_focus::AlertInput {
            flash_enabled: true,
            sound_wanted: false,
            dnd,
        });
        if !plan.flash {
            return;
        }
        match window {
            Some(window) => window.request_attention(),
            None => {
                if let Some(main) = self.main_window.handle {
                    let _ = main.update(cx, |_, window, _| window.request_attention());
                }
            }
        }
    }

    /// The incoming call ringing on the account on screen: `(call id,
    /// caller user id, video)`.
    fn ringing_call(&self) -> Option<(i32, i64, bool)> {
        self.session()
            .and_then(qiro::notify_accounts::ringing_incoming_call)
    }

    /// Picks on the incoming-call notification. Accepting must never act
    /// on a different call, and TDLib call ids repeat across accounts, so
    /// only the picks for the call ringing on screen are answered here. A
    /// pick for a call still ringing on a background account stays queued
    /// for `flush_background_call_picks`; any other (the call already ended
    /// or was answered) is dropped.
    pub(in crate::ui) fn answer_call_picks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ringing = self
            .session()
            .map(|session| session.account.clone())
            .zip(self.ringing_call().map(|(call_id, ..)| call_id));
        let queue = self.calls.notify_clicks.clone();
        let mine = {
            let mut picks = queue.lock_or_recover();
            let mine = match &ringing {
                Some((account, call_id)) => {
                    qiro::notify_call::take_call_picks(&mut picks, account, *call_id)
                }
                None => Vec::new(),
            };
            picks.retain(|pick| self.background_call_rings(pick));
            mine
        };
        for action in mine {
            match action {
                qiro::notify_call::CallNotificationAction::Accept => self.accept_incoming_call(cx),
                qiro::notify_call::CallNotificationAction::Decline => self.hang_up_call(cx),
                qiro::notify_call::CallNotificationAction::Open => {
                    self.call_screen.wanted = crate::ui::calls_state::WindowWanted::Open;
                    cx.activate(true);
                    window.activate_window();
                    if let Some(handle) = self.calls.window.handle() {
                        let _ = handle.update(cx, |_, window, _| window.activate_window());
                    }
                }
            }
        }
    }

    /// Whether the window in front shows an incoming call: the main
    /// window (its call bar) or the call window itself.
    fn call_ring_seen(&self, cx: &App) -> bool {
        cx.active_window().is_some_and(|active| {
            Some(active) == self.main_window.handle || Some(active) == self.calls.window.handle()
        })
    }

    /// Announce a new ringing call when no Qiro window is in front, and
    /// withdraw the notification once the call stops ringing.
    fn announce_ringing_call(&mut self, cx: &mut Context<Self>) {
        let Some((call_id, user_id, is_video)) = self.ringing_call() else {
            // Not ringing any more: take the toast down (macOS and Windows;
            // a Linux `notify-send` toast expires on its own).
            if let Some((account, call_id)) = self.calls.notified.take()
                && qiro::notify::current_backend() == qiro::notify::NotifyBackend::Native
            {
                cx.dismiss_system_notification(&qiro::notify_call::call_notification_tag(
                    &account.0, call_id,
                ))
                .detach();
            }
            return;
        };
        let account = self.notification_account(None);
        let caller = self.call_peer_name(user_id);
        let Some(notification) =
            qiro::notify_call::decide_call_notify(&qiro::notify_call::CallNotifyInput {
                call_id,
                caller: &caller,
                is_video,
                // Seen in the main or the call window only: a chat window
                // in front shows no call, so the OS notification goes out.
                app_active: self.call_ring_seen(cx),
                // Call ids are per account: another account's call with
                // the same id was a different call.
                last_notified: self
                    .calls
                    .notified
                    .as_ref()
                    .filter(|(notified_on, _)| *notified_on == account)
                    .map(|(_, call_id)| *call_id),
                locked: self.account.passcode.is_locked(),
            })
        else {
            return;
        };
        // The slot holds one toast: a toast it held for another call (that
        // one ended between two polls) goes down before it is overwritten.
        if let Some((old_account, old_call)) = self.calls.notified.take()
            && (old_account != account || old_call != call_id)
            && qiro::notify::current_backend() == qiro::notify::NotifyBackend::Native
        {
            cx.dismiss_system_notification(&qiro::notify_call::call_notification_tag(
                &old_account.0,
                old_call,
            ))
            .detach();
        }
        self.calls.notified = Some((account.clone(), call_id));
        self.spawn_call_notification_as(&account, notification, cx);
    }
}

/// How many times a new message asked for the taskbar flash / Dock bounce
/// on this thread, so a test can see it was asked at once.
#[cfg(test)]
pub(in crate::ui) mod attention_asks {
    use std::cell::Cell;

    thread_local! {
        static ASKS: Cell<u32> = const { Cell::new(0) };
    }

    pub(super) fn note() {
        ASKS.with(|asks| asks.set(asks.get().saturating_add(1)));
    }

    /// The asks since the last call.
    pub(in crate::ui) fn take() -> u32 {
        ASKS.with(Cell::take)
    }
}
