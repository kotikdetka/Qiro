//! Demo-only messages for the text and link preview screenshots.

use super::*;
use crate::ui::demo::{demo_file_json, demo_thumb_png_path};
use qiro::diagnostics::{DiagnosticSink, MemorySink};
use qiro::telegram::client::copy_and_parse;
use qiro::text::utf8_to_utf16_offset;
use std::sync::atomic::AtomicU64;

pub(in crate::ui) fn apply_ready_link_preview(
    session: &mut Session,
    sink: &Arc<MemorySink>,
    seq: &AtomicU64,
) {
    let dyn_sink: Arc<dyn DiagnosticSink> = sink.clone();
    let thumb = demo_file_json(41, &demo_thumb_png_path(), true);
    // Long enough to wrap, so hovering it shows the underline on each row.
    let url = "https://example.com/stories/2026/10/a-short-story-about-links-that-wrap/";
    let body = format!("see {url}");
    let url_at = body.find("https").unwrap_or(0);
    let url_len = url.len();
    let text_json = serde_json::to_string(&body).unwrap_or_default();
    let json = format!(
        r#"{{"@type":"updateMessageContent","chat_id":11,"message_id":101,"new_content":{{"@type":"messageText","text":{{"@type":"formattedText","text":{text_json},"entities":[{{"@type":"textEntity","offset":{url_at},"length":{url_len},"type":{{"@type":"textEntityTypeUrl"}}}}]}},"link_preview":{{"@type":"linkPreview","url":"https://example.com/story","display_url":"example.com","site_name":"Example","title":"A short story","description":{{"@type":"formattedText","text":"Telegram-style link preview for a private chat.","entities":[]}},"author":"","type":{{"@type":"linkPreviewTypeArticle","photo":{{"@type":"photo","has_stickers":false,"minithumbnail":null,"sizes":[{{"@type":"photoSize","type":"m","photo":{thumb},"width":90,"height":90,"progressive_sizes":[]}}]}}}},"has_large_media":true,"show_large_media":false,"show_media_above_description":false,"skip_confirmation":true,"show_above_text":false,"instant_view_version":0}},"link_preview_options":null}}}}"#
    );
    if let Some(owned) = copy_and_parse(&json, seq, &dyn_sink) {
        session.apply(owned);
    }
}

/// `ReadyTextEntities` fixture (Phase 4.1): open a dedicated "Demo entities"
/// chat (id 14) holding a `messageText` with mixed entities
/// (bold/italic/underline/strikethrough/spoiler/code/preCode with a `rust`
/// language, incl. a nested bold-inside-italic run) plus a `messagePhoto`
/// whose caption carries bold + link entities — all through the normal
/// reducer, no live Telegram. Offsets are computed in UTF-16 code units via
/// the same helper the parser uses.
pub(in crate::ui) fn apply_ready_text_entities(
    session: &mut Session,
    sink: &Arc<MemorySink>,
    seq: &AtomicU64,
) {
    let dyn_sink: Arc<dyn DiagnosticSink> = sink.clone();
    let thumb = demo_file_json(51, &demo_thumb_png_path(), true);
    // A dedicated chat keeps the screenshot focused: just the two fixture
    // messages, both visible without scrolling.
    let chat_id = 14;
    let chat_json = format!(
        r#"{{"@type":"updateNewChat","chat":{{"id":{chat_id},"title":"Demo entities","type":{{"@type":"chatTypePrivate","user_id":{chat_id}}},"unread_count":0}}}}"#
    );
    let position_json = format!(
        r#"{{"@type":"updateChatPosition","chat_id":{chat_id},"position":{{"@type":"chatPosition","list":{{"@type":"chatListMain"}},"order":"50","is_pinned":false}}}}"#
    );
    for json in [chat_json, position_json] {
        if let Some(owned) = copy_and_parse(&json, seq, &dyn_sink) {
            session.apply(owned);
        }
    }
    session.open_chat(ChatId(chat_id));

    let body = "Bold italic bolditalic underline strike secret code https://example.com\nfn demo() {\n  42\n}";
    let span = |text: &str, needle: &str| -> (i32, i32) {
        let start = text.find(needle).unwrap_or(0);
        let utf16_start = utf8_to_utf16_offset(text, start).unwrap_or(0);
        let utf16_end = utf8_to_utf16_offset(text, start + needle.len()).unwrap_or(0);
        (utf16_start, utf16_end - utf16_start)
    };
    let ent = |text: &str, needle: &str, type_json: &str| -> String {
        let (offset, length) = span(text, needle);
        format!(
            r#"{{"@type":"textEntity","offset":{offset},"length":{length},"type":{type_json}}}"#
        )
    };
    let bold = r#"{"@type":"textEntityTypeBold"}"#;
    let entities = [
        ent(body, tr(keys::Q_MISC_BOLD), bold),
        ent(body, "italic", r#"{"@type":"textEntityTypeItalic"}"#),
        // Nested: bold inside italic renders bold italic.
        ent(body, "bolditalic", bold),
        ent(body, "bolditalic", r#"{"@type":"textEntityTypeItalic"}"#),
        ent(body, "underline", r#"{"@type":"textEntityTypeUnderline"}"#),
        ent(body, "strike", r#"{"@type":"textEntityTypeStrikethrough"}"#),
        ent(body, "secret", r#"{"@type":"textEntityTypeSpoiler"}"#),
        ent(body, "code", r#"{"@type":"textEntityTypeCode"}"#),
        ent(
            body,
            "https://example.com",
            r#"{"@type":"textEntityTypeUrl"}"#,
        ),
        ent(
            body,
            "fn demo() {\n  42\n}",
            r#"{"@type":"textEntityTypePreCode","language":"rust"}"#,
        ),
    ]
    .join(",");
    let text_json = serde_json::to_string(body).unwrap_or_default();
    let text_message = format!(
        r#"{{"@type":"updateNewMessage","message":{{"id":104,"chat_id":14,"is_outgoing":false,"content":{{"@type":"messageText","text":{{"@type":"formattedText","text":{text_json},"entities":[{entities}]}}}}}}}}"#
    );

    let caption = "A captioned photo: bold caption and a link https://example.com/pic";
    let caption_entities = [
        ent(caption, tr(keys::Q_MISC_BOLD_CAPTION), bold),
        ent(
            caption,
            "https://example.com/pic",
            r#"{"@type":"textEntityTypeUrl"}"#,
        ),
    ]
    .join(",");
    let caption_json = serde_json::to_string(caption).unwrap_or_default();
    let photo_message = format!(
        r#"{{"@type":"updateNewMessage","message":{{"id":105,"chat_id":14,"is_outgoing":false,"content":{{"@type":"messagePhoto","photo":{{"@type":"photo","has_stickers":false,"sizes":[{{"@type":"photoSize","type":"m","photo":{thumb},"width":240,"height":160,"progressive_sizes":[]}}]}},"caption":{{"@type":"formattedText","text":{caption_json},"entities":[{caption_entities}]}},"has_spoiler":false,"is_secret":false}}}}}}"#
    );

    // Every interactive entity: mention, mention-name, hashtag, cashtag,
    // command, email, phone, card, media timestamp, a hidden text link, a
    // look-alike domain, a bare domain, a date, and an RTL line with a
    // mention.
    let links = "Ping @durov and Ann #news $TON /start\nwrite hello@example.com or call +1 555 010 0199\ncard 4111 1111 1111 1111, jump to 1:30\nread the docs or visit https://\u{430}pple.com/login or example.com/path\nשלום @durov מה נשמע";
    let link_entities = [
        ent(links, "@durov", r#"{"@type":"textEntityTypeMention"}"#),
        ent(
            links,
            tr(keys::Q_MISC_ANN),
            r#"{"@type":"textEntityTypeMentionName","user_id":14}"#,
        ),
        ent(links, "#news", r#"{"@type":"textEntityTypeHashtag"}"#),
        ent(
            links,
            tr(keys::Q_MISC_TON),
            r#"{"@type":"textEntityTypeCashtag"}"#,
        ),
        ent(links, "/start", r#"{"@type":"textEntityTypeBotCommand"}"#),
        ent(
            links,
            tr(keys::Q_MISC_HELLO_EXAMPLE_COM),
            r#"{"@type":"textEntityTypeEmailAddress"}"#,
        ),
        ent(
            links,
            "+1 555 010 0199",
            r#"{"@type":"textEntityTypePhoneNumber"}"#,
        ),
        ent(
            links,
            "4111 1111 1111 1111",
            r#"{"@type":"textEntityTypeBankCardNumber"}"#,
        ),
        ent(
            links,
            "1:30",
            r#"{"@type":"textEntityTypeMediaTimestamp","media_timestamp":90}"#,
        ),
        ent(
            links,
            tr(keys::Q_MISC_THE_DOCS),
            r#"{"@type":"textEntityTypeTextUrl","url":"https://docs.example.org/guide"}"#,
        ),
        ent(
            links,
            "https://\u{430}pple.com/login",
            r#"{"@type":"textEntityTypeUrl"}"#,
        ),
        ent(
            links,
            "example.com/path",
            r#"{"@type":"textEntityTypeUrl"}"#,
        ),
    ]
    .join(",");
    let links_json = serde_json::to_string(links).unwrap_or_default();
    let links_message = format!(
        r#"{{"@type":"updateNewMessage","message":{{"id":106,"chat_id":14,"is_outgoing":false,"content":{{"@type":"messageText","text":{{"@type":"formattedText","text":{links_json},"entities":[{link_entities}]}}}}}}}}"#
    );

    // The same text in an own bubble, where grey and blue do not read.
    let own_message = text_message
        .replace(r#""id":104"#, r#""id":107"#)
        .replace(r#""is_outgoing":false"#, r#""is_outgoing":true"#);
    for json in [text_message, photo_message, links_message, own_message] {
        if let Some(owned) = copy_and_parse(&json, seq, &dyn_sink) {
            session.apply(owned);
        }
    }
}
