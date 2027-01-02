//! Your own gifts for `ready-my-profile`: pinned and plain collectibles,
//! regular gifts and two collections (injected, no live Telegram).
//! `QIRO_DEMO_STORIES=gifts|collection|pick` opens the gifts page, its first
//! collection or "Add Gifts" over the profile.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::demo::{demo_file_json, demo_media_allowlist};
use gpui_kit::*;
use qiro::diagnostics::DiagnosticSink;
use qiro::gift_manage::{CollectionsFetch, parse_gift_collection};
use qiro::premium_hub::page_stage::PageStage;
use qiro::premium_hub::{ReceivedGift, ReceivedGifts, parse_received_gift};
use qiro::state::RequestPurpose;
use qiro::telegram::client::copy_and_parse;
use qiro::telegram::envelope::{ChatActiveStoriesView, MessageSender, StoryInfoView};
use serde_json::{Value, json};
use std::sync::Arc;

/// The collection with gifts in it, and the empty one.
const CARS: i32 = 11;
const EMPTY: i32 = 12;
/// Centre, edge, symbol and text of each collectible's backdrop.
const COLORS: [[i32; 4]; 6] = [
    [0x9A5ED2, 0x5E3E9E, 0x4A2C86, 0xDDC3F5],
    [0xE07B4A, 0xA3472A, 0x7E2F18, 0xFFD9C2],
    [0x6FB868, 0x3B7D46, 0x26592F, 0xD3F2CD],
    [0x4F94DC, 0x2D5FA3, 0x1C4580, 0xCBE2FA],
    [0xCFAE4C, 0x8E6F22, 0x664D10, 0xFAEBB8],
    [0x4DB8AE, 0x237B76, 0x125652, 0xC4F1EC],
];

fn sticker(file_id: i32, name: &str) -> Value {
    let path = demo_media_allowlist().join(name);
    let file = demo_file_json(file_id, &path.to_string_lossy(), true);
    let file: Value = serde_json::from_str(&file).unwrap_or_default();
    json!({"@type": "sticker", "id": file_id.to_string(), "set_id": "0", "width": 512,
        "height": 512, "emoji": "\u{1F381}", "format": {"@type": "stickerFormatTgs"},
        "full_type": {"@type": "stickerFullTypeRegular"}, "thumbnail": null, "sticker": file})
}

fn gifts(me: i64) -> Vec<Value> {
    let (model, symbol) = (
        sticker(7_310, "demo-gift-model.tgs"),
        sticker(7_311, "demo-gift-symbol.tgs"),
    );
    let rare = |per_mille: i32| json!({"@type": "upgradedGiftAttributeRarityPerMille", "per_mille": per_mille});
    let unique = (1..).zip(COLORS).map(|(n, [center, edge, ink, text])| {
        json!({"@type": "receivedGift", "received_gift_id": format!("u{n}"), "date": 1_760_000_000,
            "is_saved": n != 5, "is_pinned": n <= 2, "can_be_transferred": true,
            "transfer_star_count": 25, "collection_ids": if n <= 3 { vec![CARS] } else { vec![] },
            "gift": {"@type": "sentGiftUpgraded", "gift": {"@type": "upgradedGift",
                "id": n.to_string(), "title": "Low Rider", "name": format!("LowRider-{n}"),
                "number": 10_000 + n, "total_upgraded_count": 23_557, "max_upgraded_count": 23_950,
                "owner_id": {"@type": "messageSenderUser", "user_id": me},
                "value_currency": "USD", "value_amount": 9_600,
                "model": {"name": "Chevy 1964", "rarity": rare(30), "sticker": model},
                "symbol": {"name": "Star", "rarity": rare(5), "sticker": symbol},
                "backdrop": {"id": n, "name": "Amethyst", "rarity": rare(15), "colors": {
                    "center_color": center, "edge_color": edge, "symbol_color": ink, "text_color": text}}}}})
    });
    let regular = (1..=8).map(|n: i64| {
        json!({"@type": "receivedGift", "received_gift_id": format!("r{n}"), "date": 1_759_000_000,
            "sender_id": {"@type": "messageSenderUser", "user_id": 503},
            "is_saved": n != 2, "can_be_upgraded": n % 2 == 0, "can_be_saved": true,
            "sell_star_count": 20 * n,
            "text": {"@type": "formattedText", "text": "Happy birthday!", "entities": []},
            "gift": {"@type": "sentGiftRegular", "gift": {"@type": "gift", "id": (50 + n).to_string(),
                "star_count": 25 * n, "default_sell_star_count": 20 * n,
                "upgrade_star_count": if n % 2 == 0 { 100 } else { 0 }, "sticker": model}}})
    });
    unique.chain(regular).collect()
}

/// The collectibles of `me` alone.
pub(super) fn collectibles(me: i64) -> Vec<ReceivedGift> {
    let gifts = gifts(me);
    let unique = gifts.iter().take(COLORS.len());
    unique.filter_map(parse_received_gift).collect()
}

impl QiroApp {
    /// Gifts, collections and two active stories of `me`.
    pub(super) fn demo_own_gifts(&mut self, me: i64) {
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        let gifts = gifts(me);
        let info = session.request_for_user(RequestPurpose::GetUserFullInfo, me);
        let info = json!({"@type": "userFullInfo", "@extra": info.as_extra(),
            "bio": {"@type": "formattedText", "text": "Product designer, Berlin.", "entities": []},
            "birthdate": {"@type": "birthdate", "day": 5, "month": 5, "year": 1994},
            "gift_count": gifts.len()});
        let sink: Arc<dyn DiagnosticSink> = self.demo_ui.sink.clone();
        if let Some(owned) = copy_and_parse(&info.to_string(), &self.demo_ui.seq, &sink) {
            session.apply(owned);
        }
        let story = |story_id| StoryInfoView {
            story_id,
            date: 1_760_000_000,
            is_for_close_friends: false,
            is_live: false,
        };
        session.stories.tray.insert(
            me,
            ChatActiveStoriesView {
                chat_id: me,
                list: None,
                order: 1,
                max_read_story_id: 0,
                stories: vec![story(3), story(4)],
            },
        );
        session.payments.gifts_manage.collections_fetch = CollectionsFetch::Ready(
            [(CARS, "Cars", 3), (EMPTY, "Birthday", 0)]
                .iter()
                .filter_map(|(id, name, count)| {
                    parse_gift_collection(&json!({"@type": "giftCollection", "id": id,
                        "name": name, "gift_count": count}))
                })
                .collect(),
        );
    }

    /// The gifts page over the open profile, as `QIRO_DEMO_STORIES` names it.
    pub(super) fn demo_open_own_gifts(&mut self, page: &str, cx: &mut Context<Self>) {
        self.open_my_gifts(cx);
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        let Some(me) = session.my_user_id else {
            return;
        };
        let gifts = gifts(me);
        let received = &mut session.payments.hub.received;
        *received = ReceivedGifts::opened_for(MessageSender::User { user_id: me }, received.op);
        received.rows = gifts.iter().filter_map(parse_received_gift).collect();
        received.total = gifts.len() as i32;
        received.page = PageStage::Ready;
        if page != "gifts" {
            self.pick_gift_collection(CARS, cx);
        }
        if page == "pick" {
            self.begin_gift_pick(CARS, cx);
        }
    }
}
