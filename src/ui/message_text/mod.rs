//! message text rendering: rich text, entities, link previews, reply strips.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::message_media::{file_is_downloading, photo_display_path};
use super::pressable::PressableDiv;
use super::sticker_player::StickerView;
use super::*;
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::ids::{ChatId, FileId, MessageId};
use qiro::lang::{keys, tr};
use qiro::local_path::sandboxed_display_path;
use qiro::rich::RichBlock;
use qiro::state::{OutboxReceiptView, Session};
use qiro::telegram::envelope::{MessageContent, ParsedFile};
use qiro::text::{
    TextEntity, TextEntityKind, TextRun, collapsed_quote_len, quote_collapses, styled_runs,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use synthetic::MessageChrome;

/// Lines of message text: 16 px at 13, the bundled font's own height, as
/// Telegram Desktop sets them.
pub(crate) const LINE_HEIGHT: f32 = 16. / 13.;

mod demo_fixtures;
pub(super) use demo_fixtures::{apply_ready_link_preview, apply_ready_text_entities};

/// Slice G1: public username editor (`setSupergroupUsername`, schema
/// 1.8.67, line 15136). Empty clears the username.
/// Slice G1: coarse client-side emoji check for custom titles
/// (`setChatMemberTag` rejects emoji, schema 1.8.67 line 13597). The
/// server is authoritative; this only gives a friendlier error before
/// the request goes out.
pub(super) fn looks_like_emoji(c: char) -> bool {
    matches!(
        c as u32,
        0x200D | 0xFE00..=0xFE0F | 0x2190..=0x21FF | 0x2300..=0x23FF | 0x25A0..=0x25FF
            | 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0x1F000..=0x1FAFF
    )
}

/// MED4: `show_caption_above_media` (TDLib 1.8.67, `schema/td_api.tl:6117`
/// photo / `:6128` video / animation). Documents / audio / voice notes
/// have no such field — their captions always render below.
pub(super) fn caption_above_media(content: &MessageContent) -> bool {
    match content {
        MessageContent::Photo(photo) => photo.show_caption_above_media,
        MessageContent::Video(video) => video.show_caption_above_media,
        MessageContent::Animation(animation) => animation.show_caption_above_media,
        MessageContent::Widget(widget) => widget.show_caption_above_media,
        _ => false,
    }
}

/// kit Phase 4: in-bubble footer — `HH:MM` plus the outgoing delivery
/// state as Telegram Desktop draws it: a clock while sending, a red mark
/// when the send failed, one check
/// when sent, the joined double check when read. Incoming rows show just
/// the time. `None` when the message carries no date (nothing to stamp) —
/// the footer hides instead of inventing a time.
pub(super) fn message_footer(
    date: i32,
    delivery: DeliveryView,
    drag: Option<qiro::forward_drag::ForwardDrag>,
    alpha: f32,
    selects: bool,
) -> Option<AnyElement> {
    use gpui_kit::assets::IconName;
    let time = qiro::state::message_time_stamp(date)?;
    let glyph = |name| Icon::new(name).size(px(14.)).flex_none();
    // The ticks keep the text's full colour (`historyOutIconFg`), so one
    // and two read apart at a glance; the time beside them is dimmed.
    let mark = match delivery {
        DeliveryView::Sending => Some(glyph(IconName::Clock).opacity(alpha).into_any_element()),
        DeliveryView::Failed => Some(glyph(IconName::CircleAlert).into_any_element()),
        DeliveryView::Read => Some(receipt_ticks(true).into_any_element()),
        DeliveryView::Sent => Some(receipt_ticks(false).into_any_element()),
        DeliveryView::Incoming => None,
    };
    let status = match delivery {
        DeliveryView::Sending => "sending",
        DeliveryView::Failed => "failed",
        DeliveryView::Read => "read",
        DeliveryView::Sent => "sent",
        DeliveryView::Incoming => "",
    };
    let accessible = format!("{time} {status}");
    let footer = div()
        .id("message-time")
        .role(Role::Label)
        .aria_label(accessible)
        .flex()
        .items_center()
        .gap(px(3.))
        .text_sm()
        .when(selects, |this| {
            this.debug_selector(|| format!("message-time-{date}"))
                .on_mouse_down(
                    MouseButton::Left,
                    crate::ui::forward_drag_source::note_time_press,
                )
        })
        .child(div().opacity(alpha).child(time))
        .children(mark);
    // Pressing the time and moving picks the message up for a chat row.
    Some(crate::ui::forward_drag_source::draggable(footer, drag).into_any_element())
}

/// Telegram Desktop's delivery marks at their own size
/// (`history_sent` 13×11, `history_received` 18×11): one tick once the
/// server has the message, two once it is read. Drawn in the text's colour,
/// which a bare `svg()` would not inherit (it then paints nothing).
pub(super) fn receipt_ticks(read: bool) -> Icon {
    let (path, width) = if read {
        ("icons/ticks-read.svg", 18.)
    } else {
        ("icons/ticks-sent.svg", 13.)
    };
    Icon::default()
        .path(path)
        .w(px(width))
        .h(px(11.))
        .flex_none()
}

/// Where an outgoing message stands as the footer draws it (a view derived
/// from the message each time, never stored): one value for
/// how far the send got and the server's receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DeliveryView {
    /// Incoming, or an outgoing message with no receipt yet.
    Incoming,
    /// Not yet accepted by the server.
    Sending,
    /// The server or the connection refused it.
    Failed,
    /// Reached the server.
    Sent,
    /// The peer has read it.
    Read,
}

impl DeliveryView {
    /// A message not on the server yet has no receipt, whatever is known
    /// of the chat's.
    pub(super) fn of(send: qiro::state::SendState, receipt: OutboxReceiptView) -> Self {
        use qiro::state::SendState;
        match (send, receipt) {
            (SendState::Failed { .. }, _) => Self::Failed,
            (SendState::Unconfirmed, _) => Self::Sending,
            (SendState::Delivered, OutboxReceiptView::Read) => Self::Read,
            (SendState::Delivered, OutboxReceiptView::Sent) => Self::Sent,
            (SendState::Delivered, OutboxReceiptView::None) => Self::Incoming,
        }
    }

    pub(super) fn is_outgoing(self) -> bool {
        self != Self::Incoming
    }
}

/// What the in-bubble footer shows besides the time and the receipt.
#[derive(Clone)]
pub(super) struct FooterMeta {
    pub(super) date: i32,
    pub(super) delivery: DeliveryView,
    pub(super) views: Option<i32>,
    pub(super) signature: Option<String>,
    /// "edited" before the time (`lng_edited`).
    pub(super) edited: bool,
    /// Qiro's Deleted: someone deleted it and its copy stays («удалено»).
    pub(super) deleted: bool,
    /// The pin glyph of a pinned message.
    pub(super) pinned: bool,
    /// "imported" before the time (`lng_imported`).
    pub(super) imported: bool,
    /// Hover text with the full sent / edited / original dates.
    pub(super) tooltip: Option<String>,
    /// The badge of a message sent with an effect, at the left end.
    pub(super) effect: Option<super::message_effect_badge::FooterEffect>,
    /// What pressing the time and moving carries to a chat row.
    pub(super) forward_drag: Option<qiro::forward_drag::ForwardDrag>,
    /// Drawn on a picture's pill, not on the bubble's fill.
    pub(super) on_picture: bool,
    /// A picture of the footer that takes no press ([`Self::mirrored`]).
    pub(super) mirror: bool,
}

/// The time footer of a message: author signature, pin, view count (eye
/// icon), "edited" / "imported" and the time/receipt, on one row.
pub(super) fn message_footer_meta(meta: &FooterMeta) -> Option<AnyElement> {
    let alpha = if meta.on_picture {
        1.
    } else {
        footer_alpha(meta.delivery.is_outgoing() || chat_palette::painting_outgoing())
    };
    let time = message_footer(
        meta.date,
        meta.delivery,
        meta.forward_drag.clone(),
        alpha,
        // On a picture the press is the picture's: it opens it.
        !meta.mirror && !meta.on_picture,
    );
    if meta.plain() {
        return time;
    }
    let tooltip = meta.tooltip.clone();
    let label = if meta.deleted {
        Some(tr(keys::Q_EXTRAS_DELETED_MARK))
    } else if meta.imported {
        Some(tr(keys::IMPORTED))
    } else if meta.edited {
        Some(of::edited_label())
    } else {
        None
    };
    Some(
        div()
            .id("message-footer")
            .flex()
            .items_center()
            .gap_2()
            .text_sm()
            .when_some(tooltip, |this, text| {
                this.tooltip(move |window, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(text.clone()).build(window, cx)
                })
            })
            .children(meta.effect.as_ref().map(super::message_effect_badge::badge))
            .when_some(meta.signature.clone(), |this, signature| {
                this.child(
                    div()
                        .opacity(alpha)
                        .max_w(px(200.))
                        .truncate()
                        .child(signature),
                )
            })
            .when(meta.pinned, |this| {
                this.child(
                    div()
                        .id("message-pinned")
                        .role(Role::Label)
                        .aria_label(tr(keys::PINNED_MESSAGE))
                        .opacity(alpha)
                        .child(Icon::new(gpui_kit::assets::IconName::Pin).size(px(12.))),
                )
            })
            .when_some(meta.views, |this, views| {
                this.child(
                    div()
                        .id("message-views")
                        .role(Role::Label)
                        .aria_label(super::statistics::plural(views, keys::Q_CORE_STAT_VIEWS))
                        .flex()
                        .items_center()
                        .gap_1()
                        .opacity(alpha)
                        .child(Icon::empty().path("icons/views-fill.svg").size(px(16.)))
                        .child(super::statistics::format_view_count(views)),
                )
            })
            .when_some(label, |this, label| {
                this.child(div().opacity(alpha).child(label))
            })
            .children(time)
            .into_any_element(),
    )
}

/// kit Phase 4: kit `Avatar` — photo when available (its clip plays when
/// it is a video, `playing_avatar`), otherwise the kit's initials + theme fallback colors. Shared by the message avatar slot
/// and the `initials_avatar` / `chat_avatar` helpers below.
pub(super) fn kit_avatar_element(
    name: &str,
    photo: Option<&std::path::Path>,
    size: Pixels,
) -> AnyElement {
    match photo {
        Some(path) => super::playing_avatar::avatar(name, path, size),
        None => initials_circle(name, size),
    }
}

/// [`kit_avatar_element`] that never plays a video photo: for the places
/// that draw the clip over it themselves.
pub(super) fn kit_still_avatar(
    name: &str,
    photo: Option<&std::path::Path>,
    size: Pixels,
) -> AnyElement {
    match photo {
        Some(path) => {
            super::playing_avatar::still_avatar(name, path.into(), size).into_any_element()
        }
        None => initials_circle(name, size),
    }
}

/// Initials fallback avatar (tdesktop `EmptyUserpic`): a top-to-bottom
/// gradient of the peer's own colour and white initials at ~40%
/// of the size. The kit's own fallback sizes its text box, not its font.
fn initials_circle(name: &str, size: Pixels) -> AnyElement {
    let initials = avatar_initials(name);
    let (top, bottom) = initials_gradient(name);
    div()
        .size(size)
        .flex_none()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(linear_gradient(
            180.,
            linear_color_stop(rgb(top), 0.),
            linear_color_stop(rgb(bottom), 1.),
        ))
        // tdesktop `historyPeerUserpicFg`.
        .text_color(gpui_kit::white())
        .text_size(size * 0.4)
        .line_height(size * 0.4)
        .font_semibold()
        .child(initials)
        .into_any_element()
}

/// kit Phase 4: builds the shared kit-shell chrome (sender header /
/// avatar slot / footer) from row inputs.
pub(super) fn message_chrome(
    sender: Option<super::history_row::SenderLabel>,
    receipt: OutboxReceiptView,
    sender_avatar: Option<super::history_row::SenderAvatar>,
    date: i32,
    send: qiro::state::SendState,
) -> MessageChrome {
    let delivery = DeliveryView::of(send, receipt);
    MessageChrome {
        sender_color: sender
            .as_ref()
            .and_then(|label| label.accent)
            .filter(|_| delivery.is_outgoing() || !chat_palette::painting_outgoing())
            .map(super::chat_theme::peer_name_color),
        sender_status: None,
        sender_badge: sender.as_ref().and_then(|label| label.badge.clone()),
        sender_boosts: sender.as_ref().map_or(0, |label| label.boosts),
        sender_click: None,
        sender_after: Vec::new(),
        sender: sender.map(|label| SharedString::from(label.name)),
        // An empty name is a spacer: a row inside a sender run keeps the
        // avatar column so bubbles stay aligned.
        avatar: sender_avatar.map(|avatar| {
            if avatar.name.is_empty() {
                div().size(px(32.)).flex_none().into_any_element()
            } else {
                super::userpic_videos::UserpicFrame::over(
                    avatar.video.as_ref(),
                    kit_still_avatar(&avatar.name, avatar.photo.as_deref(), px(32.)),
                    32.,
                )
            }
        }),
        footer: message_footer(
            date,
            delivery,
            None,
            footer_alpha(delivery.is_outgoing() || chat_palette::painting_outgoing()),
            true,
        ),
        footer_inline: false,
        footer_overlay: false,
        footer_rebuild: None,
        media_led: false,
        bubbleless: false,
        ends_bare: false,
        actions: None,
        bottom_bar: None,
        below: None,
        media_width: None,
        max_width: None,
    }
}

/// Monospace family for `code` / `pre` entity runs (Phase 4.1). macOS has
/// no generic `monospace` alias, so name its system face; elsewhere the
/// generic family resolves through the platform font stack.
#[cfg(target_os = "macos")]
pub(super) const MONO_FONT: &str = "Menlo";
#[cfg(target_os = "windows")]
pub(super) const MONO_FONT: &str = "Consolas";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(super) const MONO_FONT: &str = "monospace";

/// Custom emoji ids in `entities` → downloaded sticker image paths, via the
/// EmojiPanel's `getCustomEmojiStickers` cache (thumbnail first, else static
/// WEBP — `StickerItem::display_file_id`). Ids without a resolved, downloaded
/// sticker are absent; the renderer falls back to the span text.
pub(in crate::ui) fn custom_emoji_paths(
    entities: &[TextEntity],
    stickers: Option<&qiro::emoji::CustomEmojiStickers>,
    files: &qiro::state::FileMap,
    media_roots: &[PathBuf],
) -> HashMap<i64, ImageSource> {
    let mut out = HashMap::new();
    for entity in entities {
        let TextEntityKind::CustomEmoji { custom_emoji_id } = entity.kind else {
            continue;
        };
        if out.contains_key(&custom_emoji_id) {
            continue;
        }
        let Some(item) = stickers.and_then(|stickers| stickers.lookup(custom_emoji_id)) else {
            continue;
        };
        let path = item
            .display_file_id()
            .and_then(|id| files.get(&id.0))
            .and_then(|f| f.usable_path())
            .and_then(|path| sandboxed_display_path(path, media_roots));
        if let Some(path) = path {
            out.insert(custom_emoji_id, super::emoji_ink::still(item, path));
        }
    }
    out
}

/// [`custom_emoji_paths`] of a message: an emoji still on its way holds its
/// place with a faint plate, not with the plain emoji it stands for.
pub(in crate::ui) fn message_emoji_paths(
    entities: &[TextEntity],
    stickers: Option<&qiro::emoji::CustomEmojiStickers>,
    files: &qiro::state::FileMap,
    media_roots: &[PathBuf],
) -> HashMap<i64, ImageSource> {
    let mut out = custom_emoji_paths(entities, stickers, files, media_roots);
    for entity in entities {
        if let TextEntityKind::CustomEmoji { custom_emoji_id } = entity.kind {
            out.entry(custom_emoji_id)
                .or_insert_with(super::emoji_ink::pending);
        }
    }
    out
}

/// Paint one entity run with the Phase 4.1 styles (bold/italic/…, spoiler,
/// code/pre, links). Shared by plain runs and quote-block runs.
/// `emoji_paths` maps resolved custom emoji ids to sticker images; a run
/// carrying an id renders the image inline (1.4× the text size, Qiro's 20px at 14px) and falls
/// back to its text while unresolved.
fn paint_text_run(
    run: &TextRun,
    index: usize,
    msg_key: (i64, u64),
    is_caption: bool,
    revealed: &revealed::Revealed,
    emoji_paths: &HashMap<i64, ImageSource>,
    // Decoded animated custom emoji, drawn by the conversation's
    // animation layer (`anim_layer`); they take precedence over stills.
    layered: &HashMap<i64, StickerView>,
    // Settings → Appearance: message font size.
    font: Pixels,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let run_id = format!(
        "msg-run-{}-{}-{}-{index}",
        msg_key.0, msg_key.1, is_caption as u64
    );
    let style = &run.style;
    let revealed =
        !style.spoiler || revealed.spoiler_shown(&(msg_key.0, msg_key.1, index as u64, is_caption));
    if !revealed {
        let key = (msg_key.0, msg_key.1, index as u64, is_caption);
        // The text keeps its room but is invisible; specks in the text's
        // color drift over it (tdesktop).
        let layer = super::anim_layer::current();
        let specks = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let color = window.text_style().color;
                super::spoiler_fx::layer_text_specks(
                    layer.as_ref(),
                    bounds,
                    bounds.origin,
                    color,
                    window,
                );
            },
        )
        .absolute()
        .inset_0()
        .size_full();
        return div()
            .id(run_id)
            .relative()
            .role(Role::Button)
            .aria_label(tr(keys::Q_MISC_REVEAL_SPOILER))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.message_ui.revealed.reveal_spoiler(key);
                super::spoiler_fx::mark_revealed(key);
                cx.notify();
            }))
            .child(
                div()
                    .text_color(gpui_kit::transparent_black())
                    .child(run.text.clone()),
            )
            .child(specks)
            .into_any_element();
    }
    let edge = font * 1.4;
    let emoji_image = run.custom_emoji_id.and_then(|id| {
        if let Some(clip) = layered.get(&id) {
            // Small emoji look the same at 30 fps.
            return Some(
                super::anim_layer::frames(clip.clone())
                    .flex_none()
                    .size(edge)
                    .into_any_element(),
            );
        }
        let fallback_text = run.text.clone();
        emoji_paths.get(&id).map(|source| {
            img(source.clone())
                .id(format!("{run_id}-emoji"))
                .w(edge)
                .h(edge)
                .aspect_square()
                .object_fit(ObjectFit::Contain)
                .with_fallback(move || div().child(fallback_text.clone()).into_any_element())
                .into_any_element()
        })
    });
    if let Some(image) = emoji_image {
        // A custom emoji inside a link keeps the link (role + click); the
        // image itself carries no text styling.
        if let Some(link) = run.link.clone() {
            return div()
                .id(run_id)
                .role(Role::Link)
                .aria_label(run.text.clone())
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.queue_link(link.clone(), msg_key, cx);
                }))
                .child(image)
                .into_any_element();
        }
        // A tap shows which pack the emoji comes from.
        if let Some(emoji_id) = run.custom_emoji_id {
            return div()
                .id(format!("{run_id}-tap"))
                .role(Role::Button)
                .aria_label(tr(keys::Q_MISC_CUSTOM_EMOJI))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.tap_custom_emoji(emoji_id, cx);
                }))
                .child(image)
                .into_any_element();
        }
        return image.into_any_element();
    }
    let mut el = div().id(run_id).when(!run.text.trim().is_empty(), |el| {
        el.role(if run.link.is_some() {
            Role::Link
        } else {
            Role::Label
        })
        .aria_label(run.text.clone())
    });
    if style.bold {
        el = el.font_weight(FontWeight::BOLD);
    }
    if style.italic {
        el = el.italic();
    }
    if style.underline {
        el = el.underline();
    }
    if style.strikethrough {
        el = el.line_through();
    }
    if style.code || style.pre {
        el = el.font_family(MONO_FONT);
    }
    if style.pre {
        return pre_block(run, &run_id_for_pre(msg_key, is_caption, index), font, cx);
    } else if style.code {
        el = el.text_color(message_code());
    }
    if let Some(link) = run.link.clone() {
        el = el
            .text_color(message_link())
            .underline()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.queue_link(link.clone(), msg_key, cx);
            }));
    }
    el.child(run.text.clone()).into_any_element()
}

fn run_id_for_pre(msg_key: (i64, u64), is_caption: bool, index: usize) -> String {
    format!(
        "msg-pre-{}-{}-{}-{index}",
        msg_key.0, msg_key.1, is_caption as u64
    )
}

/// A `pre` / `preCode` block like Telegram Desktop's: the language (when
/// there is one) above the code, and a copy button in the corner that shows
/// while the pointer is over the block.
fn pre_block(run: &TextRun, id: &str, font: Pixels, cx: &mut Context<QiroApp>) -> AnyElement {
    let group: SharedString = format!("{id}-group").into();
    let code = run.text.trim_end_matches('\n').to_string();
    let copy_text = code.clone();
    let language = run
        .style
        .language
        .clone()
        .filter(|language| !language.trim().is_empty());
    // Highlighted by language off the main thread; plain until ready.
    let background = super::chat_theme::code_bg();
    let body: AnyElement = match super::code_highlight::lookup(
        run.style.language.as_deref().unwrap_or_default(),
        &code,
    ) {
        (super::code_highlight::LookupView::Ready(spans), _) => {
            super::code_highlight::styled(&code, &spans, background).into_any_element()
        }
        (_, job) => {
            if let Some(job) = job {
                super::code_highlight::start(job, cx);
            }
            code.clone().into_any_element()
        }
    };
    let copy = Button::new(format!("{id}-copy"))
        .icon(IconName::Copy)
        .xsmall()
        .ghost()
        .rounded_full()
        .tooltip(tr(keys::Q_MISC_COPY))
        .accessibility_label(tr(keys::Q_MISC_COPY_CODE))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.copy_entity_text(copy_text.clone(), cx);
        }));
    // DESIGN.md: a code block is an editor pane — its own surface, radius
    // 14, the language and copy button in a header strip above the code.
    div()
        .id(id.to_string())
        .group(group.clone())
        .w_full()
        .my_1()
        .rounded(px(14.))
        .overflow_hidden()
        .bg(background)
        .font_family(MONO_FONT)
        .child(
            h_flex()
                .h(px(28.))
                .pl_3()
                .pr_1()
                .justify_between()
                // The strip rounds itself: GPUI does not clip a child to the parent's radius.
                .rounded_t(px(14.))
                .bg(super::chat_theme::code_text().opacity(0.06))
                .child(
                    div()
                        .text_size(font * 0.78)
                        .text_color(text_muted())
                        .child(language.unwrap_or_else(|| tr(keys::Q_MISC_COPY).to_lowercase())),
                )
                .child(
                    div()
                        .invisible()
                        .group_hover(group, |style| style.visible())
                        .child(copy),
                ),
        )
        .child(
            div()
                .px_3()
                .py_2()
                .line_height(font * 1.45)
                .text_color(super::chat_theme::code_text())
                .child(body),
        )
        .into_any_element()
}

/// One blockquote block: quote styling (accent bar, like `reply_quote_strip`)
/// with long quotes collapsed to `QUOTE_COLLAPSE_LINES` lines and a kit
/// "Show more"/"Show less" affordance. `start` is the group's first run
/// index; expansion state is the quotes half of `Revealed`.
fn quote_block(
    group: &[TextRun],
    start: usize,
    msg_key: (i64, u64),
    is_caption: bool,
    revealed: &revealed::Revealed,
    emoji_paths: &HashMap<i64, ImageSource>,
    layered: &HashMap<i64, StickerView>,
    // Settings → Appearance: message font size.
    font: Pixels,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let quote_text: String = group.iter().map(|run| run.text.as_str()).collect();
    let key = (msg_key.0, msg_key.1, start as u64, is_caption);
    let expanded = revealed.quote_expanded(&key);
    let collapsible = quote_collapses(&quote_text);
    let shown: Vec<TextRun> = if collapsible && !expanded {
        // Truncate to the first QUOTE_COLLAPSE_LINES lines, keeping each
        // run's own styling on the visible portion.
        let mut remaining = collapsed_quote_len(&quote_text);
        let mut shown = Vec::new();
        for run in group {
            if remaining == 0 {
                break;
            }
            let shown_len = remaining.min(run.text.len());
            remaining -= shown_len;
            let mut shown_run = run.clone();
            shown_run.text.truncate(shown_len);
            shown.push(shown_run);
        }
        shown
    } else {
        group.to_vec()
    };
    let runs_row = inline_paragraph(
        &shown,
        start,
        msg_key,
        is_caption,
        revealed,
        emoji_paths,
        layered,
        font,
        None,
        cx,
    );
    let ink = quote_ink();
    // Qiro `historyQuoteStyle`: padding 10/2/20/2 (the 3px outline
    // inside the left 10), radius 5, 4px vertical skip, accent tint with a
    // mini quote mark at the top right.
    let mut block = div()
        .id(format!("msg-quote-{}-{start}", msg_key.1))
        .relative()
        .w_full()
        .my(px(QUOTE_SKIP))
        .pl(px(QUOTE_PAD_LEFT - QUOTE_BAR))
        .pr(px(QUOTE_PAD_RIGHT))
        .py(px(QUOTE_PAD_Y))
        .rounded(px(5.))
        .border_l(px(QUOTE_BAR))
        .border_color(ink)
        .bg(ink.opacity(0.1))
        .child(
            div()
                .absolute()
                .top(px(1.))
                .right(px(5.))
                .text_size(font)
                .font_weight(FontWeight::BOLD)
                .text_color(ink)
                .child("”"),
        )
        .child(runs_row);
    if collapsible {
        let label = if expanded {
            tr(keys::Q_MISC_SHOW_LESS)
        } else {
            tr(keys::Q_MISC_SHOW_MORE)
        };
        block = block.child(
            Button::new(format!("msg-quote-toggle-{}-{start}", msg_key.1))
                .label(label)
                .ghost()
                .text_color(ink)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.message_ui.revealed.toggle_quote(key);
                    cx.notify();
                })),
        );
    }
    block.into_any_element()
}

/// The bar, tint and mark of a quote: the accent, and the bubble's own text
/// color on an outgoing fill, where blue does not read.
pub(in crate::ui) fn quote_ink() -> Hsla {
    if chat_palette::painting_outgoing() {
        chat_palette::on_fill_text()
            .unwrap_or_else(text_on_fill)
            .into()
    } else {
        accent().into()
    }
}

/// Inline code (`msgInMonoFg`, `msgOutMonoFg`): grey, and the bubble's own
/// text color on an outgoing fill, where grey does not read.
pub(in crate::ui) fn message_code() -> Hsla {
    if chat_palette::painting_outgoing() {
        quote_ink()
    } else {
        text_muted().into()
    }
}

/// Secondary text that lies right on the bubble (`mediaInFg`, `mediaOutFg`).
pub(in crate::ui) fn message_muted() -> Hsla {
    if chat_palette::painting_outgoing() {
        quote_ink().opacity(footer_alpha(true))
    } else {
        text_muted().into()
    }
}

/// Quote block geometry in px (Qiro `historyQuoteStyle`); `measure`
/// reserves the same room.
pub(super) const QUOTE_BAR: f32 = 3.;
pub(super) const QUOTE_PAD_LEFT: f32 = 10.;
pub(super) const QUOTE_PAD_RIGHT: f32 = 20.;
pub(super) const QUOTE_PAD_Y: f32 = 2.;
pub(super) const QUOTE_SKIP: f32 = 4.;

/// `styled_runs` with the one newline on each side of a quote or `pre`
/// block dropped: the block already starts and ends its own line, so the
/// newline would add an empty line (Qiro shows none). Runs keep their
/// indices, so reveal keys don't move.
pub(super) fn block_runs(text: &str, entities: &[TextEntity]) -> Vec<TextRun> {
    let mut runs = styled_runs(text, entities);
    for at in 1..runs.len() {
        let Some((left, right)) = runs.split_at_mut_checked(at) else {
            continue;
        };
        let (Some(prev), Some(next)) = (left.last_mut(), right.first_mut()) else {
            continue;
        };
        if prev.style.quote == next.style.quote && !prev.style.pre && !next.style.pre {
            continue;
        }
        if prev.text.ends_with('\n') {
            prev.text.pop();
        }
        if next.text.starts_with('\n') {
            next.text.remove(0);
        }
    }
    if let Some(last) = runs.last_mut().filter(|run| run.style.quote) {
        last.text.truncate(last.text.trim_end_matches('\n').len());
    }
    runs
}

/// Render message text or a caption with text-entity styling (Phase 4.1).
///
/// Runs come from `styled_runs`, so nested entities combine additively
/// (bold inside italic renders bold italic). `code` is a monospace chip,
/// `pre` a full-width monospace block, and spoilers render as opaque blocks
/// until tapped — reveal state lives on the app, keyed by
/// `(row_id, run index, is_caption)`. Links keep their existing
/// accent-color + open-on-click behavior. Consecutive quote runs render as
/// one blockquote block, collapsing past `QUOTE_COLLAPSE_LINES` lines.
pub(in crate::ui) fn rich_text_line(
    text: &str,
    entities: &[TextEntity],
    msg_key: (i64, u64),
    is_caption: bool,
    revealed: &revealed::Revealed,
    // Settings → Appearance: message font size (was hardcoded text_sm).
    font: Pixels,
    // Resolved custom emoji sticker images (id → path); empty when none.
    emoji_paths: &HashMap<i64, ImageSource>,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    rich_text_reserving(
        text,
        entities,
        msg_key,
        is_caption,
        revealed,
        font,
        emoji_paths,
        &HashMap::new(),
        None,
        cx,
    )
}

/// Clickable span inside an inline paragraph.
#[derive(Clone)]
enum InlineAction {
    Link(qiro::text::LinkTarget),
    /// Inline `code`: a click copies it (Telegram Desktop).
    CopyCode(String),
    RevealSpoiler((i64, u64, u64, bool)),
}

mod initials;
pub(in crate::ui) use initials::{avatar_initials, initials_gradient};
mod link_preview_tile;
mod measure;
pub(in crate::ui) mod revealed;
pub(in crate::ui) use measure::{RichTextSource, measure_rich_text};
mod of;
mod paragraph;
use paragraph::{ClickTarget, ParagraphText, paragraph_text};
mod rich_text_reserving;
#[allow(unused_imports)]
pub use rich_text_reserving::*;
mod rich_block_element;
mod rich_button;
mod rich_media;
mod rich_received;
#[allow(unused_imports)]
pub use rich_block_element::*;
use rich_button::rich_buttons;
pub(in crate::ui) use rich_received::{RichLook, rich_emoji, rich_stack, rich_track_secs};
use rich_received::{line_with_buttons, received_block};

/// Opacity of the in-bubble time row (time, receipt ticks, views, edited).
/// Dark takes Telegram Desktop's own: `msgInDateFg` #7e7e7e on the incoming
/// fill, `msgOutDateFg` white at 0xb8 on the outgoing one. The light theme
/// keeps outgoing opaque (its lighter accent falls under WCAG AA below that),
/// and high contrast keeps the stronger pair too.
fn footer_alpha(outgoing: bool) -> f32 {
    use super::chat_theme::{high_contrast, is_dark_palette};
    match (outgoing, is_dark_palette() && !high_contrast()) {
        (true, true) => 0.72,
        (false, true) => 0.39,
        (true, false) => 1.0,
        (false, false) => 0.7,
    }
}

#[cfg(test)]
mod bubble_ink_tests {
    use super::{message_code, message_muted, quote_ink, text_muted};
    use crate::ui::chat_palette::with_palette;

    /// Grey inline code and captions do not read on the blue of an own bubble.
    #[test]
    fn code_and_captions_leave_grey_on_an_outgoing_fill() {
        let (code, muted, text) = with_palette(None, true, || {
            (message_code(), message_muted(), quote_ink())
        });
        assert_eq!(code, text);
        assert_eq!((muted.h, muted.s, muted.l), (text.h, text.s, text.l));
        let incoming = with_palette(None, false, || (message_code(), message_muted()));
        assert_eq!(incoming, (text_muted().into(), text_muted().into()));
    }
}

#[cfg(test)]
mod block_runs_tests {
    use qiro::text::{TextEntity, TextEntityKind};

    /// The newlines around a quote add no empty lines; its text stays.
    #[test]
    fn quote_edges_lose_one_newline() {
        let text = "Hi\nquoted\nafter";
        let entities = [TextEntity {
            utf8_start: 3,
            utf8_end: 10,
            kind: TextEntityKind::BlockQuote,
        }];
        let runs = super::block_runs(text, &entities);
        let texts: Vec<&str> = runs.iter().map(|r| r.text.as_str()).collect();
        assert_eq!(texts, ["Hi", "quoted", "after"]);
    }
}

#[cfg(test)]
mod footer_alpha_tests {
    /// Outgoing meta is always the stronger of the two.
    #[test]
    fn incoming_meta_is_the_quieter() {
        assert!(super::footer_alpha(false) < super::footer_alpha(true));
    }
}
