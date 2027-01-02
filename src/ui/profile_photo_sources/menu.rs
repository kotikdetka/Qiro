//! The one menu that changes a photo (tdesktop `UserpicButton`, `EditContactBox`
//! and the profile's right click): a file, the camera, the copied picture, an
//! emoji. Every place with an avatar you may change opens it.

use super::{PhotoTarget, SourceMode};
use crate::ui::app::QiroApp;
use crate::ui::dialogs::edit_profile::ProfileField;
use crate::ui::photo_editor_profile::clipboard_holds_picture;
use gpui_kit::assets::IconName;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr};
use qiro::profile_forms::PersonalPhotoMode;

/// Whose cover was right-clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum CoverPhoto {
    /// One photo to change: your own, a group's, a channel's, a bot's.
    One(PhotoTarget),
    /// Somebody else: a photo only you see (contacts), and one you suggest.
    Person { user_id: i64, is_contact: bool },
}

/// The sources of `target`. Built as the menu opens: "From clipboard" shows
/// only while the clipboard holds a picture.
pub(in crate::ui) fn photo_sources_menu(
    menu: PopupMenu,
    owner: &WeakEntity<QiroApp>,
    target: PhotoTarget,
    cx: &App,
) -> PopupMenu {
    let file = if target.takes_video() {
        keys::ATTACH_PHOTO_OR_VIDEO
    } else {
        keys::ATTACH_PHOTO
    };
    let mut menu = menu.item(from_file(tr(file), owner, target));
    if target.has_panels() {
        menu = menu.item(from_panel(SourceMode::Camera, owner, target));
    }
    if clipboard_holds_picture(cx) {
        menu = menu.item(from_clipboard(
            tr(keys::PROFILE_PHOTO_FROM_CLIPBOARD),
            owner,
            target,
        ));
    }
    if target.has_panels() {
        menu = menu.item(from_panel(SourceMode::Emoji, owner, target));
    }
    menu
}

/// The right click on a profile's photo (tdesktop `TopBar::setupUserpicButton`).
pub(in crate::ui) fn cover_photo_menu(
    menu: PopupMenu,
    owner: &WeakEntity<QiroApp>,
    cover: CoverPhoto,
    cx: &App,
) -> PopupMenu {
    let (user_id, is_contact) = match cover {
        CoverPhoto::One(target) => return photo_sources_menu(menu, owner, target, cx),
        CoverPhoto::Person {
            user_id,
            is_contact,
        } => (user_id, is_contact),
    };
    let pasteable = clipboard_holds_picture(cx);
    let mut menu = menu;
    for (shown, mode, clipboard) in [
        (
            is_contact,
            PersonalPhotoMode::Set,
            keys::PROFILE_SET_PHOTO_FOR_FROM_CLIPBOARD,
        ),
        (
            true,
            PersonalPhotoMode::Suggest,
            keys::PROFILE_SUGGEST_PHOTO_FROM_CLIPBOARD,
        ),
    ] {
        if !shown {
            continue;
        }
        let target = PhotoTarget::Contact { user_id, mode };
        menu = menu.item(from_file(mode.title(), owner, target));
        if pasteable {
            menu = menu.item(from_clipboard(tr(clipboard), owner, target));
        }
    }
    menu
}

fn from_file(
    label: &'static str,
    owner: &WeakEntity<QiroApp>,
    target: PhotoTarget,
) -> PopupMenuItem {
    let owner = owner.clone();
    PopupMenuItem::new(label)
        .icon(IconName::Image)
        .on_click(move |_, window, cx| {
            let _ = owner.update(cx, |this, cx| {
                this.choose_photo_or_video(target, window, cx)
            });
        })
}

fn from_clipboard(
    label: &'static str,
    owner: &WeakEntity<QiroApp>,
    target: PhotoTarget,
) -> PopupMenuItem {
    let owner = owner.clone();
    PopupMenuItem::new(label)
        .icon(IconName::Copy)
        .on_click(move |_, window, cx| {
            let _ = owner.update(cx, |this, cx| {
                this.paste_photo_from_clipboard(target, window, cx)
            });
        })
}

fn from_panel(mode: SourceMode, owner: &WeakEntity<QiroApp>, target: PhotoTarget) -> PopupMenuItem {
    let owner = owner.clone();
    let (label, icon) = match mode {
        SourceMode::Camera => (tr(keys::Q_PEOPLE_CAMERA), IconName::Camera),
        SourceMode::Emoji => (
            tr(keys::Q_PEOPLE_USE_AN_EMOJI),
            IconName::FaceSlightlySmiling,
        ),
    };
    PopupMenuItem::new(label)
        .icon(icon)
        .on_click(move |_, window, cx| {
            let _ = owner.update(cx, |this, cx| {
                // Your own photo's panel shows in the profile box.
                if target == PhotoTarget::Profile && !this.editing_profile() {
                    this.open_profile_field(ProfileField::Photo, window, cx);
                }
                this.open_photo_source(mode, window, cx);
            });
        })
}

impl QiroApp {
    /// What a right click on this person's cover may change, if anything.
    pub(in crate::ui) fn user_cover_photo(&self, user_id: i64) -> Option<CoverPhoto> {
        let session = self.session()?;
        if session.my_user_id == Some(user_id) {
            return Some(CoverPhoto::One(PhotoTarget::Profile));
        }
        let user = session.user(user_id)?;
        if user.is_bot {
            return user
                .can_be_edited
                .then_some(CoverPhoto::One(PhotoTarget::BotNow(user_id)));
        }
        Some(CoverPhoto::Person {
            user_id,
            is_contact: user.is_contact,
        })
    }

    /// The same for a group's or channel's cover.
    pub(in crate::ui) fn chat_cover_photo(&self, chat_id: ChatId) -> Option<CoverPhoto> {
        self.session()?
            .chat_can_edit_information(chat_id)
            .then_some(CoverPhoto::One(PhotoTarget::ChatNow(chat_id)))
    }
}
