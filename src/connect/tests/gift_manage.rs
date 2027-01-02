//! Connect-driver tests: received-gift management and sending gifts
//! (recorded JSON, nothing live, no Stars move).
use super::super::*;
use super::*;
use crate::diagnostics::{DiagnosticSink, MemorySink};
use crate::gift_manage::GiftTab;
use crate::ids::ChatId;
use crate::platform::MemorySecretStore;
use crate::premium_hub::StarAmount;
use crate::state::{PaymentsPurpose, RequestPurpose};
use crate::telegram::client::copy_and_parse;
use crate::telegram::envelope::MessageSender;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

type Recorder = Arc<RecordingSender>;
type Parts = (
    ConnectDriver<Recorder>,
    Recorder,
    Arc<dyn DiagnosticSink>,
    AtomicU64,
);

fn parts() -> Parts {
    let (_dir, prepared) = prepared_tmp(&MemorySecretStore::new());
    let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
    let recorder = Arc::new(RecordingSender::new());
    let seq = AtomicU64::new(0);
    let mut driver = ready_driver(&recorder, prepared, &sink, &seq);
    driver.session.my_user_id = Some(7);
    (driver, recorder, sink, seq)
}

fn feed(p: &mut Parts, json: Value) {
    let (driver, _, sink, seq) = p;
    driver
        .ingest(copy_and_parse(&json.to_string(), seq, sink).unwrap())
        .unwrap();
}

fn count(recorder: &RecordingSender, type_name: &str) -> usize {
    recorder
        .snapshot()
        .iter()
        .filter(|json| serde_json::from_str::<Value>(json).is_ok_and(|v| v["@type"] == type_name))
        .count()
}

fn received(id: &str, extra: Value) -> Value {
    let mut gift = json!({
        "@type": "receivedGift", "received_gift_id": id, "date": 5, "is_saved": true,
        "gift": {"@type": "sentGiftUpgraded", "gift": {
            "@type": "upgradedGift", "title": "Plush Pepe", "number": 4}},
    });
    for (k, v) in extra.as_object().unwrap() {
        gift[k] = v.clone();
    }
    gift
}

fn regular(id: &str, extra: Value) -> Value {
    let mut gift = json!({
        "@type": "receivedGift", "received_gift_id": id, "date": 5, "is_saved": true,
        "can_be_upgraded": true,
        "gift": {"@type": "sentGiftRegular", "gift": {
            "@type": "gift", "id": "9", "star_count": 100, "upgrade_star_count": 30}},
    });
    for (k, v) in extra.as_object().unwrap() {
        gift[k] = v.clone();
    }
    gift
}

/// Open my own gifts list and answer it with `gifts`.
fn open_my_gifts(p: &mut Parts, gifts: Vec<Value>) {
    let extra =
        p.0.open_received_gifts(MessageSender::User { user_id: 7 })
            .unwrap();
    let total = gifts.len();
    feed(
        p,
        json!({"@type": "receivedGifts", "@extra": extra.as_extra(), "total_count": total,
            "next_offset": "", "gifts": gifts}),
    );
}

fn add_chat(p: &mut Parts, json: Value) {
    feed(p, json);
}

#[test]
fn opening_my_gifts_loads_collections_and_limits_once() {
    let mut p = parts();
    open_my_gifts(&mut p, vec![received("a", json!({}))]);
    assert_eq!(count(&p.1, "getGiftCollections"), 1);
    assert_eq!(
        count(&p.1, "getOption"),
        crate::gift_manage::GiftOption::ALL.len()
    );
    let sent = sent_request(&p.1, "getGiftCollections");
    assert_eq!(sent["owner_id"]["user_id"], 7);
    feed(
        &mut p,
        json!({"@type": "giftCollections", "@extra": sent["@extra"], "collections": [
            {"@type": "giftCollection", "id": 4, "name": "Cats", "gift_count": 1}]}),
    );
    assert_eq!(p.0.session.payments.gifts_manage.collections().len(), 1);
    // The limit options land by name.
    let option =
        p.1.snapshot()
            .iter()
            .filter_map(|j| serde_json::from_str::<Value>(j).ok())
            .find(|v| v["name"] == "pinned_gift_count_max")
            .unwrap();
    feed(
        &mut p,
        json!({"@type": "optionValueInteger", "@extra": option["@extra"], "value": "3"}),
    );
    assert_eq!(p.0.session.payments.gifts_manage.limits.pinned(), 3);
    // Reopening does not ask for the options again.
    open_my_gifts(&mut p, vec![]);
    assert_eq!(
        count(&p.1, "getOption"),
        crate::gift_manage::GiftOption::ALL.len()
    );
}

#[test]
fn pinning_sends_the_whole_order_and_respects_the_limit() {
    let mut p = parts();
    open_my_gifts(
        &mut p,
        vec![
            received("a", json!({"is_pinned": true})),
            received("b", json!({})),
            regular("r", json!({})),
        ],
    );
    // A regular gift cannot be pinned.
    assert!(p.0.set_gift_pinned("r", true).is_err());
    // Already pinned: cannot be pinned again.
    assert!(p.0.set_gift_pinned("a", true).is_err());
    let extra = p.0.set_gift_pinned("b", true).unwrap();
    let sent = sent_request(&p.1, "setPinnedGifts");
    assert_eq!(sent["received_gift_ids"], json!(["a", "b"]));
    // One mutation at a time.
    assert!(p.0.set_gift_pinned("a", false).is_err());
    feed(&mut p, json!({"@type": "ok", "@extra": extra.as_extra()}));
    assert!(!p.0.session.payments.hub.received.op.is_mutating());
    // The list refetches from the server (never optimistic).
    assert_eq!(count(&p.1, "getReceivedGifts"), 2);
    // At the limit a new pin is refused, an unpin still works.
    p.0.session.payments.gifts_manage.limits.pinned_max = Some(1);
    assert!(p.0.set_gift_pinned("b", true).is_err());
    p.0.set_gift_pinned("a", false).unwrap();
    assert_eq!(
        sent_request(&p.1, "setPinnedGifts")["received_gift_ids"],
        json!([])
    );
}

#[test]
fn pinning_is_refused_inside_a_collection() {
    let mut p = parts();
    open_my_gifts(&mut p, vec![received("b", json!({}))]);
    let sent = sent_request(&p.1, "getGiftCollections");
    feed(
        &mut p,
        json!({"@type": "giftCollections", "@extra": sent["@extra"], "collections": [
            {"@type": "giftCollection", "id": 4, "name": "Cats", "gift_count": 1}]}),
    );
    p.0.select_gift_collection(4).unwrap();
    assert_eq!(sent_request(&p.1, "getReceivedGifts")["collection_id"], 4);
    let extra = sent_request(&p.1, "getReceivedGifts")["@extra"].clone();
    feed(
        &mut p,
        json!({"@type": "receivedGifts", "@extra": extra, "total_count": 1,
            "next_offset": "", "gifts": [received("b", json!({"collection_ids": [4]}))]}),
    );
    assert!(p.0.set_gift_pinned("b", true).is_err());
    // Unknown collections cannot be selected.
    assert!(p.0.select_gift_collection(99).is_err());
    assert!(p.0.select_gift_collection(4).unwrap().is_none());
}

#[test]
fn upgrade_costs_are_taken_from_the_gift_and_balance_is_checked() {
    let mut p = parts();
    open_my_gifts(
        &mut p,
        vec![
            regular("r", json!({})),
            regular("prepaid", json!({"prepaid_upgrade_star_count": 30})),
            received("u", json!({})),
        ],
    );
    // Not upgradable: a collectible.
    assert!(p.0.upgrade_received_gift("u", false).is_err());
    // Too poor.
    p.0.session.payments.hub.balance = Some(StarAmount {
        stars: 10,
        nanos: 0,
    });
    assert!(p.0.upgrade_received_gift("r", false).is_err());
    assert_eq!(count(&p.1, "upgradeGift"), 0);
    // Prepaid upgrades are free whatever the balance.
    let extra = p.0.upgrade_received_gift("prepaid", true).unwrap();
    let sent = sent_request(&p.1, "upgradeGift");
    assert_eq!(sent["star_count"], 0);
    assert_eq!(sent["keep_original_details"], true);
    feed(
        &mut p,
        json!({"@type": "upgradeGiftResult", "@extra": extra.as_extra(),
            "gift": {"@type": "upgradedGift", "title": "Plush Pepe", "number": 12}}),
    );
    let manage = &p.0.session.payments.gifts_manage;
    assert_eq!(manage.note.as_deref(), Some("Upgraded to Plush Pepe #12."));
    assert!(!p.0.session.payments.hub.received.op.is_mutating());
    // Enough Stars: the paid upgrade sends the gift's price.
    p.0.session.payments.hub.balance = Some(StarAmount {
        stars: 50,
        nanos: 0,
    });
    p.0.upgrade_received_gift("r", false).unwrap();
    assert_eq!(sent_request(&p.1, "upgradeGift")["star_count"], 30);
}

#[test]
fn transfer_needs_a_readable_recipient_and_the_gifts_price() {
    let mut p = parts();
    add_chat(
        &mut p,
        json!({"@type":"updateNewChat","chat":{"id":7,"title":"Saved Messages","type":{"@type":"chatTypePrivate","user_id":7},"unread_count":0}}),
    );
    add_chat(
        &mut p,
        json!({"@type":"updateNewChat","chat":{"id":21,"title":"Ann","type":{"@type":"chatTypePrivate","user_id":21},"unread_count":0}}),
    );
    add_chat(
        &mut p,
        json!({"@type":"updateNewChat","chat":{"id":-100,"title":"News","type":{"@type":"chatTypeSupergroup","supergroup_id":100,"is_channel":true},"unread_count":0}}),
    );
    add_chat(
        &mut p,
        json!({"@type":"updateNewChat","chat":{"id":-200,"title":"Group","type":{"@type":"chatTypeBasicGroup","basic_group_id":200},"unread_count":0}}),
    );
    open_my_gifts(
        &mut p,
        vec![
            received(
                "u",
                json!({"can_be_transferred": true, "transfer_star_count": 25}),
            ),
            received(
                "locked",
                json!({"can_be_transferred": true, "next_transfer_date": 2_000_000_000_i64}),
            ),
            received("fixed", json!({"can_be_transferred": false})),
        ],
    );
    // Not to myself, not to a group, not for a locked or fixed gift.
    assert!(p.0.transfer_received_gift("u", ChatId(7)).is_err());
    assert!(p.0.transfer_received_gift("u", ChatId(-200)).is_err());
    assert!(p.0.transfer_received_gift("locked", ChatId(21)).is_err());
    assert!(p.0.transfer_received_gift("fixed", ChatId(21)).is_err());
    p.0.session.payments.hub.balance = Some(StarAmount { stars: 5, nanos: 0 });
    assert!(p.0.transfer_received_gift("u", ChatId(21)).is_err());
    assert_eq!(count(&p.1, "transferGift"), 0);
    p.0.session.payments.hub.balance = Some(StarAmount {
        stars: 25,
        nanos: 0,
    });
    let extra = p.0.transfer_received_gift("u", ChatId(-100)).unwrap();
    let sent = sent_request(&p.1, "transferGift");
    assert_eq!(sent["new_owner_id"]["@type"], "messageSenderChat");
    assert_eq!(sent["new_owner_id"]["chat_id"], -100);
    assert_eq!(sent["star_count"], 25);
    feed(&mut p, json!({"@type": "ok", "@extra": extra.as_extra()}));
    let hub = &p.0.session.payments.hub;
    assert!(!hub.received.op.is_mutating() && hub.received.view.selected().is_none());
}

#[test]
fn resale_price_must_be_in_range_and_removal_needs_a_listing() {
    let mut p = parts();
    open_my_gifts(
        &mut p,
        vec![
            received("sale", json!({"next_resale_date": 10})),
            received("none", json!({})),
            received(
                "listed",
                json!({"next_resale_date": 10, "gift": {"@type": "sentGiftUpgraded",
                "gift": {"@type": "upgradedGift", "title": "X", "number": 1,
                    "resale_parameters": {"star_count": 500, "gram_only": false}}}}),
            ),
        ],
    );
    assert!(
        p.0.set_received_gift_resale_price("none", Some(500))
            .is_err()
    );
    assert!(
        p.0.set_received_gift_resale_price("sale", Some(10))
            .is_err()
    );
    assert!(p.0.set_received_gift_resale_price("sale", None).is_err());
    {
        let view = &mut p.0.session.payments.hub.received.view;
        view.select(Some("sale".into()));
        view.set_form(Some(crate::premium_hub::gift_view::GiftForm::resale()));
    }
    let extra =
        p.0.set_received_gift_resale_price("sale", Some(500))
            .unwrap();
    let sent = sent_request(&p.1, "setGiftResalePrice");
    assert_eq!(sent["price"]["star_count"], 500);
    // The form that sent it is the one its answer closes; the panel stays.
    feed(&mut p, json!({"@type": "ok", "@extra": extra.as_extra()}));
    let view = &p.0.session.payments.hub.received.view;
    assert_eq!((view.form(), view.selected()), (None, Some("sale")));
    p.0.set_received_gift_resale_price("listed", None).unwrap();
    assert!(sent_request(&p.1, "setGiftResalePrice")["price"].is_null());
}

#[test]
fn collections_are_created_renamed_filled_and_deleted() {
    let mut p = parts();
    open_my_gifts(
        &mut p,
        vec![
            received("a", json!({"collection_ids": [4]})),
            received("b", json!({})),
        ],
    );
    let list = sent_request(&p.1, "getGiftCollections");
    feed(
        &mut p,
        json!({"@type": "giftCollections", "@extra": list["@extra"], "collections": [
            {"@type": "giftCollection", "id": 4, "name": "Cats", "gift_count": 1}]}),
    );
    assert!(p.0.create_gift_collection("   ").is_err());
    assert!(p.0.create_gift_collection("far too long a name").is_err());
    let extra = p.0.create_gift_collection(" Dogs ").unwrap();
    assert_eq!(sent_request(&p.1, "createGiftCollection")["name"], "Dogs");
    let before = count(&p.1, "getGiftCollections");
    feed(
        &mut p,
        json!({"@type": "giftCollection", "@extra": extra.as_extra(), "id": 5, "name": "Dogs", "gift_count": 0}),
    );
    // The answer marks both lists stale; the same ingest refetches them.
    assert!(
        !p.0.session
            .payments
            .gifts_manage
            .collections_fetch
            .is_stale()
    );
    assert_eq!(count(&p.1, "getGiftCollections"), before + 1);
    // The new one opens, empty; back to all the gifts.
    assert_eq!(p.0.session.payments.gifts_manage.active_collection, 5);
    open_my_gifts(
        &mut p,
        vec![
            received("a", json!({"collection_ids": [4]})),
            received("b", json!({})),
        ],
    );
    let list = sent_request(&p.1, "getGiftCollections");
    feed(
        &mut p,
        json!({"@type": "giftCollections", "@extra": list["@extra"], "collections": [
            {"@type": "giftCollection", "id": 4, "name": "Cats", "gift_count": 1},
            {"@type": "giftCollection", "id": 5, "name": "Dogs", "gift_count": 0}]}),
    );

    // Add only when absent, remove only when present.
    assert!(p.0.change_gift_collection(4, "a", true).is_err());
    assert!(p.0.change_gift_collection(4, "b", false).is_err());
    assert!(p.0.change_gift_collection(99, "b", true).is_err());
    let extra = p.0.change_gift_collection(4, "b", true).unwrap();
    let sent = sent_request(&p.1, "addGiftCollectionGifts");
    assert_eq!(sent["collection_id"], 4);
    assert_eq!(sent["received_gift_ids"], json!(["b"]));
    feed(
        &mut p,
        json!({"@type": "giftCollection", "@extra": extra.as_extra(), "id": 4, "name": "Cats", "gift_count": 2}),
    );
    p.0.change_gift_collection(4, "a", false).unwrap();
    assert_eq!(count(&p.1, "removeGiftCollectionGifts"), 1);
    p.0.session.payments.hub.received.op = crate::state::fetch::ListOp::Idle;

    assert!(p.0.rename_gift_collection(4, "").is_err());
    p.0.rename_gift_collection(4, "Kittens").unwrap();
    assert_eq!(
        sent_request(&p.1, "setGiftCollectionName")["name"],
        "Kittens"
    );
    p.0.session.payments.hub.received.op = crate::state::fetch::ListOp::Idle;
    assert!(p.0.delete_gift_collection(99).is_err());
    let extra = p.0.delete_gift_collection(4).unwrap();
    feed(&mut p, json!({"@type": "ok", "@extra": extra.as_extra()}));
    assert_eq!(p.0.session.payments.gifts_manage.active_collection, 0);
}

/// A list of your gifts "a" and "b" with the collection 4, "a" in it.
fn open_with_a_collection(p: &mut Parts) {
    open_my_gifts(
        p,
        vec![
            received("a", json!({"collection_ids": [4]})),
            received("b", json!({})),
        ],
    );
    let list = sent_request(&p.1, "getGiftCollections");
    feed(
        p,
        json!({"@type": "giftCollections", "@extra": list["@extra"], "collections": [
            {"@type": "giftCollection", "id": 4, "name": "Cats", "gift_count": 1}]}),
    );
}

#[test]
fn a_created_collection_is_the_one_shown() {
    let mut p = parts();
    open_with_a_collection(&mut p);
    let extra = p.0.create_gift_collection("Dogs").unwrap();
    feed(
        &mut p,
        json!({"@type": "giftCollection", "@extra": extra.as_extra(), "id": 9, "name": "Dogs", "gift_count": 0}),
    );
    let payments = &p.0.session.payments;
    assert_eq!(payments.gifts_manage.active_collection, 9);
    assert!(payments.gifts_manage.collection(9).is_some());
    assert!(payments.hub.received.rows.is_empty());
    assert!(payments.hub.received.op.is_stale(), "it is asked for next");
}

#[test]
fn deleting_another_collection_keeps_the_open_one() {
    let mut p = parts();
    open_with_a_collection(&mut p);
    let extra = p.0.delete_gift_collection(4).unwrap();
    p.0.session.payments.gifts_manage.active_collection = 7;
    feed(&mut p, json!({"@type": "ok", "@extra": extra.as_extra()}));
    assert_eq!(p.0.session.payments.gifts_manage.active_collection, 7);
}

#[test]
fn picked_gifts_go_in_and_unpicked_ones_out() {
    let mut p = parts();
    open_with_a_collection(&mut p);
    let rows = p.0.session.payments.hub.received.rows.clone();
    p.0.begin_gift_pick(4).unwrap();
    let all = sent_request(&p.1, "getReceivedGifts");
    assert_eq!(all["collection_id"], 0, "picked from every gift");
    let pick = p.0.session.payments.hub.received.pick.as_mut().unwrap();
    rows.iter().for_each(|gift| pick.toggle(gift));
    p.0.save_gift_pick().unwrap();
    let added = sent_request(&p.1, "addGiftCollectionGifts");
    assert_eq!(added["received_gift_ids"], json!(["b"]));
    let removed = sent_request(&p.1, "removeGiftCollectionGifts");
    assert_eq!(removed["received_gift_ids"], json!(["a"]));
    assert!(p.0.session.payments.hub.received.pick.is_none());
}

#[test]
fn a_dragged_gift_takes_the_place_of_the_one_it_is_dropped_on() {
    let mut p = parts();
    open_with_a_collection(&mut p);
    assert!(p.0.move_gift("b", "a").is_err(), "nothing is pinned");
    p.0.session.payments.gifts_manage.active_collection = 4;
    p.0.move_gift("b", "a").unwrap();
    let sent = sent_request(&p.1, "reorderGiftCollectionGifts");
    assert_eq!(sent["received_gift_ids"], json!(["b", "a"]));
    let rows = &p.0.session.payments.hub.received.rows;
    let ids: Vec<_> = rows.iter().map(|gift| gift.id.as_str()).collect();
    assert_eq!(ids, ["b", "a"]);
}

#[test]
fn deleting_a_gift_sends_delete_gift_and_removes_it_on_ok() {
    let mut p = parts();
    open_my_gifts(
        &mut p,
        vec![
            regular("a", json!({"can_be_deleted": true})),
            regular("b", json!({})),
            received("c", json!({"can_be_deleted": true})),
        ],
    );
    p.0.session
        .payments
        .hub
        .received
        .view
        .select(Some("a".into()));
    // Only a gift TDLib marks deletable, and only one that is listed.
    assert!(p.0.delete_received_gift("b").is_err());
    assert!(p.0.delete_received_gift("zzz").is_err());
    assert_eq!(count(&p.1, "deleteGift"), 0);
    let extra = p.0.delete_received_gift("a").unwrap();
    let sent = sent_request(&p.1, "deleteGift");
    assert_eq!(sent["received_gift_id"], "a");
    assert!(p.0.session.payments.hub.received.op.is_mutating());
    // Nothing is optimistic: the gift stays until the answer.
    assert_eq!(p.0.session.payments.hub.received.rows.len(), 3);
    feed(&mut p, json!({"@type": "ok", "@extra": extra.as_extra()}));
    let hub = &p.0.session.payments.hub;
    assert!(!hub.received.op.is_mutating());
    assert_eq!(
        hub.received
            .rows
            .iter()
            .map(|g| g.id.as_str())
            .collect::<Vec<_>>(),
        ["b", "c"]
    );
    assert_eq!(hub.received.total, 2);
    assert_eq!(hub.received.view.selected(), None);
    // The toast is a one-shot, and the server's list is refetched.
    assert!(p.0.session.payments.gifts_manage.deleted());
    // ...so the driver asked for the list again, right after the answer.
    assert_eq!(count(&p.1, "getReceivedGifts"), 2);
}

#[test]
fn a_failed_delete_keeps_the_gift_and_says_why() {
    let mut p = parts();
    open_my_gifts(&mut p, vec![regular("a", json!({"can_be_deleted": true}))]);
    let extra = p.0.delete_received_gift("a").unwrap();
    feed(
        &mut p,
        json!({"@type": "error", "@extra": extra.as_extra(), "code": 400, "message": "SAVED_ID_INVALID"}),
    );
    let hub = &p.0.session.payments.hub;
    assert!(!hub.received.op.is_mutating());
    assert_eq!(hub.received.rows.len(), 1);
    assert!(
        p.0.session
            .payments
            .gifts_manage
            .note
            .as_deref()
            .is_some_and(|n| n.starts_with("Couldn't delete the gift"))
    );
}

#[test]
fn deleting_is_refused_on_other_peoples_gifts() {
    let mut p = parts();
    let extra =
        p.0.open_received_gifts(MessageSender::User { user_id: 99 })
            .unwrap();
    feed(
        &mut p,
        json!({"@type": "receivedGifts", "@extra": extra.as_extra(), "total_count": 1,
            "next_offset": "", "gifts": [regular("a", json!({"can_be_deleted": true}))]}),
    );
    assert!(p.0.delete_received_gift("a").is_err());
}

#[test]
fn owner_actions_are_refused_on_other_peoples_gifts() {
    let mut p = parts();
    let extra =
        p.0.open_received_gifts(MessageSender::User { user_id: 99 })
            .unwrap();
    feed(
        &mut p,
        json!({"@type": "receivedGifts", "@extra": extra.as_extra(), "total_count": 1,
            "next_offset": "", "gifts": [received("a", json!({"can_be_transferred": true,
                "next_resale_date": 10}))]}),
    );
    assert!(p.0.set_gift_pinned("a", true).is_err());
    assert!(p.0.create_gift_collection("Mine").is_err());
    assert!(p.0.set_received_gift_resale_price("a", Some(500)).is_err());
}

fn open_send_dialog(p: &mut Parts) {
    add_chat(
        p,
        json!({"@type":"updateNewChat","chat":{"id":21,"title":"Ann","type":{"@type":"chatTypePrivate","user_id":21},"unread_count":0}}),
    );
    p.0.open_send_gift(ChatId(21)).unwrap();
    let sent = sent_request(&p.1, "getAvailableGifts");
    feed(
        p,
        json!({"@type": "availableGifts", "@extra": sent["@extra"], "gifts": [
            {"@type": "availableGift", "resale_count": 0, "gift": {
                "@type": "gift", "id": "55", "star_count": 50, "upgrade_star_count": 20}},
            {"@type": "availableGift", "resale_count": 0, "gift": {
                "@type": "gift", "id": "56", "star_count": 90, "upgrade_star_count": 0,
                "overall_limits": {"remaining_count": 0, "total_count": 10}}},
        ]}),
    );
}

#[test]
fn an_own_collectible_is_given_from_the_send_dialog_and_leaves_the_profile() {
    let mut p = parts();
    let gift = || {
        received(
            "u",
            json!({"can_be_transferred": true, "transfer_star_count": 25}),
        )
    };
    open_my_gifts(&mut p, vec![gift(), received("other", json!({}))]);
    open_send_dialog(&mut p);
    let asked = |p: &Parts| -> Value {
        let sent = p.1.snapshot();
        let last = sent
            .iter()
            .rev()
            .find(|json| json.contains("getReceivedGifts"));
        serde_json::from_str(last.unwrap()).unwrap()
    };
    let first = asked(&p);
    assert_eq!(first["exclude_upgraded"], false);
    assert_eq!(first["exclude_unlimited"], true);
    feed(
        &mut p,
        json!({"@type": "receivedGifts", "@extra": first["@extra"], "total_count": 2,
            "next_offset": "more", "gifts": [gift()]}),
    );
    // The next page is asked only while the tab is shown, and once.
    let before = count(&p.1, "getReceivedGifts");
    p.0.load_my_collectibles();
    assert_eq!(count(&p.1, "getReceivedGifts"), before);
    p.0.session.payments.gifts_manage.send.set_tab(GiftTab::My);
    p.0.load_my_collectibles();
    p.0.load_my_collectibles();
    assert_eq!(count(&p.1, "getReceivedGifts"), before + 1);
    assert_eq!(asked(&p)["offset"], "more");

    p.0.session.payments.hub.balance = Some(StarAmount { stars: 5, nanos: 0 });
    assert!(p.0.give_my_collectible("u").is_err());
    p.0.session.payments.hub.balance = Some(StarAmount {
        stars: 25,
        nanos: 0,
    });
    assert!(p.0.give_my_collectible("missing").is_err());
    let extra = p.0.give_my_collectible("u").unwrap();
    assert!(p.0.give_my_collectible("u").is_err(), "one at a time");
    let sent = sent_request(&p.1, "transferGift");
    assert_eq!(sent["new_owner_id"]["user_id"], 21);
    assert_eq!(sent["star_count"], 25);
    feed(&mut p, json!({"@type": "ok", "@extra": extra.as_extra()}));
    let payments = &p.0.session.payments;
    assert!(!payments.gifts_manage.send.is_open());
    let left: Vec<_> = payments.hub.received.rows.iter().map(|g| &g.id).collect();
    assert_eq!(left, ["other"]);
}

#[test]
fn sending_a_gift_needs_an_open_dialog_a_sendable_gift_and_enough_stars() {
    let mut p = parts();
    // Nothing is requested for a group or before the dialog is open.
    assert!(p.0.send_star_gift(55, "", false, false).is_err());
    add_chat(
        &mut p,
        json!({"@type":"updateNewChat","chat":{"id":-200,"title":"Group","type":{"@type":"chatTypeBasicGroup","basic_group_id":200},"unread_count":0}}),
    );
    assert!(p.0.open_send_gift(ChatId(-200)).is_err());
    assert_eq!(count(&p.1, "getAvailableGifts"), 0);

    open_send_dialog(&mut p);
    let send = &p.0.session.payments.gifts_manage.send;
    assert!(send.is_open() && send.gifts().len() == 2);
    assert_eq!(count(&p.1, "getPremiumGiftPaymentOptions"), 1);
    // A sold-out gift and an unknown gift are refused.
    assert!(p.0.send_star_gift(56, "", false, false).is_err());
    assert!(p.0.send_star_gift(1, "", false, false).is_err());
    // The upgrade is only allowed when the gift has an upgrade price.
    assert!(p.0.send_star_gift(56, "", false, true).is_err());
    // Not enough Stars for the gift plus the upgrade.
    p.0.session.payments.hub.balance = Some(StarAmount {
        stars: 60,
        nanos: 0,
    });
    assert!(p.0.send_star_gift(55, "", false, true).is_err());
    assert_eq!(count(&p.1, "sendGift"), 0);
    // A comment needs the length limit.
    assert!(p.0.send_star_gift(55, "hello", false, false).is_err());
    p.0.session.payments.gift_text_length_max = Some(255);
    assert!(
        p.0.send_star_gift(55, &"x".repeat(256), false, false)
            .is_err()
    );

    let extra = p.0.send_star_gift(55, " hello ", true, false).unwrap();
    let sent = sent_request(&p.1, "sendGift");
    assert_eq!(sent["gift_id"], "55");
    assert_eq!(sent["owner_id"]["user_id"], 21);
    assert_eq!(sent["text"]["text"], "hello");
    assert_eq!(sent["is_private"], true);
    assert_eq!(sent["pay_for_upgrade"], false);
    // No double submit while it is in flight.
    assert!(p.0.send_star_gift(55, "", false, false).is_err());
    assert_eq!(count(&p.1, "sendGift"), 1);
    feed(&mut p, json!({"@type": "ok", "@extra": extra.as_extra()}));
    let send = &p.0.session.payments.gifts_manage.send;
    assert!(!send.sending() && !send.is_open(), "the box closes");
}

/// A gift held back asks Telegram first: a refusal gives its reason and
/// picks nothing, a yes picks the gift, and an answer for a box that moved
/// on is dropped.
#[test]
fn a_held_back_gift_is_checked_before_it_is_picked() {
    use crate::gift_manage::{GiftEvent, GiftListFetch, SendGate, SendPick};
    let mut p = parts();
    open_send_dialog(&mut p);
    let send = &mut p.0.session.payments.gifts_manage.send;
    let mut gifts = send.gifts().to_vec();
    gifts[0].next_send_date = i32::MAX;
    send.set_gifts_fetch(GiftListFetch::Answered(gifts));

    let extra = p.0.check_send_gift(55).unwrap();
    assert_eq!(sent_request(&p.1, "canSendGift")["gift_id"], "55");
    assert!(p.0.check_send_gift(55).is_err(), "one check at a time");
    feed(
        &mut p,
        json!({"@type": "canSendGiftResultFail", "@extra": extra.as_extra(),
            "reason": {"@type": "formattedText", "text": "Wait a week", "entities": []}}),
    );
    let manage = &mut p.0.session.payments.gifts_manage;
    assert_eq!(manage.send.pick(), None);
    assert_eq!(
        manage.take_events(),
        vec![GiftEvent::Locked("Wait a week".into())]
    );

    let dropped = p.0.check_send_gift(55).unwrap();
    p.0.pick_send_gift(None);
    feed(
        &mut p,
        json!({"@type": "canSendGiftResultOk", "@extra": dropped.as_extra()}),
    );
    assert_eq!(p.0.session.payments.gifts_manage.send.pick(), None);

    let extra = p.0.check_send_gift(55).unwrap();
    feed(
        &mut p,
        json!({"@type": "canSendGiftResultOk", "@extra": extra.as_extra()}),
    );
    let send = &p.0.session.payments.gifts_manage.send;
    assert_eq!(send.pick(), Some(SendPick::Gift(55)));
    let gate = send
        .selected_gift()
        .zip(send.recipient())
        .map(|(gift, to)| gift.gate(to, false, 1));
    assert_eq!(gate, Some(SendGate::Ready));
}

#[test]
fn a_failed_send_releases_the_dialog_and_says_so() {
    let mut p = parts();
    open_send_dialog(&mut p);
    let extra = p.0.send_star_gift(55, "", false, false).unwrap();
    feed(
        &mut p,
        json!({"@type": "error", "@extra": extra.as_extra(), "code": 400, "message": "STARGIFT_USAGE_LIMITED"}),
    );
    let send = &p.0.session.payments.gifts_manage.send;
    assert!(!send.sending() && send.is_open());
    assert!(
        send.error_line()
            .is_some_and(|e| e.starts_with("Couldn't send the gift"))
    );
    assert!(p.0.send_star_gift(55, "", false, false).is_ok());
}

#[test]
fn bots_and_self_are_handled_as_recipients() {
    let mut p = parts();
    add_chat(
        &mut p,
        json!({"@type":"updateNewChat","chat":{"id":7,"title":"Saved Messages","type":{"@type":"chatTypePrivate","user_id":7},"unread_count":0}}),
    );
    let me = p.0.session.gift_recipient(ChatId(7)).unwrap();
    assert!(me.is_self && !me.is_channel);
    // Gifts to myself have no Premium option request.
    p.0.open_send_gift(ChatId(7)).unwrap();
    assert_eq!(count(&p.1, "getPremiumGiftPaymentOptions"), 0);
    let purpose = RequestPurpose::Payments(PaymentsPurpose::GetAvailableGifts);
    assert!(p.0.session.requests.has_purpose(purpose));
}

#[test]
fn a_channel_creator_can_delete_its_gift_and_an_admin_cannot() {
    let mut p = parts();
    for (id, title) in [(-1001, "Mine"), (-1002, "Theirs")] {
        feed(
            &mut p,
            json!({"@type": "updateNewChat", "chat": {"id": id, "title": title, "unread_count": 0,
                "type": {"@type": "chatTypeSupergroup", "supergroup_id": -id - 1_000_000_000_000_i64, "is_channel": true}}}),
        );
    }
    p.0.session
        .chats
        .get_mut(&-1001)
        .unwrap()
        .assume_member_status(Some(
            crate::telegram::envelope::ChannelMemberStatus::Creator,
        ));
    p.0.session
        .chats
        .get_mut(&-1002)
        .unwrap()
        .assume_member_status(Some(
            crate::telegram::envelope::ChannelMemberStatus::Administrator,
        ));
    p.0.session.payments.hub.received.owner = Some(MessageSender::Chat { chat_id: -1002 });
    p.0.session.payments.hub.received.rows = vec![
        crate::premium_hub::parse_received_gift(&regular("a", json!({"can_be_deleted": true})))
            .unwrap(),
    ];
    assert!(p.0.delete_received_gift("a").is_err());
    assert_eq!(count(&p.1, "deleteGift"), 0);
    p.0.session.payments.hub.received.owner = Some(MessageSender::Chat { chat_id: -1001 });
    p.0.delete_received_gift("a").unwrap();
    assert_eq!(sent_request(&p.1, "deleteGift")["received_gift_id"], "a");
}

/// Reopening the send dialog for the same recipient while its `sendGift` is
/// out keeps that send: its answer is shown, and Send stays off until then
/// (no second purchase). Another recipient waits for the answer.
#[test]
fn reopening_the_send_dialog_keeps_the_send_that_is_out() {
    let mut p = parts();
    p.0.session.payments.hub.balance = Some(StarAmount {
        stars: 1000,
        nanos: 0,
    });
    open_send_dialog(&mut p);
    let first = p.0.send_star_gift(55, "", false, false).unwrap();
    p.0.close_send_gift();
    p.0.open_send_gift(ChatId(21)).unwrap();
    let send = &p.0.session.payments.gifts_manage.send;
    assert!(
        send.is_open() && send.sending(),
        "the same send, shown again"
    );
    assert!(
        p.0.send_star_gift(55, "", false, false).is_err(),
        "Send stays disabled: no double purchase"
    );
    assert_eq!(count(&p.1, "sendGift"), 1);
    add_chat(
        &mut p,
        json!({"@type":"updateNewChat","chat":{"id":22,"title":"Bob","type":{"@type":"chatTypePrivate","user_id":22},"unread_count":0}}),
    );
    assert!(
        p.0.open_send_gift(ChatId(22)).is_err(),
        "waits for the answer"
    );
    feed(&mut p, json!({"@type": "ok", "@extra": first.as_extra()}));
    let send = &p.0.session.payments.gifts_manage.send;
    assert!(!send.sending() && !send.is_open(), "the box closes");
}

/// Round 17 outside item: a gift list or Premium options answer belongs to
/// the box that asked. A box reopened before the first answer drops the
/// earlier box's failure and options.
#[test]
fn an_earlier_boxs_gift_answers_are_dropped() {
    let mut p = parts();
    add_chat(
        &mut p,
        json!({"@type":"updateNewChat","chat":{"id":21,"title":"Ann","type":{"@type":"chatTypePrivate","user_id":21},"unread_count":0}}),
    );
    p.0.open_send_gift(ChatId(21)).unwrap();
    let first_gifts = sent_request(&p.1, "getAvailableGifts");
    let first_premium = sent_request(&p.1, "getPremiumGiftPaymentOptions");
    p.0.open_send_gift(ChatId(21)).unwrap();
    feed(
        &mut p,
        json!({"@type": "error", "@extra": first_gifts["@extra"], "code": 400, "message": "FLOOD"}),
    );
    feed(
        &mut p,
        json!({"@type": "error", "@extra": first_premium["@extra"], "code": 400, "message": "FLOOD"}),
    );
    let send = &p.0.session.payments.gifts_manage.send;
    assert!(send.gifts_loading() && send.error_line().is_none());
    assert!(send.premium_loading());
    assert!(
        send.gifts().is_empty(),
        "a list asked again shows no old answer"
    );
    let second = sent_request(&p.1, "getAvailableGifts");
    feed(
        &mut p,
        json!({"@type": "availableGifts", "@extra": second["@extra"], "gifts": [
            {"@type": "availableGift", "resale_count": 0, "gift": {
                "@type": "gift", "id": "55", "star_count": 50, "upgrade_star_count": 20}},
        ]}),
    );
    let send = &p.0.session.payments.gifts_manage.send;
    assert!(send.gifts().len() == 1);
}

/// Sweep r2-27 (10-013): a failed Premium options list is a line the box
/// shows, and Retry asks again only the list that failed.
#[test]
fn a_failed_premium_list_shows_a_line_and_retry_asks_only_it() {
    let mut p = parts();
    add_chat(
        &mut p,
        json!({"@type":"updateNewChat","chat":{"id":21,"title":"Ann","type":{"@type":"chatTypePrivate","user_id":21},"unread_count":0}}),
    );
    p.0.open_send_gift(ChatId(21)).unwrap();
    let gifts = sent_request(&p.1, "getAvailableGifts");
    let premium = sent_request(&p.1, "getPremiumGiftPaymentOptions");
    feed(
        &mut p,
        json!({"@type": "availableGifts", "@extra": gifts["@extra"], "gifts": []}),
    );
    feed(
        &mut p,
        json!({"@type": "error", "@extra": premium["@extra"], "code": 400, "message": "FLOOD"}),
    );
    let send = &p.0.session.payments.gifts_manage.send;
    assert!(send.lists_failed());
    assert!(send.error_line().is_some_and(|line| !line.is_empty()));
    p.0.retry_send_gift_lists().unwrap();
    let send = &p.0.session.payments.gifts_manage.send;
    assert!(send.premium_loading());
    assert!(send.gifts_answered_empty());
    assert!(!send.lists_failed());
}

/// A form that names a gift lives in that gift's panel, so every way the
/// panel ends (another gift, another collection, a delete answer, the box
/// closing) leaves no form for a gift that is not shown.
#[test]
fn a_gifts_form_ends_with_its_panel_on_every_path() {
    use crate::premium_hub::gift_view::GiftForm;
    let open_form = |p: &mut Parts, id: &str| {
        let view = &mut p.0.session.payments.hub.received.view;
        view.select(Some(id.into()));
        view.set_form(Some(GiftForm::resale()));
        assert_eq!(view.form_of(id), Some(&GiftForm::resale()));
    };
    let mut p = parts();
    open_my_gifts(
        &mut p,
        vec![
            regular("a", json!({"can_be_deleted": true})),
            regular("b", json!({})),
        ],
    );
    let sent = sent_request(&p.1, "getGiftCollections");
    feed(
        &mut p,
        json!({"@type": "giftCollections", "@extra": sent["@extra"], "collections": [
            {"@type": "giftCollection", "id": 4, "name": "Cats", "gift_count": 1}]}),
    );
    // Another gift.
    open_form(&mut p, "a");
    p.0.session
        .payments
        .hub
        .received
        .view
        .select(Some("b".into()));
    assert_eq!(p.0.session.payments.hub.received.view.form(), None);
    // Another collection.
    open_form(&mut p, "a");
    p.0.select_gift_collection(4).unwrap();
    let view = &p.0.session.payments.hub.received.view;
    assert_eq!((view.form(), view.selected()), (None, None));
    // The delete answer of the shown gift.
    p.0.select_gift_collection(0).unwrap();
    let extra = sent_request(&p.1, "getReceivedGifts")["@extra"].clone();
    feed(
        &mut p,
        json!({"@type": "receivedGifts", "@extra": extra, "total_count": 1,
            "next_offset": "", "gifts": [regular("a", json!({"can_be_deleted": true}))]}),
    );
    open_form(&mut p, "a");
    let extra = p.0.delete_received_gift("a").unwrap();
    feed(&mut p, json!({"@type": "ok", "@extra": extra.as_extra()}));
    let view = &p.0.session.payments.hub.received.view;
    assert_eq!((view.form(), view.selected()), (None, None));
    // The box closing.
    p.0.session.payments.hub.received.open();
    open_form(&mut p, "b");
    p.0.session.payments.hub.received.close();
    assert_eq!(p.0.session.payments.hub.received.view.form(), None);
}

#[test]
fn collections_are_reordered_whole() {
    let mut p = parts();
    open_my_gifts(&mut p, vec![received("a", json!({}))]);
    let list = sent_request(&p.1, "getGiftCollections");
    feed(
        &mut p,
        json!({"@type": "giftCollections", "@extra": list["@extra"], "collections": [
            {"@type": "giftCollection", "id": 4, "name": "Cats", "gift_count": 0},
            {"@type": "giftCollection", "id": 5, "name": "Dogs", "gift_count": 0}]}),
    );
    assert!(p.0.reorder_gift_collections(&[5]).is_err());
    let extra = p.0.reorder_gift_collections(&[5, 4]).unwrap();
    let sent = sent_request(&p.1, "reorderGiftCollections");
    assert_eq!(sent["collection_ids"], json!([5, 4]));
    assert_eq!(sent["owner_id"]["user_id"], 7);
    feed(&mut p, json!({"@type": "ok", "@extra": extra.as_extra()}));
    let ids: Vec<i32> =
        p.0.session
            .payments
            .gifts_manage
            .collections()
            .iter()
            .map(|c| c.id)
            .collect();
    assert_eq!(ids, [5, 4]);
}

#[test]
fn removing_the_gifted_by_line_costs_what_the_gift_says() {
    let mut p = parts();
    let details = json!({"@type": "upgradedGiftOriginalDetails", "date": 5,
        "receiver_id": {"@type": "messageSenderUser", "user_id": 7},
        "text": {"@type": "formattedText", "text": "", "entities": []}});
    let mut gift = received("a", json!({"drop_original_details_star_count": 25}));
    gift["gift"]["gift"]["original_details"] = details;
    open_my_gifts(&mut p, vec![gift, received("b", json!({}))]);
    p.0.session.payments.hub.balance = Some(StarAmount {
        stars: 24,
        nanos: 0,
    });
    assert!(
        p.0.drop_gift_original_details("a").is_err(),
        "too few Stars"
    );
    p.0.session.payments.hub.balance = Some(StarAmount {
        stars: 25,
        nanos: 0,
    });
    assert!(p.0.drop_gift_original_details("b").is_err(), "no such line");
    p.0.drop_gift_original_details("a").unwrap();
    let sent = sent_request(&p.1, "dropGiftOriginalDetails");
    assert_eq!(sent["received_gift_id"], "a");
    assert_eq!(sent["star_count"], 25);
}

#[test]
fn an_upgrade_for_someone_else_is_paid_once() {
    let mut p = parts();
    p.0.session.payments.hub.balance = Some(StarAmount {
        stars: 100,
        nanos: 0,
    });
    let owner = MessageSender::User { user_id: 9 };
    assert!(p.0.buy_gift_upgrade(owner, "", 30).is_err());
    assert!(p.0.buy_gift_upgrade(owner, "hash", 101).is_err());
    p.0.buy_gift_upgrade(owner, "hash", 30).unwrap();
    assert!(p.0.buy_gift_upgrade(owner, "hash", 30).is_err());
    assert_eq!(count(&p.1, "buyGiftUpgrade"), 1);
    let sent = sent_request(&p.1, "buyGiftUpgrade");
    assert_eq!(sent["owner_id"]["user_id"], 9);
    assert_eq!(sent["prepaid_upgrade_hash"], "hash");
    assert_eq!(sent["star_count"], 30);
}
