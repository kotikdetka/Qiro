//! A hidden picture of the send box: strongly blurred under tdesktop's
//! drifting specks, the way the chat will show it
//! (`attach_prepare.cpp` `BlurredPreview`).
#![deny(clippy::indexing_slicing)]

use gpui_kit::*;
use std::path::PathBuf;

/// The blurred `picture` and the specks over it, filling the parent.
pub(super) fn hidden_picture(picture: PathBuf) -> impl IntoElement {
    let source = crate::ui::message_media::blurred_file(picture);
    div()
        .absolute()
        .inset_0()
        .child(img(source).size_full().object_fit(ObjectFit::Cover))
        .child(
            crate::ui::anim_layer::painter(
                crate::ui::spoiler_fx::specks_fps(),
                |bounds, window| {
                    crate::ui::spoiler_fx::paint_media_specks(bounds, window);
                },
            )
            .absolute()
            .inset_0()
            .size_full(),
        )
}
