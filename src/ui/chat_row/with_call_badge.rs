//! Methods moved out of `chat_row.rs` to keep files under 1000 lines.

use super::*;
use crate::ui::message_text::receipt_ticks;
use crate::ui::status_emoji::{StatusGlyph, status_element};
use qiro::lang::{keys, tr, trn};

/// The active-video-chat badge on a group or channel avatar, bottom-right
/// and ringed in the sidebar color like the online dot (tdesktop paints a
/// speaking indicator there, `dialogs_row.cpp` `paintCornerBadge`).
pub(in crate::ui) fn with_call_badge(avatar: AnyElement, active: bool, cx: &App) -> AnyElement {
    if !active {
        return avatar;
    }
    const BADGE: f32 = 18.;
    const RING: f32 = 2.;
    div()
        .relative()
        .flex_none()
        .child(avatar)
        .child(
            div()
                .absolute()
                .right(px(-1.))
                .bottom(px(-1.))
                .size(px(BADGE))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(cx.theme().sidebar)
                .child(
                    div()
                        .size(px(BADGE - 2. * RING))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(cx.theme().success)
                        .child(
                            Icon::new(IconName::Mic)
                                .size(px(BADGE - 2. * RING - 3.))
                                .text_color(gpui_kit::white()),
                        ),
                ),
        )
        .into_any_element()
}

/// Small inline icon in a chat row (lock, muted bell, pin, receipts).
/// A chat-type mark (`dialogsChatIcon`, `dialogsChannelIcon`,
/// `dialogsBotIcon`): tdesktop's filled 16 px mask at its own size.
pub(in crate::ui) fn kind_glyph(path: &'static str, color: Hsla) -> impl IntoElement {
    Icon::empty()
        .path(path)
        .size(px(16.))
        .flex_none()
        .text_color(color)
}

pub(in crate::ui) fn row_glyph(name: IconName, color: Hsla) -> impl IntoElement {
    Icon::new(name).size(px(14.)).flex_none().text_color(color)
}

/// Whether the chat is pinned in the list this row belongs to.
pub(super) fn pinned_here(chat: &ChatSummary, archived: bool) -> bool {
    if archived {
        chat.archive_is_pinned()
    } else {
        chat.is_pinned()
    }
}

/// Trailing title-line stamp: `(status mark for an outgoing last
/// message, local time/day label)`, or `None` for an empty chat.
pub(super) fn row_stamp(chat: &ChatSummary) -> Option<(RowStatusIcon, String)> {
    let stamp = qiro::local_time::list_stamp(chat.last_message()?.date)?;
    Some((chat.row_status(), stamp))
}

/// The mark beside the date: a clock while sending, a red "!" when the
/// send failed, one check when delivered, two when read.
/// `on_fill`: the solid selected row's text colour, which the marks take
/// so they read on the accent fill.
pub(super) fn row_status_mark(
    status: RowStatusIcon,
    on_fill: Option<Hsla>,
    cx: &App,
) -> AnyElement {
    let check: Hsla = on_fill.unwrap_or_else(|| accent().into());
    match status {
        RowStatusIcon::None => div().into_any_element(),
        RowStatusIcon::Sending => row_glyph(
            IconName::Clock,
            on_fill.unwrap_or(cx.theme().muted_foreground),
        )
        .into_any_element(),
        RowStatusIcon::Failed => div()
            .id("row-send-failed")
            .flex_none()
            .size(px(14.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(cx.theme().danger)
            .text_color(text_on_fill())
            .text_size(px(10.))
            .line_height(px(14.))
            .font_bold()
            .aria_label(tr(keys::Q_CHATLIST_FAILED_TO_SEND))
            .child("!")
            .into_any_element(),
        RowStatusIcon::Sent => receipt_ticks(false).text_color(check).into_any_element(),
        RowStatusIcon::Read => receipt_ticks(true).text_color(check).into_any_element(),
    }
}

/// `(count, is_dot)` for a row's unread badge, or `None` when it shows
/// none: a marked-as-unread chat shows a dot even with zero unread; the
/// count wins when there are unread messages; with mentions and a single
/// unread message the @ badge carries it (TGX `setCounter`).
pub(in crate::ui) fn chat_unread_indicator(chat: &ChatSummary) -> Option<(i32, bool)> {
    if chat.unread_count == 0 && chat.is_marked_as_unread {
        Some((0, true))
    } else if chat.unread_mention_count > 0 && chat.unread_count == 1 {
        None
    } else if chat.unread_count > 0 {
        Some((chat.unread_count, false))
    } else {
        None
    }
}

/// The red "Draft:" lead of a draft preview, with Telegram Desktop's
/// reply mark before it when the draft replies to a message
/// (`dialogsDraftFg`).
/// `on_fill`: the solid selected row's text colour, in place of the red.
pub(in crate::ui) fn draft_prefix(
    reply: bool,
    bare: bool,
    on_fill: Option<Hsla>,
) -> impl IntoElement {
    let tone = on_fill.unwrap_or_else(|| Hsla::from(danger()));
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap_0p5()
        .text_xs()
        .text_color(tone)
        .when(reply, |this| {
            this.child(
                Icon::new(IconName::Reply)
                    .size(px(12.))
                    .flex_none()
                    .text_color(tone),
            )
        })
        .child(if bare {
            tr(keys::Q_CHATLIST_DRAFT_2)
        } else {
            tr(keys::Q_CHATLIST_DRAFT_3)
        })
}

/// An 18 px badge of masks: the shape and the mark on it.
pub(in crate::ui) fn two_tone_badge(
    shape: (&'static str, Hsla),
    mark: Option<(&'static str, Hsla)>,
) -> AnyElement {
    div()
        .relative()
        .flex_none()
        .size(px(18.))
        .my(px(-2.))
        .children(std::iter::once(shape).chain(mark).map(|(path, color)| {
            Icon::empty()
                .path(path)
                .absolute()
                .top_0()
                .left_0()
                .size(px(18.))
                .text_color(color)
        }))
        .into_any_element()
}

/// The mark after a row title: verified check, Premium star or status
/// emoji, or a bordered SCAM / FAKE label (`Ui::PeerBadge`). `on_fill` is
/// the text and the fill of a row filled with the accent.
pub(in crate::ui) fn title_badge_element(
    badge: TitleBadge,
    emoji: Option<StatusGlyph>,
    on_fill: Option<(Hsla, Hsla)>,
    cx: &App,
) -> AnyElement {
    let (tint, inner) = on_fill.unwrap_or((accent_strong().into(), text_on_fill().into()));
    if let Some(label) = badge.label() {
        let tone = on_fill.map_or(cx.theme().danger, |(text, _)| text);
        // `dialogsScamFont` 9px semibold, 2px padding, 2px radius.
        return div()
            .flex_none()
            .px(px(2.))
            .rounded(px(2.))
            .border_1()
            .border_color(tone)
            .text_color(tone)
            .text_size(px(9.))
            .line_height(px(11.))
            .font_semibold()
            .child(label)
            .into_any_element();
    }
    match (badge, emoji) {
        (TitleBadge::Verified, _) => two_tone_badge(
            ("icons/verified-star.svg", tint),
            Some(("icons/verified-check.svg", inner)),
        ),
        (TitleBadge::EmojiStatus(_), Some(emoji)) => status_element(emoji),
        // A status that has not downloaded yet shows the star.
        (TitleBadge::EmojiStatus(_) | TitleBadge::PremiumStar, _) => {
            crate::ui::status_emoji::status_star(tint)
        }
        (TitleBadge::Scam | TitleBadge::Fake, _) => div().into_any_element(),
    }
}

/// Unread counter at the row's trailing edge: accent for active chats,
/// neutral for muted ones; a bare dot for marked-as-unread.
pub(super) fn unread_pill(
    id: ElementId,
    count: i32,
    dot: bool,
    muted: bool,
    ink: BadgeInk,
    // 0..1 scale-in progress (1 = settled); see `qiro::row_fx`.
    scale: f32,
) -> AnyElement {
    let (bg, fg) = match (ink, muted) {
        (BadgeInk::Own, muted) => (
            Hsla::from(crate::ui::chat_theme::unread_bg(muted)),
            Hsla::from(text_on_fill()),
        ),
        (BadgeInk::OnFill { fill, text }, true) => (text.opacity(0.7), fill),
        (BadgeInk::OnFill { fill, text }, false) => (text, fill),
    };
    let label = if count > 999 {
        format!("{}K", count / 1000)
    } else {
        count.to_string()
    };
    // Appearing badges grow from 60% and fade in; a settled one is the
    // plain pill, with no extra styling.
    let animating = scale < 1.;
    let k = 0.6 + 0.4 * scale;
    div()
        .id(id)
        .test_support()
        .flex_none()
        // Qiro `dialogsUnread*`: 19 high, 5 padding, 12 bold.
        .h(px(19.))
        .min_w(px(19.))
        .when(dot, |this| this.w(px(12.)).h(px(12.)).min_w(px(12.)))
        .when(animating, |this| {
            let edge = if dot { 12. } else { 19. } * k;
            this.h(px(edge))
                .min_w(px(edge))
                .when(dot, |this| this.w(px(edge)))
                .opacity(scale)
                .text_size(px(12. * k))
        })
        .px(if dot { px(0.) } else { px(5.) })
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(bg)
        .text_color(fg)
        .text_size(px(12.))
        .font_bold()
        .aria_label(if dot {
            tr(keys::Q_CHATLIST_MARKED_AS_UNREAD_2).to_string()
        } else {
            trn(keys::Q_CORE_UNREAD_COUNT, count)
        })
        .when(!dot, |this| this.child(label))
        .into_any_element()
}

/// Phase 5.1: forum indicator for forum supergroups in the chat list.
pub(super) fn forum_badge(chat_id: ChatId, cx: &App) -> impl IntoElement {
    div()
        .id(("forum-badge", chat_id.0 as u64))
        .flex_none()
        .px_1()
        .rounded_full()
        .bg(cx.theme().secondary)
        .text_color(cx.theme().muted_foreground)
        .text_xs()
        .child(tr(keys::Q_CHATLIST_TOPICS))
}

/// kit Phase 4: the unread indicator is a kit `Badge` overlaying the given
/// anchor (the chat avatar in chat rows, the topic name in topic rows) —
/// the kit's designed badge pattern. A count pill for `count > 0`
/// (capped at `99+` like the old pill), a dot for marked-as-unread.
pub(in crate::ui) fn unread_badge(anchor: AnyElement, count: i32, dot: bool) -> AnyElement {
    let badge = if dot {
        Badge::new().dot()
    } else {
        Badge::new().count(count.max(0) as usize).max(99)
    };
    badge
        .color(crate::ui::chat_theme::unread_bg(false))
        .child(anchor)
        .into_any_element()
}

/// Slice CL3 / kit Phase 4: the @ mention badge (TGX `TGChat.mentionCounter`
/// — shown when `unread_mention_count > 0`) as a kit `Badge` (Icon variant)
/// on a 16px anchor — the badge exactly fills its anchor by construction.
pub(super) fn mention_badge(ink: BadgeInk) -> impl IntoElement {
    // Telegram Desktop: a bare "@" in the accent color, no badge.
    Icon::new(IconName::AtSign)
        .size(px(16.))
        .text_color(match ink {
            BadgeInk::Own => Hsla::from(accent_strong()),
            BadgeInk::OnFill { text, .. } => text,
        })
        .into_any_element()
}

/// The unread-reaction mark: Telegram Desktop draws a bare filled heart,
/// red, or grey when the chat is muted (`dialogsUnreadReaction`).
pub(super) fn reaction_badge(muted: bool, ink: BadgeInk) -> impl IntoElement {
    // An 18x18 box like `dialogs_chatlist_reaction-18x18`, glyph centred on
    // the counter line rather than on the font baseline.
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(18.))
        .text_size(px(19.))
        .line_height(px(18.))
        .text_color(match ink {
            // Selected row: white like `dialogsNameFgActive`.
            BadgeInk::OnFill { text, .. } => text,
            BadgeInk::Own if muted => Hsla::from(bg_badge_muted()),
            BadgeInk::Own => Hsla::from(danger_bright()),
        })
        .child("\u{2665}")
        .into_any_element()
}

/// Slice CL3: the select-mode check circle shown on every row while
/// multi-select is active (TGX select mode shows checkboxes over the
/// rows).
/// `on_fill`: the solid selected row's text and fill, which the circle
/// swaps so it reads on the accent.
pub(super) fn select_check(
    chat_id: ChatId,
    checked: bool,
    on_fill: Option<(Hsla, Hsla)>,
) -> impl IntoElement {
    let (ring, tick) = on_fill.unwrap_or((accent_strong().into(), text_on_fill().into()));
    div()
        .id(("select-check", chat_id.0 as u64))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_1()
        .border_color(ring)
        .when(checked, |this| this.bg(ring))
        .text_color(tick)
        .text_xs()
        .font_semibold()
        .w(px(20.))
        .h(px(20.))
        .child(if checked { "✓" } else { "" })
}
