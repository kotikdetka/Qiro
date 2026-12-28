//! Screenshot demo of the marks at the end of a chat row (unread reaction,
//! mention, counter) after previews that do not fit: an emoji in the middle,
//! bold text, a long sender's name; the first row is the open one, and the
//! forward bar in it holds a message of several lines. The last row is a
//! pinned bot with an "Open" button, and a folder's name holds a custom emoji.

use crate::ui::app::QiroApp;
use crate::ui::demo::{demo_file_json, demo_thumb_png_path};
use crate::ui::forward_stage::{BarOptions, ForwardStage};
use crate::ui::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::*;
use qiro::composer::ForwardDraft;
use qiro::diagnostics::DiagnosticSink;
use qiro::ids::ChatId;
use qiro::telegram::client::copy_and_parse;
use qiro::telegram::envelope::{StickerFormat, StickerItem};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

register_demos![
    DemoSpec::chats(
        "ready-row-marks",
        "screenshot demo — chat list: reaction, mention and unread marks after long previews"
    )
    .setup(QiroApp::demo_row_marks),
];

const LONG_NAME: &str = "Iris | Moonlight Dylan and the whole orchestra of friends";
const EMOJI_TEXT: &str = "The weekend plan is a long hike in the mountains \u{26f0}\u{fe0f} then pizza \u{1f355} and a movie";
const BOLD_TEXT: &str = "Release notes for everyone who waited so long are finally out today";

const LINES_TEXT: &str =
    "The bot is online \u{1f680}\n\nCommands:\n\u{1f4b3} /pay\n\u{1f4ca} /stats";
const FOLDER_EMOJI: i64 = 9_460;

/// A pinned bot with a main mini app.
fn updates_of_bot() -> Vec<Value> {
    vec![
        json!({"@type": "updateUser", "user": {"id": 946, "first_name": "OnePay | Bot",
            "type": {"@type": "userTypeBot", "has_main_web_app": true}}}),
        json!({"@type": "updateNewChat", "chat": {"id": 946, "title": "OnePay | Bot",
            "type": {"@type": "chatTypePrivate", "user_id": 946}, "unread_count": 0}}),
        json!({"@type": "updateChatPosition", "chat_id": 946, "position": {
            "@type": "chatPosition", "list": {"@type": "chatListMain"},
            "order": "9000000000000000001", "is_pinned": true}}),
    ]
}

fn folder_updates() -> Value {
    let folder = |id: i32, name: &str, entities: Value| {
        json!({"@type": "chatFolderInfo", "id": id, "color_id": -1, "name": {
            "@type": "chatFolderName", "animate_custom_emoji": true,
            "text": {"@type": "formattedText", "text": name, "entities": entities}}})
    };
    let emoji = json!([{"@type": "textEntity", "offset": 5, "length": 1, "type": {
        "@type": "textEntityTypeCustomEmoji", "custom_emoji_id": FOLDER_EMOJI.to_string()}}]);
    json!({"@type": "updateChatFolders", "main_chat_list_position": 0, "chat_folders": [
        folder(5, "Work \u{2b50}", emoji), folder(6, "Family", json!([]))]})
}

impl QiroApp {
    fn demo_row_marks(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        let seq = AtomicU64::new(session.last_seq);
        let sink: Arc<dyn DiagnosticSink> = self.demo_ui.sink.clone();
        let mut updates = vec![json!({"@type": "updateUser", "user": {
            "id": 940, "first_name": LONG_NAME, "type": {"@type": "userTypeRegular"}
        }})];
        let bold = json!([{"@type": "textEntity", "offset": 0, "length": 26,
            "type": {"@type": "textEntityTypeBold"}}]);
        // (chat, title, text, entities, unread, mentions, reactions)
        let rows: [(i64, &str, &str, Value, i32, i32, i32); 5] = [
            (941, "OnePay | Chat", "Hello there", json!([]), 1_240, 1, 1),
            (
                942,
                "Emoji in the middle",
                EMOJI_TEXT,
                json!([]),
                1_240,
                1,
                1,
            ),
            (943, "Bold start", BOLD_TEXT, bold, 12, 0, 1),
            (944, "Mention only", EMOJI_TEXT, json!([]), 1, 1, 0),
            (945, "Short", "Fine \u{1f44d}", json!([]), 0, 0, 1),
        ];
        for (index, (id, title, text, entities, unread, mentions, reactions)) in
            rows.into_iter().enumerate()
        {
            let sender = if id == 941 { 940 } else { 81 };
            updates.extend([
                json!({"@type": "updateNewChat", "chat": {
                    "id": id, "title": title,
                    "type": {"@type": "chatTypeBasicGroup", "basic_group_id": id},
                    "unread_count": unread, "unread_mention_count": mentions,
                    "unread_reaction_count": reactions,
                    "last_read_inbox_message_id": 0, "last_read_outbox_message_id": 0
                }}),
                json!({"@type": "updateChatLastMessage", "chat_id": id, "positions": [],
                    "last_message": {"id": 10, "chat_id": id, "date": 1_790_640_000,
                        "is_outgoing": false,
                        "sender_id": {"@type": "messageSenderUser", "user_id": sender},
                        "content": {"@type": "messageText", "text": {
                            "@type": "formattedText", "text": text, "entities": entities}}}}),
                json!({"@type": "updateChatPosition", "chat_id": id, "position": {
                    "@type": "chatPosition", "list": {"@type": "chatListMain"},
                    "order": (9_000_000_000_000_000_009 - index as i64).to_string(),
                    "is_pinned": false}}),
                json!({"@type": "updateChatUnreadMentionCount", "chat_id": id,
                    "unread_mention_count": mentions}),
                json!({"@type": "updateChatUnreadReactionCount", "chat_id": id,
                    "unread_reaction_count": reactions}),
            ]);
        }
        let mut bot = updates_of_bot();
        updates.append(&mut bot);
        updates.push(folder_updates());
        updates.push(json!({"@type": "updateNewMessage", "message": {
            "id": 101, "chat_id": 946, "date": 1_790_640_000, "is_outgoing": false,
            "sender_id": {"@type": "messageSenderUser", "user_id": 946},
            "content": {"@type": "messageText", "text": {
                "@type": "formattedText", "text": LINES_TEXT, "entities": []}}}}));
        let picture = demo_file_json(946, &demo_thumb_png_path(), true);
        updates.extend(serde_json::from_str::<Value>(&picture));
        for update in updates {
            if let Some(owned) = copy_and_parse(&update.to_string(), &seq, &sink) {
                session.apply(owned);
            }
        }
        self.demo_ui
            .seq
            .store(seq.load(Ordering::SeqCst), Ordering::SeqCst);
        session.stickers.emoji.custom_emoji_stickers.update(|list| {
            list.push(StickerItem {
                custom_emoji_id: Some(FOLDER_EMOJI),
                id: FOLDER_EMOJI,
                set_id: 0,
                emoji: "\u{2b50}".to_string(),
                width: 512,
                height: 512,
                format: StickerFormat::Webp,
                file_id: qiro::ids::FileId(946),
                thumb_file_id: None,
                thumb_width: 0,
                thumb_height: 0,
                needs_repainting: false,
                premium: None,
            });
        });
        session.open_chat(ChatId(941));
        if let Some(draft) = ForwardDraft::from_message(
            ChatId(946),
            qiro::ids::TopicId::None,
            qiro::ids::MessageId(101),
            false,
        ) {
            self.share.forward = ForwardStage::Bar {
                draft,
                dest: ChatId(941),
                options: BarOptions::Shut,
            };
        }
        cx.notify();
    }
}
