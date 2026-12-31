//! «Скачать по ссылке» (mokaGram `mokagram_saveinator.cpp`): a TikTok,
//! Instagram or YouTube link of a message, or one typed into the composer,
//! becomes a file. «Send» downloads and sends it in the background
//! (`link_send`). A send that needs one more answer first (its price, a
//! bot's new thread, a post's terms) gets the file into the composer
//! instead; where one cannot write, it goes to the downloads folder.
#![deny(clippy::indexing_slicing)]

use super::super::QiroApp;
use super::super::audio::CancelOnDrop;
use super::super::composer_sends::{SendOnce, SendSlot};
use super::super::settings_window::rows::card_note;
use crate::ui::media_panel::{segment_pill, segment_track};
use crate::ui::shell::{DialogKind, QiroShell, dialog_title, one_shot_dialog_content};
use crate::ui::status_note::StatusNote;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::*;
use gpui_kit::prelude::*;
use gpui_kit::*;
use qiro::composer::{ComposerAttachment, ComposerReplyTo};
use qiro::ids::{ChatId, MessageId};
use qiro::lang::{keys, tr, tr_with, trn};
use qiro::link_media::{HEIGHTS, LinkError, Media, media_link, sound_only};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// The open box: the link and what to make of it.
pub(in crate::ui) struct LinkBox {
    link: String,
    media: Media,
    height: u16,
    from: LinkFrom,
}

#[derive(Clone)]
enum LinkFrom {
    Message {
        chat: ChatId,
        message: MessageId,
    },
    /// Sent from the composer: the text and how it was being sent.
    Composer {
        text: String,
        once: SendOnce,
    },
}

/// The one download of a window. It ends with its answer, with the next
/// download (which replaces it) or with the window; dropping it stops it.
#[derive(Default)]
pub(in crate::ui) enum LinkJob {
    #[default]
    Idle,
    Loading {
        _cancel: CancelOnDrop,
        _task: Task<()>,
    },
}

/// What the box's main button does in the open chat.
#[derive(Clone, Copy, PartialEq, Eq)]
enum LinkWay {
    Send,
    ToComposer,
    ToDownloads,
}

/// Where the files go, settled when the download starts.
enum Landing {
    Composer(SendSlot),
    Downloads,
}

pub(super) fn error_note(error: LinkError) -> StatusNote {
    StatusNote::error(tr(match error {
        LinkError::Offline => keys::Q_EXTRAS_LINK_OFFLINE,
        LinkError::Busy => keys::Q_EXTRAS_LINK_BUSY,
        LinkError::Login => keys::Q_EXTRAS_LINK_LOGIN,
        LinkError::TooLarge => keys::Q_EXTRAS_LINK_TOO_LARGE,
        LinkError::Nothing => keys::Q_EXTRAS_LINK_NOTHING,
        LinkError::Failed => keys::Q_EXTRAS_LINK_FAILED,
    }))
}

/// Copies `files` to the downloads folder and drops the work copies.
fn save_to_downloads(files: &[PathBuf]) -> Option<PathBuf> {
    let dir = qiro::media_viewer::downloads_dir()?;
    let mut last = None;
    for file in files {
        let name = file.file_name()?.to_str()?;
        last = Some(qiro::media_viewer::save_file_in_dir_as(file, &dir, name).ok()?);
        let _ = std::fs::remove_file(file);
    }
    last
}

impl QiroApp {
    /// The menu row's link: the first of the message, or the one under the
    /// pointer.
    pub(in crate::ui) fn menu_media_link(
        &self,
        content: &qiro::telegram::envelope::MessageContent,
    ) -> Option<String> {
        if !self.chat_prefs.link_downloads {
            return None;
        }
        if let Some(qiro::text::LinkTarget::Url { url, .. }) = self.message_ui.menu.link()
            && let Some(link) = media_link(&url)
        {
            return Some(link);
        }
        let (text, entities) = qiro::translate::translatable_content(content)?;
        qiro::link_media::first_media_link(text, entities)
    }

    pub(in crate::ui) fn open_link_box(
        &mut self,
        link: String,
        chat: ChatId,
        message: MessageId,
        cx: &mut Context<Self>,
    ) {
        self.show_link_box(link, LinkFrom::Message { chat, message }, cx);
    }

    /// The reply a link of a message is sent with: that message, while it
    /// is in the open chat.
    fn link_reply(&self, from: &LinkFrom) -> Option<ComposerReplyTo> {
        match *from {
            LinkFrom::Composer { .. } => self.chat_ui.reply().cloned(),
            LinkFrom::Message { chat, message } => {
                self.session()?.reply_target(chat, message)?;
                (self.open_chat_id() == Some(chat)).then(|| ComposerReplyTo::new(chat, message))
            }
        }
    }

    fn link_way(&self, from: &LinkFrom) -> LinkWay {
        let (Some(chat), Some(session), Some(_)) =
            (self.open_chat_id(), self.session(), self.send_slot())
        else {
            return LinkWay::ToDownloads;
        };
        if !self.file_drop_enabled() {
            return LinkWay::ToDownloads;
        }
        let reply = self.link_reply(from).map(|reply| reply.message_id);
        if session.send_gate(chat).stars() > 0
            || session.suggest_bar(chat).is_some()
            || session.send_starts_bot_thread(chat, reply)
        {
            LinkWay::ToComposer
        } else {
            LinkWay::Send
        }
    }

    /// The box's main button. True when the box is done.
    fn agree_link_box(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(open) = self.message_ui.link_box.as_ref() else {
            return true;
        };
        if self.link_way(&open.from) != LinkWay::Send {
            self.start_link_download(window, cx);
            return true;
        }
        let (link, media, height) = (open.link.clone(), open.media, open.height);
        let reply = self.link_reply(&open.from);
        let typed = match &open.from {
            LinkFrom::Composer { text, once } => Some((text.clone(), *once)),
            LinkFrom::Message { .. } => None,
        };
        let sent = self.send_link_media(&link, media, height, typed, reply, window, cx);
        if sent {
            self.close_media_link_box(cx);
        }
        sent
    }

    fn show_link_box(&mut self, link: String, from: LinkFrom, cx: &mut Context<Self>) {
        self.message_ui.link_box = Some(LinkBox {
            media: if sound_only(&link) {
                Media::Audio
            } else {
                Media::Video
            },
            link,
            height: 0,
            from,
        });
        cx.notify();
    }

    /// A message that is just such a link: offers the download first. True
    /// when the send waits for the box.
    pub(in crate::ui) fn link_send_waits(
        &mut self,
        text: &str,
        once: SendOnce,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.chat_prefs.link_downloads
            || !self.file_drop_enabled()
            || !self.pending_attachments().is_empty()
            || self.forward_bar_here()
        {
            return false;
        }
        let Some(link) = media_link(text) else {
            return false;
        };
        let from = LinkFrom::Composer {
            text: text.to_string(),
            once,
        };
        self.show_link_box(link, from, cx);
        true
    }

    fn close_media_link_box(&mut self, cx: &mut Context<Self>) {
        self.message_ui.link_box = None;
        cx.notify();
    }

    fn start_link_download(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(asked) = self.message_ui.link_box.take() else {
            return;
        };
        let landing = match self.send_slot().filter(|_| self.file_drop_enabled()) {
            Some(slot) => Landing::Composer(slot),
            None => Landing::Downloads,
        };
        let typed = match asked.from {
            LinkFrom::Composer { text, .. } => Some(text),
            LinkFrom::Message { .. } => None,
        };
        let dir = qiro::scratch::temp_work_dir("qiro-links");
        let to_downloads = matches!(landing, Landing::Downloads);
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let work = cx.background_spawn(async move {
            let files =
                qiro::link_media::fetch(&asked.link, asked.media, asked.height, &dir, &stopped)?;
            if to_downloads {
                let saved = save_to_downloads(&files).ok_or(LinkError::Failed)?;
                return Ok(vec![saved]);
            }
            Ok(files)
        });
        let task = self.spawn_scoped_in(window, cx, async move |this, cx| {
            let got = work.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.link_downloaded(landing, typed, got, window, cx);
            });
        });
        self.composer_ui.link_job = LinkJob::Loading {
            _cancel: CancelOnDrop(stop),
            _task: task,
        };
        self.set_note(StatusNote::info(tr(keys::Q_EXTRAS_LINK_LOADING)));
        cx.notify();
    }

    fn link_downloaded(
        &mut self,
        landing: Landing,
        typed: Option<String>,
        got: Result<Vec<PathBuf>, LinkError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // This runs inside the job's task: let it finish, not drop mid-poll.
        if let LinkJob::Loading { _task: task, .. } = std::mem::take(&mut self.composer_ui.link_job)
        {
            task.detach();
        }
        let note = match (got, landing) {
            (Err(error), _) => error_note(error),
            (Ok(files), Landing::Downloads) => {
                let saved = files.first().map(PathBuf::as_path).unwrap_or(Path::new(""));
                StatusNote::info(qiro::media_viewer::saved_note(
                    saved,
                    qiro::media_viewer::downloads_dir().as_deref(),
                ))
            }
            (Ok(files), Landing::Composer(slot)) => {
                let here = self.send_slot().as_ref() == Some(&slot);
                let added = self.composer_sends.update(&slot, |send| {
                    ComposerAttachment::append_dropped_files(&mut send.attachments, &files)
                });
                if here {
                    // The link itself has done its work.
                    let field = self.composer.clone();
                    if typed.is_some_and(|text| field.read(cx).value().trim() == text.trim()) {
                        field.update(cx, |input, cx| input.set_value("", window, cx));
                    }
                    self.check_tray_videos(cx);
                }
                match added {
                    Err(note) => StatusNote::error(note),
                    Ok(count) if here => {
                        StatusNote::silent(trn(keys::Q_CHAT_ATTACHED_FILES_SEND_TO_UPLOAD, count))
                    }
                    Ok(_) => {
                        let chat = self
                            .session()
                            .and_then(|s| s.chats.get(&slot.draft.chat_id))
                            .map_or(String::new(), |chat| chat.title.clone());
                        StatusNote::info(tr_with(keys::Q_EXTRAS_LINK_READY, &[("chat", &chat)]))
                    }
                }
            }
        };
        self.set_note(note);
        cx.notify();
    }

    fn build_link_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::LinkDownload, |this, _, cx| {
                this.close_media_link_box(cx);
            });
        let entered = app.downgrade();
        app.update(cx, |this, cx| {
            let Some(open) = this.message_ui.link_box.as_ref() else {
                return dialog.on_close(on_close);
            };
            let (media, height, from) = (open.media, open.height, open.from.clone());
            let sends = this.link_way(&from) == LinkWay::Send;
            let heading = |key| {
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(key))
            };
            let mut formats = segment_track(cx.theme()).flex_none();
            for (id, label, which) in [
                ("link-video", keys::MEDIA_VIDEO, Media::Video),
                ("link-audio", keys::Q_EXTRAS_LINK_AUDIO, Media::Audio),
            ] {
                formats = formats.child(
                    segment_pill(id, tr(label).into(), media == which, cx.theme())
                        .flex_1()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(open) = this.message_ui.link_box.as_mut() {
                                open.media = which;
                            }
                            cx.notify();
                        })),
                );
            }
            let mut heights = segment_track(cx.theme()).flex_none();
            for which in HEIGHTS {
                let label = match which {
                    0 => tr(keys::Q_EXTRAS_LINK_BEST).to_string(),
                    height => height.to_string(),
                };
                heights = heights.child(
                    segment_pill(
                        ("link-height", which as usize),
                        label.into(),
                        height == which,
                        cx.theme(),
                    )
                    .flex_1()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(open) = this.message_ui.link_box.as_mut() {
                            open.height = which;
                        }
                        cx.notify();
                    })),
                );
            }
            let body = div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .text_sm()
                        .truncate()
                        .text_color(cx.theme().primary)
                        .child(open.link.clone()),
                )
                .when(!sound_only(&open.link), |this| {
                    this.child(heading(keys::Q_EXTRAS_LINK_FORMAT))
                        .child(formats)
                })
                .when(media == Media::Video, |this| {
                    this.child(heading(keys::Q_EXTRAS_LINK_QUALITY))
                        .child(heights)
                })
                .child(card_note(tr(keys::Q_EXTRAS_LINK_ABOUT), cx))
                .into_any_element();
            let other = match from {
                LinkFrom::Message { .. } => Button::new("link-cancel")
                    .label(tr(keys::CANCEL))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.close_media_link_box(cx);
                        this.close_kit_dialog_if_done(DialogKind::LinkDownload, window, cx);
                    })),
                LinkFrom::Composer { text, once } => Button::new("link-send")
                    .label(tr(keys::Q_EXTRAS_LINK_SEND))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.close_media_link_box(cx);
                        this.close_kit_dialog_if_done(DialogKind::LinkDownload, window, cx);
                        this.submit_composer_agreed(text.clone(), once, None, window, cx);
                    })),
            };
            let footer = div()
                .flex()
                .justify_end()
                .gap_2()
                .child(other.ghost().rounded_full())
                .child(
                    Button::new("link-download")
                        .label(tr(if sends {
                            keys::SEND_BUTTON
                        } else {
                            keys::MEDIA_DOWNLOAD
                        }))
                        .primary()
                        .rounded_full()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.agree_link_box(window, cx);
                            this.close_kit_dialog_if_done(DialogKind::LinkDownload, window, cx);
                        })),
                );
            dialog
                .overlay(true)
                .title(dialog_title(tr(if sends {
                    keys::Q_EXTRAS_LINK_SEND_TITLE
                } else {
                    keys::Q_EXTRAS_LINK_TITLE
                })))
                .content(one_shot_dialog_content(body))
                .footer(footer)
                .on_ok(move |_, window, cx| {
                    entered
                        .update(cx, |this, cx| this.agree_link_box(window, cx))
                        .unwrap_or(true)
                })
                .on_close(on_close)
        })
    }
}

crate::ui::shell::register_dialogs! {
    LinkDownload => DialogSpec::new(
        5474,
        |app| app.message_ui.link_box.is_some(),
        QiroApp::build_link_dialog,
    )
    .per_window()
    .close(|app, _, cx| app.close_media_link_box(cx)),
}

crate::ui::screenshot_demo::register_demos![
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-link-download").setup(|app, _, cx| {
        if let Some(session) = app.demo_session.as_mut() {
            session.open_chat(qiro::ids::ChatId(11));
        }
        app.sync_chat_ui(cx);
        app.link_send_waits(
            "https://www.tiktok.com/@qiro/video/7300000000000000000",
            SendOnce::default(),
            cx,
        );
    }),
];
