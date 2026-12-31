//! Document chips and the small helpers they share with other rows
//! (accent color, inline links, the action disc, sizes and names).

use super::*;
use qiro::lang::{keys, tr, tr_with};

/// Accent color for controls drawn inside a bubble: the theme primary on
/// incoming bubbles, white on the accent-filled outgoing ones.
pub(in crate::ui) fn bubble_accent(outgoing: bool, cx: &App) -> Hsla {
    if outgoing {
        gpui_kit::white()
    } else {
        cx.theme().primary
    }
}

/// A compact text action inside a bubble ("Show in folder", "Transcribe",
/// "1.5×") in the bubble accent color.
pub(in crate::ui) fn inline_link(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    color: Hsla,
) -> Stateful<Div> {
    let label = label.into();
    div()
        .id(id)
        .role(gpui_kit::Role::Button)
        .aria_label(label.clone())
        .tab_index(0)
        .cursor_pointer()
        .text_xs()
        .font_medium()
        .text_color(color)
        .hover(|style| style.underline())
        .child(label)
}

/// Round accent action disc used by voice, audio and document rows: an
/// icon, optionally inside a progress ring (`ring: Some(None)` spins).
pub(in crate::ui) fn action_disc(
    id: impl Into<ElementId>,
    outgoing: bool,
    icon: gpui_kit::assets::IconName,
    ring: Option<Option<f32>>,
    label: &'static str,
    cx: &App,
) -> Stateful<Div> {
    let id = id.into();
    let (bg, fg) = if outgoing {
        (gpui_kit::white().opacity(0.22), gpui_kit::white())
    } else {
        (cx.theme().primary, gpui_kit::white())
    };
    div()
        .id(id.clone())
        .relative()
        .size(px(44.))
        .flex_none()
        .rounded_full()
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .role(gpui_kit::Role::Button)
        .aria_label(label)
        .tab_index(0)
        .cursor_pointer()
        .when_some(ring, |this, fraction| {
            this.child(
                div().absolute().inset(px(3.)).child(
                    ProgressCircle::new(ElementId::NamedChild(Arc::new(id), "ring".into()))
                        .size_full()
                        .color(fg)
                        .loading(fraction.is_none())
                        .value(fraction.unwrap_or(0.) * 100.),
                ),
            )
        })
        .child(Icon::new(icon).size(px(20.)).text_color(fg))
}

/// Where a document row sits: a chat message (Open resolves like
/// tdesktop's `ResolveDocument`, so a picture opens in the viewer) or a
/// sponsored message (downloads report to the sponsor's chat).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum DocOrigin {
    Message(ChatId, MessageId),
    Sponsored(ChatId, i64),
}

impl DocOrigin {
    pub(in crate::ui) fn sponsored(self) -> Option<(ChatId, i64)> {
        match self {
            Self::Sponsored(chat, id) => Some((chat, id)),
            Self::Message(..) => None,
        }
    }

    /// Open a downloaded document: in the viewer when it is a picture
    /// Qiro can show, else in another app.
    pub(in crate::ui) fn open(
        self,
        file_id: FileId,
        this: &mut QiroApp,
        cx: &mut Context<QiroApp>,
    ) {
        match self {
            Self::Message(chat_id, message_id) => {
                this.open_document(chat_id, message_id, file_id, cx)
            }
            Self::Sponsored(..) => this.open_downloaded_file(file_id, cx),
        }
    }
}

/// A document row (tdesktop `HistoryDocument`): a round action disc —
/// download, progress ring with cancel, open, or retry — then the name and
/// its size ("450 KB", "1.2 MB of 3.4 MB") with Retry or Pause/Resume.
pub(in crate::ui) fn document_chip(
    row_id: u64,
    doc: &qiro::telegram::envelope::DocumentContent,
    // The disc is accent-filled; on an accent outgoing bubble it switches
    // to a translucent white one.
    outgoing: bool,
    files: &qiro::state::FileMap,
    downloading: &qiro::state::DownloadIntents,
    saves: Option<&qiro::state::FolderSaves>,
    media_roots: &[PathBuf],
    // Slice media-downloads-pause: `None` when the file isn't a pausable
    // (user-initiated, listed) download; `Some(paused)` otherwise.
    paused: Option<bool>,
    origin: DocOrigin,
    // The bubble's room (`BubbleRoom`): in the plain (bubble-less) look
    // the row takes Telegram Desktop's bubble widths whole, with no
    // padding to leave out; a narrow history narrows them.
    room: crate::ui::history::bubble_width::BubbleRoom,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    if doc.thumbnail.is_some() {
        return super::document_thumbed::thumbed_document_chip(
            row_id,
            doc,
            outgoing,
            files,
            downloading,
            saves,
            media_roots,
            origin,
            room,
            cx,
        );
    }
    let file_id = doc.file_id;
    let file = files.get(&file_id.0);
    let ready = file_is_ready(file_id, files, saves);
    let downloading_now = file_is_downloading(file_id, files, downloading);
    let paused_now = downloading_now && paused == Some(true);
    let failed_now = !ready && !downloading_now && downloading.is_failed(file_id.0);
    let progress = file.and_then(|f| f.download_progress());
    let size = file.map(|f| f.display_size()).unwrap_or(0);
    let size_label = format_bytes(size);
    let meta = if downloading_now {
        let done = file.map(|f| f.local.downloaded_size()).unwrap_or(0);
        let mut text = match (done > 0, size_label.is_empty()) {
            (true, false) => tr_with(
                keys::Q_CORE_OF_3,
                &[
                    ("done", &format_bytes(done)),
                    ("size_label", &size_label.to_string()),
                ],
            ),
            _ => tr(keys::Q_MISC_DOWNLOADING).to_string(),
        };
        if paused_now {
            text.push_str(tr(keys::Q_MISC_PAUSED));
        }
        text
    } else if failed_now {
        tr(keys::Q_MISC_DOWNLOAD_FAILED).to_string()
    } else {
        size_label.clone()
    };
    let name = if doc.file_name.is_empty() {
        tr(keys::ATTACH_DOCUMENT).to_string()
    } else {
        doc.file_name.clone()
    };
    let (disc_bg, disc_fg) = if outgoing {
        (gpui_kit::white().opacity(0.22), gpui_kit::white())
    } else {
        (cx.theme().primary, gpui_kit::white())
    };
    let (disc_icon, disc_label) = if ready {
        (document_glyph(), tr(keys::Q_MISC_OPEN))
    } else if downloading_now {
        (
            Icon::new(gpui_kit::assets::IconName::X).size(px(20.)),
            tr(keys::Q_MISC_CANCEL_DOWNLOAD),
        )
    } else if failed_now {
        (
            Icon::new(gpui_kit::assets::IconName::RotateCcw).size(px(20.)),
            tr(keys::Q_MISC_RETRY_DOWNLOAD),
        )
    } else {
        (
            Icon::new(gpui_kit::assets::IconName::ArrowDown).size(px(20.)),
            tr(keys::MEDIA_DOWNLOAD),
        )
    };
    let primary_action = move |this: &mut QiroApp, cx: &mut Context<QiroApp>| {
        if ready {
            origin.open(file_id, this, cx);
        } else if downloading_now {
            this.cancel_media_download(file_id, cx);
        } else {
            this.request_document_download(file_id, origin, cx);
        }
    };
    let disc = div()
        .id(("doc-disc", row_id))
        .relative()
        .size(px(44.))
        .flex_none()
        .rounded_full()
        .bg(disc_bg)
        .flex()
        .items_center()
        .justify_center()
        .role(gpui_kit::Role::Button)
        .aria_label(disc_label)
        .tab_index(0)
        .cursor_pointer()
        .pressable(cx.theme())
        .when(downloading_now, |this| {
            this.child(
                div().absolute().inset(px(3.)).child(
                    ProgressCircle::new(("doc-ring", row_id))
                        .size_full()
                        .color(disc_fg)
                        .loading(progress.is_none() && !paused_now)
                        .value(progress.unwrap_or(0.) * 100.),
                ),
            )
        })
        .child(disc_icon.text_color(disc_fg))
        .on_click(cx.listener(move |this, _, _, cx| primary_action(this, cx)));
    let link_color = (!outgoing).then_some(cx.theme().primary);
    let link = |id: (&'static str, u64), label: &'static str| {
        div()
            .id(id)
            .when_some(link_color, |this, color| this.text_color(color))
            .role(gpui_kit::Role::Button)
            .aria_label(label)
            .tab_index(0)
            .cursor_pointer()
            .font_medium()
            .hover(|style| style.underline())
            .child(label)
    };
    // Slice media-downloads-pause: Pause/Resume only for user-initiated
    // (listed) downloads — `None` hides it.
    let pause_label = if downloading_now {
        paused.map(|is_paused| {
            if is_paused {
                tr(keys::Q_MISC_RESUME)
            } else {
                tr(keys::Q_MISC_PAUSE)
            }
        })
    } else {
        None
    };
    // `msgFileMinWidth` to `msgMaxWidth`; the name widens the row between.
    let (min_width, max_width) = crate::ui::history::bubble_width::file_row_bounds(room);
    div()
        .id(("doc-chip", row_id))
        .mt_1()
        .flex()
        .items_center()
        .gap_3()
        .min_w(min_width)
        .max_w(max_width)
        .child(disc)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .id(("doc-chip-name", row_id))
                        .role(gpui_kit::Role::Button)
                        .aria_label(tr_with(
                            keys::Q_MISC_OPEN_DOCUMENT,
                            &[("name", &name.to_string())],
                        ))
                        .tab_index(0)
                        .cursor_pointer()
                        .text_sm()
                        .font_medium()
                        .truncate()
                        .child(name)
                        .on_click(cx.listener(move |this, _, _, cx| primary_action(this, cx))),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_x_2()
                        .pr(room.time())
                        .text_xs()
                        .child(div().opacity(0.7).child(meta))
                        .when(failed_now, |this| {
                            this.child(
                                link(("doc-action", row_id), tr(keys::BOT_DOWNLOAD_RETRY))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.request_document_download(file_id, origin, cx);
                                    })),
                            )
                        })
                        .when_some(pause_label, |this, label| {
                            this.child(link(("doc-pause", row_id), label).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if paused_now {
                                        this.resume_media_download(file_id, cx);
                                    } else {
                                        this.pause_media_download(file_id, cx);
                                    }
                                },
                            )))
                        }),
                ),
        )
        .into_any_element()
}

/// The filled sheet of a loaded file (`historyFileInDocument`, 32 px).
pub(in crate::ui) fn document_glyph() -> Icon {
    Icon::empty().path("icons/document-fill.svg").size(px(32.))
}

/// MED3: display name for a downloads-manager row — the document's
/// `file_name` when the file belongs to a known message, else the local
/// path's file name, else a plain "File {id}" fallback.
pub(in crate::ui) fn download_display_name(session: &Session, file_id: i32) -> String {
    if let Some(name) = session.sync.download_names.get(&file_id) {
        return name.clone();
    }
    for history in session.histories.values() {
        for message in history.messages.values() {
            if let qiro::telegram::envelope::MessageContent::Document(doc) = &message.content
                && doc.file_id.0 == file_id
            {
                return if doc.file_name.is_empty() {
                    tr(keys::ATTACH_DOCUMENT).to_string()
                } else {
                    doc.file_name.clone()
                };
            }
        }
    }
    session
        .media
        .files
        .get(&file_id)
        .and_then(|f| f.usable_path())
        .and_then(|p| std::path::Path::new(p).file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| tr_with(keys::Q_MISC_FILE, &[("file_id", &file_id.to_string())]))
}

pub(in crate::ui) fn format_bytes(n: i64) -> String {
    if n <= 0 {
        String::new()
    } else {
        qiro::telegram::envelope::format_size_text(n)
    }
}
