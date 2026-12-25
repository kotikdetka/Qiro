//! `ready-gift-delete`: one of the user's regular gifts open in the gifts
//! dialog with "Delete Gift" offered (injected, no live Telegram).
//! `QIRO_DEMO_GIFT_DELETE=confirm` also opens tdesktop's confirmation.
//! The GPUI tests in `gift_delete_tests.rs` drive the same demo.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::gift_market_demo::{ME, seed_gift_market_session};
use super::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::*;
use qiro::diagnostics::MemorySink;
use qiro::local_time::now_unix;
use qiro::premium_hub::parse_received_gift;
use qiro::state::Session;
use qiro::telegram::envelope::MessageSender;
use serde_json::{Value, json};
use std::sync::Arc;

register_demos![
    DemoSpec::ready(
        "ready-gift-delete",
        seed_gift_delete_session,
        "screenshot demo — delete a received gift (injected, no live Telegram)"
    )
    .setup(QiroApp::demo_gift_delete),
];

/// The gift that can be deleted; the second one cannot.
pub(super) const DELETABLE: &str = "own-gift-1";
pub(super) const KEPT: &str = "own-gift-2";

fn regular_gift(id: &str, stars: i64, can_be_deleted: bool) -> Value {
    json!({"@type": "receivedGift", "received_gift_id": id, "date": now_unix() - 86_400,
        "is_saved": true, "can_be_deleted": can_be_deleted,
        "gift": {"@type": "sentGiftRegular", "gift": {
            "@type": "gift", "id": "9", "star_count": stars}}})
}

/// A collectible that still says who gifted it (`QIRO_DEMO_GIFT_DELETE=details`).
fn unique_gift() -> Value {
    let mut listed = super::gift_market_demo::listing(1204, 0, 0, 0);
    let mut gift = listed.get_mut("gift").map(Value::take).unwrap_or_default();
    if let Some(gift) = gift.as_object_mut() {
        gift.insert(
            "original_details".into(),
            json!({"@type": "upgradedGiftOriginalDetails", "date": 1_760_000_000,
                "sender_id": {"@type": "messageSenderUser", "user_id": 503},
                "receiver_id": {"@type": "messageSenderUser", "user_id": ME},
                "text": {"@type": "formattedText", "text": "Happy birthday!", "entities": []}}),
        );
    }
    json!({"@type": "receivedGift", "received_gift_id": DELETABLE, "date": 1_760_000_000,
        "is_saved": true, "drop_original_details_star_count": 25,
        "gift": {"@type": "sentGiftUpgraded", "gift": gift}})
}

/// The channel of `QIRO_DEMO_GIFT_DELETE=channel`, created by the user.
pub(super) const CHANNEL: i64 = -1_002_000_000_777;
/// A second channel where the user is only an admin.
pub(super) const ADMIN_CHANNEL: i64 = -1_002_000_000_778;

pub(super) fn seed_gift_delete_session(sink: Arc<MemorySink>) -> Session {
    let mut session = seed_gift_market_session(sink.clone());
    seed_channels(&mut session, &sink);
    let channel = std::env::var("QIRO_DEMO_GIFT_DELETE").ok();
    let hub = &mut session.payments.hub;
    hub.received.open();
    hub.received.owner = Some(match channel.as_deref() {
        Some("channel") => MessageSender::Chat { chat_id: CHANNEL },
        Some("admin") => MessageSender::Chat {
            chat_id: ADMIN_CHANNEL,
        },
        _ => MessageSender::User { user_id: ME },
    });
    hub.received.rows = [
        regular_gift(DELETABLE, 100, true),
        regular_gift(KEPT, 250, false),
    ]
    .iter()
    .filter_map(parse_received_gift)
    .collect();
    hub.received.total = 2;
    hub.received.page = qiro::premium_hub::page_stage::PageStage::Ready;
    hub.received.view.select(Some(DELETABLE.into()));
    if channel.as_deref() == Some("details") {
        hub.received.rows = parse_received_gift(&unique_gift()).into_iter().collect();
    }
    session
}

fn seed_channels(session: &mut Session, sink: &Arc<MemorySink>) {
    use qiro::diagnostics::DiagnosticSink;
    use qiro::telegram::client::copy_and_parse;
    use qiro::telegram::envelope::ChannelMemberStatus;
    let dyn_sink: Arc<dyn DiagnosticSink> = sink.clone();
    let seq = std::sync::atomic::AtomicU64::new(session.last_seq);
    for (id, title) in [(CHANNEL, "Qiro news"), (ADMIN_CHANNEL, "Qiro makers")] {
        let json = format!(
            r#"{{"@type":"updateNewChat","chat":{{"id":{id},"title":"{title}","type":{{"@type":"chatTypeSupergroup","supergroup_id":{},"is_channel":true}},"unread_count":0}}}}"#,
            -id - 1_000_000_000_000
        );
        if let Some(owned) = copy_and_parse(&json, &seq, &dyn_sink) {
            session.apply(owned);
        }
    }
    for (id, status) in [
        (CHANNEL, ChannelMemberStatus::Creator),
        (ADMIN_CHANNEL, ChannelMemberStatus::Administrator),
    ] {
        if let Some(chat) = session.chats.get_mut(&id) {
            chat.assume_member_status(Some(status));
        }
    }
}

impl QiroApp {
    fn demo_gift_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::env::var("QIRO_DEMO_GIFT_DELETE").is_ok_and(|v| v == "confirm") {
            // The window's dialog layer exists only after the first frame.
            self.defer_screen_in(window, cx, |this, window, cx| {
                this.ask_delete_gift(DELETABLE, window, cx)
            });
        }
        cx.notify();
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "gift_delete_tests.rs"]
mod tests;
