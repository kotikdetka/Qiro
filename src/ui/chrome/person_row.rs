//! One person in a dialog's list (mokaGram `peerListItem`): the avatar,
//! the name over a muted status line, and what the caller puts at the end.

use crate::ui::app::QiroApp;
use crate::ui::bidi_line::name_line;
use crate::ui::message_text::kit_avatar_element;
use gpui_kit::component::{ActiveTheme, skeleton::Skeleton};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::local_path::sandboxed_display_path;

/// The avatar in a dialog's people list.
pub(in crate::ui) const PERSON_AVATAR: f32 = 40.;

/// The row; a caller that makes it clickable adds `on_click` and
/// `PressableDiv::pressable`.
pub(in crate::ui) fn person_row(
    id: impl Into<ElementId>,
    avatar: AnyElement,
    name: impl Into<SharedString>,
    status: impl Into<SharedString>,
    cx: &App,
) -> Stateful<Div> {
    let status = status.into();
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap_3()
        .w_full()
        .min_h(px(52.))
        .px_2()
        .rounded(px(16.))
        .child(avatar)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(div().text_size(px(15.)).truncate().child(name_line(name)))
                .when(!status.is_empty(), |column| {
                    column.child(
                        div()
                            .text_size(px(13.))
                            .truncate()
                            .text_color(cx.theme().muted_foreground)
                            .child(status),
                    )
                }),
        )
}

/// The rows of a people list still on their way.
pub(in crate::ui) fn waiting_people(count: usize) -> impl Iterator<Item = Div> {
    (0..count).map(|_| {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .h(px(52.))
            .px_2()
            .child(Skeleton::new().size(px(PERSON_AVATAR)).rounded_full())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(Skeleton::new().w(px(150.)).h(px(12.)).rounded_full())
                    .child(Skeleton::new().w(px(90.)).h(px(10.)).rounded_full()),
            )
    })
}

impl QiroApp {
    /// A user's round photo, or their initials.
    pub(in crate::ui) fn user_avatar(&self, user_id: i64, name: &str, size: f32) -> AnyElement {
        let photo = self
            .session()
            .and_then(|session| session.user_photo_path(user_id))
            .and_then(|path| sandboxed_display_path(path, &self.media_display_roots()));
        kit_avatar_element(name, photo.as_deref(), px(size))
    }
}
