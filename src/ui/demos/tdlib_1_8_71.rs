//! Screenshot demos for what TDLib 1.8.71 added (docs/decisions/tdlib-1-8-71.md),
//! all injected, no live Telegram:
//!
//! - `ready-bot-invite`: a chat with a bot someone invited the user to: the
//!   bot-invite bar (Block bot, Report Spam, who invited and who owns it)
//!   over the bot's `messageBotInvite` line.
//! - `ready-bot-invite-box`: the "Invite to Bot" box for a bot the user owns,
//!   two people ticked.
//! - `ready-bot-invite-profile`: that bot's info panel with "Invite to Bot".
//! - `ready-gift-on-chain`: on-chain gift service messages (an incoming
//!   on-chain offer, the user's own accepted one, a gift bought on-chain),
//!   text only.
//! - `ready-gift-card`: received gifts as cards, with the sender's comment as
//!   their message, and the confetti.
#![deny(clippy::indexing_slicing)]

use crate::ui::app::QiroApp;
use crate::ui::demo::{demo_file_json, demo_media_allowlist, seed_ready_chats_session};
use crate::ui::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::*;
use qiro::diagnostics::{DiagnosticSink, MemorySink};
use qiro::ids::{ChatId, MessageId};
use qiro::state::Session;
use qiro::telegram::client::copy_and_parse;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

register_demos![
    DemoSpec::ready(
        "ready-bot-invite",
        seed_bot_invite,
        "screenshot demo — bot invite bar and service message (TDLib 1.8.71)"
    ),
    DemoSpec::ready(
        "ready-bot-invite-box",
        seed_owned_bot,
        "screenshot demo — Invite to Bot box (TDLib 1.8.71)"
    )
    .setup(QiroApp::demo_invite_to_bot_box),
    DemoSpec::ready(
        "ready-bot-invite-profile",
        seed_owned_bot,
        "screenshot demo — an owned bot's profile with Invite to Bot (TDLib 1.8.71)"
    )
    .setup(QiroApp::demo_owned_bot_profile),
    DemoSpec::ready(
        "ready-gift-on-chain",
        seed_gift_on_chain,
        "screenshot demo — on-chain gift offers and origins (TDLib 1.8.71)"
    ),
    DemoSpec::ready(
        "ready-gift-card",
        seed_gift_card,
        "screenshot demo — received gift cards with a comment and confetti"
    ),
    DemoSpec::ready(
        "ready-gift-offers",
        seed_gift_offers,
        "screenshot demo — offers to buy a collectible: waiting, sent, accepted"
    ),
    DemoSpec::ready(
        "ready-gift-offer-accept",
        seed_gift_offers,
        "screenshot demo — accepting an offer to buy a collectible"
    )
    .setup(|app, _, cx| app.open_gift_offer_answer(ChatId(43), MessageId(930), true, cx)),
    DemoSpec::ready(
        "ready-gift-offer-reject",
        seed_gift_offers,
        "screenshot demo — rejecting an offer to buy a collectible"
    )
    .setup(|app, _, cx| app.open_gift_offer_answer(ChatId(43), MessageId(930), false, cx)),
    DemoSpec::ready(
        "ready-gift-offer-make",
        seed_gift_offers,
        "screenshot demo — offering a price for a collectible"
    )
    .setup(QiroApp::demo_make_gift_offer),
];

const BOT: i64 = 4_100;
const INVITER: i64 = 41;
const OWNER: i64 = 42;
const PEOPLE: [(i64, &str, &str); 4] = [
    (41, "Dana", "Levi"),
    (42, "Omer", "Katz"),
    (43, "Maya", "Cohen"),
    (44, "Noa", "Mizrahi"),
];

fn bot_user(id: i64, name: &str, owned: bool) -> String {
    format!(
        r#"{{"@type":"updateUser","user":{{"id":{id},"first_name":"{name}","last_name":"","usernames":{{"@type":"usernames","active_usernames":["helper_demo_bot"],"disabled_usernames":[],"editable_username":"helper_demo_bot","collectible_usernames":[]}},"type":{{"@type":"userTypeBot","can_be_edited":{owned},"can_join_groups":true,"can_read_all_group_messages":false,"has_main_web_app":false,"has_topics":false,"allows_users_to_create_topics":false,"can_manage_bots":false,"is_inline":false,"inline_query_placeholder":"","supports_guest_queries":false,"is_guard":false,"need_location":false,"can_connect_to_business":false,"can_be_added_to_attachment_menu":false,"active_user_count":0}}}}}}"#
    )
}

fn person(id: i64, first: &str, last: &str) -> String {
    format!(
        r#"{{"@type":"updateUser","user":{{"id":{id},"first_name":"{first}","last_name":"{last}","type":{{"@type":"userTypeRegular"}},"is_contact":true}}}}"#
    )
}

fn private_chat(id: i64, title: &str, order: i64, action_bar: &str) -> [String; 2] {
    [
        format!(
            r#"{{"@type":"updateNewChat","chat":{{"id":{id},"title":"{title}","type":{{"@type":"chatTypePrivate","user_id":{id}}},"unread_count":0,"can_be_reported":true,"action_bar":{action_bar}}}}}"#
        ),
        format!(
            r#"{{"@type":"updateChatPosition","chat_id":{id},"position":{{"@type":"chatPosition","list":{{"@type":"chatListMain"}},"order":"{order}","is_pinned":false}}}}"#
        ),
    ]
}

fn message(id: i64, chat: i64, outgoing: bool, sender: i64, content: &str) -> String {
    format!(
        r#"{{"@type":"updateNewMessage","message":{{"id":{id},"chat_id":{chat},"is_outgoing":{outgoing},"sender_id":{{"@type":"messageSenderUser","user_id":{sender}}},"date":1790632000,"content":{content}}}}}"#
    )
}

fn apply_all(session: &mut Session, sink: Arc<MemorySink>, jsons: &[String]) {
    let dyn_sink: Arc<dyn DiagnosticSink> = sink;
    let seq = AtomicU64::new(session.last_seq);
    for json in jsons {
        if let Some(owned) = copy_and_parse(json, &seq, &dyn_sink) {
            session.apply(owned);
        }
    }
}

/// The people and their chats, after the seed's own chats.
fn people() -> Vec<String> {
    let mut jsons = Vec::new();
    for (index, (id, first, last)) in PEOPLE.iter().enumerate() {
        jsons.push(person(*id, first, last));
        let order = 50 - i64::try_from(index).unwrap_or(0);
        jsons.extend(private_chat(*id, &format!("{first} {last}"), order, "null"));
    }
    jsons
}

fn seed_bot_invite(sink: Arc<MemorySink>) -> Session {
    let mut session = seed_ready_chats_session(sink.clone());
    let mut jsons = people();
    jsons.push(bot_user(BOT, "Helper Bot", false));
    jsons.extend(private_chat(
        BOT,
        "Helper Bot",
        60,
        &format!(
            r#"{{"@type":"chatActionBarBotInvite","can_unarchive":false,"inviter_user_id":{INVITER},"owner_user_id":{OWNER}}}"#
        ),
    ));
    jsons.push(message(
        900,
        BOT,
        false,
        BOT,
        &format!(r#"{{"@type":"messageBotInvite","inviter_user_id":{INVITER}}}"#),
    ));
    jsons.push(message(
        901,
        BOT,
        false,
        BOT,
        r#"{"@type":"messageText","text":{"@type":"formattedText","text":"Hi! Dana thought you might like me. Send /start to begin.","entities":[]}}"#,
    ));
    apply_all(&mut session, sink, &jsons);
    session.open_chat(ChatId(BOT));
    session
}

fn seed_owned_bot(sink: Arc<MemorySink>) -> Session {
    let mut session = seed_ready_chats_session(sink.clone());
    let mut jsons = people();
    jsons.push(bot_user(BOT, "Helper Bot", true));
    jsons.extend(private_chat(BOT, "Helper Bot", 60, "null"));
    apply_all(&mut session, sink, &jsons);
    session.open_chat(ChatId(BOT));
    session
}

fn gift(name: &str, number: i32) -> String {
    format!(
        r#"{{"@type":"upgradedGift","id":"77","regular_gift_id":"5","title":"{name}","name":"{name}-{number}","number":{number},"total_upgraded_count":100,"max_upgraded_count":1000}}"#
    )
}

fn seed_gift_on_chain(sink: Arc<MemorySink>) -> Session {
    let mut session = seed_ready_chats_session(sink.clone());
    let mut jsons = people();
    // 12.5 and 40 Grams, in their smallest units.
    let incoming = format!(
        r#"{{"@type":"messageUpgradedGiftOnChainPurchaseOffer","gift":{gift},"is_buyer":false,"state":{{"@type":"giftOnChainPurchaseOfferStatePending"}},"offer_address":"EQ-demo","gram_amount":"12500000000","fee_basis_points":500,"expiration_date":1790718400,"offer_message_id":0}}"#,
        gift = gift("PlushPepe", 1204),
    );
    let mine = format!(
        r#"{{"@type":"messageUpgradedGiftOnChainPurchaseOffer","gift":{gift},"is_buyer":true,"state":{{"@type":"giftOnChainPurchaseOfferStatePending"}},"offer_address":"EQ-demo2","gram_amount":"40000000000","fee_basis_points":500,"expiration_date":1790718400,"offer_message_id":0}}"#,
        gift = gift("SnoopDogg", 77),
    );
    let accepted = format!(
        r#"{{"@type":"messageUpgradedGiftOnChainPurchaseOffer","gift":{gift},"is_buyer":true,"state":{{"@type":"giftOnChainPurchaseOfferStateAccepted"}},"offer_address":"EQ-demo3","gram_amount":"40000000000","fee_basis_points":500,"expiration_date":1790718400,"offer_message_id":0}}"#,
        gift = gift("SnoopDogg", 78),
    );
    let declined = format!(
        r#"{{"@type":"messageUpgradedGiftOnChainPurchaseOffer","gift":{gift},"is_buyer":false,"state":{{"@type":"giftOnChainPurchaseOfferStateDeclined","refund_amount":"0"}},"offer_address":"EQ-demo4","gram_amount":"9000000000","fee_basis_points":500,"expiration_date":1790718400,"offer_message_id":0}}"#,
        gift = gift("PlushPepe", 1205),
    );
    jsons.push(message(910, 43, false, 43, &incoming));
    jsons.push(message(911, 43, true, 1, &mine));
    jsons.push(message(912, 43, true, 1, &accepted));
    jsons.push(message(913, 43, false, 43, &declined));
    apply_all(&mut session, sink, &jsons);
    session.open_chat(ChatId(43));
    session
}

fn seed_gift_card(sink: Arc<MemorySink>) -> Session {
    let mut session = seed_ready_chats_session(sink.clone());
    let me = *session.my_user_id.get_or_insert(777);
    let mut jsons = people();
    // Animated stickers, as real gifts have.
    let sticker = |id: i32, name: &str| {
        let path = demo_media_allowlist().join(name);
        let file = demo_file_json(id, &path.to_string_lossy(), true);
        format!(
            r#"{{"@type":"sticker","id":"{id}","set_id":"77","width":512,"height":512,"emoji":"🎁","format":{{"@type":"stickerFormatTgs"}},"full_type":{{"@type":"stickerFullTypeRegular","premium_animation":null}},"thumbnail":null,"sticker":{file}}}"#
        )
    };
    let plain = sticker(9201, "demo-sticker.tgs");
    let model = sticker(9202, "demo-gift-model.tgs");
    let symbol = sticker(9203, "demo-gift-symbol.tgs");
    let regular = format!(
        r#"{{"@type":"messageGift","gift":{{"@type":"gift","id":"5","star_count":50,"sticker":{plain}}},"sender_id":{{"@type":"messageSenderUser","user_id":43}},"receiver_id":{{"@type":"messageSenderUser","user_id":{me}}},"received_gift_id":"rg1","text":{{"@type":"formattedText","text":"","entities":[]}}}}"#
    );
    let unique = format!(
        r#"{{"@type":"messageUpgradedGift","gift":{{"@type":"upgradedGift","id":"77","regular_gift_id":"5","title":"Desk Calendar","name":"DeskCalendar-49442","number":49442,"model":{{"@type":"upgradedGiftModel","name":"Paper","sticker":{model}}},"symbol":{{"@type":"upgradedGiftSymbol","name":"Moon","sticker":{symbol}}},"backdrop":{{"@type":"upgradedGiftBackdrop","id":1,"name":"Onyx","colors":{{"@type":"upgradedGiftBackdropColors","center_color":3553080,"edge_color":1052688,"symbol_color":9211020,"text_color":16777215}}}}}},"sender_id":{{"@type":"messageSenderUser","user_id":43}},"receiver_id":{{"@type":"messageSenderUser","user_id":{me}}},"origin":{{"@type":"upgradedGiftOriginTransfer"}},"received_gift_id":"rg2","text":{{"@type":"formattedText","text":"Happy birthday!","entities":[]}}}}"#
    );
    jsons.push(message(920, 43, false, 43, &regular));
    jsons.push(message(921, 43, false, 43, &unique));
    apply_all(&mut session, sink, &jsons);
    session.open_chat(ChatId(43));
    session
}

/// `messageUpgradedGiftPurchaseOffer` of a gift owned by `owner`.
fn gift_offer(owner: i64, state: &str, price: &str) -> String {
    let sticker = |id: i32, name: &str| {
        let path = demo_media_allowlist().join(name);
        let file = demo_file_json(id, &path.to_string_lossy(), true);
        format!(
            r#"{{"@type":"sticker","id":"{id}","set_id":"77","width":512,"height":512,"emoji":"🎁","format":{{"@type":"stickerFormatTgs"}},"full_type":{{"@type":"stickerFullTypeRegular","premium_animation":null}},"thumbnail":null,"sticker":{file}}}"#
        )
    };
    let model = sticker(9202, "demo-gift-model.tgs");
    let symbol = sticker(9203, "demo-gift-symbol.tgs");
    let ends = qiro::local_time::now_unix() + 23 * 3600 + 11 * 60;
    let rare =
        |n: i32| format!(r#"{{"@type":"upgradedGiftAttributeRarityPerMille","per_mille":{n}}}"#);
    let (r1, r2, r3) = (rare(15), rare(4), rare(20));
    format!(
        r#"{{"@type":"messageUpgradedGiftPurchaseOffer","gift":{{"@type":"upgradedGift","id":"77","regular_gift_id":"5","title":"Desk Calendar","name":"DeskCalendar-49442","number":49442,"owner_id":{{"@type":"messageSenderUser","user_id":{owner}}},"can_send_purchase_offer":true,"value_currency":"USD","value_amount":1900,"value_usd_amount":1900,"model":{{"@type":"upgradedGiftModel","name":"Paper","sticker":{model},"rarity":{r1}}},"symbol":{{"@type":"upgradedGiftSymbol","name":"Moon","sticker":{symbol},"rarity":{r2}}},"backdrop":{{"@type":"upgradedGiftBackdrop","id":1,"name":"Onyx","colors":{{"@type":"upgradedGiftBackdropColors","center_color":3553080,"edge_color":1052688,"symbol_color":9211020,"text_color":16777215}},"rarity":{r3}}}}},"state":{{"@type":"giftPurchaseOfferState{state}"}},"price":{price},"expiration_date":{ends}}}"#
    )
}

fn seed_gift_offers(sink: Arc<MemorySink>) -> Session {
    let mut session = seed_ready_chats_session(sink.clone());
    let me = *session.my_user_id.get_or_insert(777);
    let stars = r#"{"@type":"giftResalePriceStar","star_count":1500}"#;
    let grams = r#"{"@type":"giftResalePriceGram","gram_cent_count":1250}"#;
    let mut jsons = people();
    jsons.push(message(
        928,
        43,
        false,
        43,
        &gift_offer(me, "Accepted", stars),
    ));
    jsons.push(message(
        929,
        43,
        true,
        me,
        &gift_offer(43, "Pending", grams),
    ));
    jsons.push(message(
        930,
        43,
        false,
        43,
        &gift_offer(me, "Pending", stars),
    ));
    apply_all(&mut session, sink, &jsons);
    session.open_chat(ChatId(43));
    session
}

impl QiroApp {
    /// The offer box for the gift of the demo's own offer (43 owns it).
    pub(in crate::ui) fn demo_make_gift_offer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let gift = self
            .session()
            .and_then(|s| s.histories.get(&43)?.messages.get(&929))
            .and_then(|message| match &message.content {
                qiro::telegram::envelope::MessageContent::Action(action) => {
                    action.waiting_offer().map(|offer| offer.gift.clone())
                }
                _ => None,
            });
        if let Some(gift) = gift {
            self.open_gift_offer(&gift, window, cx);
        }
    }

    fn demo_owned_bot_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_info_panel_target(qiro::state::InfoPanelTarget::User(BOT), window, cx);
        cx.notify();
    }

    fn demo_invite_to_bot_box(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.open_invite_to_bot(BOT, cx)
            && let Some(invite) = self.dialogs.invite_to_bot.as_mut()
        {
            invite.toggle(43);
            invite.toggle(41);
        }
        cx.notify();
    }
}
