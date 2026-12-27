//! The helper window starts at the tap, while TDLib is still asked for the
//! app's address, so the WebView is up (or nearly) when the URL lands.
//!
//! The warm helper is one stage of [`MiniApps`]: it waits for the answer
//! to its own open call (`RequestId`) and is adopted by that answer only.
//! It goes with a failure, a newer launch, the lock, the account leaving,
//! or an ask that is no longer the session's.

use super::helper_pipe::{HelperWriter, Line, read_bounded_line};
use super::*;
use qiro::ids::RequestId;
use std::time::Instant;

/// A started helper process with its pipes.
pub(super) struct HelperParts {
    pub(super) child: Child,
    pub(super) writer: HelperWriter,
    pub(super) events: mpsc::Receiver<HelperEvent>,
    /// When it started: its start deadline runs from here.
    pub(super) started: Instant,
}

/// A helper nobody shows an app in yet; it closes when dropped.
pub(super) struct SpawnedHelper {
    parts: Option<HelperParts>,
}

impl SpawnedHelper {
    pub(super) fn into_parts(mut self) -> Option<HelperParts> {
        self.parts.take()
    }

    /// Close it as `Drop` does, and hear when the process is gone.
    pub(super) fn close_with_notice(mut self) -> Option<mpsc::Receiver<()>> {
        let parts = self.parts.take()?;
        let _ = parts.writer.send(encode(&HostCommand::Close).into_bytes());
        Some(qiro::child_reap::reap_after_notice(
            parts.child,
            Duration::from_millis(200),
        ))
    }
}

impl Drop for SpawnedHelper {
    fn drop(&mut self) {
        if let Some(parts) = self.parts.take() {
            let _ = parts.writer.send(encode(&HostCommand::Close).into_bytes());
            qiro::child_reap::reap_after(parts.child, Duration::from_millis(200));
        }
    }
}

/// The helper started for an open call still in flight.
#[derive(Default)]
pub(super) enum WarmHelper {
    #[default]
    Idle,
    Warming {
        request: RequestId,
        bot_user_id: i64,
        helper: SpawnedHelper,
    },
}

impl WarmHelper {
    /// The helper for the answer to `request` about `bot_user_id`; any
    /// other answer leaves it where it is.
    pub(super) fn adopt(&mut self, request: RequestId, bot_user_id: i64) -> Option<SpawnedHelper> {
        match std::mem::take(self) {
            WarmHelper::Warming {
                request: held,
                bot_user_id: bot,
                helper,
            } if held == request && bot == bot_user_id => Some(helper),
            other => {
                *self = other;
                None
            }
        }
    }

    /// Its request, while one is held.
    pub(super) fn request(&self) -> Option<RequestId> {
        match self {
            WarmHelper::Warming { request, .. } => Some(*request),
            WarmHelper::Idle => None,
        }
    }
}

/// Why no helper started.
pub(super) enum SpawnError {
    /// `qiro-webview` is not installed next to Qiro.
    Missing,
    /// It is there but would not start.
    Failed,
}

impl QiroApp {
    /// Start the helper for `bot_user_id`'s app, titled `title`.
    pub(super) fn spawn_helper(
        &self,
        bot_user_id: i64,
        title: &str,
    ) -> Result<SpawnedHelper, SpawnError> {
        let path = helper_path().ok_or(SpawnError::Missing)?;
        let account = self.web_app_account();
        let mut command = Command::new(path);
        command
            .arg("--title")
            .arg(title)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            // The helper is quiet unless `QIRO_WEBVIEW_DEBUG` is set, in
            // which case its trace goes to Qiro's stderr.
            .stderr(if std::env::var_os("QIRO_WEBVIEW_DEBUG").is_some() {
                Stdio::inherit()
            } else {
                Stdio::null()
            });
        if self.chat_prefs.mini_app_devtools {
            command.arg("--devtools");
        }
        if let Some(dir) = data_dir(&account, bot_user_id) {
            let _ = std::fs::create_dir_all(&dir);
            command.arg("--data-dir").arg(dir);
        }
        // The header's userpic; the helper shows the initial without it.
        if let Some(avatar) = self
            .session()
            .and_then(|session| session.user_photo_path(bot_user_id))
        {
            command.arg("--avatar").arg(avatar);
        }
        command
            .arg("--data-id")
            .arg(data_store_id(&account, bot_user_id));
        // No console window flashes up next to the mini app on Windows.
        qiro::media_tools::NoConsole::no_console(&mut command);
        let mut child = command.spawn().map_err(|_| SpawnError::Failed)?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            return Err(SpawnError::Failed);
        };
        let (sender, events) = mpsc::channel();
        qiro::thread_guard::spawn_guarded("qiro-webview-reader", move || {
            let mut reader = std::io::BufReader::new(stdout);
            // A message at the IPC limit can grow when JSON-escaped.
            let cap = qiro_webview_protocol::MAX_IPC_MESSAGE_BYTES * 4;
            let mut logged_too_long = false;
            loop {
                let line = match read_bounded_line(&mut reader, cap) {
                    Ok(Line::Text(line)) => line,
                    Ok(Line::TooLong) => {
                        if !std::mem::replace(&mut logged_too_long, true) {
                            eprintln!(
                                "mini app helper sent a line over {cap} bytes; dropping such lines"
                            );
                        }
                        continue;
                    }
                    Ok(Line::End) | Err(_) => break,
                };
                let Ok(line) = String::from_utf8(line) else {
                    continue;
                };
                if let Ok(event) = decode::<HelperEvent>(&line) {
                    if sender.send(event).is_err() {
                        break;
                    }
                    qiro::wake::MINI_APPS.poke();
                }
            }
            let _ = sender.send(HelperEvent::Closed);
            qiro::wake::MINI_APPS.poke();
        })
        .ok();
        Ok(SpawnedHelper {
            parts: Some(HelperParts {
                child,
                writer: HelperWriter::spawn(stdin),
                events,
                started: Instant::now(),
            }),
        })
    }

    /// The open call `request` for `bot_user_id` went out: its helper
    /// starts now. Without one the answer starts it as before.
    pub(super) fn warm_mini_app_helper(&mut self, request: RequestId, bot_user_id: i64) {
        self.mini_apps.warm = WarmHelper::Idle;
        if self.refused_while_locked() {
            return;
        }
        let title = self.mini_app_title(bot_user_id);
        if let Ok(helper) = self.spawn_helper(bot_user_id, &title) {
            self.mini_apps.warm = WarmHelper::Warming {
                request,
                bot_user_id,
                helper,
            };
        }
    }

    /// The window title for `bot_user_id`'s app: the bot's name.
    pub(super) fn mini_app_title(&self, bot_user_id: i64) -> String {
        self.session()
            .and_then(|session| session.users.get(&bot_user_id))
            .map(|user| user.display_name())
            .unwrap_or_else(|| qiro::lang::tr(qiro::lang::keys::Q_MEDIA_MINI_APP).into())
    }

    /// A warm helper whose open call is no longer the session's ask (it
    /// failed, was dropped, or its answer was taken) goes.
    pub(super) fn end_orphan_warm_helper(&mut self) {
        let Some(request) = self.mini_apps.warm.request() else {
            return;
        };
        let asked = self
            .session()
            .and_then(|session| session.bots.web_apps.opening())
            .map(|pending| pending.request);
        if asked != Some(request) {
            self.mini_apps.warm = WarmHelper::Idle;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // `gpui_kit::*` brings its own `test` attribute; this is a plain test.
    use core::prelude::v1::test;

    #[test]
    fn only_its_own_answer_adopts_the_warm_helper() {
        let mut warm = WarmHelper::Warming {
            request: RequestId(7),
            bot_user_id: 42,
            helper: SpawnedHelper { parts: None },
        };
        assert!(warm.adopt(RequestId(8), 42).is_none());
        assert!(warm.adopt(RequestId(7), 43).is_none());
        assert_eq!(warm.request(), Some(RequestId(7)));
        assert!(warm.adopt(RequestId(7), 42).is_some());
        assert_eq!(warm.request(), None);
    }
}
