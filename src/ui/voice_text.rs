//! Voice messages turned into text on this device (`qiro::speech`): one
//! the user pressed Transcribe on, and new ones in the chat on screen.
//! What the device cannot make out goes to the server's recognition when
//! it was asked for by hand.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::audio::{CancelOnDrop, speech_sound};
use gpui_kit::*;
use qiro::ids::{ChatMessage, FileId};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

const DOWNLOAD_PRIORITY: i32 = 32;

/// One voice message at a time: each takes several processors.
enum Listening {
    Idle,
    To {
        key: ChatMessage,
        by: AskedBy,
        _cancel: CancelOnDrop,
        _task: Task<()>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AskedBy {
    /// The Transcribe button: the server is asked when nothing is heard.
    Press,
    /// The setting for new messages: nothing heard leaves the button.
    Arrival,
}

/// The account's voice messages being recognized (`OnScreen`).
pub(in crate::ui) struct VoiceTexts {
    /// Messages sent after the account came on screen are the new ones.
    since: i64,
    /// Pressed, waiting for the file or for their turn.
    asked: Vec<(ChatMessage, FileId)>,
    /// Listened to without a word heard: not tried again.
    silent: HashSet<ChatMessage>,
    listening: Listening,
}

impl VoiceTexts {
    pub(super) fn new() -> Self {
        Self {
            since: qiro::local_time::now_unix(),
            asked: Vec::new(),
            silent: HashSet::new(),
            listening: Listening::Idle,
        }
    }
}

impl super::on_screen::Farewell for VoiceTexts {
    /// The messages stay with the account: their buttons stop waiting.
    fn farewell(app: &mut QiroApp, _window: &mut Window, _cx: &mut Context<QiroApp>) {
        let mut waiting: Vec<_> = app
            .voice_texts
            .asked
            .drain(..)
            .map(|(key, _)| key)
            .collect();
        if let Listening::To { key, .. } =
            std::mem::replace(&mut app.voice_texts.listening, Listening::Idle)
        {
            waiting.push(key);
        }
        if let Some(session) = app.session_mut() {
            for key in waiting {
                session.device_heard(key, None);
            }
        }
    }
}

impl QiroApp {
    /// Transcribe was pressed: whether this device takes the message.
    pub(super) fn hear_voice(&mut self, key: ChatMessage, cx: &mut Context<Self>) -> bool {
        if self.voice_texts.silent.contains(&key) {
            return false;
        }
        let Some(session) = self.session() else {
            return false;
        };
        if !session.settings.media_prefs.device_speech {
            return false;
        }
        let Some(file) = session.voice_to_hear(key) else {
            return false;
        };
        if self.voice_path(file).is_none() {
            let sent = self
                .live
                .as_mut()
                .is_some_and(|live| live.driver.download_file(file, DOWNLOAD_PRIORITY).is_ok());
            if !sent {
                return false;
            }
        }
        if let Some(session) = self.session_mut() {
            session.device_listens(key);
        }
        self.voice_texts.asked.push((key, file));
        cx.notify();
        true
    }

    fn voice_path(&self, file: FileId) -> Option<PathBuf> {
        let file = self.session()?.media.files.get(&file.0)?;
        file.usable_path().map(PathBuf::from)
    }

    /// Frame upkeep: the next voice message to listen to.
    pub(in crate::ui) fn voice_texts_upkeep(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.session_mut() else {
            return;
        };
        let open = session.open_chat_id();
        if let Some(chat) = open {
            session.restore_device_texts(chat);
        }
        if !matches!(self.voice_texts.listening, Listening::Idle) {
            return;
        }
        let mut lost = Vec::new();
        let mut next = None;
        for (key, file) in &self.voice_texts.asked {
            if let Some(path) = self.voice_path(*file) {
                next = Some((*key, path));
                break;
            }
            let coming = self.session().is_some_and(|session| {
                let media = &session.media;
                media.downloads.is_downloading(file.0, &media.files)
            });
            if !coming {
                lost.push(*key);
            }
        }
        // The file did not come: the server has its own copy.
        for key in lost {
            self.voice_texts.asked.retain(|(asked, _)| *asked != key);
            self.voice_heard(key, AskedBy::Press, None, cx);
        }
        if let Some((key, path)) = next {
            self.voice_texts.asked.retain(|(asked, _)| *asked != key);
            self.listen_to_voice(key, AskedBy::Press, path, cx);
        } else if let Some((key, path)) = open.and_then(|chat| self.new_voice(chat)) {
            if let Some(session) = self.session_mut() {
                session.device_listens(key);
            }
            self.listen_to_voice(key, AskedBy::Arrival, path, cx);
        }
    }

    // shortcut: only the chats on screen, so a voice message in another chat
    // gets its text when that chat opens; take new messages from the updates
    // if that wait bothers anyone.
    fn new_voice(&self, chat: qiro::ids::ChatId) -> Option<(ChatMessage, PathBuf)> {
        let session = self.session()?;
        let prefs = &session.settings.media_prefs;
        if !prefs.device_speech || !prefs.device_speech_new {
            return None;
        }
        session
            .new_voices(chat, self.voice_texts.since)
            .into_iter()
            .filter(|(key, _)| !self.voice_texts.silent.contains(key))
            .find_map(|(key, file)| Some((key, self.voice_path(file)?)))
    }

    fn listen_to_voice(
        &mut self,
        key: ChatMessage,
        by: AskedBy,
        path: PathBuf,
        cx: &mut Context<Self>,
    ) {
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        let task = self.spawn_screen(cx, async move |this, cx| {
            let text = cx
                .background_spawn(async move {
                    let sound = speech_sound(&path, qiro::state::MAX_VOICE_SECS, &stop)?;
                    qiro::speech::voice(&sound, &stop)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let Listening::To { key: now, by, .. } = &this.voice_texts.listening else {
                    return;
                };
                if *now != key {
                    return;
                }
                let by = *by;
                this.voice_texts.listening = Listening::Idle;
                this.voice_heard(key, by, text.filter(|text| !text.is_empty()), cx);
            });
        });
        self.voice_texts.listening = Listening::To {
            key,
            by,
            _cancel: CancelOnDrop(cancelled),
            _task: task,
        };
    }

    fn voice_heard(
        &mut self,
        key: ChatMessage,
        by: AskedBy,
        text: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let nothing = text.is_none();
        if let Some(session) = self.session_mut() {
            session.device_heard(key, text);
        }
        if nothing {
            self.voice_texts.silent.insert(key);
            if by == AskedBy::Press {
                let window = self.window_showing(key.chat);
                self.as_asked_by(window, |app| {
                    app.request_transcription(key.chat, key.message, cx);
                });
            }
        }
        cx.notify();
    }
}
