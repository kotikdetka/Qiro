//! The send box's options, a checkbox each: together, as files, remember
//! (tdesktop's `SendFilesBox`). HD, the price and the caption's place are in
//! the box's ⋮ menu (`top_menu.rs`), the timer in each picture's (`tiles.rs`).
#![deny(clippy::indexing_slicing)]

use crate::ui::app::QiroApp;

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::*;
use qiro::composer::{AttachmentKind, ComposerAttachment};
use qiro::lang::{keys, tr, trn};
use qiro::telegram::requests::SelfDestructSend;

/// How the photos and videos of the tray go out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Quality {
    /// Photos and videos, compressed by Telegram.
    Compressed,
    /// tdesktop "High Quality": big photos keep more of their size.
    Hd,
    /// tdesktop "Send without compression": every one goes as a file.
    File,
}

impl Quality {
    /// The choices on offer: "HD" only when a photo is big enough to gain
    /// from it.
    pub(super) fn offered(large_photo: bool) -> &'static [Quality] {
        if large_photo {
            &[Quality::Compressed, Quality::Hd, Quality::File]
        } else {
            &[Quality::Compressed, Quality::File]
        }
    }
}

impl QiroApp {
    /// The quality in effect and the ones on offer; `None` for a tray with
    /// no photo or video file to choose it for.
    pub(super) fn send_card_quality(&self) -> Option<(Quality, &'static [Quality])> {
        let tray = self.pending_attachments();
        if !ComposerAttachment::can_send_as_files(tray) {
            return None;
        }
        let offered = Quality::offered(self.tray_has_large_photo());
        let as_files = tray
            .iter()
            .all(|attachment| attachment.kind == AttachmentKind::Document);
        let current = if as_files {
            Quality::File
        } else if self.pending_send().hd_photos && offered.contains(&Quality::Hd) {
            Quality::Hd
        } else {
            Quality::Compressed
        };
        Some((current, offered))
    }

    /// Send the tray as albums or as separate messages (remembered when
    /// "Remember choice" is on).
    pub(super) fn set_send_card_grouped(&mut self, grouped: bool, cx: &mut Context<Self>) {
        if grouped != self.composer_group_media_effective() {
            self.toggle_composer_group_media(cx);
        }
    }

    pub(super) fn set_send_card_quality(&mut self, quality: Quality, cx: &mut Context<Self>) {
        let was_files = self
            .pending_attachments()
            .iter()
            .all(|attachment| attachment.kind == AttachmentKind::Document);
        let files = quality == Quality::File;
        if files != was_files {
            self.update_pending_attachments(|tray| {
                ComposerAttachment::set_send_as_files(tray, files)
            });
            // Back to media: read the videos again.
            self.composer_sends.reads.sound.clear_done();
            self.check_tray_videos(cx);
        }
        if !files {
            self.update_pending_send(|send| send.hd_photos = quality == Quality::Hd);
        }
        cx.notify();
    }

    /// What the card is waiting on before it can send, if anything.
    pub(in crate::ui) fn send_card_status(&self) -> Option<&'static str> {
        if self.tray_preparing() {
            Some(tr(keys::Q_OPS_PREPARING_THE_FILES))
        } else if self.tray_videos_checking() {
            Some(tr(keys::Q_OPS_CHECKING_THE_VIDEO))
        } else {
            None
        }
    }

    /// One checkbox per choice the tray offers.
    #[inline(never)]
    pub(super) fn send_card_option_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let several = self.pending_attachments().len() >= 2;
        let grouped = self.composer_group_media_effective();
        let mut rows = Vec::with_capacity(3);
        if several {
            rows.push(option_row(
                "send-card-grouped",
                tr(keys::SEND_GROUPED),
                grouped,
                cx.listener(|this, checked: &bool, _, cx| {
                    this.set_send_card_grouped(*checked, cx);
                }),
            ));
        }
        if let Some((current, _)) = self.send_card_quality() {
            rows.push(option_row(
                "send-card-as-file",
                if several {
                    tr(keys::SEND_AS_DOCUMENTS)
                } else {
                    tr(keys::SEND_AS_DOCUMENTS_ONE)
                },
                current == Quality::File,
                cx.listener(|this, checked: &bool, _, cx| {
                    let quality = if *checked {
                        Quality::File
                    } else {
                        Quality::Compressed
                    };
                    this.set_send_card_quality(quality, cx);
                }),
            ));
        }
        // Only a choice other than the usual one is worth remembering.
        let remembered = self
            .session()
            .is_some_and(|s| s.settings.media_prefs.media_grouping.is_remembered());
        if several && (remembered || !grouped) {
            rows.push(option_row(
                "send-card-remember",
                tr(keys::Q_CHAT_REMEMBER_CHOICE),
                remembered,
                cx.listener(|this, _: &bool, _, cx| this.toggle_remember_media_grouping(cx)),
            ));
        }
        rows
    }
}

/// A row of the options card (`send_box_footer`): a checkbox that takes
/// clicks over the whole row.
fn option_row(
    id: &'static str,
    label: &'static str,
    checked: bool,
    on_click: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> AnyElement {
    Checkbox::new(id)
        .debug_selector(move || id.to_string())
        .label(label)
        .checked(checked)
        .on_click(on_click)
        .w_full()
        .h(px(super::layout::OPTION_ROW as f32))
        .items_center()
        .px(px(16.))
        .gap(px(12.))
        .text_size(px(14.))
        .cursor_pointer()
        .into_any_element()
}

pub(super) fn timer_label(choice: Option<SelfDestructSend>) -> String {
    match choice {
        None => tr(keys::TTL_PERIOD_KEEP).to_string(),
        Some(SelfDestructSend::Timer(seconds)) => trn(keys::SECONDS, i64::from(seconds)),
        Some(SelfDestructSend::Immediately) => tr(keys::TTL_PERIOD_ONCE).to_string(),
    }
}

/// "2 Photos", "3 Videos", "4 Media", "2 Files" (tdesktop
/// `lng_media_selected_*`).
pub(super) fn tray_title(tray: &[ComposerAttachment]) -> String {
    let count = tray.len();
    let all = |kind: AttachmentKind| tray.iter().all(|attachment| attachment.kind == kind);
    let key = if all(AttachmentKind::Photo) {
        keys::MEDIA_SELECTED_PHOTO
    } else if all(AttachmentKind::Video) || all(AttachmentKind::VideoNote) {
        keys::MEDIA_SELECTED_VIDEO
    } else if all(AttachmentKind::Document) {
        keys::MEDIA_SELECTED_FILE
    } else {
        keys::MEDIA_SELECTED_MEDIA
    };
    trn(key, count as i64)
}
