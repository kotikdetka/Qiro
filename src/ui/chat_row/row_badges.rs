//! The counters at the trailing edge of a chat row: ♥ reactions, @ mentions,
//! then the unread counter (or the pin mark), in TGX's order.
#![deny(clippy::indexing_slicing)]

use super::*;

/// `id` keys the unread pill; `pinned` shows the pin mark when nothing is
/// counted. Chat rows and forum topic rows share it.
#[allow(clippy::too_many_arguments)]
pub(in crate::ui) fn row_badges(
    id: ElementId,
    pinned: bool,
    ink: BadgeInk,
    muted_fg: Hsla,
    muted: bool,
    unread_indicator: Option<(i32, bool)>,
    has_reactions: bool,
    has_mentions: bool,
    badge_scale: f32,
) -> impl IntoElement + use<> {
    div()
        .flex()
        .flex_none()
        .items_center()
        // `dialogsUnreadPadding`.
        .gap(px(5.))
        .when(has_reactions, |this| this.child(reaction_badge(muted, ink)))
        .when(has_mentions, |this| this.child(mention_badge(ink)))
        .map(|this| match unread_indicator {
            Some((count, dot)) => this.child(unread_pill(id, count, dot, muted, ink, badge_scale)),
            None if pinned && !has_mentions && !has_reactions => {
                this.child(row_glyph(IconName::Pin, muted_fg))
            }
            None => this,
        })
}

/// "Open" of a bot's mini app (`dialogRowOpenBot`): 20 high, 10 a side,
/// fully round. `on_fill` is its look on the accent row of the open chat.
pub(in crate::ui) fn open_app_button(
    id: impl Into<ElementId>,
    on_fill: Option<ButtonCustomVariant>,
) -> Button {
    Button::new(id)
        .label(tr(keys::Q_MISC_OPEN))
        .map(|button| match on_fill {
            // A custom variant rests at 20% of its colour: the solid white
            // is set on the button itself.
            Some(ink) => button.custom(ink).bg(gpui_kit::white()),
            None => button.primary(),
        })
        .small()
        .h(px(20.))
        .px(px(10.))
        .text_size(px(13.))
        .rounded(ButtonRounded::Size(px(10.)))
}
