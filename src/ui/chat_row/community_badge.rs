//! The badge on the photo of a chat that belongs to a community (tdesktop
//! `PaintCommunityBadge`): a small disc with a chevron that opens the
//! community's box.

use super::PRESENCE_ROW;
use crate::ui::anim_layer::mirror;
use crate::ui::app::QiroApp;
use gpui_kit::assets::IconName;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::state::InfoPanelTarget;

/// The disc, and the ring cut around it in the row's fill.
const DISC: f32 = 16.;
const RING: f32 = 2.;
/// How far the disc sticks out past the photo's corner.
const OUT: f32 = 3.;

/// `userpic` with the badge of `community`. The whole photo opens the box
/// (`whole`), or only the badge when the photo has stories to show. `ring`
/// is the row's fill, and its fill under the pointer.
pub(super) fn with_community_badge(
    userpic: impl IntoElement,
    community: Option<i64>,
    whole: bool,
    (ring, ring_over): (Hsla, Hsla),
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let Some(community) = community else {
        return userpic.into_any_element();
    };
    let (fill, ink) = (cx.theme().foreground, cx.theme().background);
    let badge = move |over: Option<Hsla>| {
        div()
            .size(px(DISC + 2. * RING))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(ring)
            .when_some(over, |this, over| {
                this.group_hover(PRESENCE_ROW, move |style| style.bg(over))
            })
            .child(
                div()
                    .size(px(DISC))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(fill)
                    .child(
                        Icon::new(IconName::ChevronDown)
                            .size(px(DISC))
                            .text_color(ink),
                    ),
            )
    };
    let corner = div()
        .absolute()
        .right(px(-(OUT + RING)))
        .bottom(px(-(OUT + RING)))
        .child(mirror(badge(Some(ring_over)), move || {
            badge(None).into_any_element()
        }));
    let opens = |target: Stateful<Div>, cx: &mut Context<QiroApp>| {
        target
            .role(Role::Button)
            .aria_label(tr(keys::Q_PEOPLE_COMMUNITY_INFO))
            // The press is the badge's: the row neither opens nor peeks.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.open_profile_modal_target(InfoPanelTarget::Community(community), window, cx);
            }))
    };
    let photo = div()
        .id("community-badge")
        .debug_selector(|| "community-badge".into())
        .relative()
        .flex_none()
        .child(userpic);
    if whole {
        opens(photo.child(corner), cx).into_any_element()
    } else {
        photo
            .child(opens(corner.id("community-badge-corner"), cx))
            .into_any_element()
    }
}
