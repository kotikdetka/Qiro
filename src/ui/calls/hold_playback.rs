//! What a call pauses and gives back at its end, as Telegram Desktop's
//! `Player::Instance::pauseOnCall` / `resumeOnCall` do: the song or voice
//! message, round videos heard in the chat, and the viewer's video.
use super::*;
use qiro::ids::ChatMessage;

/// The call's hold on the sounds that were playing when it came.
#[derive(Default)]
pub(in crate::ui) enum CallHold {
    #[default]
    NoCall,
    InCall {
        /// The track, until you play or change it yourself.
        track: Option<ChatMessage>,
        /// Round videos heard in a chat, by chat and message.
        rounds: Vec<(i64, i64)>,
        /// Windows whose media viewer was playing a video.
        viewers: Vec<Option<ChatId>>,
    },
}

impl QiroApp {
    /// A call is dialled, rings or runs, or a voice chat is joined. A live
    /// story plays through a group call of its own and holds nothing.
    pub(in crate::ui) fn in_any_call(&self) -> bool {
        self.session().is_some_and(|session| {
            let calls = &session.calls;
            calls.active_call.is_some()
                || !calls.creates.is_empty()
                || calls
                    .active_group_call
                    .as_ref()
                    .is_some_and(|call| call.is_joined && !call.is_live_story)
                || crate::ui::call_conference_ui::ringing_invite_key(session).is_some()
        })
    }

    /// Pause what plays when a call starts, play it on when it ends.
    pub(in crate::ui) fn sync_call_hold(&mut self, cx: &mut Context<Self>) {
        match (self.in_any_call(), &self.call_screen.hold) {
            (true, CallHold::NoCall) => {
                self.call_screen.hold = self.hold_for_call(cx);
                self.story_call_changed(cx);
            }
            (true, CallHold::InCall { track: Some(_), .. }) if self.is_playing() => {
                if let CallHold::InCall { track, .. } = &mut self.call_screen.hold {
                    *track = None;
                }
            }
            (false, CallHold::InCall { .. }) => {
                let hold = std::mem::take(&mut self.call_screen.hold);
                self.release_after_call(hold, cx);
                self.story_call_changed(cx);
            }
            _ => {}
        }
    }

    fn hold_for_call(&mut self, cx: &mut Context<Self>) -> CallHold {
        let track = self.active_playback_key().filter(|_| self.is_playing());
        if track.is_some() {
            self.pause_active_playback();
        }
        let rounds = self.players.inline_videos.sounding();
        for (chat, message) in &rounds {
            self.players.inline_videos.toggle_sound(*chat, *message);
        }
        let mut viewers = Vec::new();
        self.in_every_window(cx, |app, cx| {
            let plays = app.viewer_transport().is_some_and(|t| t.is_playing());
            if plays && !app.viewer_loops() {
                app.pause_viewer_video(cx);
                viewers.push(app.windows.scope);
            }
        });
        CallHold::InCall {
            track,
            rounds,
            viewers,
        }
    }

    fn release_after_call(&mut self, hold: CallHold, cx: &mut Context<Self>) {
        let CallHold::InCall {
            track,
            rounds,
            viewers,
        } = hold
        else {
            return;
        };
        if track.is_some() && track == self.active_playback_key() && !self.is_playing() {
            self.resume_active_playback(cx);
        }
        for (chat, message) in rounds {
            // Only a clip still paused where the call left it.
            if self.players.inline_videos.is_sound_paused((chat, message)) {
                self.players.inline_videos.toggle_sound(chat, message);
            }
        }
        for window in viewers {
            self.in_window_scope(window, cx, |app, cx| {
                if app.viewer_transport().is_some_and(|t| !t.is_playing()) {
                    app.resume_viewer_video(cx);
                }
            });
        }
        cx.notify();
    }
}
