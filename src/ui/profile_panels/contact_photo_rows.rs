//! Set, Suggest and Reset a person's photo from the Edit contact and Add
//! contact boxes (tdesktop `EditContactBox` in `edit_contact_box.cpp`),
//! not from the profile's action list.
#![deny(clippy::indexing_slicing)]

use crate::ui::app::QiroApp;
use crate::ui::dialogs::ProfileDialog;
use crate::ui::pressable::action_row_with;
use crate::ui::profile_photo_sources::{PhotoTarget, photo_sources_menu};
use crate::ui::shell::DialogKind;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::profile_forms::PersonalPhotoMode;

/// The box the rows sit in. A pick from the Add contact box closes it
/// first; the Edit contact box is replaced by the photo step itself.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) enum PhotoRowsHost {
    EditContact,
    AddContact,
}

impl QiroApp {
    pub(in crate::ui) fn contact_photo_rows(
        &self,
        user_id: i64,
        host: PhotoRowsHost,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let session = self.session()?;
        let user = session.user(user_id)?;
        if session.my_user_id == Some(user_id) || user.is_bot {
            return None;
        }
        let has_personal = session
            .user_full_info(user_id)
            .is_some_and(|info| info.extras.personal_photo.is_some());
        let rows = [
            (
                user.is_contact,
                PersonalPhotoMode::Set,
                "contact-photo-set",
                IconName::Image,
            ),
            (
                true,
                PersonalPhotoMode::Suggest,
                "contact-photo-suggest",
                IconName::Camera,
            ),
            (
                has_personal,
                PersonalPhotoMode::Reset,
                "contact-photo-reset",
                IconName::RotateCcw,
            ),
        ];
        let mut column = div().flex().flex_col().w_full().gap_0p5();
        // tdesktop leads the photo buttons with it, in the edit box only.
        if host == PhotoRowsHost::EditContact && session.can_suggest_birthday(user_id) {
            column = column.child(
                action_row_with(
                    "contact-suggest-birthday",
                    Some(gpui_kit::component::Icon::empty().path("icons/birthday-add.svg")),
                    tr(keys::SUGGEST_BIRTHDAY),
                    false,
                    cx,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_suggest_birthday(user_id, cx);
                }))
                .test_support(),
            );
        }
        for (shown, mode, id, icon) in rows {
            if !shown {
                continue;
            }
            let row = Button::new(id)
                .ghost()
                .w_full()
                .h(px(36.))
                .px_2()
                .rounded(ButtonRounded::Size(px(16.)))
                .debug_selector(move || id.to_string())
                .child(
                    div()
                        .flex()
                        .w_full()
                        .items_center()
                        .gap_3()
                        .child(Icon::new(icon))
                        .child(mode.title()),
                );
            column = column.child(if mode == PersonalPhotoMode::Reset {
                row.on_click(cx.listener(move |this, _, window, cx| {
                    if host == PhotoRowsHost::AddContact {
                        this.close_add_contact_dialog(cx);
                        this.close_kit_dialog_if_done(DialogKind::AddContact, window, cx);
                    }
                    this.open_profile_dialog(ProfileDialog::ResetPhoto { user_id });
                    cx.notify();
                }))
                .into_any_element()
            } else {
                let owner = cx.entity().downgrade();
                let target = PhotoTarget::Contact { user_id, mode };
                row.dropdown_menu(move |menu, _, cx| photo_sources_menu(menu, &owner, target, cx))
                    .into_any_element()
            });
        }
        Some(column.into_any_element())
    }
}
