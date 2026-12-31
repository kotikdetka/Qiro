//! Screenshot demo of the bot's Edit box (injected, no live Telegram): an
//! owned bot with a username, both texts, balances and an affiliate
//! program.
#![deny(clippy::indexing_slicing)]

use crate::ui::app::QiroApp;
use crate::ui::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::*;
use qiro::diagnostics::DiagnosticSink;
use qiro::earn::{EarnPeer, TonAmounts};
use qiro::ids::RequestId;
use qiro::premium_hub::StarAmount;
use qiro::state::{BotEditTexts, BotSave, BotText};
use qiro::telegram::client::copy_and_parse;
use std::sync::Arc;
use std::sync::atomic::Ordering;

register_demos![
    DemoSpec::chats("ready-bot-edit-box", "screenshot demo — bot Edit box")
        .setup(QiroApp::demo_bot_edit_box),
];

const BOT: i64 = 502;
const ASKED: (RequestId, RequestId) = (RequestId(1), RequestId(2));

impl QiroApp {
    /// `QIRO_DEMO_BOT_EDIT=refused`: the server refused the last name;
    /// `loading`: the texts are still on their way.
    fn demo_bot_edit_box(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let step = std::env::var("QIRO_DEMO_BOT_EDIT").unwrap_or_default();
        if let Some(session) = self.demo_session.as_mut() {
            self.demo_ui.seq.store(session.last_seq, Ordering::SeqCst);
            let sink: Arc<dyn DiagnosticSink> = self.demo_ui.sink.clone();
            let bot = format!(
                r#"{{"@type":"updateUser","user":{{"@type":"user","id":{BOT},"first_name":"Palette Bot","last_name":"","usernames":{{"@type":"usernames","active_usernames":["palettebot"],"disabled_usernames":[],"editable_username":"palettebot"}},"phone_number":"","status":null,"profile_photo":null,"is_contact":false,"is_mutual_contact":false,"is_close_friend":false,"is_verified":false,"is_premium":false,"is_support":false,"restriction_reason":"","is_scam":false,"is_fake":false,"type":{{"@type":"userTypeBot","can_be_edited":true,"can_join_groups":true,"can_read_all_group_messages":false,"has_main_web_app":false,"is_inline":false,"inline_query_placeholder":"","need_location":false,"can_connect_to_business":false,"can_be_added_to_attachment_menu":false,"active_user_count":0}}}}}}"#
            );
            if let Some(owned) = copy_and_parse(&bot, &self.demo_ui.seq, &sink) {
                session.apply(owned);
            }
            let mut edit = BotEditTexts::new(BOT, ASKED.0, ASKED.1);
            if step != "loading" {
                edit.name = BotText::Loaded {
                    text: "Palette Bot".into(),
                    request: ASKED.0,
                };
                edit.about = BotText::Loaded {
                    text: "Send a photo and get its five main colours.".into(),
                    request: ASKED.1,
                };
            }
            if step == "refused" {
                edit.name_save = BotSave::Failed("Too many tries. Try again later.".into());
            }
            session.bots.owned.edit = Some(edit);
            let earn = &mut session.payments.earn;
            earn.limits.starref_setup_allowed = true;
            earn.ton_balances.insert(
                EarnPeer::User(BOT),
                TonAmounts {
                    total: 12_400_000_000,
                    balance: 3_200_000_000,
                    available: 3_200_000_000,
                    withdrawal_enabled: true,
                },
            );
            earn.star_balances.insert(
                EarnPeer::User(BOT),
                StarAmount {
                    stars: 1_250,
                    nanos: 0,
                },
            );
        }
        self.show_bot_edit(BOT, ASKED, window, cx);
    }
}
