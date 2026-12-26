//! Screenshot demo: a bot's messages with everything the Bot API gives them
//! (injected, no live Telegram). A text with custom emoji and a mention over
//! coloured buttons of different label lengths, then a rich message with a
//! heading, a list, a quote, a table, pictures, an audio track and buttons of
//! its own.
#![deny(clippy::indexing_slicing)]

use crate::ui::app::QiroApp;
use crate::ui::demo::{demo_file_json, demo_media_allowlist};
use crate::ui::demos::animated_emoji::{CUSTOM_FILE, CUSTOM_IDS, custom_sticker};
use crate::ui::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::telegram::client::copy_and_parse;
use serde_json::{Value, json};
use std::sync::atomic::Ordering;

const CHAT: i64 = 21;

register_demos![
    DemoSpec::chats(
        "ready-rich-message",
        "screenshot demo — a bot's rich message with buttons (injected)"
    )
    .setup(QiroApp::demo_rich_message)
    .timing(900, 3000)
];

fn plain(text: &str) -> Value {
    json!({"@type": "richTextPlain", "text": text})
}

fn styled(kind: &str, text: &str) -> Value {
    json!({"@type": kind, "text": plain(text)})
}

fn emoji() -> Value {
    let id = CUSTOM_IDS.first().copied().unwrap_or_default();
    json!({"@type": "richTextCustomEmoji", "custom_emoji_id": id.to_string(), "alternative_text": "⭐"})
}

fn texts(parts: Vec<Value>) -> Value {
    json!({"@type": "richTexts", "texts": parts})
}

fn paragraph(text: Value) -> Value {
    json!({"@type": "pageBlockParagraph", "text": text})
}

fn caption(text: &str) -> Value {
    json!({"@type": "pageBlockCaption", "text": plain(text), "credit": null})
}

fn button(text: &str, style: &str, kind: Value) -> Value {
    json!({"@type": "inlineButton", "text": plain(text), "style": {"@type": style}, "type": kind})
}

fn callback() -> Value {
    json!({"@type": "inlineKeyboardButtonTypeCallback", "data": "eA=="})
}

fn link() -> Value {
    json!({"@type": "inlineKeyboardButtonTypeUrl", "url": "https://example.com/"})
}

fn cell(text: &str, header: bool, align: &str) -> Value {
    json!({
        "@type": "pageBlockTableCell", "text": plain(text), "is_header": header,
        "colspan": 1, "rowspan": 1,
        "align": {"@type": format!("pageBlockHorizontalAlignment{align}")},
        "valign": {"@type": "pageBlockVerticalAlignmentMiddle"},
    })
}

fn row(name: &str, price: &str, header: bool) -> Value {
    json!([cell(name, header, "Left"), cell(price, header, "Right")])
}

fn item(text: &str, checkbox: bool, checked: bool) -> Value {
    json!({
        "@type": "pageBlockListItem", "label": "•", "blocks": [paragraph(plain(text))],
        "has_checkbox": checkbox, "is_checked": checked, "value": 0, "type": "",
    })
}

fn file(id: i32, name: &str) -> Value {
    let path = demo_media_allowlist().join(name);
    serde_json::from_str(&demo_file_json(id, &path.to_string_lossy(), true)).unwrap_or_default()
}

fn photo(id: i32, name: &str, spoiler: bool) -> Value {
    json!({
        "@type": "pageBlockPhoto", "caption": caption(""), "url": "", "has_spoiler": spoiler,
        "photo": {"@type": "photo", "has_stickers": false, "sizes": [{
            "@type": "photoSize", "type": "x", "photo": file(id, name),
            "width": 1100, "height": 739, "progressive_sizes": [],
        }]},
    })
}

fn blocks() -> Value {
    json!([
        {"@type": "pageBlockSectionHeading", "text": plain("Order 1042"), "size": 1},
        paragraph(texts(vec![
            emoji(), plain(" Paid by "),
            json!({"@type": "richTextMention", "text": plain("@demo_pay"), "username": "demo_pay"}),
            plain(", "), styled("richTextBold", "thank you"), plain("! Track: "),
            styled("richTextFixed", "QX-77-1042"),
        ])),
        {"@type": "pageBlockTable", "caption": plain("Your order"), "is_bordered": true,
         "is_striped": true, "is_compact": false, "cells": [
            row("Item", "Price", true), row("Coffee beans, 1 kg", "$18.00", false),
            row("Paper filters", "$4.50", false), row("Total", "$22.50", false)]},
        {"@type": "pageBlockList", "items": [
            item("Packed", true, true), item("Handed to the courier", true, false)]},
        {"@type": "pageBlockBlockQuote", "credit": plain("Demo Shop"),
         "blocks": [paragraph(plain("Roasted this morning, best within a month."))]},
        {"@type": "pageBlockCollage", "caption": caption("Our roastery"), "blocks": [
            photo(9501, "showcase/p1.jpg", false), photo(9502, "showcase/p2.jpg", false),
            photo(9503, "showcase/p3.jpg", true)]},
        {"@type": "pageBlockDetails", "header": plain("Delivery terms"), "is_open": false,
         "blocks": [paragraph(plain("Two working days."))]},
        {"@type": "pageBlockAudio", "caption": caption(""), "audio": {
            "@type": "audio", "duration": 95, "title": "Morning roast", "performer": "Demo Shop",
            "file_name": "roast.mp3", "mime_type": "audio/mpeg", "album_cover_minithumbnail": null,
            "album_cover_thumbnail": null, "external_album_covers": [],
            "audio": file(9504, "demo-voice.ogg")}},
        {"@type": "pageBlockDivider"},
        {"@type": "pageBlockButtonRow",
         "align": {"@type": "pageBlockHorizontalAlignmentCenter"}, "buttons": [
            button("Track", "buttonStylePrimary", link()),
            button("Cancel order", "buttonStyleDanger", callback())]},
        {"@type": "pageBlockFooter", "footer": plain("Demo Shop, support around the clock")},
    ])
}

/// Text with custom emoji and a mention over rows of coloured buttons.
fn keyboard_message(id: i64) -> Value {
    let key = |text: &str, style: &str, kind: Value| {
        json!({"@type": "inlineKeyboardButton", "text": text, "icon_custom_emoji_id": "0",
               "style": {"@type": style}, "type": kind})
    };
    let emoji_id = CUSTOM_IDS.first().copied().unwrap_or_default().to_string();
    json!({"@type": "updateNewMessage", "message": {
        "id": id, "chat_id": CHAT, "date": 1_760_000_000, "is_outgoing": false,
        "reply_markup": {"@type": "replyMarkupInlineKeyboard", "rows": [
            [key("Open One Shop", "buttonStyleSuccess", json!({"@type": "inlineKeyboardButtonTypeWebApp", "url": "https://example.com/app"}))],
            [key("OK", "buttonStylePrimary", callback()), key("Remind me tomorrow", "buttonStyleDefault", callback())],
            [key("Channel", "buttonStyleDefault", link()), key("Delete", "buttonStyleDanger", callback())],
        ]},
        "content": {"@type": "messageText", "text": {"@type": "formattedText",
            "text": "⭐ Welcome! Help: @demo_pay_help", "entities": [
                {"@type": "textEntity", "offset": 0, "length": 1,
                 "type": {"@type": "textEntityTypeCustomEmoji", "custom_emoji_id": emoji_id}},
                {"@type": "textEntity", "offset": 17, "length": 14,
                 "type": {"@type": "textEntityTypeMention"}},
        ]}},
    }})
}

impl QiroApp {
    fn demo_rich_message(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        self.demo_ui.seq.store(session.last_seq, Ordering::SeqCst);
        crate::ui::bots::apply_ready_bot_chat(session, &self.demo_ui.sink, &self.demo_ui.seq);
        let sink: std::sync::Arc<dyn qiro::diagnostics::DiagnosticSink> = self.demo_ui.sink.clone();
        let rich = json!({"@type": "updateNewMessage", "message": {
            "id": 401, "chat_id": CHAT, "date": 1_760_000_000, "is_outgoing": false,
            "content": {"@type": "messageRichMessage", "message": {
                "@type": "richMessage", "blocks": blocks(), "is_rtl": false, "is_full": true}},
        }});
        // The buttons alone fit one screen; the long message comes on request.
        let mut updates =
            vec![json!({"@type": "updateFile", "file": file(CUSTOM_FILE, "demo-sticker-60.tgs")})];
        if std::env::var_os("QIRO_DEMO_KEYBOARD").is_none() {
            updates.push(rich);
        }
        updates.push(keyboard_message(402));
        for update in updates {
            if let Some(owned) = copy_and_parse(&update.to_string(), &self.demo_ui.seq, &sink) {
                session.apply(owned);
            }
        }
        session.stickers.emoji.custom_emoji_stickers.update(|list| {
            list.extend(CUSTOM_IDS.map(custom_sticker));
        });
        session.open_chat(ChatId(CHAT));
    }
}
