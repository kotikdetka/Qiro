//! Screenshot demo: a channel that shows its authors (injected, no live
//! Telegram): two people's runs of posts, a picture under the name and with
//! the comments row, and the viewer's own posts, the last one with a Star.
#![deny(clippy::indexing_slicing)]

use crate::ui::app::QiroApp;
use crate::ui::demo::{demo_file_json, demo_thumb_png_path};
use crate::ui::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::*;
use qiro::telegram::client::copy_and_parse;
use std::sync::atomic::Ordering;

register_demos![
    DemoSpec::chats(
        "ready-channel-authors",
        "screenshot demo — a channel whose posts show who wrote them"
    )
    .setup(QiroApp::demo_channel_authors)
    .timing(900, 3000)
];

const CHANNEL: i64 = -1002000000733;
const GROUP: i64 = 2000000733;
const LENA: i64 = 7_331;
const MARK: i64 = 7_332;

impl QiroApp {
    fn demo_channel_authors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        self.demo_ui.seq.store(session.last_seq, Ordering::SeqCst);
        let sink: std::sync::Arc<dyn qiro::diagnostics::DiagnosticSink> = self.demo_ui.sink.clone();
        let person = |id: i64, name: &str| {
            format!(
                r#"{{"@type":"updateUser","user":{{"@type":"user","id":{id},"first_name":"{name}","last_name":"","type":{{"@type":"userTypeRegular"}}}}}}"#
            )
        };
        let text = |text: &str| {
            format!(
                r#"{{"@type":"messageText","text":{{"@type":"formattedText","text":"{text}","entities":[]}}}}"#
            )
        };
        let photo = format!(
            r#"{{"@type":"messagePhoto","photo":{{"@type":"photo","has_stickers":false,"sizes":[{{"@type":"photoSize","type":"m","photo":{},"width":320,"height":240,"progressive_sizes":[]}}]}},"caption":{{"@type":"formattedText","text":"","entities":[]}},"has_spoiler":false,"is_secret":false}}"#,
            demo_file_json(7_333, &demo_thumb_png_path(), true)
        );
        let info = |comments: i32, stars: Option<i32>| {
            let replies = if comments > 0 {
                format!(
                    r#"{{"@type":"messageReplyInfo","reply_count":{comments},"recent_replier_ids":[{{"@type":"messageSenderUser","user_id":{LENA}}},{{"@type":"messageSenderUser","user_id":{MARK}}}],"last_read_inbox_message_id":1,"last_read_outbox_message_id":0,"last_message_id":9}}"#
                )
            } else {
                "null".to_string()
            };
            let reactions = stars.map_or("null".to_string(), |stars| {
                format!(
                    r#"{{"@type":"messageReactions","reactions":[{{"@type":"messageReaction","type":{{"@type":"reactionTypePaid"}},"total_count":{stars},"is_chosen":false,"recent_sender_ids":[]}},{{"@type":"messageReaction","type":{{"@type":"reactionTypeEmoji","emoji":"❤"}},"total_count":2,"is_chosen":false,"recent_sender_ids":[{{"@type":"messageSenderUser","user_id":{LENA}}},{{"@type":"messageSenderUser","user_id":{MARK}}}]}}],"are_tags":false,"paid_reactors":[],"can_get_added_reactions":false}}"#
                )
            });
            format!(
                r#"{{"@type":"messageInteractionInfo","view_count":412,"forward_count":0,"reply_info":{replies},"reactions":{reactions}}}"#
            )
        };
        let own = session.my_user_id.unwrap_or(MARK);
        let posts = [
            (LENA, "Лена", false, text("Доброе утро"), info(0, None)),
            (
                LENA,
                "Лена",
                false,
                text("Сегодня выходит новая сборка"),
                info(0, None),
            ),
            (LENA, "Лена", false, photo.clone(), info(71, None)),
            (MARK, "Марк", false, photo, info(0, None)),
            (
                MARK,
                "Марк",
                false,
                text("Список изменений готов"),
                info(4, None),
            ),
            (own, "Я", true, text("Проверяю"), info(0, None)),
            (
                own,
                "Я",
                true,
                text("Всё работает, спасибо"),
                info(71, Some(0)),
            ),
            (own, "Я", true, text("И ещё одна новость"), info(0, Some(3))),
        ];
        let mut updates = vec![
            person(LENA, "Лена 🍒"),
            person(MARK, "Марк 👨‍👩‍👧 🇫🇷"),
            format!(
                r#"{{"@type":"updateSupergroup","supergroup":{{"@type":"supergroup","id":{GROUP},"is_channel":true,"sign_messages":true,"show_message_sender":true,"status":{{"@type":"chatMemberStatusCreator","is_member":true}}}}}}"#
            ),
            format!(
                r#"{{"@type":"updateNewChat","chat":{{"id":{CHANNEL},"title":"Новости проекта 🚀","type":{{"@type":"chatTypeSupergroup","supergroup_id":{GROUP},"is_channel":true}},"unread_count":0}}}}"#
            ),
        ];
        updates.extend((7_401..).zip(&posts).map(|(id, (sender, name, outgoing, content, info))| {
            format!(
                r#"{{"@type":"updateNewMessage","message":{{"id":{id},"chat_id":{CHANNEL},"sender_id":{{"@type":"messageSenderUser","user_id":{sender}}},"date":1790674500,"is_outgoing":{outgoing},"is_channel_post":true,"author_signature":"{name}","interaction_info":{info},"content":{content}}}}}"#
            )
        }));
        for json in updates {
            if let Some(owned) = copy_and_parse(&json, &self.demo_ui.seq, &sink) {
                session.apply(owned);
            }
        }
        session
            .histories
            .entry(CHANNEL)
            .or_default()
            .set_loaded_complete(true);
        self.select_listed_chat(qiro::ids::ChatId(CHANNEL), window, cx);
    }
}
