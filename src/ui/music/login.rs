//! Signing in to SoundCloud. The site's own page opens in the helper
//! process (`qiro-webview --soundcloud-login`); it hands back the site's
//! token once the user is in. The token goes to the client and nowhere else.
use super::*;
use qiro::soundcloud::AccountInfo;
use std::io::BufReader;
use std::process::{ChildStdin, ChildStdout, Command, Stdio};

/// How the account's likes and playlists stand.
#[derive(Default)]
pub(super) enum Sync {
    /// Not asked since the player opened first.
    #[default]
    Stale,
    Loading {
        _task: Task<()>,
    },
    Done {
        likes: usize,
        playlists: usize,
    },
    Failed(SharedString),
}

#[derive(Default)]
pub(super) enum Account {
    #[default]
    Out,
    /// The helper shows the site. It closes when its input does, so giving
    /// up the stage closes the window.
    SigningIn {
        _task: Task<()>,
        _window: ChildStdin,
    },
    In {
        info: AccountInfo,
        sync: Sync,
    },
}

impl Account {
    pub(super) fn known(info: Option<AccountInfo>) -> Self {
        info.map_or(Self::Out, |info| Self::In {
            info,
            sync: Sync::Stale,
        })
    }

    pub(super) fn is_signed_in(&self) -> bool {
        matches!(self, Self::In { .. })
    }
}

fn start_helper(dir: &std::path::Path) -> Option<(ChildStdin, ChildStdout)> {
    let program = qiro::proxy_carrier::helper::helper_program()?;
    let mut command = Command::new(program);
    command
        .arg("--soundcloud-login")
        .arg("--data-dir")
        .arg(dir)
        .arg("--title")
        .arg("SoundCloud")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    qiro::media_tools::NoConsole::no_console(&mut command);
    let mut child = command.spawn().ok()?;
    let pipes = child.stdin.take().zip(child.stdout.take());
    // The helper ends by itself: signed in, closed, or its input gone.
    let _ = qiro::thread_guard::spawn_guarded("qiro-soundcloud-login", move || {
        let _ = child.wait();
    });
    pipes
}

/// The token the helper prints; `None` when its window was closed.
fn read_token(out: ChildStdout) -> Option<String> {
    match qiro_webview_protocol::lines::read_bounded_line(&mut BufReader::new(out), 4096) {
        Ok(qiro_webview_protocol::lines::Line::Text(line)) => String::from_utf8(line)
            .ok()
            .map(|line| line.trim().to_string())
            .filter(|line| qiro::soundcloud::looks_like_token(line)),
        _ => None,
    }
}

impl QiroApp {
    pub(super) fn start_soundcloud_login(&mut self, cx: &mut Context<Self>) {
        if self.refused_while_locked() || matches!(self.music.account, Account::SigningIn { .. }) {
            return;
        }
        let Some(client) = self.music_client() else {
            return;
        };
        let Some((window, out)) = start_helper(&client.dir().join("web")) else {
            self.set_note(StatusNote::error(tr(keys::Q_MUSIC_LOGIN_MISSING)));
            return;
        };
        // screen-scope: the music outlives a switch of accounts.
        let task = Self::spawn_app(cx, async move |this, cx| {
            let answer = cx
                .background_spawn(async move { Some(client.sign_in(&read_token(out)?)) })
                .await;
            this.update(cx, |this, cx| {
                this.music.account = match answer {
                    Some(Ok(info)) => Account::known(Some(info)),
                    Some(Err(error)) => {
                        this.set_note(StatusNote::error(error_text(&error)));
                        Account::Out
                    }
                    None => Account::Out,
                };
                if this.music.account.is_signed_in() {
                    this.music.home = Fetch::Idle;
                    this.load_music_home(cx);
                }
                this.sync_soundcloud_if_stale(cx);
                this.rebuild_music(cx);
            })
            .ok();
        });
        self.music.account = Account::SigningIn {
            _task: task,
            _window: window,
        };
        self.rebuild_music(cx);
    }

    /// The lock closes the site's window with everything else.
    pub(in crate::ui) fn close_soundcloud_login(&mut self) {
        if matches!(self.music.account, Account::SigningIn { .. }) {
            self.music.account = Account::Out;
        }
    }

    pub(super) fn sync_soundcloud_if_stale(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.music.account,
            Account::In {
                sync: Sync::Stale | Sync::Failed(_),
                ..
            }
        ) {
            self.sync_soundcloud(cx);
        }
    }

    /// Take the account's likes and playlists, and give it the likes made
    /// here.
    pub(super) fn sync_soundcloud(&mut self, cx: &mut Context<Self>) {
        let task = self.ask_cloud(
            cx,
            |client| Ok((client.likes()?, client.playlists()?)),
            |this, answer, cx| {
                let done = match answer {
                    Ok((likes, playlists)) => {
                        let done = Sync::Done {
                            likes: likes.len(),
                            playlists: playlists.len(),
                        };
                        let ours = this.music.library.merge_likes(likes);
                        this.music.library.merge_playlists(playlists);
                        this.push_likes(ours, cx);
                        this.save_music_library(cx);
                        done
                    }
                    Err(error) => Sync::Failed(error_text(&error)),
                };
                if let Account::In { sync, .. } = &mut this.music.account {
                    *sync = done;
                }
                this.rebuild_music(cx);
            },
        );
        if let Account::In { sync, .. } = &mut self.music.account {
            *sync = Sync::Loading { _task: task };
        }
        self.rebuild_music(cx);
    }

    /// One after another: the site limits how often it is asked.
    fn push_likes(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        if ids.is_empty() {
            return;
        }
        self.ask_cloud(
            cx,
            move |client| {
                for id in &ids {
                    client.set_liked(id, true)?;
                }
                Ok(())
            },
            |this, answer, _| {
                if answer.is_err() {
                    this.set_note(StatusNote::error(tr(keys::Q_MUSIC_LIKE_FAILED)));
                }
            },
        )
        .detach();
    }

    pub(super) fn leave_soundcloud(&mut self, cx: &mut Context<Self>) {
        let Some(client) = self.music_client() else {
            return;
        };
        client.sign_out();
        // The site's own cookies go too, or the next window would sign the
        // same account in by itself.
        let web = client.dir().join("web");
        let _ = qiro::thread_guard::spawn_guarded("qiro-soundcloud-leave", move || {
            let _ = std::fs::remove_dir_all(web);
        });
        self.music.account = Account::Out;
        self.music.library.forget_account();
        self.music.home = Fetch::Idle;
        self.save_music_library(cx);
    }
}
