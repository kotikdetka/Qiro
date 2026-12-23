//! One person in a dialog's list (mokaGram `peerListItem`): the avatar,
//! the name over a muted status line, and what the caller puts at the end.

use crate::ui::app::QiroApp;
use crate::ui::bidi_line::name_line;
use crate::ui::message_text::kit_avatar_element;
use crate::ui::pressable::PressableDiv;
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme, Icon, StyledExt, skeleton::Skeleton};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::local_path::sandboxed_display_path;
use std::time::Duration;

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
                .child(
                    div()
                        .text_size(px(13.))
                        .font_semibold()
                        .truncate()
                        .child(name_line(name)),
                )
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

/// The accent check on the corner of a chosen row's avatar.
const CHECK: f32 = 20.;
const CHECK_POP: Duration = Duration::from_millis(160);

/// An avatar `size` across, with the accent check of a chosen row on its
/// corner; the check pops in.
pub(in crate::ui) fn avatar_with_check(
    id: impl Into<ElementId>,
    avatar: AnyElement,
    size: f32,
    checked: bool,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let (primary, on_primary, ring) = (theme.primary, theme.primary_foreground, theme.background);
    let reduce_motion = cx.reduce_motion();
    div()
        .relative()
        .flex_none()
        .size(px(size))
        .child(avatar)
        .when(checked, |this| {
            let check = div()
                .absolute()
                .right(px(-3.))
                .bottom(px(-3.))
                .size(px(CHECK))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_2()
                .border_color(ring)
                .bg(primary)
                .child(
                    Icon::new(IconName::Check)
                        .size(px(11.))
                        .text_color(on_primary),
                );
            if reduce_motion {
                return this.child(check);
            }
            this.child(check.with_animation(
                id,
                Animation::new(CHECK_POP).with_easing(ease_out_quint()),
                |check, t| check.opacity(t).size(px(CHECK * (0.55 + 0.45 * t))),
            ))
        })
}

/// A row that is chosen by a click anywhere on it: the check stands on
/// the avatar. `on_click` gets the new state.
pub(in crate::ui) fn tick_row(
    id: (&'static str, u64),
    avatar: AnyElement,
    name: impl Into<SharedString>,
    ticked: bool,
    on_click: impl Fn(&bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let name = name.into();
    let avatar = avatar_with_check(("tick-pop", id.1), avatar, PERSON_AVATAR, ticked, cx);
    person_row(id, avatar.into_any_element(), name.clone(), "", cx)
        .role(Role::CheckBox)
        .aria_label(format!(
            "{name}, {}",
            tr(if ticked {
                keys::Q_OPS_SELECTED
            } else {
                keys::Q_OPS_NOT_SELECTED
            })
        ))
        .tab_index(0)
        .pressable(cx.theme())
        .on_click(move |_, window, cx| on_click(&!ticked, window, cx))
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
