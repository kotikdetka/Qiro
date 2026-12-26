//! One person in a dialog's list (mokaGram `peerListItem`): the avatar,
//! the name over a muted status line, and what the caller puts at the end.

use crate::ui::app::QiroApp;
use crate::ui::bidi_line::{name_line, one_line_plain};
use crate::ui::chat_theme;
use crate::ui::message_text::kit_avatar_element;
use crate::ui::pressable::PressableDiv;
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme, Icon, StyledExt, skeleton::Skeleton};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::inline_members::MemberBadge;
use qiro::lang::{keys, tr};
use qiro::local_path::sandboxed_display_path;
use std::time::Duration;

/// The avatar in a dialog's people list (`peerListBoxItem.photoSize`).
pub(in crate::ui) const PERSON_AVATAR: f32 = 42.;
/// The row (`peerListBoxItem.height`), and the air between its photo and
/// its name.
const ROW: f32 = 56.;
const GAP: f32 = 16.;

/// The row; a caller that makes it clickable adds `on_click` and
/// `PressableDiv::pressable`.
pub(in crate::ui) fn person_row(
    id: impl Into<ElementId>,
    avatar: AnyElement,
    name: impl Into<SharedString>,
    status: impl Into<SharedString>,
    cx: &App,
) -> Stateful<Div> {
    row_of(id, avatar, person_lines(name, status, false, cx))
}

fn row_of(id: impl Into<ElementId>, avatar: AnyElement, lines: Div) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(GAP))
        .w_full()
        .min_h(px(ROW))
        .px_2()
        .rounded(px(16.))
        .child(avatar)
        .child(lines)
}

/// The name over its status line, as every list of people and chats shows
/// them; `online` puts the status in the accent. An empty status takes no
/// room.
pub(in crate::ui) fn person_lines(
    name: impl Into<SharedString>,
    status: impl Into<SharedString>,
    online: bool,
    cx: &App,
) -> Div {
    let status = status.into();
    let theme = cx.theme();
    let color = if online {
        theme.primary
    } else {
        theme.muted_foreground
    };
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(px(3.))
        .line_height(px(18.))
        .text_size(px(13.))
        .child(div().font_semibold().truncate().child(name_line(name)))
        .when(!status.is_empty(), |column| {
            column.child(div().truncate().text_color(color).child(status))
        })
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

/// What [`pick_row`] says about its person or chat.
#[derive(Default)]
pub(in crate::ui) struct Pick {
    pub(in crate::ui) name: SharedString,
    pub(in crate::ui) status: SharedString,
    pub(in crate::ui) online: bool,
    pub(in crate::ui) ticked: bool,
    pub(in crate::ui) disabled: bool,
}

/// A row that is chosen by a click anywhere on it: the check stands on
/// the avatar. `key` tells the rows of one list apart; `on_click` gets the
/// new state.
pub(in crate::ui) fn pick_row(
    id: impl Into<ElementId>,
    key: u64,
    avatar: AnyElement,
    pick: Pick,
    on_click: impl Fn(&bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let Pick {
        name,
        status,
        online,
        ticked,
        disabled,
    } = pick;
    let label = format!(
        "{name}, {}",
        tr(if ticked {
            keys::Q_OPS_SELECTED
        } else {
            keys::Q_OPS_NOT_SELECTED
        })
    );
    let avatar = avatar_with_check(("tick-pop", key), avatar, PERSON_AVATAR, ticked, cx);
    let lines = person_lines(name, status, online, cx);
    let row = row_of(id, avatar.into_any_element(), lines)
        .role(Role::CheckBox)
        .aria_label(label);
    if disabled {
        return row.opacity(0.5);
    }
    row.tab_index(0)
        .pressable(cx.theme())
        .on_click(move |_, window, cx| on_click(&!ticked, window, cx))
}

/// [`pick_row`] with the name alone.
pub(in crate::ui) fn tick_row(
    id: (&'static str, u64),
    avatar: AnyElement,
    name: impl Into<SharedString>,
    ticked: bool,
    on_click: impl Fn(&bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let pick = Pick {
        name: name.into(),
        ticked,
        ..Pick::default()
    };
    pick_row(id, id.1, avatar, pick, on_click, cx)
}

/// The rows of a people list still on their way.
pub(in crate::ui) fn waiting_people(count: usize) -> impl Iterator<Item = Div> {
    (0..count).map(|_| {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(GAP))
            .h(px(ROW))
            .px_2()
            .child(
                Skeleton::new()
                    .flex_none()
                    .size(px(PERSON_AVATAR))
                    .rounded_full(),
            )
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

/// The last-seen line of `user` ("bot" for a bot).
pub(in crate::ui) fn presence_line(user: &qiro::telegram::envelope::ParsedUser) -> String {
    if user.is_bot {
        tr(keys::STATUS_BOT).to_string()
    } else {
        user.status.display()
    }
}

/// A member's tag, in lists and beside the sender's name: the owner's
/// purple and an administrator's green on a pill of the same colour at
/// `fill`, anyone else's plain, in `plain` (`paintRankBadge`).
pub(in crate::ui) fn member_tag(badge: &MemberBadge, fill: f32, plain: Hsla) -> Div {
    let ink = match (badge.pill, badge.owner) {
        (false, _) => plain,
        (true, true) => chat_theme::rank_owner().into(),
        (true, false) => chat_theme::rank_admin().into(),
    };
    div()
        .flex_none()
        .max_w(px(140.))
        .text_size(px(13.))
        .line_height(px(18.))
        .font_weight(gpui_kit::FontWeight::NORMAL)
        .text_color(ink)
        .when(badge.pill, |tag| {
            tag.min_w(px(18.))
                .px(px(5.))
                .rounded_full()
                .bg(ink.opacity(fill))
                .text_center()
        })
        .child(div().truncate().child(one_line_plain(badge.text.clone())))
}
