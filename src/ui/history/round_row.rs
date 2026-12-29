//! A round video on the wallpaper, as Telegram Desktop lays it out
//! (`Gif::draw`): no bubble; the time on a plate at the circle's edge, the
//! forward, reply and "via" lines on a plate beside its top, the round
//! buttons (transcribe; comments or share) beside its foot.
#![deny(clippy::indexing_slicing)]

use super::bubble_width::BubbleRoom;
use super::*;
use crate::ui::message_media::VIDEO_NOTE_DIAMETER;
use crate::ui::message_text::{FooterMeta, message_footer_meta};
use qiro::lang::{keys, tr};
use qiro::state::comments_bar_label;
use qiro::telegram::envelope::{MessageReplyInfo, SpeechRecognition};

/// `msgReplyPadding.left`: the gap between the circle and its plate.
const PLATE_GAP: f32 = 6.;
/// The widest plate beside the circle; a longer line wraps.
const PLATE_MAX: f32 = 184.;
/// With less room than this beside the circle the plate goes above it and
/// the time stays inside the circle's square.
const SIDE_MIN: f32 = 110.;
/// How far the time's plate runs over the circle's square.
const TIME_OVERLAP: f32 = 29.;
/// The time's plate and the duration's stand this far off the bottom.
const FOOT: f32 = 4.;
/// `historyTranscribeSize`, made round.
const BUTTON: f32 = 32.;
const BUTTON_GAP: f32 = 10.;

/// What stands around the circle.
pub(super) struct RoundSurroundings<'a> {
    /// Forward, reply and "via" lines.
    pub(super) header: Option<AnyElement>,
    pub(super) footer: FooterMeta,
    /// The post's comments, `None` when it has no discussion.
    pub(super) comments: Option<&'a MessageReplyInfo>,
    /// The channel's share button, where there are no comments.
    pub(super) share: Option<AnyElement>,
    pub(super) transcription: &'a Option<SpeechRecognition>,
    /// Self-destructing: nothing to transcribe.
    pub(super) secret: bool,
    /// The row hangs on the right edge: everything mirrors.
    pub(super) right: bool,
    pub(super) room: BubbleRoom,
}

/// The widest plate beside the circle, `None` where it has no room.
fn plate_width(outer: i32) -> Option<f32> {
    let beside = outer as f32 - VIDEO_NOTE_DIAMETER - PLATE_GAP;
    (beside >= SIDE_MIN).then(|| beside.min(PLATE_MAX))
}

pub(in crate::ui) fn plate(cx: &App) -> Div {
    div()
        .bg(crate::ui::chat_palette::service_bg())
        .text_color(cx.theme().secondary_foreground)
}

pub(in crate::ui) fn round_button(
    id: (&'static str, u64),
    label: impl Into<SharedString>,
    cx: &App,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    plate(cx)
        .id(id)
        .flex_none()
        .w(px(BUTTON))
        .min_h(px(BUTTON))
        .rounded_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .role(gpui_kit::Role::Button)
        .aria_label(label.clone())
        .tab_index(0)
        .cursor_pointer()
        .hover(|style| style.opacity(0.8))
        .tooltip(move |window, cx| {
            gpui_kit::component::tooltip::Tooltip::new(label.clone()).build(window, cx)
        })
}

fn transcribe(
    chat_id: ChatId,
    message_id: MessageId,
    transcription: &Option<SpeechRecognition>,
    cx: &mut Context<QiroApp>,
) -> Option<AnyElement> {
    let ink = cx.theme().secondary_foreground;
    let button = round_button(
        ("round-transcribe", message_id.0 as u64),
        tr(keys::Q_AV_TRANSCRIBE),
        cx,
    );
    match transcription {
        None => Some(
            button
                .child(Icon::new(gpui_kit::assets::IconName::Captions).size(px(16.)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.request_transcription(chat_id, message_id, cx);
                }))
                .into_any_element(),
        ),
        Some(SpeechRecognition::Pending { .. }) => Some(
            button
                .child(
                    gpui_kit::component::spinner::Spinner::new()
                        .xsmall()
                        .color(ink),
                )
                .into_any_element(),
        ),
        Some(SpeechRecognition::Text { .. } | SpeechRecognition::Error { .. }) => None,
    }
}

fn comments(
    chat_id: ChatId,
    message_id: MessageId,
    info: &MessageReplyInfo,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let count = info.reply_count;
    round_button(
        ("round-comments", message_id.0 as u64),
        comments_bar_label(count),
        cx,
    )
    .debug_selector(move || format!("reply-bar-{}", message_id.0))
    .relative()
    .when(count > 0, |this| this.py(px(6.)))
    .child(Icon::new(gpui_kit::assets::IconName::MessageSquare).size(px(16.)))
    .when(count > 0, |this| {
        this.child(
            div()
                .text_xs()
                .child(crate::ui::statistics::format_view_count(count)),
        )
    })
    .when(info.has_unread(), |this| {
        this.child(
            div()
                .absolute()
                .top(px(1.))
                .right(px(1.))
                .size(px(7.))
                .rounded_full()
                .bg(cx.theme().primary),
        )
    })
    .on_click(cx.listener(move |this, _, window, cx| {
        this.open_thread_view(chat_id, message_id, window, cx);
    }))
    .into_any_element()
}

/// The time and the views, always shown. An animation layer that draws the
/// looping video draws the plate again above it.
fn time_plate(footer: &FooterMeta, cx: &App) -> Option<AnyElement> {
    let footer = footer.clone().on_picture(true);
    let (fill, ink) = (
        crate::ui::chat_palette::service_bg(),
        cx.theme().secondary_foreground,
    );
    let pill = move |line: AnyElement| {
        div()
            .flex_none()
            .px_2()
            .rounded_full()
            .bg(fill)
            .text_color(ink)
            .whitespace_nowrap()
            .child(line)
    };
    let shown = pill(message_footer_meta(&footer)?);
    let copy = footer.mirrored();
    Some(
        crate::ui::anim_layer::mirror(shown, move || {
            pill(message_footer_meta(&copy).unwrap_or_else(|| Empty.into_any_element()))
                .into_any_element()
        })
        .into_any_element(),
    )
}

/// `circle` with everything around it.
pub(super) fn round_row(
    chat_id: ChatId,
    message_id: MessageId,
    circle: AnyElement,
    around: RoundSurroundings<'_>,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let RoundSurroundings {
        header,
        footer,
        comments: replies,
        share,
        transcription,
        secret,
        right,
        room,
    } = around;
    let width = plate_width(room.outer());
    let header = header.map(|header| {
        plate(cx)
            .max_w(px(width.unwrap_or(VIDEO_NOTE_DIAMETER)))
            .min_w_0()
            .px_2()
            .rounded_xl()
            .overflow_hidden()
            .child(header)
            .into_any_element()
    });
    let (beside, above) = if width.is_some() {
        (header, None)
    } else {
        (None, header)
    };
    let time = time_plate(&footer, cx);
    // On the right edge, or with no room, the time keeps to the circle.
    let (time_out, time_in) = if right || width.is_none() {
        (None, time)
    } else {
        (time, None)
    };
    let transcribe = (!secret)
        .then(|| transcribe(chat_id, message_id, transcription, cx))
        .flatten();
    let last = replies
        .map(|info| comments(chat_id, message_id, info, cx))
        .or(share);
    let buttons = (transcribe.is_some() || last.is_some()).then(|| {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .map(|this| match right {
                true => this.items_end().mr(px(BUTTON_GAP)),
                false => this.items_start().ml(px(BUTTON_GAP)),
            })
            .children(transcribe)
            .children(last)
    });
    let foot = div()
        .flex()
        .items_end()
        .children(time_out.map(|time| {
            div()
                .flex_none()
                .ml(px(-TIME_OVERLAP))
                .mb(px(FOOT))
                .child(time)
        }))
        .children(buttons);
    let side = div()
        .h(px(VIDEO_NOTE_DIAMETER))
        .flex()
        .flex_col()
        .justify_between()
        .when(right, |this| this.items_end())
        .child(
            div()
                .map(|this| match right {
                    true => this.mr(px(PLATE_GAP)),
                    false => this.ml(px(PLATE_GAP)),
                })
                .children(beside),
        )
        .child(foot);
    let said = match transcription {
        None => false,
        Some(SpeechRecognition::Pending { partial_text }) => !partial_text.is_empty(),
        Some(SpeechRecognition::Text { .. } | SpeechRecognition::Error { .. }) => true,
    };
    let transcript = said.then(|| {
        plate(cx)
            .max_w(px(VIDEO_NOTE_DIAMETER))
            .px_2p5()
            .py_1()
            .rounded_xl()
            .child(crate::ui::message_media::transcription_row(
                chat_id,
                message_id,
                transcription,
                cx.theme().primary,
                cx,
            ))
    });
    div()
        .mt_2()
        .flex()
        .flex_col()
        .gap_1()
        .map(|this| match right {
            true => this.items_end(),
            false => this.items_start(),
        })
        .children(above)
        .child(
            div()
                .flex()
                .when(right, |this| this.flex_row_reverse())
                .child(
                    div()
                        .flex_none()
                        .relative()
                        .size(px(VIDEO_NOTE_DIAMETER))
                        .child(circle)
                        .children(
                            time_in.map(|time| {
                                div().absolute().right_0().bottom(px(FOOT)).child(time)
                            }),
                        ),
                )
                .child(side),
        )
        .children(transcript)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{PLATE_MAX, plate_width};

    #[test]
    fn the_plate_stands_beside_the_circle_only_with_room() {
        assert_eq!(plate_width(430), Some(PLATE_MAX));
        assert_eq!(plate_width(366), Some(120.));
        assert_eq!(plate_width(340), None);
    }
}
