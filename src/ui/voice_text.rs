//! Voice messages turned into text on this device (`qiro::speech`): one
//! the user pressed Transcribe on, and new ones in the chat on screen.
//! What the device cannot make out goes to the server's recognition when
//! it was asked for by hand, and what the server fails on comes here.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::audio::{CancelOnDrop, speech_sound};
use gpui_kit::*;
use qiro::ids::{ChatMessage, FileId, RequestId};
use qiro::telegram::envelope::SpeechRecognition;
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
pub(super) enum AskedBy {
    /// The Transcribe button: the server is asked when nothing is heard.
    Press,
    /// The setting for new messages: nothing heard leaves the button.
    Arrival,
    /// The server failed: nothing heard says so.
    AfterServer,
}

/// The account's voice messages being recognized (`OnScreen`).
pub(in crate::ui) struct VoiceTexts {
    /// Messages sent after the account came on screen are the new ones.
    since: i64,
    /// Pressed, waiting for the file or for their turn.
    asked: Vec<(ChatMessage, FileId, AskedBy)>,
    /// With the server: the device takes those it fails on.
    at_server: Vec<(ChatMessage, RequestId)>,
    /// Listened to without a word heard: not tried again.
    silent: HashSet<ChatMessage>,
    listening: Listening,
}

impl VoiceTexts {
    pub(super) fn new() -> Self {
        Self {
            since: qiro::local_time::now_unix(),
            asked: Vec::new(),
            at_server: Vec::new(),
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
            .map(|(key, ..)| key)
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
    /// The file of a message this device may still try.
    fn hearable(&self, key: ChatMessage) -> Option<FileId> {
        let session = self.session()?;
        (session.settings.media_prefs.device_speech && !self.voice_texts.silent.contains(&key))
            .then(|| session.voice_to_hear(key))?
    }

    /// The server works on a message: the device waits for how it ends.
    pub(super) fn voice_at_server(&mut self, key: ChatMessage, request: RequestId) {
        self.voice_texts.at_server.retain(|(at, _)| *at != key);
        self.voice_texts.at_server.push((key, request));
    }

    /// Whether the device has taken, or is about to take, a message the
    /// server refused: that refusal is not worth a note.
    pub(super) fn device_follows_server(&self) -> bool {
        let texts = &self.voice_texts;
        let after = |by: &AskedBy| *by == AskedBy::AfterServer;
        matches!(&texts.listening, Listening::To { by, .. } if after(by))
            || texts.asked.iter().any(|(_, _, by)| after(by))
            || (texts.at_server.iter()).any(|(key, _)| self.hearable(*key).is_some())
    }

    /// The messages the server is done with: a failure comes to the device.
    fn take_from_server(&mut self, cx: &mut Context<Self>) {
        let waiting = std::mem::take(&mut self.voice_texts.at_server);
        for (key, request) in waiting {
            let Some(session) = self.session() else {
                return;
            };
            let in_flight = session.requests.get(request).is_some();
            match session.transcription(key) {
                Some(SpeechRecognition::Text { .. }) => {}
                Some(SpeechRecognition::Pending { .. }) => {
                    self.voice_texts.at_server.push((key, request));
                }
                // The error of an earlier try stands until the answer.
                None | Some(SpeechRecognition::Error { .. }) if in_flight => {
                    self.voice_texts.at_server.push((key, request));
                }
                None | Some(SpeechRecognition::Error { .. }) => {
                    self.hear_voice(key, AskedBy::AfterServer, cx);
                }
            }
        }
    }

    /// Whether this device takes the message.
    pub(super) fn hear_voice(
        &mut self,
        key: ChatMessage,
        by: AskedBy,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(file) = self.hearable(key) else {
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
        self.voice_texts.asked.push((key, file, by));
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
        self.take_from_server(cx);
        if !matches!(self.voice_texts.listening, Listening::Idle) {
            return;
        }
        let mut lost = Vec::new();
        let mut next = None;
        for (key, file, by) in &self.voice_texts.asked {
            if let Some(path) = self.voice_path(*file) {
                next = Some((*key, *by, path));
                break;
            }
            let coming = self.session().is_some_and(|session| {
                let media = &session.media;
                media.downloads.is_downloading(file.0, &media.files)
            });
            if !coming {
                lost.push((*key, *by));
            }
        }
        // The file did not come: the server has its own copy.
        for (key, by) in lost {
            self.voice_texts.asked.retain(|(asked, ..)| *asked != key);
            self.voice_heard(key, by, None, cx);
        }
        if let Some((key, by, path)) = next {
            self.voice_texts.asked.retain(|(asked, ..)| *asked != key);
            self.listen_to_voice(key, by, path, cx);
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
            .filter(|(key, _)| {
                let texts = &self.voice_texts;
                !texts.silent.contains(key) && !texts.at_server.iter().any(|(at, _)| at == key)
            })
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
        // window-scope: `voice_heard` asks as the window that shows the chat.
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
            match by {
                AskedBy::Press => {
                    let window = self.window_showing(key.chat);
                    self.as_asked_by(window, |app| {
                        app.request_transcription(key.chat, key.message, cx);
                    });
                }
                AskedBy::AfterServer => {
                    if let Some(session) = self.session_mut() {
                        session.device_gave_up(key);
                    }
                }
                AskedBy::Arrival => {}
            }
        }
        cx.notify();
    }
}
