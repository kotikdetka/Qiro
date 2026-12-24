//! Screenshot demo for the forward box (`forward_box`).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use gpui_kit::*;
use qiro::ids::ChatId;

impl QiroApp {
    /// Demo: the box over a chat list with Saved Messages, people (online,
    /// last seen, a bot), a group, a channel and right-to-left names; two
    /// chats chosen. `QIRO_DEMO_FORWARD_BOX=empty` opens it with nothing
    /// chosen, `bar` shows the forward waiting over the field and `options`
    /// the "Forward Message" box opened from it.
    fn demo_ready_forward_box(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use qiro::composer::ForwardDraft;
        use qiro::ids::MessageId;
        self.demo_seed_share_chats();
        let kind = std::env::var("QIRO_DEMO_FORWARD_BOX").unwrap_or_default();
        let over_the_field = matches!(kind.as_str(), "bar" | "options");
        if let Some(mut draft) =
            ForwardDraft::from_message(ChatId(11), qiro::ids::TopicId::None, MessageId(101), false)
        {
            if !over_the_field {
                draft.toggle(ChatId(11), qiro::ids::TopicId::None, MessageId(102), false);
            }
            if over_the_field {
                self.share.forward = crate::ui::forward_stage::ForwardStage::Bar {
                    draft,
                    dest: ChatId(62),
                    options: Default::default(),
                };
                if let Some(session) = self.demo_session.as_mut() {
                    session.open_chat(ChatId(62));
                }
                if kind == "options" {
                    self.open_forward_options(cx);
                }
                return;
            }
            self.share.forward = crate::ui::forward_stage::ForwardStage::Selecting(draft);
        }
        self.open_forward_picker(window, cx);
        if kind != "empty" {
            self.share.toggle_tick(ChatId(61));
            self.share.toggle_tick(ChatId(63));
        }
    }

    /// Demo: right-to-left names in lists and the chat header, with the
    /// Hebrew group open (`bidi_line::name_line`). Type into the sidebar
    /// search to list the chats as search results.
    fn demo_ready_rtl_names(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.demo_seed_share_chats();
        if let Some(session) = self.demo_session.as_mut() {
            session.open_chat(ChatId(63));
        }
    }

    /// Demo: "Reply in Another Chat" for a message of chat 11;
    /// `QIRO_DEMO_REPLY=options` opens the reply's options instead.
    fn demo_ready_reply_elsewhere(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use qiro::composer::ComposerReplyTo;
        use qiro::ids::MessageId;
        self.demo_seed_share_chats();
        self.chat_ui
            .set_reply(Some(ComposerReplyTo::new(ChatId(11), MessageId(101))));
        if std::env::var("QIRO_DEMO_REPLY").is_ok_and(|kind| kind == "options") {
            self.open_reply_options(window, cx);
        } else {
            self.open_reply_elsewhere(window, cx);
        }
    }

    /// Saved Messages, people (online, last seen, a bot), groups and
    /// right-to-left names for the demos above.
    fn demo_seed_share_chats(&mut self) {
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        self.demo_ui
            .seq
            .store(session.last_seq, std::sync::atomic::Ordering::SeqCst);
        let sink: std::sync::Arc<dyn qiro::diagnostics::DiagnosticSink> = self.demo_ui.sink.clone();
        session.my_user_id = Some(99);
        let private = |id: i64| format!(r#"{{"@type":"chatTypePrivate","user_id":{id}}}"#);
        let user = |id: i64, first: &str, status: &str, kind: &str| {
            format!(
                r#"{{"@type":"updateUser","user":{{"@type":"user","id":{id},"first_name":"{first}","last_name":"","usernames":null,"phone_number":"","status":{status},"profile_photo":null,"is_contact":true,"is_mutual_contact":false,"is_close_friend":false,"is_verified":false,"is_premium":false,"is_scam":false,"is_fake":false,"type":{{"@type":"{kind}"}}}}}}"#
            )
        };
        let chats: [(i64, &str, String, i64); 8] = [
            (99, "Demo me", private(99), 5),
            (61, "נועה פרץ", private(61), 9),
            (62, "Daniel Katz", private(62), 8),
            (
                63,
                "צוות הפיתוח של קוויל",
                r#"{"@type":"chatTypeBasicGroup","basic_group_id":63}"#.to_string(),
                7,
            ),
            (64, "Weather Bot", private(64), 6),
            (
                65,
                "A very long chat title that keeps going past the edge of the box",
                private(65),
                4,
            ),
            (66, "יעל דגן", private(66), 3),
            (
                67,
                "Book Club",
                r#"{"@type":"chatTypeBasicGroup","basic_group_id":67}"#.to_string(),
                2,
            ),
        ];
        let mut jsons = vec![
            user(61, "נועה", r#"{"@type":"userStatusOnline","expires":4102444800}"#, "userTypeRegular"),
            user(62, "Daniel", r#"{"@type":"userStatusRecently","by_my_privacy_settings":false}"#, "userTypeRegular"),
            user(64, "Weather", r#"{"@type":"userStatusEmpty"}"#, "userTypeBot"),
            user(65, "Long", r#"{"@type":"userStatusLastWeek","by_my_privacy_settings":false}"#, "userTypeRegular"),
            user(66, "יעל", r#"{"@type":"userStatusOffline","was_online":1790600000}"#, "userTypeRegular"),
            r#"{"@type":"updateBasicGroup","basic_group":{"@type":"basicGroup","id":63,"member_count":14,"status":{"@type":"chatMemberStatusMember"},"is_active":true,"upgraded_to_supergroup_id":0}}"#.to_string(),
            r#"{"@type":"updateBasicGroup","basic_group":{"@type":"basicGroup","id":67,"member_count":6,"status":{"@type":"chatMemberStatusMember"},"is_active":true,"upgraded_to_supergroup_id":0}}"#.to_string(),
        ];
        for (id, title, kind, order) in chats {
            jsons.push(format!(
                r#"{{"@type":"updateNewChat","chat":{{"id":{id},"title":"{title}","type":{kind},"unread_count":0}}}}"#
            ));
            jsons.push(format!(
                r#"{{"@type":"updateChatPosition","chat_id":{id},"position":{{"@type":"chatPosition","list":{{"@type":"chatListMain"}},"order":"{order}","is_pinned":false}}}}"#
            ));
        }
        for json in jsons {
            if let Some(owned) =
                qiro::telegram::client::copy_and_parse(&json, &self.demo_ui.seq, &sink)
            {
                session.apply(owned);
            }
        }
    }
}

crate::ui::screenshot_demo::register_demos![
    crate::ui::screenshot_demo::DemoSpec::chats(
        "ready-forward-box",
        "screenshot demo — forward box over the chat"
    )
    .setup(QiroApp::demo_ready_forward_box),
    crate::ui::screenshot_demo::DemoSpec::chats(
        "ready-rtl-names",
        "screenshot demo — right-to-left names in lists"
    )
    .setup(QiroApp::demo_ready_rtl_names),
    crate::ui::screenshot_demo::DemoSpec::chats(
        "ready-reply-elsewhere",
        "screenshot demo — reply in another chat"
    )
    .setup(QiroApp::demo_ready_reply_elsewhere),
];
