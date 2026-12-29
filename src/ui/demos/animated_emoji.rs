//! Screenshot demo: messages of only emoji drawn as stickers (injected, no
//! live Telegram). An incoming lone emoji (`messageAnimatedEmoji`, the demo
//! hand), the same emoji sent with a skin tone, messages of two and three
//! custom emoji, and a sent picture built of them. `QIRO_DEMO_EMOJI_TONE=<0-6>` picks the outgoing
//! one's `fitzpatrick_type` (4 by default).
#![deny(clippy::indexing_slicing)]

use crate::ui::app::QiroApp;
use crate::ui::demo::{demo_file_json, demo_media_allowlist};
use crate::ui::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::*;
use qiro::ids::FileId;
use qiro::telegram::client::copy_and_parse;
use qiro::telegram::envelope::{StickerFormat, StickerItem};
use std::sync::atomic::Ordering;

register_demos![
    DemoSpec::chats(
        "ready-animated-emoji",
        "screenshot demo — lone emoji and custom emoji drawn as stickers"
    )
    .setup(QiroApp::demo_animated_emoji)
    .timing(900, 3000),
    DemoSpec::chats(
        "ready-bare-run",
        "screenshot demo — messages without a bubble between ordinary ones"
    )
    .setup(QiroApp::demo_bare_run)
    .timing(900, 3000)
];

const CHAT: i64 = 11;
/// The first message id; files take ids from 7_300.
const FIRST_MESSAGE: i64 = 9_301;
const HAND_FILE: i32 = 7_301;
pub(super) const CUSTOM_FILE: i32 = 7_302;

/// A `sticker` for `file`, a custom emoji's when `custom_emoji_id` is set.
fn sticker_json(file: i32, path: &str, emoji: &str, custom_emoji_id: Option<i64>) -> String {
    let file_json = demo_file_json(file, path, true);
    let full_type = match custom_emoji_id {
        Some(id) => format!(
            r#"{{"@type":"stickerFullTypeCustomEmoji","custom_emoji_id":"{id}","needs_repainting":false}}"#
        ),
        None => r#"{"@type":"stickerFullTypeRegular","premium_animation":null}"#.to_string(),
    };
    format!(
        r#"{{"@type":"sticker","id":"{file}","set_id":"0","width":512,"height":512,"emoji":"{emoji}","format":{{"@type":"stickerFormatTgs"}},"full_type":{full_type},"thumbnail":null,"sticker":{file_json}}}"#
    )
}

/// `messageAnimatedEmoji` for the demo hand in skin tone `fitz`.
pub(super) fn hand_message_json(id: i64, outgoing: bool, emoji: &str, fitz: i32) -> String {
    let path = demo_media_allowlist().join("demo-emoji-fitz.tgs");
    let sticker = sticker_json(HAND_FILE, &path.to_string_lossy(), "👋", None);
    format!(
        r#"{{"@type":"updateNewMessage","message":{{"id":{id},"chat_id":{CHAT},"date":1760000000,"is_outgoing":{outgoing},"content":{{"@type":"messageAnimatedEmoji","emoji":"{emoji}","animated_emoji":{{"@type":"animatedEmoji","sticker":{sticker},"sticker_width":512,"sticker_height":512,"fitzpatrick_type":{fitz},"sound":null,"is_regular_emoji":true}}}}}}}}"#
    )
}

/// A text message of `rows` lines of custom emoji `ids`, each over "⭐".
fn custom_message_json(id: i64, ids: &[i64], rows: usize, outgoing: bool) -> String {
    let text = vec!["⭐".repeat(ids.len()); rows].join("\\n");
    let entities: Vec<String> = (0..rows)
        .flat_map(|row| {
            (row * (ids.len() + 1)..)
                .zip(ids)
                .collect::<Vec<(usize, &i64)>>()
        })
        .map(|(index, emoji)| {
            format!(
                r#"{{"@type":"textEntity","offset":{index},"length":1,"type":{{"@type":"textEntityTypeCustomEmoji","custom_emoji_id":"{emoji}"}}}}"#
            )
        })
        .collect();
    format!(
        r#"{{"@type":"updateNewMessage","message":{{"id":{id},"chat_id":{CHAT},"date":1760000000,"is_outgoing":{outgoing},"content":{{"@type":"messageText","text":{{"@type":"formattedText","text":"{text}","entities":[{}]}}}}}}}}"#,
        entities.join(",")
    )
}

/// The demo's custom emoji: one animated sticker under three ids.
pub(super) const CUSTOM_IDS: [i64; 3] = [8_801, 8_802, 8_803];

pub(super) fn custom_sticker(id: i64) -> StickerItem {
    StickerItem {
        custom_emoji_id: Some(id),
        id,
        set_id: 0,
        emoji: "⭐".into(),
        width: 512,
        height: 512,
        format: StickerFormat::Tgs,
        file_id: FileId(CUSTOM_FILE),
        thumb_file_id: None,
        thumb_width: 0,
        thumb_height: 0,
        needs_repainting: false,
        premium: None,
    }
}

impl QiroApp {
    /// Emoji, custom emoji, a sticker and a round video, each between two
    /// ordinary messages of the same sender. `QIRO_DEMO_RUN_OUT=1` sends them.
    fn demo_bare_run(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        self.demo_ui.seq.store(session.last_seq, Ordering::SeqCst);
        let sink: std::sync::Arc<dyn qiro::diagnostics::DiagnosticSink> = self.demo_ui.sink.clone();
        let outgoing = std::env::var("QIRO_DEMO_RUN_OUT").is_ok();
        let text = |text: &str| {
            format!(
                r#"{{"@type":"messageText","text":{{"@type":"formattedText","text":"{text}","entities":[]}}}}"#
            )
        };
        let sticker_path = demo_media_allowlist().join("demo-sticker-60.tgs");
        let sticker = sticker_json(CUSTOM_FILE, &sticker_path.to_string_lossy(), "⭐", None);
        let contents = [
            text("ID"),
            text("✅✅✅"),
            text("Готово"),
            format!(r#"{{"@type":"messageSticker","is_premium":false,"sticker":{sticker}}}"#),
            text("Проверил"),
            r#"{"@type":"messageVideoNote","video_note":{"@type":"videoNote","duration":8,"waveform":"","length":240,"minithumbnail":null,"thumbnail":null,"speech_recognition_result":null,"video":{"@type":"file","id":7303,"size":1,"expected_size":1,"local":{"@type":"localFile","path":"","can_be_downloaded":true},"remote":{"@type":"remoteFile","id":"","unique_id":""}}},"is_viewed":true,"is_secret":false}"#.to_string(),
            text("Ок"),
            text("😂"),
            text("👍👍"),
            text("Всё"),
        ];
        let mut updates: Vec<String> = (FIRST_MESSAGE..)
            .zip(&contents)
            .map(|(id, content)| {
                format!(
                    r#"{{"@type":"updateNewMessage","message":{{"id":{id},"chat_id":{CHAT},"date":1760000000,"is_outgoing":{outgoing},"content":{content}}}}}"#
                )
            })
            .collect();
        updates.extend([1, 3].map(|index| {
            let id = FIRST_MESSAGE + index;
            format!(
                r#"{{"@type":"updateMessageInteractionInfo","chat_id":{CHAT},"message_id":{id},"interaction_info":{{"@type":"messageInteractionInfo","view_count":0,"forward_count":0,"reply_info":null,"reactions":{{"@type":"messageReactions","reactions":[{{"@type":"messageReaction","type":{{"@type":"reactionTypeEmoji","emoji":"❤"}},"total_count":1,"is_chosen":false,"recent_sender_ids":[]}}],"are_tags":false,"paid_reactors":[],"can_get_added_reactions":false}}}}}}"#
            )
        }));
        for json in updates {
            if let Some(owned) = copy_and_parse(&json, &self.demo_ui.seq, &sink) {
                session.apply(owned);
            }
        }
        if let Some(history) = session.histories.get_mut(&CHAT) {
            history.messages.retain(|id, _| *id >= FIRST_MESSAGE);
        }
        cx.notify();
    }

    fn demo_animated_emoji(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        self.demo_ui.seq.store(session.last_seq, Ordering::SeqCst);
        let sink: std::sync::Arc<dyn qiro::diagnostics::DiagnosticSink> = self.demo_ui.sink.clone();
        let tone = std::env::var("QIRO_DEMO_EMOJI_TONE")
            .ok()
            .and_then(|tone| tone.parse::<i32>().ok())
            .unwrap_or(4);
        let custom_path = demo_media_allowlist().join("demo-sticker-60.tgs");
        let [a, b, c] = CUSTOM_IDS;
        let updates = [
            format!(
                r#"{{"@type":"updateFile","file":{}}}"#,
                demo_file_json(CUSTOM_FILE, &custom_path.to_string_lossy(), true)
            ),
            hand_message_json(FIRST_MESSAGE, false, "👋", 0),
            hand_message_json(FIRST_MESSAGE + 1, true, "👋🏽", tone),
            custom_message_json(FIRST_MESSAGE + 2, &[a, b], 1, false),
            custom_message_json(FIRST_MESSAGE + 3, &[a, b, c], 1, false),
            custom_message_json(FIRST_MESSAGE + 4, &[a, b, c, a, b, c, a], 5, true),
        ];
        for json in updates {
            if let Some(owned) = copy_and_parse(&json, &self.demo_ui.seq, &sink) {
                session.apply(owned);
            }
        }
        session.stickers.emoji.custom_emoji_stickers.update(|list| {
            list.extend(CUSTOM_IDS.map(custom_sticker));
        });
        if let Some(history) = session.histories.get_mut(&CHAT) {
            history
                .messages
                .retain(|id, _| (FIRST_MESSAGE..FIRST_MESSAGE + 5).contains(id));
        }
        cx.notify();
    }
}
