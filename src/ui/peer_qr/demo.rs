//! `ready-peer-qr`: your own QR code box open over the chat list, with
//! six colors to pick from (injected, no live Telegram).
//!
//! - `QIRO_DEMO_PEER_QR_SUBJECT=friend|group|invite`: another user's,
//!   a public group's or an invite link's box instead of your own.
//! - `QIRO_DEMO_PEER_QR_COLOR=<n>`: pick the n-th offered color (1-6).
//! - `QIRO_DEMO_PEER_QR_EMOJI=<a>,<b>`: pick emoji for the pattern; a
//!   number is a premium emoji (9101 and 9102 in `ready-profile-screenshot`).
//! - `QIRO_DEMO_PEER_QR_PANEL=colors|emoji|gifts`: open a panel.
//! - `QIRO_DEMO_PEER_QR_GIFTS=<n>`: how many upgraded gifts you own
//!   (default 5; 0 shows the empty state), served twelve to a page.
//! - `QIRO_DEMO_PEER_QR_GIFT=<n>`: show the n-th of them (1-based).
//! - `QIRO_DEMO_PEER_QR_THEME=emoji|gift`: every peer has a saved share
//!   theme: the third color with 🐱 and 🌸, or the second gift.
//! - `QIRO_DEMO_PEER_QR_PRICE=<stars>`: charge for messages (the pill).
//! - `QIRO_DEMO_PEER_QR_FREE=temporary|permanent`: the code already
//!   lets scanners message you free (no server to ask in the demo).
//!
//! The GPUI tests in `tests.rs` drive the same demo.
#![deny(clippy::indexing_slicing)]

use super::super::app::QiroApp;
use super::super::demo::seed_ready_chats_session;
use super::super::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::*;
use qiro::diagnostics::{DiagnosticSink, MemorySink};
use qiro::ids::FileId;
use qiro::peer_qr::appearance::{ShareThemeBackdrop, SwatchKey};
use qiro::peer_qr::color::Rgb;
use qiro::peer_qr::free::FreeMode;
use qiro::peer_qr::state::{QrAction, QrPanel, QrPeer, QrSubject};
use qiro::peer_qr::theme::{
    Backdrops, BackdropsStage, ShareTheme, ThemeEmoji, ThemeGift, ThemeGifts, ThemeOwner,
};
use qiro::privacy::{NewChatPrivacy, NewChatPrivacyState};
use qiro::state::Session;
use qiro::telegram::client::copy_and_parse;
use qiro::telegram::envelope::{StickerContent, StickerFormat, StickerItem, StickerSetInfo};
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

register_demos![
    DemoSpec::ready(
        "ready-peer-qr",
        seed_peer_qr_session,
        "screenshot demo — your own QR code box (injected, no live Telegram)"
    )
    .setup(QiroApp::demo_peer_qr),
    DemoSpec::ready(
        "ready-profile-screenshot",
        seed_profile_screenshot_session,
        "screenshot demo — the profile screenshot box (injected, no live Telegram)"
    )
    .setup(QiroApp::demo_profile_screenshot),
];

/// Your photo in the profile screenshot demo (a fixture).
const PHOTO_FILE: i32 = 9_103;

/// [`seed_peer_qr_session`] with a bio and, unless
/// `QIRO_DEMO_PROFILE_PHOTO=0`, a profile photo.
fn seed_profile_screenshot_session(sink: Arc<MemorySink>) -> Session {
    let dyn_sink: Arc<dyn DiagnosticSink> = sink.clone();
    let mut session = seed_peer_qr_session(sink);
    let seq = AtomicU64::new(session.last_seq);
    let mut apply = |json: &str| {
        if let Some(owned) = copy_and_parse(json, &seq, &dyn_sink) {
            session.apply(owned);
        }
    };
    if std::env::var("QIRO_DEMO_PROFILE_PHOTO").as_deref() != Ok("0") {
        let path = super::super::demo::demo_media_allowlist().join("demo-gif-still-photo.jpg");
        let file = super::super::demo::demo_file_json(PHOTO_FILE, &path.to_string_lossy(), true);
        apply(&format!(
            r#"{{"@type":"updateUser","user":{{"@type":"user","id":{ME},"first_name":"Avery","last_name":"Stone","usernames":{{"@type":"usernames","active_usernames":["averystone"],"disabled_usernames":[],"editable_username":"averystone","collectible_usernames":[]}},"phone_number":"15550101","status":{{"@type":"userStatusRecently"}},"profile_photo":{{"@type":"profilePhoto","id":"9103","small":{file},"big":{file},"has_animation":false,"is_personal":false}},"is_contact":true,"type":{{"@type":"userTypeRegular"}}}}}}"#
        ));
    }
    apply(&format!(
        r#"{{"@type":"updateUserFullInfo","user_id":{ME},"user_full_info":{{"@type":"userFullInfo","bio":{{"@type":"formattedText","text":"Designer in Lisbon. I collect film cameras and write about small software that does one thing well.","entities":[]}},"bot_info":null}}}}"#
    ));
    seed_premium_emoji(&mut session);
    session
}

/// An installed pack of two animated premium emoji, 9101 and 9102.
fn seed_premium_emoji(session: &mut Session) {
    let covers: Vec<StickerItem> = [(MODEL_FILE, false), (SYMBOL_FILE, true)]
        .into_iter()
        .map(|(file, needs_repainting)| StickerItem {
            custom_emoji_id: Some(i64::from(file)),
            id: i64::from(file),
            set_id: 91,
            emoji: "🐍".into(),
            width: 100,
            height: 100,
            format: StickerFormat::Tgs,
            file_id: FileId(file),
            thumb_file_id: None,
            thumb_width: 0,
            thumb_height: 0,
            needs_repainting,
            premium: None,
        })
        .collect();
    session.media.media_library.insert(91, covers.clone());
    let emoji = &mut session.stickers.emoji;
    emoji.custom_emoji_stickers = covers.iter().cloned().collect();
    emoji.lists.installed.succeed(vec![StickerSetInfo {
        id: 91,
        title: "Lunar Snakes".into(),
        name: "LunarSnakes".into(),
        size: 2,
        is_installed: true,
        is_official: false,
        is_owned: false,
        covers,
        cover_files: Vec::new(),
        is_viewed: true,
    }]);
}

/// The account, another user and a public group, all with usernames.
pub(super) const ME: i64 = 501;
pub(super) const FRIEND: i64 = 502;
pub(super) const GROUP_CHAT: i64 = -100_777;
const GROUP_SUPERGROUP: i64 = 777;
/// The demo gifts' model and symbol stickers (fixtures).
const MODEL_FILE: i32 = 9_101;
const SYMBOL_FILE: i32 = 9_102;
/// The gifts' pattern colors, one per backdrop.
const SYMBOL_COLORS: [u32; 6] = [0x0E2A5A, 0x0F3D24, 0x2A1A5A, 0x5A2A0E, 0x5A1A3D, 0x0E3D42];

/// The colors the server offers, `(id, center, edge)`.
pub(super) const BACKDROPS: [(i32, u32, u32); 6] = [
    (1, 0x4B8FE0, 0x1D3E7A),
    (2, 0x5FBF7A, 0x1F5C3A),
    (3, 0x9B6FE0, 0x3E2A78),
    (4, 0xF0A050, 0x7A3A1A),
    (5, 0xE87FB0, 0x7A2A55),
    (6, 0x4FC3C8, 0x1A5560),
];

pub(super) fn seed_peer_qr_session(sink: Arc<MemorySink>) -> Session {
    let dyn_sink: Arc<dyn DiagnosticSink> = sink.clone();
    let mut session = seed_ready_chats_session(sink);
    session.my_user_id = Some(ME);
    let seq = AtomicU64::new(session.last_seq);
    let mut apply = |json: &str| {
        if let Some(owned) = copy_and_parse(json, &seq, &dyn_sink) {
            session.apply(owned);
        }
    };
    let user = |id: i64, first: &str, username: &str, phone: &str| {
        format!(
            r#"{{"@type":"updateUser","user":{{"@type":"user","id":{id},"first_name":"{first}","last_name":"","usernames":{{"@type":"usernames","active_usernames":["{username}"],"disabled_usernames":[],"editable_username":"{username}","collectible_usernames":[]}},"phone_number":"{phone}","status":{{"@type":"userStatusRecently"}},"is_contact":true,"type":{{"@type":"userTypeRegular"}}}}}}"#
        )
    };
    apply(&user(ME, "Avery", "averystone", "15550101"));
    apply(&user(FRIEND, "Maya", "mayachen", ""));
    apply(&format!(
        r#"{{"@type":"updateNewChat","chat":{{"id":{FRIEND},"title":"Maya","type":{{"@type":"chatTypePrivate","user_id":{FRIEND}}},"unread_count":0}}}}"#
    ));
    apply(&format!(
        r#"{{"@type":"updateSupergroup","supergroup":{{"@type":"supergroup","id":{GROUP_SUPERGROUP},"usernames":{{"@type":"usernames","active_usernames":["qiroreaders"],"disabled_usernames":[],"editable_username":"qiroreaders","collectible_usernames":[]}},"status":{{"@type":"chatMemberStatusCreator","is_anonymous":false,"is_member":true}},"member_count":42,"is_channel":false}}}}"#
    ));
    apply(&format!(
        r#"{{"@type":"updateNewChat","chat":{{"id":{GROUP_CHAT},"title":"Qiro Readers","type":{{"@type":"chatTypeSupergroup","supergroup_id":{GROUP_SUPERGROUP},"is_channel":false}},"unread_count":0,"permissions":{{"@type":"chatPermissions","can_change_info":true}}}}}}"#
    ));
    session.users_state.peer_qr.backdrops = Backdrops {
        list: BACKDROPS
            .iter()
            .map(|(id, center, edge)| ShareThemeBackdrop {
                id: *id,
                name: format!("demo-{id}"),
                center: Rgb::hex(*center),
                edge: Rgb::hex(*edge),
            })
            .collect(),
        stage: BackdropsStage::Ready {
            at: qiro::local_time::now_unix(),
        },
    };
    let root = super::super::demo::demo_media_allowlist();
    for (id, name) in [
        (MODEL_FILE, "demo-gift-model.tgs"),
        (SYMBOL_FILE, "demo-gift-symbol.tgs"),
    ] {
        let path = root.join(name);
        let json = super::super::demo::demo_file_json(id, &path.to_string_lossy(), true);
        if let Some(owned) = copy_and_parse(&json, &seq, &dyn_sink) {
            session.apply(owned);
        }
    }
    let count = std::env::var("QIRO_DEMO_PEER_QR_GIFTS")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(5);
    let (list, offset) = demo_gifts_page(0, count);
    session.users_state.peer_qr.gifts = ThemeGifts::listed(ThemeOwner::User(ME), list, offset);
    let theme = match std::env::var("QIRO_DEMO_PEER_QR_THEME").as_deref() {
        Ok("emoji") => Some(ShareTheme::Emoji {
            backdrop: BACKDROPS.get(2).map(|(id, _, _)| *id),
            emoji: vec![
                ThemeEmoji::Plain("🐱".into()),
                ThemeEmoji::Plain("🌸".into()),
            ],
        }),
        Ok("gift") => Some(ShareTheme::Gift(Box::new(ThemeGift {
            received_id: String::new(),
            ..demo_gift(1)
        }))),
        _ => None,
    };
    if let Some(theme) = theme {
        for owner in [
            ThemeOwner::User(ME),
            ThemeOwner::User(FRIEND),
            ThemeOwner::Supergroup(GROUP_SUPERGROUP),
        ] {
            session.users_state.peer_qr.keep_theme(owner, theme.clone());
        }
    }
    let price = std::env::var("QIRO_DEMO_PEER_QR_PRICE")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    session.settings.privacy_data.new_chat = Some(NewChatPrivacyState::Ready(NewChatPrivacy {
        allow_from_unknown: true,
        incoming_paid_message_star_count: price,
    }));
    session
}

fn sticker(file: i32) -> StickerContent {
    StickerContent {
        emoji: String::new(),
        width: 512,
        height: 512,
        format: StickerFormat::Tgs,
        file_id: FileId(file),
        thumb_file_id: None,
        thumb_width: 0,
        thumb_height: 0,
        is_premium: false,
        premium: None,
        set_id: 0,
    }
}

/// The `index`-th upgraded gift you own in the demo, on the backdrop of
/// the same index.
/// Demo gifts come in pages this long, so a short scroll reaches the next.
pub(super) const DEMO_GIFTS_PAGE: usize = 12;

/// Demo gifts `start..` of `total`, a page of them, and the offset of the
/// next page (empty after the last).
pub(super) fn demo_gifts_page(start: usize, total: usize) -> (Vec<ThemeGift>, String) {
    let end = start.saturating_add(DEMO_GIFTS_PAGE).min(total);
    let list = (start..end).map(demo_gift).collect();
    let offset = if end < total {
        format!("demo-{end}-{total}")
    } else {
        String::new()
    };
    (list, offset)
}

impl QiroApp {
    /// The demo has no server: the next page of gifts comes at once.
    pub(super) fn qr_demo_more_gifts(&mut self, now: i64) {
        let Some(gifts) = self
            .demo_session
            .as_mut()
            .map(|session| &mut session.users_state.peer_qr.gifts)
        else {
            return;
        };
        let Some(owner) = gifts.owner else {
            return;
        };
        let next = gifts.offset().strip_prefix("demo-").and_then(|rest| {
            let (start, total) = rest.split_once('-')?;
            Some((start.parse().ok()?, total.parse().ok()?))
        });
        let Some((start, total)) = next else {
            return;
        };
        if gifts.plan(owner, true, now).is_some() {
            let (list, offset) = demo_gifts_page(start, total);
            gifts.accept(list, offset, false);
        }
    }
}

pub(super) fn demo_gift(index: usize) -> ThemeGift {
    let (_, center, edge) = BACKDROPS
        .get(index % BACKDROPS.len())
        .copied()
        .unwrap_or((0, 0x4B8FE0, 0x1D3E7A));
    let symbol = SYMBOL_COLORS
        .get(index % SYMBOL_COLORS.len())
        .copied()
        .unwrap_or(0);
    ThemeGift {
        id: 7_001 + index as i64,
        slug: format!("LunarSnake-{}", 128 + index),
        received_id: format!("demo-gift-{index}"),
        name: format!("Lunar Snake #{}", 128 + index),
        center: Rgb::hex(center),
        edge: Rgb::hex(edge),
        symbol_color: Rgb::hex(symbol),
        model: Some(sticker(MODEL_FILE)),
        symbol: Some(sticker(SYMBOL_FILE)),
        files: Vec::new(),
    }
}

impl QiroApp {
    fn demo_profile_screenshot(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let user = match std::env::var("QIRO_DEMO_PEER_QR_SUBJECT").as_deref() {
            Ok("friend") => FRIEND,
            _ => ME,
        };
        self.open_profile_screenshot(user, cx);
        self.demo_qr_look(cx);
    }

    fn demo_peer_qr(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        match std::env::var("QIRO_DEMO_PEER_QR_SUBJECT").as_deref() {
            Ok("friend") => self.open_peer_qr_box(QrPeer::User(FRIEND), cx),
            Ok("group") => self.open_peer_qr_box(QrPeer::Chat(GROUP_CHAT), cx),
            Ok("invite") => self.open_invite_link_qr("https://t.me/+qiroreaders", cx),
            _ => self.open_qr_box(QrSubject::Peer(QrPeer::User(ME)), cx),
        }
        self.demo_qr_look(cx);
    }

    /// The box's look and open panel, from the environment.
    fn demo_qr_look(&mut self, cx: &mut Context<Self>) {
        let color = std::env::var("QIRO_DEMO_PEER_QR_COLOR")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .and_then(|index| BACKDROPS.get(index.checked_sub(1)?))
            .map(|(id, _, _)| SwatchKey::Backdrop(*id));
        if let Some(color) = color {
            self.qr_act(QrAction::PickColor(color), cx);
        }
        for emoji in std::env::var("QIRO_DEMO_PEER_QR_EMOJI")
            .unwrap_or_default()
            .split(',')
            .filter(|emoji| !emoji.is_empty())
        {
            let emoji = match emoji.parse() {
                Ok(id) => ThemeEmoji::Custom(id),
                Err(_) => ThemeEmoji::Plain(emoji.to_string()),
            };
            self.qr_act(QrAction::ToggleEmoji(emoji), cx);
        }
        let free = |permanent: bool| qiro::peer_qr::free::FreeCode {
            link: qiro::peer_qr::link::UserLinkData {
                url: "https://t.me/+free-demo".into(),
                expires_at: if permanent {
                    0
                } else {
                    qiro::local_time::now_unix() + 3_600
                },
            },
            can_permanent: true,
        };
        let mode = match std::env::var("QIRO_DEMO_PEER_QR_FREE").as_deref() {
            Ok("temporary") => Some(FreeMode::Temporary { code: free(false) }),
            Ok("permanent") => Some(FreeMode::Permanent { code: free(true) }),
            _ => None,
        };
        if let (Some(mode), Some(open)) = (mode, self.peer_qr.open.as_mut()) {
            open.state.free.mode = mode;
        }
        let gift = std::env::var("QIRO_DEMO_PEER_QR_GIFT")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .and_then(|index| index.checked_sub(1))
            .map(demo_gift);
        if let Some(gift) = gift {
            self.qr_act(QrAction::PickGift(Box::new(gift)), cx);
        }
        let panel = match std::env::var("QIRO_DEMO_PEER_QR_PANEL").as_deref() {
            Ok("colors") => Some(QrPanel::Colors),
            Ok("emoji") => Some(QrPanel::Emoji),
            Ok("gifts") => Some(QrPanel::Gifts),
            _ => None,
        };
        if let Some(panel) = panel {
            self.qr_act(QrAction::OpenPanel(panel), cx);
        }
        cx.notify();
    }
}
