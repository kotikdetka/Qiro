//! Screenshot demos for the Qiro-style boxes: `ready-delete-chat-box`
//! (delete a private chat, with "Also delete for …"), `ready-delete-bot-box`
//! ("Stop and block bot"), `ready-leave-channel-box` and `ready-chatbots`
//! (Business → Chat Automation). Injected, no live Telegram.
use crate::ui::app::QiroApp;
use crate::ui::business::View;
use crate::ui::dialogs::group_confirm::GroupConfirmAction;
use crate::ui::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::telegram::envelope::ChatKind;

register_demos![
    DemoSpec::chat_list("ready-delete-chat-box").setup(QiroApp::demo_delete_chat_box),
    DemoSpec::chat_list("ready-delete-bot-box").setup(QiroApp::demo_delete_bot_box),
    DemoSpec::chat_list("ready-leave-channel-box").setup(QiroApp::demo_leave_channel_box),
    DemoSpec::chat_list("ready-chatbots").setup(QiroApp::demo_chatbots),
    DemoSpec::chat_list("ready-reaction-userpics").setup(QiroApp::demo_reaction_userpics),
    DemoSpec::chat_list("ready-saved-tags").setup(QiroApp::demo_saved_tags),
    DemoSpec::chat_list("ready-quick-replies").setup(QiroApp::demo_quick_replies),
    DemoSpec::chat_list("ready-gifts-empty").setup(QiroApp::demo_gifts_empty),
    DemoSpec::chat_list("ready-subscriptions-empty").setup(QiroApp::demo_subscriptions_empty),
    DemoSpec::chat_list("ready-playlist-card").setup(QiroApp::demo_playlist_card),
    DemoSpec::chat_list("ready-boost-box").setup(QiroApp::demo_boost_box),
];

/// Which chat of the demo list a box is about.
#[derive(Clone, Copy)]
enum Pick {
    Person,
    Bot,
    Channel,
}

impl QiroApp {
    /// Reaction pills with who reacted (one and two userpics) instead of a count.
    fn demo_reaction_userpics(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        use qiro::diagnostics::DiagnosticSink;
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        self.demo_ui
            .seq
            .store(session.last_seq, std::sync::atomic::Ordering::SeqCst);
        let sink: std::sync::Arc<dyn DiagnosticSink> = self.demo_ui.sink.clone();
        let json = r#"{"@type":"updateMessageInteractionInfo","chat_id":11,"message_id":101,"interaction_info":{"@type":"messageInteractionInfo","view_count":0,"forward_count":0,"reply_info":null,"reactions":{"@type":"messageReactions","reactions":[{"@type":"messageReaction","type":{"@type":"reactionTypeEmoji","emoji":"😁"},"total_count":1,"is_chosen":false,"used_sender_id":null,"recent_sender_ids":[{"@type":"messageSenderUser","user_id":11}]},{"@type":"messageReaction","type":{"@type":"reactionTypeEmoji","emoji":"❤"},"total_count":2,"is_chosen":true,"used_sender_id":null,"recent_sender_ids":[{"@type":"messageSenderUser","user_id":11},{"@type":"messageSenderUser","user_id":12}]}],"are_tags":false,"paid_reactors":[],"can_get_added_reactions":false}}}"#;
        if let Some(owned) = qiro::telegram::client::copy_and_parse(json, &self.demo_ui.seq, &sink)
        {
            session.apply(owned);
        }
    }

    /// Saved Messages with its tags bar, tags in a bubble and under a photo
    /// (a plain one, a named one and a custom emoji), and forwarded lines.
    /// `QIRO_DEMO_PREMIUM=1`: with Premium, so no "Unlock".
    fn demo_saved_tags(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        use qiro::diagnostics::DiagnosticSink;
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        session.my_user_id = Some(11);
        let premium = std::env::var_os("QIRO_DEMO_PREMIUM").is_some();
        let user = |id: i64, name: &str| {
            format!(
                r#"{{"@type":"updateUser","user":{{"id":{id},"first_name":"{name}","is_premium":{premium},"type":{{"@type":"userTypeRegular"}}}}}}"#
            )
        };
        self.demo_ui
            .seq
            .store(session.last_seq, std::sync::atomic::Ordering::SeqCst);
        let photo =
            crate::ui::demo::demo_file_json(6_201, &crate::ui::demo::demo_thumb_png_path(), true);
        let emoji = r#"{"@type":"reactionTypeEmoji","emoji":"📆"}"#;
        let heart = r#"{"@type":"reactionTypeEmoji","emoji":"❤"}"#;
        let custom = r#"{"@type":"reactionTypeCustomEmoji","custom_emoji_id":"4242"}"#;
        let tags = |message: i64| {
            let chips: Vec<String> = [(emoji, true), (heart, true), (custom, false)]
                .map(|(kind, chosen)| {
                    format!(
                        r#"{{"@type":"messageReaction","type":{kind},"total_count":1,"is_chosen":{chosen},"used_sender_id":null,"recent_sender_ids":[]}}"#
                    )
                })
                .to_vec();
            format!(
                r#"{{"@type":"updateMessageInteractionInfo","chat_id":11,"message_id":{message},"interaction_info":{{"@type":"messageInteractionInfo","view_count":0,"forward_count":0,"reply_info":null,"reactions":{{"@type":"messageReactions","reactions":[{}],"are_tags":true,"paid_reactors":[],"can_get_added_reactions":false}}}}}}"#,
                chips.join(",")
            )
        };
        let forwarded = |message: i64, outgoing: bool| {
            format!(
                r#"{{"@type":"updateNewMessage","message":{{"id":{message},"chat_id":11,"is_outgoing":{outgoing},"date":1790632400,"forward_info":{{"@type":"messageForwardInfo","origin":{{"@type":"messageOriginUser","sender_user_id":12}},"date":1790632000,"source":null}},"content":{{"@type":"messageText","text":{{"@type":"formattedText","text":"okay","entities":[]}}}}}}}}"#
            )
        };
        let updates = [
            user(11, "Demo"),
            user(12, "Ada"),
            format!(
                r#"{{"@type":"updateSavedMessagesTags","saved_messages_topic_id":"0","tags":{{"@type":"savedMessagesTags","tags":[{{"tag":{emoji},"label":"","count":3}},{{"tag":{heart},"label":"Love","count":2}},{{"tag":{custom},"label":"","count":1}}]}}}}"#
            ),
            forwarded(201, false),
            forwarded(202, true),
            format!(
                r#"{{"@type":"updateNewMessage","message":{{"id":203,"chat_id":11,"is_outgoing":true,"date":1790632500,"content":{{"@type":"messagePhoto","photo":{{"@type":"photo","has_stickers":false,"sizes":[{{"@type":"photoSize","type":"m","photo":{photo},"width":240,"height":160,"progressive_sizes":[]}}]}},"caption":{{"@type":"formattedText","text":"","entities":[]}},"has_spoiler":false,"is_secret":false}}}}}}"#
            ),
            tags(201),
            tags(202),
            tags(203),
        ];
        let sink: std::sync::Arc<dyn DiagnosticSink> = self.demo_ui.sink.clone();
        for json in &updates {
            if let Some(owned) =
                qiro::telegram::client::copy_and_parse(json, &self.demo_ui.seq, &sink)
            {
                session.apply(owned);
            }
        }
    }

    fn demo_pick(&mut self, pick: Pick) -> Option<ChatId> {
        let session = self.demo_session.as_mut()?;
        // The demo list holds people only: one of them stands in for the bot.
        if matches!(pick, Pick::Bot)
            && let Some(user) = session.chats.values().find_map(|chat| match &chat.kind {
                ChatKind::Private { user_id } if session.users.contains_key(&user_id.0) => {
                    Some(user_id.0)
                }
                _ => None,
            })
            && let Some(user) = session.users.get_mut(&user)
        {
            user.is_bot = true;
        }
        let id = session
            .chats
            .values()
            .find(|chat| match (pick, &chat.kind) {
                (Pick::Channel, _) => chat.is_channel(),
                (Pick::Person | Pick::Bot, ChatKind::Private { user_id }) => {
                    let bot = session.users.get(&user_id.0).is_some_and(|u| u.is_bot);
                    bot == matches!(pick, Pick::Bot)
                }
                _ => false,
            })
            .map(|chat| chat.id)?;
        if let Some(chat) = session.chats.get_mut(&id.0) {
            chat.can_be_deleted_for_all_users = true;
            chat.can_be_deleted_only_for_self = true;
        }
        Some(ChatId(id.0))
    }

    fn demo_delete_chat_box(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(chat_id) = self.demo_pick(Pick::Person) {
            self.open_group_confirm(GroupConfirmAction::RemoveFromList { chat_id }, cx);
        }
    }

    fn demo_delete_bot_box(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(chat_id) = self.demo_pick(Pick::Bot) {
            self.open_group_confirm(GroupConfirmAction::RemoveFromList { chat_id }, cx);
        }
    }

    /// The boost box on the demo channel, level 1 with 3 of 5 boosts.
    fn demo_boost_box(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(chat_id) = self.demo_pick(Pick::Channel) else {
            return;
        };
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        session.groups.set_boost_status(
            chat_id.0,
            qiro::telegram::envelope::ParsedBoostStatus {
                level: 1,
                boost_count: 3,
                current_level_boost_count: 2,
                next_level_boost_count: 5,
                ..Default::default()
            },
        );
        session.groups.boost_box = Some(qiro::boost_box::BoostBoxState::new(chat_id.0, false));
        cx.notify();
    }

    fn demo_leave_channel_box(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(chat_id) = self.demo_pick(Pick::Channel) {
            self.open_group_confirm(GroupConfirmAction::LeaveChat { chat_id }, cx);
        }
    }

    /// Chat Automation with the account's full info on hand, so the screen
    /// draws at once.
    fn demo_chatbots(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.demo_business_owner();
        self.open_business(window, cx);
        self.business_go(View::Chatbots, window, cx);
        cx.notify();
    }

    /// Settings → Telegram → Business → Quick Replies: the list takes the
    /// settings card's place, with nothing of the hub behind it.
    fn demo_quick_replies(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.demo_business_owner();
        self.open_settings_on(qiro::settings_catalog::Page::Telegram, cx);
        self.open_business(window, cx);
        self.business_open_feature(qiro::premium_hub::BusinessFeature::QuickReplies, window, cx);
        cx.notify();
    }

    fn demo_gifts_empty(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.demo_business_owner();
        self.open_settings_on(qiro::settings_catalog::Page::Telegram, cx);
        if let Some(session) = self.demo_session.as_mut() {
            let hub = &mut session.payments.hub;
            hub.received = qiro::premium_hub::ReceivedGifts::opened_for(
                qiro::telegram::envelope::MessageSender::User { user_id: 777 },
                hub.received.op,
            );
            hub.apply_gifts(
                qiro::premium_hub::GiftsPage {
                    total_count: 0,
                    gifts: Vec::new(),
                    next_offset: String::new(),
                    notifications: false,
                },
                false,
            );
        }
        self.open_box(crate::ui::shell::DialogKind::ReceivedGifts);
        cx.notify();
    }

    /// Your saved music opened from the player bar: the floating card.
    fn demo_playlist_card(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        let me = *session.my_user_id.get_or_insert(777);
        let track = |id: i32, performer: &str, title: &str, duration: i32| {
            qiro::telegram::envelope::ProfileAudio {
                file_id: qiro::ids::FileId(id),
                title: title.into(),
                performer: performer.into(),
                file_name: String::new(),
                duration,
            }
        };
        session
            .media
            .playlists
            .entry(me)
            .or_default()
            .set_ready(vec![
                track(9101, "Northern Lines", "Glass Harbour", 184),
                track(9102, "Mira Vale", "Slow Orbit", 131),
                track(9103, "Kite Theory", "Paper Sun", 89),
                track(9104, "Kite Theory", "Low Tide", 85),
                track(9105, "", "voice memo.mp3", 13),
            ]);
        session.media.shared_media.open_playlist(me);
        cx.notify();
    }

    fn demo_subscriptions_empty(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.open_settings_on(qiro::settings_catalog::Page::Telegram, cx);
        if let Some(session) = self.demo_session.as_mut() {
            session.payments.subscriptions.open();
            session.payments.star_subscriptions.set_data(Some(
                qiro::telegram::envelope::StarSubscriptionsData {
                    star_amount: 0,
                    subscriptions: Vec::new(),
                    required_star_count: 0,
                    next_offset: String::new(),
                },
            ));
        }
        self.open_box(crate::ui::shell::DialogKind::Subscriptions);
        cx.notify();
    }

    fn demo_business_owner(&mut self) {
        if let Some(session) = self.demo_session.as_mut() {
            session.my_user_id = Some(777);
            session.payments.premium_option = Some(true);
            session.users_state.user_full_infos.insert(
                777,
                qiro::state::UserFullInfoData {
                    extras: qiro::telegram::envelope::UserProfileExtras {
                        business: Some(qiro::business_info::BusinessInfo::default()),
                        ..Default::default()
                    },
                    ..Default::default()
                },
            );
        }
    }
}
