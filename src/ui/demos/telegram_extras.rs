//! Screenshot demos of smaller Telegram functions: an ad in the search and
//! its report, a bot's previews, a suggested birthday, deleting by dates, a
//! reported reaction, and what a gift box offers for a gift.
#![deny(clippy::indexing_slicing)]

use crate::ui::app::QiroApp;
use crate::ui::demo::{demo_file_json, demo_media_allowlist};
use crate::ui::menu_states::MessageMenuState;
use crate::ui::message_menu_state::MessageMenuPage;
use crate::ui::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::*;
use qiro::ids::{ChatId, FileId, MessageId};
use qiro::search_filters::local_day_number;
use qiro::state::{
    Audience, BotPreview, BotPreviews, CalendarPage, DaySelection, InfoPanelTarget,
    MessageAudience, PreviewsStage, RequestPurpose, SponsoredChatReport, SponsoredChatReportPage,
};
use qiro::telegram::envelope::{
    AddedReaction, AddedReactionsPage, MessageActions, MessageSender, PhotoSizeView, ReactionType,
    ReportOption, StoryContentView,
};
use serde_json::json;

register_demos![
    // `QIRO_DEMO_EXTRA=report`: the box that asks what is wrong with the ad.
    DemoSpec::chats("ready-search-ad", "screenshot demo — an ad in the search")
        .setup(QiroApp::demo_search_ad),
    // `QIRO_DEMO_EXTRA=visitor|empty|select`.
    DemoSpec::chats("ready-bot-previews", "screenshot demo — a bot's previews")
        .setup(QiroApp::demo_bot_previews),
    DemoSpec::chats(
        "ready-suggest-birthday",
        "screenshot demo — suggesting a birthday"
    )
    .setup(QiroApp::demo_suggest_birthday),
    DemoSpec::chats(
        "ready-delete-days",
        "screenshot demo — choosing days to delete"
    )
    .setup(QiroApp::demo_delete_days),
    DemoSpec::chats(
        "ready-report-reaction",
        "screenshot demo — who reacted, with Report"
    )
    .setup(QiroApp::demo_report_reaction),
    // Someone else's gift with a paid upgrade.
    DemoSpec::chats(
        "ready-gifted-upgrade",
        "screenshot demo — upgrading someone's gift"
    )
    .setup(QiroApp::demo_gifted_upgrade),
];

const CHAT: ChatId = ChatId(11);
const AD_CHAT: i64 = -1_002_000_000_300;
pub(in crate::ui) const BOT: i64 = 9_701;
const FIRST_PREVIEW: i32 = 5_300;

fn extra_mode() -> String {
    std::env::var("QIRO_DEMO_EXTRA").unwrap_or_default()
}

impl QiroApp {
    fn demo_search_ad(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.demo_ready_search(window, cx);
        self.demo_apply_jsons([format!(
            r#"{{"@type":"updateNewChat","chat":{{"id":{AD_CHAT},"title":"Northern Rails","type":{{"@type":"chatTypeSupergroup","supergroup_id":2000000300,"is_channel":true}},"unread_count":0}}}}"#
        )]);
        let Some(extra) = self
            .demo_session
            .as_mut()
            .map(|session| session.request_search(RequestPurpose::GetSponsoredChats))
        else {
            return;
        };
        self.demo_apply_jsons([format!(
            r#"{{"@type":"sponsoredChats","@extra":"{}","chats":[{{"@type":"sponsoredChat","unique_id":77,"chat_id":{AD_CHAT},"sponsor_info":"Northern Rails Ltd","additional_info":""}}]}}"#,
            extra.0
        )]);
        if extra_mode() != "report" {
            return;
        }
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        let ad = session
            .search
            .search
            .shown_sponsored()
            .first()
            .copied()
            .cloned();
        if let Some(ad) = ad {
            let options = ["Spam", "Misleading", "Not relevant", "Something else"];
            session.search.search.sponsored.report = SponsoredChatReport::Picking {
                ad: qiro::state::ReportedAd::Chat(ad),
                pages: vec![SponsoredChatReportPage {
                    title: "What is wrong with this ad?".into(),
                    options: options
                        .map(|text| ReportOption {
                            id: text.into(),
                            text: text.into(),
                        })
                        .into(),
                }],
            };
        }
    }

    fn demo_bot_previews(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mode = extra_mode();
        let mine = mode != "visitor";
        let mut jsons = vec![format!(
            r#"{{"@type":"updateUser","user":{{"id":{BOT},"first_name":"Forecast","type":{{"@type":"userTypeBot","can_be_edited":{mine},"has_main_web_app":true}}}}}}"#
        )];
        let mut previews = BotPreviews::new(BOT, mine);
        previews.stage = PreviewsStage::Ready;
        if mode != "empty" {
            for (n, name) in (0..).zip(["p1", "p2", "p3", "p4", "p5"]) {
                let id = FIRST_PREVIEW + n;
                let path = demo_media_allowlist().join(format!("showcase/{name}.jpg"));
                jsons.push(demo_file_json(id, &path.to_string_lossy(), true));
                previews
                    .items
                    .extend(BotPreview::new(StoryContentView::Photo {
                        sizes: vec![PhotoSizeView {
                            type_name: "x".into(),
                            file_id: FileId(id),
                            width: 1080,
                            height: 1920,
                        }],
                    }));
            }
            previews.languages = vec!["de".into(), "ru".into()];
        }
        if mode == "select" {
            previews.toggle_selected(FileId(FIRST_PREVIEW + 1));
        }
        self.demo_apply_jsons(jsons);
        if let Some(session) = self.demo_session.as_mut() {
            session.bots.previews.limit = 12;
            session.bots.previews.open = Some(previews);
        }
        self.open_info_panel_target(InfoPanelTarget::BotPreviews(BOT), window, cx);
    }

    fn demo_suggest_birthday(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.demo_apply_jsons([format!(
            r#"{{"@type":"updateUser","user":{{"id":{},"first_name":"Ada","last_name":"","is_contact":true}}}}"#,
            CHAT.0
        )]);
        self.open_suggest_birthday(CHAT.0, cx);
    }

    fn demo_delete_days(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(chat) = self
            .demo_session
            .as_mut()
            .and_then(|session| session.chats.get_mut(&CHAT.0))
        {
            chat.can_be_deleted_for_all_users = true;
            chat.can_be_deleted_only_for_self = true;
        }
        self.open_jump_date_ui(cx);
        let today = local_day_number(qiro::local_time::now_unix());
        if let Some(calendar) = self
            .demo_session
            .as_mut()
            .and_then(|session| session.search.history_calendar.as_mut())
        {
            calendar.page = CalendarPage::Select(DaySelection::Range {
                start: today,
                end: today - 9,
            });
        }
    }

    fn demo_report_reaction(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let message = MessageId(101);
        self.demo_apply_jsons([(31, "Ada"), (32, "Nora")].map(|(id, name)| {
            format!(
                r#"{{"@type":"updateUser","user":{{"id":{id},"first_name":"{name}","type":{{"@type":"userTypeRegular"}}}}}}"#
            )
        }));
        if let Some(session) = self.demo_session.as_mut() {
            session.messages.menu_actions.set(
                CHAT,
                message,
                MessageActions {
                    can_be_replied: true,
                    can_report_reactions: true,
                    ..MessageActions::default()
                },
            );
            let mut audience = MessageAudience::new(CHAT, message);
            audience.reactions = Audience::Ready(AddedReactionsPage {
                total_count: 2,
                reactions: [(31, "👍"), (32, "🔥")]
                    .map(|(user_id, emoji)| AddedReaction {
                        reaction_type: ReactionType::emoji(emoji),
                        sender: MessageSender::User { user_id },
                        is_outgoing: false,
                        date: 1_790_640_000,
                    })
                    .into(),
                next_offset: String::new(),
            });
            session.messages.message_audience = Some(audience);
        }
        self.message_ui.menu.open_at(MessageMenuState {
            chat_id: CHAT,
            message_id: message,
            position: point(px(600.), px(300.)),
        });
        self.message_ui
            .menu
            .show_page(MessageMenuPage::Audience { tab: None });
        cx.notify();
    }

    fn demo_gifted_upgrade(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_info_panel_target(InfoPanelTarget::User(CHAT.0), window, cx);
        if let Some(session) = self.demo_session.as_mut() {
            let tab = qiro::state::SharedMediaTab::Gifts;
            session.media.shared_media.open_for_tab(CHAT, tab);
        }
        let gift = qiro::premium_hub::parse_received_gift(&json!({
            "@type": "receivedGift", "received_gift_id": "", "date": 1_790_000_000,
            "is_saved": true, "prepaid_upgrade_hash": "demo",
            "gift": {"@type": "sentGiftRegular", "gift": {
                "@type": "gift", "id": "9", "star_count": 100, "upgrade_star_count": 250}}
        }));
        if let Some(gift) = gift {
            self.open_received_gift(gift, cx);
        }
    }
}
