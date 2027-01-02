//! The gift worn as a status: the request, its answer opening the box, a
//! stale answer and a failure.
use super::super::*;
use super::support::{prepared_tmp, ready_driver, sent_request};
use crate::diagnostics::{DiagnosticSink, MemorySink};
use crate::platform::MemorySecretStore;
use crate::premium_hub::worn_gift::WornGiftLookup;
use crate::telegram::client::copy_and_parse;
use crate::telegram::envelope::MessageSender;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

fn answer(extra: &Value, number: i32) -> Value {
    json!({"@type": "upgradedGift", "@extra": extra, "id": "41", "title": "Low Rider",
        "name": format!("LowRider-{number}"), "number": number})
}

#[test]
fn only_the_last_asked_gift_opens_and_a_failure_ends_the_wait() {
    let store = MemorySecretStore::new();
    let (_dir, prepared) = prepared_tmp(&store);
    let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
    let recorder = Arc::new(RecordingSender::new());
    let seq = AtomicU64::new(0);
    let mut driver = ready_driver(&recorder, prepared, &sink, &seq);
    let ingest = |driver: &mut ConnectDriver<Arc<RecordingSender>>, json: Value| {
        driver
            .ingest(copy_and_parse(&json.to_string(), &seq, &sink).unwrap())
            .unwrap();
    };

    assert!(driver.request_worn_gift("").is_err(), "nothing to ask for");
    driver.request_worn_gift("LowRider-1").unwrap();
    let first = sent_request(&recorder, "getUpgradedGift");
    assert_eq!(first["name"], "LowRider-1");
    driver.request_worn_gift("LowRider-2").unwrap();
    let second = sent_request(&recorder, "getUpgradedGift");
    assert_eq!(second["name"], "LowRider-2");

    ingest(&mut driver, answer(&first["@extra"], 1));
    assert!(driver.session.payments.hub.worn_gift.gift().is_none());
    ingest(&mut driver, answer(&second["@extra"], 2));
    let open = driver.session.payments.hub.worn_gift.gift().unwrap();
    assert_eq!(open.gift.number, 2);

    driver.request_worn_gift("LowRider-3").unwrap();
    let third = sent_request(&recorder, "getUpgradedGift");
    let error = json!({"@type": "error", "@extra": third["@extra"], "code": 400,
        "message": "STARGIFT_SLUG_INVALID"});
    ingest(&mut driver, error);
    let payments = &driver.session.payments;
    assert_eq!(payments.hub.worn_gift, WornGiftLookup::Idle);
    assert!(!payments.notices.is_empty(), "the user is told");
}

/// The View button opens that very gift; when the server does not know it,
/// the box shows what the message says, with nothing to manage.
#[test]
fn a_messages_gift_opens_in_its_own_box_even_when_the_server_refuses() {
    let store = MemorySecretStore::new();
    let (_dir, prepared) = prepared_tmp(&store);
    let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
    let recorder = Arc::new(RecordingSender::new());
    let seq = AtomicU64::new(0);
    let mut driver = ready_driver(&recorder, prepared, &sink, &seq);
    driver.session.my_user_id = Some(7);
    let wire = |extra: Option<&Value>| {
        json!({"@type": "receivedGift", "@extra": extra, "received_gift_id": "g1",
            "date": 5, "is_saved": true, "gift": {"@type": "sentGiftRegular",
            "gift": {"@type": "gift", "id": "9", "star_count": 50}}})
    };
    let mut told = crate::premium_hub::parse_received_gift(&wire(None)).unwrap();
    told.receiver = Some(MessageSender::User { user_id: 7 });
    let ask = |driver: &mut ConnectDriver<Arc<RecordingSender>>| {
        driver.request_message_gift(Box::new(told.clone()));
        sent_request(&recorder, "getReceivedGift")
    };
    let ingest = |driver: &mut ConnectDriver<Arc<RecordingSender>>, json: Value| {
        driver
            .ingest(copy_and_parse(&json.to_string(), &seq, &sink).unwrap())
            .unwrap();
    };

    let asked = ask(&mut driver);
    assert_eq!(asked["received_gift_id"], "g1");
    ingest(&mut driver, wire(Some(&asked["@extra"])));
    let hub = &driver.session.payments.hub;
    assert_eq!(hub.selected_gift().map(|g| g.id.as_str()), Some("g1"));
    assert!(hub.worn_gift.gift().is_none());

    let asked = ask(&mut driver);
    let error = json!({"@type": "error", "@extra": asked["@extra"], "code": 400,
        "message": "GIFT_NOT_FOUND"});
    ingest(&mut driver, error);
    let shown = driver.session.payments.hub.worn_gift.gift();
    assert_eq!(shown.map(|g| g.id.as_str()), Some(""));
}
