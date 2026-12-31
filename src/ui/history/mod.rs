//! message history: loading, rows, albums, skeletons.
#![deny(clippy::indexing_slicing)]

use super::app::{PaneMode, QiroApp};
use super::bubble_header::{ephemeral_line, forward_header_line, reply_header_strip, via_bot_line};
use super::demo::{demo_file_json, demo_media_allowlist, demo_thumb_png_path};
use super::message_checklist::checklist_body;
use super::message_games::game_card;
use super::message_media::{
    ContactCardState, action_card, animation_attachment, audio_row, call_card, contact_row,
    dice_row, document_chip, location_row, photo_attachment, picture_file_attachment,
    sticker_attachment, transcription_shown, venue_row, video_attachment, video_note_circle,
    voice_note_row,
};
use super::message_media::{
    DocOrigin, MediaCorners, caption_width_with_pill, fading_spoiler, leads_with_media,
    single_media_frame, single_media_width, spoiler_cover,
};
use super::message_payments::{
    inline_keyboard, invoice_body, payment_received_row, payment_success_row,
};
use super::message_poll::session_poll_body as poll_row;
use super::message_text::{
    FooterMeta, caption_above_media, message_chrome, message_footer_meta, message_rich_block,
    message_text_block, rich_text_reserving,
};
use super::pressable::PressableDiv;
use super::synthetic::{BubbleLook, footer_reserve, session_bubble_quoted, session_bubble_rich};
use super::*;
use gpui_kit::component::button::*;
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::diagnostics::{DiagnosticSink, MemorySink};
use qiro::ids::FileId;
use qiro::ids::{ChatId, MessageId};
use qiro::lang::{keys, tr};
use qiro::local_path::sandboxed_display_path;
use qiro::state::{HistoryMessage, OutboxReceiptView, Session, unix_ms_now};
use qiro::telegram::client::copy_and_parse;
use qiro::telegram::envelope::{MessageContent, effective_content};
use qiro::text::TextEntity;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
/// kit Phase 3: per-render shared inputs for message-history rows.
#[derive(Default)]
pub(super) struct HistoryShared {
    pub(super) media_roots: std::rc::Rc<[PathBuf]>,
}

pub(super) fn apply_ready_albums(session: &mut Session, sink: &Arc<MemorySink>, seq: &AtomicU64) {
    let dyn_sink: Arc<dyn DiagnosticSink> = sink.clone();
    let wide = demo_file_json(71, &demo_thumb_png_path(), true);
    let left = demo_file_json(
        72,
        &demo_media_allowlist()
            .join("demo-gif-1.png")
            .to_string_lossy(),
        true,
    );
    let right = demo_file_json(
        73,
        &demo_media_allowlist()
            .join("demo-gif-2.png")
            .to_string_lossy(),
        true,
    );
    let own_photo = demo_file_json(74, &demo_thumb_png_path(), true);
    let own_clip = demo_file_json(
        75,
        &demo_media_allowlist()
            .join("demo-clip.mp4")
            .to_string_lossy(),
        true,
    );
    let own_thumb = demo_file_json(76, &demo_thumb_png_path(), true);
    let received_a = format!(
        r#"{{"@type":"updateNewMessage","message":{{"id":801,"chat_id":11,"is_outgoing":false,"date":1790632320,"media_album_id":"77001","content":{{"@type":"messagePhoto","photo":{{"@type":"photo","has_stickers":false,"sizes":[{{"@type":"photoSize","type":"m","photo":{wide},"width":640,"height":200,"progressive_sizes":[]}}]}},"caption":{{"@type":"formattedText","text":"","entities":[]}},"has_spoiler":false,"is_secret":false}}}}}}"#
    );
    let received_b = format!(
        r#"{{"@type":"updateNewMessage","message":{{"id":802,"chat_id":11,"is_outgoing":false,"date":1790632320,"media_album_id":"77001","content":{{"@type":"messagePhoto","photo":{{"@type":"photo","has_stickers":false,"sizes":[{{"@type":"photoSize","type":"m","photo":{left},"width":200,"height":200,"progressive_sizes":[]}}]}},"caption":{{"@type":"formattedText","text":"","entities":[]}},"has_spoiler":false,"is_secret":false}}}}}}"#
    );
    let received_c = format!(
        r#"{{"@type":"updateNewMessage","message":{{"id":803,"chat_id":11,"is_outgoing":false,"date":1790632320,"media_album_id":"77001","content":{{"@type":"messagePhoto","photo":{{"@type":"photo","has_stickers":false,"sizes":[{{"@type":"photoSize","type":"m","photo":{right},"width":200,"height":220,"progressive_sizes":[]}}]}},"caption":{{"@type":"formattedText","text":"From Ada","entities":[]}},"has_spoiler":false,"is_secret":false}}}}}}"#
    );
    let sent_photo = format!(
        r#"{{"@type":"updateNewMessage","message":{{"id":811,"chat_id":11,"is_outgoing":true,"date":1790632440,"media_album_id":"77002","content":{{"@type":"messagePhoto","photo":{{"@type":"photo","has_stickers":false,"sizes":[{{"@type":"photoSize","type":"m","photo":{own_photo},"width":240,"height":200,"progressive_sizes":[]}}]}},"caption":{{"@type":"formattedText","text":"","entities":[]}},"has_spoiler":false,"is_secret":false}}}}}}"#
    );
    let sent_video = format!(
        r#"{{"@type":"updateNewMessage","message":{{"id":812,"chat_id":11,"is_outgoing":true,"date":1790632440,"media_album_id":"77002","content":{{"@type":"messageVideo","video":{{"@type":"video","duration":1,"width":320,"height":180,"file_name":"demo-clip.mp4","mime_type":"video/mp4","has_stickers":false,"supports_streaming":true,"minithumbnail":null,"thumbnail":{{"@type":"thumbnail","format":{{"@type":"thumbnailFormatJpeg"}},"width":240,"height":140,"file":{own_thumb}}},"video":{own_clip}}},"alternative_videos":[],"storyboards":[],"cover":null,"start_timestamp":0,"caption":{{"@type":"formattedText","text":"Sent album","entities":[]}},"show_caption_above_media":false,"has_spoiler":false,"is_secret":false}}}}}}"#
    );
    let drop_seed = r#"{"@type":"updateDeleteMessages","chat_id":11,"message_ids":[101,102,103],"is_permanent":true,"from_cache":false}"#;
    for json in [
        received_a,
        received_b,
        received_c,
        sent_photo,
        sent_video,
        drop_seed.to_string(),
    ] {
        if let Some(owned) = copy_and_parse(&json, seq, &dyn_sink) {
            session.apply(owned);
        }
    }
}

/// Groups of four placeholder bubbles: enough for the tallest window, the
/// history clips the rest at its top.
const SKELETON_GROUPS: usize = 8;

/// kit Phase 9: loading placeholders for the message history — a few
/// alternating kit `Skeleton` bubbles while the first history batch is
/// in flight. `composer` is the height of the floating composer they stop
/// above; `wide` puts all of them in the left column, where a wide chat
/// has its messages.
pub(super) fn history_skeleton(composer: Pixels, wide: bool) -> impl IntoElement {
    let own = move || {
        div()
            .flex()
            .flex_none()
            .when(!wide, |row| row.justify_end())
    };
    let bubble = |w: f32, h: f32| {
        Skeleton::new()
            .flex_none()
            .w(px(w))
            .h(px(h))
            .rounded(px(16.))
    };
    div()
        .id("history-skeleton")
        .flex()
        .flex_col()
        // At the bottom, where the messages land.
        .size_full()
        .overflow_hidden()
        .justify_end()
        .gap_3()
        .p_4()
        .pb(composer + px(16.))
        .children((0..SKELETON_GROUPS).flat_map(|_| {
            [
                bubble(220., 52.).into_any_element(),
                own().child(bubble(180., 40.)).into_any_element(),
                bubble(260., 52.).secondary().into_any_element(),
                own()
                    .child(bubble(140., 36.).secondary())
                    .into_any_element(),
            ]
        }))
}

/// A sender avatar's click target (tdesktop `Element::fromLink`): opens
/// the sender's profile. Built beside the row, wrapped around the kit
/// avatar by [`AvatarLink::wrap`].
struct AvatarLink {
    id: u64,
    on_click: Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
}

impl AvatarLink {}

/// Link for a row's avatar; `None` for spacers (rows continuing a sender
/// run), outgoing rows and senders TDLib did not name.
fn avatar_link(
    sender_avatar: &Option<SenderAvatar>,
    message: &HistoryMessage,
    cx: &mut Context<QiroApp>,
) -> Option<AvatarLink> {
    if sender_avatar.as_ref()?.name.is_empty() {
        return None;
    }
    let sender = message.sender?;
    Some(AvatarLink {
        id: message.id.0 as u64,
        on_click: Box::new(cx.listener(move |this, _, window, cx| {
            this.open_avatar_profile(sender, window, cx);
        })),
    })
}

pub(super) fn album_history_row(
    album_id: i64,
    messages: &[&HistoryMessage],
    files: &qiro::state::FileMap,
    downloading: &qiro::state::DownloadIntents,
    media_roots: &[PathBuf],
    // kit Phase 4: per-row chrome (sender header / outbox receipt /
    // avatar) computed at row-build time so the virtualized row doesn't
    // carry the chat.
    sender: Option<SenderLabel>,
    sender_status: Option<AnyElement>,
    receipt: OutboxReceiptView,
    sender_avatar: Option<SenderAvatar>,
    // "via @bot", "Forwarded from" and the reply quote (`row_header`).
    header: Option<AnyElement>,
    // Settings → Appearance: font size + bubble/plain style.
    look: BubbleLook,
    session: Option<&Session>,
    // Revealed spoilers: tiles keep their cover until clicked.
    revealed: &crate::ui::message_text::revealed::Revealed,
    corner: CornerActions,
    select: &AlbumSelect,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let Some(first) = messages.first() else {
        return div().into_any_element();
    };
    let sizes: Vec<(i32, i32)> = messages
        .iter()
        .map(|message| qiro::album::album_pixel_size(&message.content))
        .collect();
    let layout = qiro::album::layout_media_group(
        &sizes,
        qiro::album::ALBUM_MAX_WIDTH,
        qiro::album::ALBUM_MIN_WIDTH,
        qiro::album::ALBUM_SPACING,
    );
    // A narrow history scales the mosaic down (`GroupedMedia::countCurrentSize`).
    // Under a header the mosaic sits inside the bubble's padding, and the
    // bubble keeps to `msgMaxWidth`.
    let room = bubble_width::BubbleRoom::new(look.history, sender_avatar.is_some(), look.plain);
    // Qiro: the mosaic runs to the bubble's edges under a header too.
    let media_max = match header {
        Some(_) if look.plain => room.media(false),
        _ => room.media(true),
    };
    let layout = qiro::album::scale_layout(&layout, media_max, qiro::album::ALBUM_SPACING);
    let (box_w, box_h) = qiro::album::layout_bounds(&layout);
    let mut mosaic = div()
        .id(("album", album_id as u64))
        .debug_selector(move || format!("album-mosaic-{album_id}"))
        .relative()
        .w(px(box_w as f32))
        .h(px(box_h as f32))
        .overflow_hidden();
    let album_has_caption = messages.iter().any(|message| match &message.content {
        MessageContent::Photo(photo) => !photo.caption.is_empty(),
        MessageContent::Video(video) => !video.caption.is_empty(),
        _ => false,
    });
    // The comments or replies bar of the album: on the first item that
    // has one (Telegram Desktop reads the group's first item).
    let reply_bar = messages
        .iter()
        .find_map(|message| row_reply_bar(message, session, media_roots, cx));
    // Without a caption, a header, a bar or a sender name the mosaic stands
    // on its own (`GroupedMedia::computeNeedBubble`; `qiro::media_bubble`).
    let bubbleless = !look.plain
        && !qiro::media_bubble::MediaSurroundings {
            caption: album_has_caption,
            header: header.is_some(),
            comments_bar: reply_bar.is_some(),
            sender_name: sender.is_some(),
            ..Default::default()
        }
        .needs_bubble();
    // Reactions sit under the mosaic, on the chat background when the
    // album has no bubble (`qiro::media_bubble`).
    let footer_meta = row_footer_meta(first, receipt, session, files, media_roots);
    let chip_row = album_reactions_owner(messages).and_then(|owner| {
        message_reactions_row(
            owner,
            if bubbleless {
                ChipPlace::Outside
            } else {
                ChipPlace::InBubble
            },
            session,
            files,
            media_roots,
            cx,
        )
    });
    let corner_base = if bubbleless {
        MediaCorners::bare(
            cx,
            qiro::chat_wide::has_right_layout(first.is_outgoing, look.wide),
            look.joined_above,
        )
    } else {
        MediaCorners::in_bubble(
            look.plain,
            true,
            sender.is_none() && header.is_none(),
            !album_has_caption && chip_row.is_none(),
        )
        .joined(
            qiro::chat_wide::has_right_layout(first.is_outgoing, look.wide),
            look.joined_above,
            look.joined_below,
        )
    };
    for (index, message) in messages.iter().enumerate() {
        let Some(part) = layout.get(index) else {
            continue;
        };
        let tile = album_tile(
            message,
            part,
            (box_w, box_h),
            corner_base,
            files,
            downloading,
            media_roots,
            0,
            super::forward_drag_source::drag_for_media(session, message),
            super::spoiler_fx::media_cover(
                &message.content,
                super::spoiler_fx::media_key(message.chat_id, message.id),
                revealed,
            ),
            Some(select.tile(message.id)),
            cx,
        );
        mosaic = mosaic.child(tile);
    }
    let caption = messages.iter().rev().find_map(|message| {
        let (text, entities) = match &message.content {
            MessageContent::Photo(photo) => (&photo.caption, &photo.caption_entities),
            MessageContent::Video(video) => (&video.caption, &video.caption_entities),
            _ => return None,
        };
        if text.is_empty() {
            None
        } else {
            Some((message.chat_id, message.id, text.clone(), entities.clone()))
        }
    });
    // Media-led like single photos: the mosaic sits on a thin inset and,
    // without a caption, the time rides on the picture.
    let has_caption = caption.is_some();
    let avatar_link = avatar_link(&sender_avatar, first, cx);
    let (sender_click, sender_after) =
        sender_links(first, sender.as_ref(), first.is_outgoing && !look.plain, cx);
    let mut chrome = message_chrome(sender, receipt, sender_avatar, first.date, first.send);
    if let Some(link) = avatar_link
        && let Some(avatar) = chrome.avatar.take()
    {
        chrome.avatar = Some(link.wrap(avatar));
    }
    chrome.sender_status = sender_status;
    chrome.sender_click = sender_click;
    chrome.sender_after = sender_after;
    chrome.footer_overlay = !has_caption && chip_row.is_none() && reply_bar.is_none();
    // Over the comments bar the time stays on the pictures too.
    let time_over_bar = !has_caption && chip_row.is_none() && reply_bar.is_some();
    let footer_meta = footer_meta.on_picture(chrome.footer_overlay || bubbleless || time_over_bar);
    chrome.footer = message_footer_meta(&footer_meta);
    // The time ends the caption's last line, as under a single photo.
    chrome.footer_inline = has_caption && chip_row.is_none() && reply_bar.is_none();
    let caption_reserve = (chrome.footer_inline && chrome.footer.is_some())
        .then(|| footer_meta.reserve(footer_reserve(first.is_outgoing)));
    chrome.media_led = true;
    chrome.bubbleless = bubbleless;
    chrome.ends_bare = bubbleless && chip_row.is_some();
    chrome.media_width = Some(px(box_w as f32));
    // Bubble-less, the time stays on the picture with reactions under it;
    // in a bubble it moves to the reactions' line.
    let pill = (time_over_bar || (bubbleless && chip_row.is_some()))
        .then(|| message_footer_meta(&footer_meta))
        .flatten()
        .map(|footer| {
            let meta = footer_meta.mirrored();
            crate::ui::synthetic::media_footer_pill(
                footer,
                Some(std::rc::Rc::new(move || message_footer_meta(&meta))),
            )
        });
    if time_over_bar || (chip_row.is_some() && bubbleless) {
        chrome.footer = None;
    }
    let mosaic = div()
        .relative()
        .group(crate::ui::synthetic::MEDIA_TIME_GROUP)
        .child(mosaic)
        .children(pill);
    chrome.bottom_bar = reply_bar;
    chrome.actions = corner_with_share(corner, first, session)
        .0
        .mount(|| message_corner_actions(first.chat_id, first.id, first, session, cx));
    let emoji: HashMap<i64, ImageSource> = HashMap::new();
    let layered: HashMap<i64, super::sticker_player::StickerView> = HashMap::new();
    let extra = div()
        .id(("album-extra", album_id as u64))
        .flex()
        .flex_col()
        .gap_1()
        .child(mosaic)
        .when_some(caption, |this, (chat_id, message_id, text, entities)| {
            // Same paragraph path as a single photo. A plain string is
            // GPUI's left-to-right layout, so a Hebrew caption reads
            // backwards.
            this.child(
                div()
                    .w(px(box_w as f32))
                    .px_3()
                    .py_1()
                    .child(rich_text_reserving(
                        &text,
                        &entities,
                        (chat_id.0, message_id.0 as u64),
                        true,
                        revealed,
                        look.font,
                        &emoji,
                        &layered,
                        caption_reserve,
                        cx,
                    )),
            )
        })
        .when_some(chip_row, |this, chips| {
            this.child(chips.when(!bubbleless, reaction_chip_row::under_media))
        })
        .into_any_element();
    session_bubble_quoted(
        first.chat_id,
        album_id as u64,
        chrome,
        String::new(),
        first.is_outgoing,
        Some(extra),
        header,
        // Settings → Appearance: font size + bubble/plain style.
        look,
    )
}

/// A round button shown beside a bubble on hover. It is built and turned
/// into an element here, so the row that holds it never keeps a `Button`
/// (7 KB per builder step in a debug build) in its own frame
/// (docs/decisions/main-thread-stack.md).
fn corner_button(
    id: String,
    icon: gpui_kit::assets::IconName,
    label: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    Button::new(id)
        .icon(icon)
        .xsmall()
        .rounded_full()
        .custom(
            ButtonCustomVariant::new(cx)
                .color(cx.theme().background.opacity(0.85))
                .foreground(cx.theme().foreground)
                .hover(cx.theme().background),
        )
        .tooltip(label)
        .accessibility_label(label)
        .on_click(on_click)
        .into_any_element()
}

/// The buttons beside a bubble, in a column as tall as it: the summary at
/// the top, the channel's share button at the foot (Telegram Desktop
/// `drawRightAction`), and the undrawn "…" ([`message_actions_button`]).
/// Reply, react and the rest are on right-click.
fn message_corner_actions(
    chat_id: ChatId,
    message_id: MessageId,
    message: &HistoryMessage,
    session: Option<&Session>,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let more = message_actions_button(chat_id, message_id, cx);
    let fast_share = fast_share::facts(message, session).and_then(qiro::corner_buttons::fast_share);
    let summary = crate::ui::summary_ui::offers_summary(message, session);
    if fast_share.is_none() && !summary {
        return more;
    }
    let mut column = div().relative().flex().flex_col().gap_1();
    if summary {
        column = column.child(crate::ui::summary_ui::summary_button(
            chat_id, message_id, session, cx,
        ));
    }
    if let Some(what) = fast_share {
        column = column.child(div().flex_1()).child(fast_share::button(
            chat_id,
            message_id,
            message.pending(),
            what,
            cx,
        ));
    }
    column
        .child(div().absolute().top_0().left_0().child(more))
        .into_any_element()
}

/// Which corner buttons a row has: a channel's share button stands beside
/// the post at all times (Telegram Desktop `displayFastShare`), the others
/// only under the pointer.
fn corner_with_share(
    corner: CornerActions,
    message: &HistoryMessage,
    session: Option<&Session>,
) -> (CornerActions, bool) {
    let share = fast_share::facts(message, session)
        .and_then(qiro::corner_buttons::fast_share)
        .is_some();
    (if share { CornerActions::Shown } else { corner }, share)
}

/// The "…" button beside a bubble, which opens the message menu. It is laid
/// out for a reader of the accessibility tree and never drawn: with a pointer
/// the menu is on right-click.
fn message_actions_button(
    chat_id: ChatId,
    message_id: MessageId,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let button = corner_button(
        format!("message-actions-{}", message_id.0),
        gpui_kit::assets::IconName::Ellipsis,
        tr(keys::Q_MEDIA_MESSAGE_ACTIONS),
        cx.listener(move |this, event: &ClickEvent, window, cx| {
            this.open_message_menu(
                MessageMenuState {
                    chat_id,
                    message_id,
                    position: event.position(),
                },
                window,
                cx,
            );
        }),
        cx,
    );
    div().invisible().child(button).into_any_element()
}

/// A service message ("X joined", "pinned a message", timers, screenshots)
/// as a centered translucent pill, Telegram Desktop style
/// (`msgServicePadding`, semibold) and matching the day separators.
pub(super) fn service_pill(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    cx: &App,
) -> Stateful<Div> {
    div().id(id).flex().justify_center().py_1().child(
        div()
            .max_w_full()
            .px(px(qiro::bubble_layout::SERVICE_PADDING.left as f32))
            .pt(px(qiro::bubble_layout::SERVICE_PADDING.top as f32))
            .pb(px(qiro::bubble_layout::SERVICE_PADDING.bottom as f32))
            .rounded_xl()
            .bg(super::chat_palette::service_bg())
            .text_size(px(crate::ui::chat_palette::SERVICE_TEXT))
            .line_height(px(18.))
            .font_semibold()
            .text_center()
            .text_color(cx.theme().secondary_foreground)
            .child(text.into()),
    )
}

/// The downloaded map tile of a place, if TDLib has produced one.
pub(in crate::ui) fn map_tile_path(
    session: Option<&Session>,
    location: &qiro::telegram::envelope::GeoLocation,
    files: &qiro::state::FileMap,
    media_roots: &[PathBuf],
) -> Option<PathBuf> {
    let file_id = session?.media.map_thumbs.file_id(location)?;
    files
        .get(&file_id)
        .and_then(|file| file.usable_path())
        .and_then(|path| sandboxed_display_path(path, media_roots))
}

impl QiroApp {}

pub(in crate::ui) mod bubble_width;
#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "demo_chat_tests.rs"]
pub(in crate::ui) mod demo_chat;
mod reaction_chip_row;
mod round_row;
pub(in crate::ui) use round_row::round_button;
mod row_parts;
pub(in crate::ui) use row_parts::row_header;
use row_parts::{comments_info, row_footer_meta, row_reply_bar, sender_links};
mod row_hover;
pub(in crate::ui) use row_hover::{CornerActions, RowHover};
pub(in crate::ui) mod text_measure;
use reaction_chip_row::album_reactions_owner;
pub(in crate::ui) use reaction_chip_row::{ChipPlace, message_reactions_row};
mod album_tile;
pub(in crate::ui) use album_tile::{AlbumSelect, album_tile, plain_tile};
mod community_rows;
pub(in crate::ui) mod fast_share;
mod file_album;
mod file_album_demo;
pub(super) use file_album::{FileAlbum, file_album_history_row};
mod session_history_row;
mod wrap;
#[allow(unused_imports)]
pub use session_history_row::*;
mod custom_emoji_chip_glyph;
mod fact_check_block;
mod load_older_action;
pub(in crate::ui) mod new_bot_thread;
pub(in crate::ui) mod sharing_request;
pub(in crate::ui) mod suggested_post_block;
#[allow(unused_imports)]
pub use custom_emoji_chip_glyph::*;
