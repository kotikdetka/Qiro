//! Screenshot demos: the buttons under a profile's name and its More
//! menu, for a contact, a location-based group and a channel.
#![deny(clippy::indexing_slicing)]

use crate::ui::app::QiroApp;
use crate::ui::screenshot_demo::{DemoSpec, register_demos};
use crate::ui::status_note::StatusNote;
use gpui_kit::*;
use qiro::diagnostics::{DiagnosticSink, MemorySink};
use qiro::ids::ChatId;
use qiro::state::{GroupsPurpose, InfoPanelTarget, MemberListFilter, RequestPurpose, Session};
use qiro::telegram::client::copy_and_parse;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

register_demos![
    DemoSpec::chats(
        "ready-profile-user",
        "screenshot demo — contact profile actions"
    )
    .setup(QiroApp::demo_profile_user),
    DemoSpec::chats(
        "ready-profile-owner",
        "screenshot demo — profile and chat of a person with the Qiro badge"
    )
    .setup(QiroApp::demo_profile_owner),
    DemoSpec::chats(
        "ready-profile-gifts",
        "screenshot demo — profile with a worn gift, pinned gifts and a TON balance"
    )
    .setup(QiroApp::demo_profile_gifts),
    DemoSpec::chats(
        "ready-profile-group",
        "screenshot demo — group profile actions"
    )
    .setup(QiroApp::demo_profile_group),
    DemoSpec::chats(
        "ready-profile-channel",
        "screenshot demo — channel profile actions"
    )
    .setup(QiroApp::demo_profile_channel),
    DemoSpec::chats(
        "ready-profile-channel-admin",
        "screenshot demo — channel profile actions for its owner (Add Story)"
    )
    .setup(QiroApp::demo_profile_channel_owner),
    DemoSpec::chats(
        "ready-profile-modal-group",
        "screenshot demo — group profile layer with its members, scrolled to the end"
    )
    .setup(QiroApp::demo_profile_modal_group),
];

const PROFILE_USER: i64 = 81;
const PROFILE_OWNER: i64 = 8_987_075_202;
const PROFILE_GROUP: i64 = 82;
const PROFILE_CHANNEL: i64 = 83;

fn apply_all(session: &mut Session, sink: &Arc<MemorySink>, seq: &AtomicU64, jsons: &[String]) {
    let dyn_sink: Arc<dyn DiagnosticSink> = sink.clone();
    for json in jsons {
        if let Some(owned) = copy_and_parse(json, seq, &dyn_sink) {
            session.apply(owned);
        }
    }
}

fn listed_chat(id: i64, title: &str, kind: &str) -> [String; 2] {
    [
        format!(
            r#"{{"@type":"updateNewChat","chat":{{"id":{id},"title":"{title}","type":{kind},"can_be_reported":true,"unread_count":0}}}}"#
        ),
        format!(
            r#"{{"@type":"updateChatPosition","chat_id":{id},"position":{{"@type":"chatPosition","list":{{"@type":"chatListMain"}},"order":"70","is_pinned":false}}}}"#
        ),
    ]
}

fn apply_group(session: &mut Session, sink: &Arc<MemorySink>, seq: &AtomicU64) {
    let mut jsons: Vec<String> = listed_chat(
        PROFILE_GROUP,
        "Qiro Berlin",
        &format!(
            r#"{{"@type":"chatTypeSupergroup","supergroup_id":{PROFILE_GROUP},"is_channel":false}}"#
        ),
    )
    .into();
    jsons.extend([
        format!(
            r#"{{"@type":"updateSupergroup","supergroup":{{"@type":"supergroup","id":{PROFILE_GROUP},"is_channel":false,"has_location":true,"usernames":{{"@type":"usernames","active_usernames":["qiroberlin","qiro_de","berlinqiro"],"disabled_usernames":[],"editable_username":"qiroberlin","collectible_usernames":[]}},"status":{{"@type":"chatMemberStatusMember"}},"member_count":1284}}}}"#
        ),
        format!(
            r#"{{"@type":"updateSupergroupFullInfo","supergroup_id":{PROFILE_GROUP},"supergroup_full_info":{{"description":"Qiro users in Berlin: meetups, tips and help.","member_count":1284,"location":{{"@type":"chatLocation","location":{{"latitude":52.5219,"longitude":13.4132}},"address":"Alexanderplatz, Berlin"}}}}}}"#
        ),
        format!(
            r#"{{"@type":"updateChatOnlineMemberCount","chat_id":{PROFILE_GROUP},"online_member_count":37}}"#
        ),
    ]);
    apply_all(session, sink, seq, &jsons);
}

/// Twelve members of `PROFILE_GROUP`, the viewer its owner: an owner
/// and an admin rank, the rest plain.
fn apply_group_members(session: &mut Session, sink: &Arc<MemorySink>, seq: &AtomicU64) {
    let chat = ChatId(PROFILE_GROUP);
    let request = session.request(
        RequestPurpose::Groups(GroupsPurpose::GetSupergroupMembers {
            filter: MemberListFilter::Recent,
        }),
        Some(chat),
    );
    session
        .groups
        .note_member_first((PROFILE_GROUP, MemberListFilter::Recent), request, "");
    let names = [
        "Mira Stein",
        "Jonas Berg",
        "Ada Klein",
        "Tom Weber",
        "Lea Roth",
        "Ben Hart",
        "Noor Aziz",
        "Ivo Lang",
        "Sara Brandt",
        "Kai Fischer",
        "Ella Voss",
        "Paul Rehn",
    ];
    let mut jsons = vec![format!(
        r#"{{"@type":"updateSupergroup","supergroup":{{"@type":"supergroup","id":{PROFILE_GROUP},"is_channel":false,"member_count":1284,"status":{{"@type":"chatMemberStatusCreator","custom_title":"","is_anonymous":false,"is_member":true}}}}}}"#
    )];
    let mut members = Vec::new();
    for (n, name) in (8201_i64..).zip(names) {
        let (first, last) = name.split_once(' ').unwrap_or((name, ""));
        jsons.push(format!(
            r#"{{"@type":"updateUser","user":{{"@type":"user","id":{n},"first_name":"{first}","last_name":"{last}","status":{{"@type":"userStatusRecently"}},"type":{{"@type":"userTypeRegular"}}}}}}"#
        ));
        let status = match n {
            8201 => r#"{"@type":"chatMemberStatusCreator","custom_title":"","is_anonymous":false,"is_member":true}"#.to_string(),
            8202 => r#"{"@type":"chatMemberStatusAdministrator","custom_title":"Cat","can_be_edited":false,"rights":{"@type":"chatAdministratorRights","can_manage_chat":true}}"#.to_string(),
            _ => r#"{"@type":"chatMemberStatusMember"}"#.to_string(),
        };
        let tag = if n == 8203 { "Cop" } else { "" };
        members.push(format!(
            r#"{{"@type":"chatMember","member_id":{{"@type":"messageSenderUser","user_id":{n}}},"tag":"{tag}","inviter_user_id":0,"joined_chat_date":1760000000,"status":{status}}}"#
        ));
    }
    jsons.push(format!(
        r#"{{"@type":"chatMembers","@extra":"{}","total_count":12,"members":[{}]}}"#,
        request.0,
        members.join(",")
    ));
    apply_all(session, sink, seq, &jsons);
}

impl QiroApp {
    /// The group's profile as the centered layer, its members block
    /// scrolled into view: the one body scrolls and the corners cut it.
    fn demo_profile_modal_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(session) = self.demo_session.as_mut() {
            self.demo_ui.seq.store(session.last_seq, Ordering::SeqCst);
            apply_group(session, &self.demo_ui.sink, &self.demo_ui.seq);
            session.open_chat(ChatId(PROFILE_GROUP));
        }
        self.open_profile_modal_target(InfoPanelTarget::Supergroup(PROFILE_GROUP), window, cx);
        if let Some(session) = self.demo_session.as_mut() {
            apply_group_members(session, &self.demo_ui.sink, &self.demo_ui.seq);
        }
        self.inline_members.scroll.scroll_to_bottom();
        self.set_note(StatusNote::silent("screenshot demo — group profile layer"));
        cx.notify();
    }

    fn demo_profile_user(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.demo_profile_of(PROFILE_USER, window, cx);
    }

    /// The person with the Qiro badge, their chat open beside the profile.
    /// The list's people wear the badges of every level and form.
    fn demo_profile_owner(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shapes = [
            "seal", "mark", "circle", "tile", "seal", "shield", "bubble", "comb", "spark",
        ];
        let mut jsons = Vec::new();
        let mut badges = Vec::new();
        for ((n, user), shape) in (0..).zip(901_i64..).zip(shapes) {
            let level = if n == 0 { 1 } else { 2 };
            let kind = format!(r#"{{"@type":"chatTypePrivate","user_id":{user}}}"#);
            jsons.extend(listed_chat(user, &format!("Level {level}: {shape}"), &kind));
            badges.push(format!(
                r#"{{"userId":{user},"level":{level},"shape":"{shape}"}}"#
            ));
        }
        if let Some(session) = self.demo_session.as_mut() {
            self.demo_ui.seq.store(session.last_seq, Ordering::SeqCst);
            apply_all(session, &self.demo_ui.sink, &self.demo_ui.seq, &jsons);
            // Your own badge, at the top of the settings.
            badges.extend(session.my_user_id.map(|me| {
                format!(r#"{{"userId":{me},"level":3,"shape":"comb","caption":"My own line"}}"#)
            }));
        }
        qiro::qiro_badge::apply(format!(r#"{{"badges":[{}]}}"#, badges.join(",")).as_bytes());
        self.demo_profile_of(PROFILE_OWNER, window, cx);
        self.select_search_chat(ChatId(PROFILE_OWNER), window, cx);
    }

    fn demo_profile_of(&mut self, user: i64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(session) = self.demo_session.as_mut() {
            self.demo_ui.seq.store(session.last_seq, Ordering::SeqCst);
            let extra = session.request_for_user(RequestPurpose::GetUserFullInfo, user);
            let mut jsons = vec![format!(
                r#"{{"@type":"updateUser","user":{{"id":{user},"first_name":"Lena","last_name":"Vogel","phone_number":"15550101081","is_contact":true,"usernames":{{"@type":"usernames","active_usernames":["lenavogel"],"disabled_usernames":[],"editable_username":"lenavogel"}},"type":{{"@type":"userTypeRegular"}}}}}}"#
            )];
            jsons.extend(listed_chat(
                user,
                "Lena Vogel",
                &format!(r#"{{"@type":"chatTypePrivate","user_id":{user}}}"#),
            ));
            jsons.push(format!(
                r#"{{"@type":"userFullInfo","@extra":"{}","bio":{{"@type":"formattedText","text":"Product designer, Berlin.","entities":[]}},"can_be_called":true}}"#,
                extra.0
            ));
            apply_all(session, &self.demo_ui.sink, &self.demo_ui.seq, &jsons);
        }
        #[cfg(feature = "demo-capture")]
        self.demo_profile_stories(user, false);
        self.open_info_panel_target(InfoPanelTarget::User(user), window, cx);
        self.set_note(StatusNote::silent("screenshot demo — contact profile"));
        cx.notify();
    }

    /// The contact with a worn collectible, six pinned gifts around the
    /// avatar and a public wallet card.
    fn demo_profile_gifts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.demo_profile_user(window, cx);
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        let chat = ChatId(PROFILE_USER);
        let full = session.request_for_user(RequestPurpose::GetUserFullInfo, PROFILE_USER);
        let purpose = RequestPurpose::Media(qiro::state::MediaPurpose::GetPinnedGifts);
        let gifts = session.request(purpose, Some(chat));
        session
            .media
            .pinned_gifts
            .entry(chat.0)
            .or_default()
            .begin_with(gifts);
        let path = crate::ui::demo::demo_media_allowlist().join("demo-gift-model.tgs");
        let file = crate::ui::demo::demo_file_json(7_310, &path.to_string_lossy(), true);
        let path = crate::ui::demo::demo_media_allowlist().join("demo-gift-symbol.tgs");
        let symbol = crate::ui::demo::demo_file_json(7_311, &path.to_string_lossy(), true);
        // Centre, edge, symbol and text of six real backdrops' kind.
        let colors = [
            (0x9A5ED2, 0x5E3E9E, 0x4A2C86, 0xDDC3F5),
            (0xE07B4A, 0xA3472A, 0x7E2F18, 0xFFD9C2),
            (0x6FB868, 0x3B7D46, 0x26592F, 0xD3F2CD),
            (0x4F94DC, 0x2D5FA3, 0x1C4580, 0xCBE2FA),
            (0xCFAE4C, 0x8E6F22, 0x664D10, 0xFAEBB8),
            (0x4DB8AE, 0x237B76, 0x125652, 0xC4F1EC),
        ];
        let list: Vec<String> = (1..)
            .zip(colors)
            .map(|(n, (center, edge, ink, text))| {
                let sticker = |file: &str| {
                    format!(
                        r#"{{"@type":"sticker","id":"{n}","set_id":"0","width":512,"height":512,"emoji":"⭐","format":{{"@type":"stickerFormatTgs"}},"full_type":{{"@type":"stickerFullTypeRegular"}},"thumbnail":null,"sticker":{file}}}"#
                    )
                };
                let (model, symbol) = (sticker(&file), sticker(&symbol));
                format!(
                    r#"{{"received_gift_id":"g{n}","is_pinned":true,"date":1760000000,"gift":{{"@type":"sentGiftUpgraded","gift":{{"@type":"upgradedGift","id":"{n}","title":"Low Rider","name":"LowRider-{n}","number":1000{n},"total_upgraded_count":23557,"max_upgraded_count":23950,"owner_id":{{"@type":"messageSenderUser","user_id":{PROFILE_USER}}},"value_currency":"USD","value_amount":9600,"model":{{"name":"Chevy 1964","rarity":{{"@type":"upgradedGiftAttributeRarityPerMille","per_mille":30}},"sticker":{model}}},"symbol":{{"name":"Star","rarity":{{"@type":"upgradedGiftAttributeRarityPerMille","per_mille":5}},"sticker":{symbol}}},"backdrop":{{"id":{n},"name":"Amethyst","rarity":{{"@type":"upgradedGiftAttributeRarityPerMille","per_mille":15}},"colors":{{"center_color":{center},"edge_color":{edge},"symbol_color":{ink},"text_color":{text}}}}}}}}}}}"#
                )
            })
            .collect();
        let jsons = [
            format!(
                r#"{{"@type":"updateUser","user":{{"id":{PROFILE_USER},"first_name":"Lena","last_name":"Vogel","phone_number":"15550101081","is_contact":true,"is_premium":true,"emoji_status":{{"@type":"emojiStatus","type":{{"@type":"emojiStatusTypeUpgradedGift","upgraded_gift_id":"99","gift_title":"Low Rider #10003","model_custom_emoji_id":"7001","symbol_custom_emoji_id":"0","backdrop_colors":{{"center_color":10116658,"edge_color":6176815,"symbol_color":3807254,"text_color":14533631}}}},"expiration_date":0}},"usernames":{{"@type":"usernames","active_usernames":["lenavogel"],"disabled_usernames":[],"editable_username":"lenavogel"}},"type":{{"@type":"userTypeRegular"}}}}}}"#
            ),
            format!(
                r#"{{"@type":"userFullInfo","@extra":"{}","bio":{{"@type":"formattedText","text":"Product designer, Berlin.","entities":[]}},"can_be_called":true,"ton_wallet_card":{{"@type":"tonWalletCard","address":"UQDemoDemoDemoDemoDemoDemoDemoDemoDemoDemoDemoDemo","gram_amount":"901645000","stickers":[],"background_nft_address":""}}}}"#,
                full.0
            ),
            format!(
                r#"{{"@type":"receivedGifts","@extra":"{}","total_count":6,"next_offset":"","gifts":[{}]}}"#,
                gifts.0,
                list.join(",")
            ),
        ];
        apply_all(session, &self.demo_ui.sink, &self.demo_ui.seq, &jsons);
        cx.notify();
    }

    fn demo_profile_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(session) = self.demo_session.as_mut() {
            self.demo_ui.seq.store(session.last_seq, Ordering::SeqCst);
            apply_group(session, &self.demo_ui.sink, &self.demo_ui.seq);
            session.open_chat(ChatId(PROFILE_GROUP));
        }
        self.open_info_panel_target(InfoPanelTarget::Supergroup(PROFILE_GROUP), window, cx);
        self.set_note(StatusNote::silent("screenshot demo — group profile"));
        cx.notify();
    }

    fn demo_profile_channel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.demo_profile_channel_as(r#"{"@type":"chatMemberStatusMember"}"#, window, cx);
    }

    fn demo_profile_channel_owner(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.demo_profile_channel_as(
            r#"{"@type":"chatMemberStatusCreator","custom_title":"","is_anonymous":false,"is_member":true}"#,
            window,
            cx,
        );
    }

    fn demo_profile_channel_as(
        &mut self,
        status: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(session) = self.demo_session.as_mut() {
            self.demo_ui.seq.store(session.last_seq, Ordering::SeqCst);
            apply_group(session, &self.demo_ui.sink, &self.demo_ui.seq);
            let mut jsons: Vec<String> = listed_chat(
                PROFILE_CHANNEL,
                "Qiro Releases",
                &format!(
                    r#"{{"@type":"chatTypeSupergroup","supergroup_id":{PROFILE_CHANNEL},"is_channel":true}}"#
                ),
            )
            .into();
            jsons.extend([
                format!(
                    r#"{{"@type":"updateSupergroup","supergroup":{{"@type":"supergroup","id":{PROFILE_CHANNEL},"is_channel":true,"usernames":{{"@type":"usernames","active_usernames":["qiroreleases"],"disabled_usernames":[],"editable_username":"qiroreleases","collectible_usernames":[]}},"status":{status},"member_count":20480}}}}"#
                ),
                format!(
                    r#"{{"@type":"updateSupergroupFullInfo","supergroup_id":{PROFILE_CHANNEL},"supergroup_full_info":{{"description":"New Qiro versions and what changed.","member_count":20480,"linked_chat_id":{PROFILE_GROUP},"can_send_gift":true}}}}"#
                ),
            ]);
            apply_all(session, &self.demo_ui.sink, &self.demo_ui.seq, &jsons);
            session.open_chat(ChatId(PROFILE_CHANNEL));
        }
        #[cfg(feature = "demo-capture")]
        self.demo_profile_stories(PROFILE_CHANNEL, false);
        self.open_info_panel_target(InfoPanelTarget::Supergroup(PROFILE_CHANNEL), window, cx);
        self.set_note(StatusNote::silent("screenshot demo — channel profile"));
        cx.notify();
    }
}
