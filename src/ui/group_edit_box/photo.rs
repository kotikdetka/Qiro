//! The Edit box's photo (tdesktop `UserpicButton` with `ChangeType`): the
//! chosen photo, else the chat's own; a click opens its sources menu. The
//! New Group / New Channel box uses the same button.

use super::GroupEditBox;
use crate::ui::app::QiroApp;
use crate::ui::message_text::kit_avatar_element;
use crate::ui::profile_photo_sources::{
    ChosenPhoto, PhotoPreview, PhotoTarget, photo_sources_menu,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::menu::DropdownMenu;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::local_path::sandboxed_display_path;

pub(in crate::ui) const PHOTO_PX: f32 = 72.0;

impl QiroApp {
    pub(super) fn group_edit_photo(
        &self,
        edit: &GroupEditBox,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let chat_id = edit.chat_id;
        let title = self
            .session()
            .and_then(|s| s.chats.get(&chat_id.0))
            .map(|chat| chat.title.clone())
            .unwrap_or_default();
        let roots = self.media_display_roots();
        let path = self
            .session()
            .and_then(|s| s.chat_photo_path(chat_id))
            .and_then(|path| sandboxed_display_path(path, &roots));
        let fallback = kit_avatar_element(&title, path.as_deref(), px(PHOTO_PX)).into_any_element();
        self.chat_photo_button(
            "group-edit-photo",
            edit.photo.as_ref(),
            fallback,
            PhotoTarget::Chat(chat_id),
            None,
            cx,
        )
    }

    /// The round photo button with its sources menu, for
    /// the Edit box and the New Group / New Channel box. `fallback` shows
    /// until a source made a photo; the pointer brings up the camera.
    pub(in crate::ui) fn chat_photo_button(
        &self,
        id: &'static str,
        chosen: Option<&ChosenPhoto>,
        fallback: AnyElement,
        target: PhotoTarget,
        note: Option<String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let picture = match chosen.and_then(|photo| photo.preview.clone()) {
            Some(PhotoPreview::Image(image)) => img(ImageSource::Render(image))
                .size(px(PHOTO_PX))
                .rounded_full()
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            Some(PhotoPreview::Sticker {
                background,
                sticker,
            }) => div()
                .size(px(PHOTO_PX))
                .relative()
                .rounded_full()
                .clip_rounded()
                .child(
                    img(ImageSource::Render(background))
                        .absolute()
                        .size(px(PHOTO_PX))
                        .object_fit(ObjectFit::Cover),
                )
                .child(
                    div()
                        .absolute()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(self.sticker_visual(&sticker, PHOTO_PX * 0.6)),
                )
                .into_any_element(),
            None => fallback,
        };
        let owner = cx.entity().downgrade();
        let button = Button::new(id)
            .ghost()
            .rounded(ButtonRounded::Size(px(PHOTO_PX / 2.)))
            .size(px(PHOTO_PX))
            .p_0()
            .tooltip(tr(keys::PROFILE_SET_PHOTO_BUTTON))
            .accessibility_label(tr(keys::PROFILE_SET_PHOTO_BUTTON))
            .child(
                div()
                    .group("edit-photo")
                    .relative()
                    .size(px(PHOTO_PX))
                    .child(picture)
                    // tdesktop `UserpicButton::paintEvent`: the pointer
                    // dims the photo under a camera.
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded_full()
                            .bg(gpui_kit::black().opacity(0.4))
                            .flex()
                            .items_center()
                            .justify_center()
                            .opacity(0.)
                            .group_hover("edit-photo", |cover| cover.opacity(1.))
                            .child(
                                Icon::new(IconName::Camera)
                                    .size(px(28.))
                                    .text_color(gpui_kit::white()),
                            ),
                    ),
            )
            .dropdown_menu(move |menu, _, cx| photo_sources_menu(menu, &owner, target, cx));
        let note = note.map(|text| {
            div()
                .text_size(px(13.))
                .text_color(cx.theme().danger)
                .child(text)
        });
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .child(button)
            .children(note)
            .into_any_element()
    }
}
