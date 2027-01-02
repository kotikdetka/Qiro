//! Your photo on the settings card. Under the pointer a dark strip with a
//! camera rises along its bottom, cut to the circle (tdesktop
//! `UserpicButton::paintEvent`, `uploadHeight`); it opens the photo menu.
#![deny(clippy::indexing_slicing)]

use super::QiroApp;
use crate::ui::profile_photo_sources::{PhotoTarget, photo_sources_menu};
use gpui_kit::assets::IconName;
use gpui_kit::base::{Transition, transition};
use gpui_kit::component::button::*;
use gpui_kit::component::menu::DropdownMenu;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use std::time::Duration;

pub(super) const SIZE: f32 = 72.;
/// `uploadHeight`.
const STRIP: f32 = 24.;

#[derive(IntoElement)]
pub(super) struct AvatarCamera {
    pub(super) picture: AnyElement,
    pub(super) owner: WeakEntity<QiroApp>,
}

impl RenderOnce for AvatarCamera {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hovered = window.use_keyed_state("settings-profile-avatar-hover", cx, |_, _| false);
        let shown = transition(
            "settings-profile-avatar-strip",
            if *hovered.read(cx) { 1.0_f32 } else { 0. },
            Transition::new(Duration::from_millis(150)),
            window,
            cx,
        );
        let owner = self.owner;
        let camera = Button::new("settings-profile-avatar-camera")
            .icon(Icon::new(IconName::Camera).size(px(16.)))
            .custom(
                ButtonCustomVariant::new(cx)
                    .color(gpui_kit::black().opacity(0.45))
                    .foreground(gpui_kit::white())
                    .hover(gpui_kit::black().opacity(0.55))
                    .active(gpui_kit::black().opacity(0.65)),
            )
            // The kit draws a custom resting fill at 20 %; `bg` puts it back.
            .bg(gpui_kit::black().opacity(0.45))
            .w_full()
            .h(px(STRIP))
            // The circle around it does the rounding.
            .rounded(ButtonRounded::Size(px(0.)))
            .debug_selector(|| "settings-profile-avatar-camera".into())
            .tooltip(tr(keys::PROFILE_SET_PHOTO_BUTTON))
            .accessibility_label(tr(keys::PROFILE_SET_PHOTO_BUTTON))
            .dropdown_menu(move |menu, _, cx| {
                photo_sources_menu(menu, &owner, PhotoTarget::Profile, cx)
            });
        div()
            .id("settings-profile-avatar")
            .debug_selector(|| "settings-profile-avatar".into())
            .relative()
            .flex_none()
            .size(px(SIZE))
            .rounded_full()
            .clip_rounded()
            .on_hover(move |inside, _, cx| {
                hovered.update(cx, |hovered, cx| {
                    *hovered = *inside;
                    cx.notify();
                })
            })
            .child(self.picture)
            .child(
                div()
                    .absolute()
                    .left_0()
                    .bottom(px(STRIP * (shown - 1.)))
                    .w_full()
                    .h(px(STRIP))
                    .flex()
                    // The card under it opens the Account page.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(camera),
            )
    }
}
