//! `ready-gift-value`: the value of an upgraded gift over the ready chat
//! list, from the recorded `upgradedGiftValueInfo` fixtures (injected, no
//! live Telegram). `QIRO_DEMO_GIFT_VALUE` picks the view: unset or `box`
//! for the value box after a last sale on Fragment, `average` for the box
//! explained by the average price, `row` for the gift box with its Value
//! row, `card` for the gift card of a profile, `traits` for the variants
//! box over it, `loading` for the row while the value loads, `error` for the row
//! after a failed request.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::gift_market_demo::{
    ME, RESALE_GIFT, listing, seed_gift_market_session, upgrade_variants,
};
use super::screenshot_demo::{DemoSpec, register_demos};
use crate::ui::status_note::StatusNote;
use gpui_kit::*;
use qiro::diagnostics::MemorySink;
use qiro::gift_market::AttributeKind;
use qiro::premium_hub::gift_value::{
    GiftValueInfo, GiftValueLookup, GiftValueStage, parse_gift_value_info,
};
use qiro::premium_hub::parse_received_gift;
use qiro::state::Session;
use qiro::state::fetch::Fetch;
use qiro::telegram::envelope::MessageSender;
use serde_json::{Value, json};
use std::sync::Arc;

/// After a last sale on Fragment, above the average.
pub(super) const LAST: &str = include_str!("../../tests/fixtures/gift_value/value_info_last.json");
/// No resale yet: the average explains the price.
pub(super) const AVERAGE: &str =
    include_str!("../../tests/fixtures/gift_value/value_info_average.json");
/// The received gift the demo opens.
pub(super) const RECEIVED_ID: &str = "demo-value-gift";

register_demos![
    DemoSpec::ready(
        "ready-gift-value",
        seed_gift_value_session,
        "screenshot demo — gift value: the Value row and the value box (injected, no live Telegram)"
    )
    .setup(QiroApp::demo_gift_value),
];

pub(super) fn fixture(text: &str) -> Option<GiftValueInfo> {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|value| parse_gift_value_info(&value))
}

/// "Plush Pepe #1,204" with its estimate, as the user's received gift.
fn received_gift() -> Value {
    let mut gift = listing(1204, 0, 0, 1_250)
        .get("gift")
        .cloned()
        .unwrap_or(Value::Null);
    if let Some(fields) = gift.as_object_mut() {
        fields.insert("resale_parameters".into(), Value::Null);
        fields.insert("value_currency".into(), json!("USD"));
        fields.insert("value_amount".into(), json!(248_750));
        fields.insert("value_usd_amount".into(), json!(248_750));
    }
    json!({"@type": "receivedGift", "received_gift_id": RECEIVED_ID,
        "sender_id": {"@type": "messageSenderUser", "user_id": 502},
        "text": {"@type": "formattedText", "text": "", "entities": []},
        "is_private": false, "is_saved": true, "is_pinned": false,
        "can_be_upgraded": false, "can_be_transferred": false, "was_refunded": false,
        "date": 1_758_110_400, "sell_star_count": 0,
        "gift": {"@type": "sentGiftUpgraded", "gift": gift}})
}

/// The gift market seed plus the user's gift box open on that gift.
pub(super) fn seed_gift_value_session(sink: Arc<MemorySink>) -> Session {
    let mut session = seed_gift_market_session(sink);
    let hub = &mut session.payments.hub;
    hub.received.rows = parse_received_gift(&received_gift()).into_iter().collect();
    hub.received.total = 1;
    hub.received.page = qiro::premium_hub::page_stage::PageStage::Ready;
    hub.received.owner = Some(MessageSender::User { user_id: ME });
    hub.received.open();
    hub.received.view.select(Some(RECEIVED_ID.into()));
    session
}

impl QiroApp {
    /// The demo's gift as a value lookup, filled with `info`.
    pub(super) fn demo_gift_value_lookup(
        &self,
        info: Option<GiftValueInfo>,
    ) -> Option<GiftValueLookup> {
        let session = self.session()?;
        let gift = session.payments.hub.selected_gift()?;
        let collectible = gift.gift.collectible.as_deref()?;
        Some(GiftValueLookup {
            stage: info.map_or(GiftValueStage::Idle, GiftValueStage::Known),
            ..GiftValueLookup::new(collectible)
        })
    }

    /// The gift as it opens from somebody's profile, and its variants.
    fn demo_gift_card(&mut self, traits: bool, cx: &mut Context<Self>) {
        if let Some(session) = self.demo_session.as_mut() {
            session.payments.hub.received = Default::default();
            session
                .payments
                .gift_market
                .previews
                .insert(RESALE_GIFT, Fetch::Ready(upgrade_variants()));
        }
        let Some(gift) = parse_received_gift(&received_gift()) else {
            return;
        };
        let collectible = gift.gift.collectible.clone();
        self.open_received_gift(gift, cx);
        if let Some(collectible) = collectible.filter(|_| traits) {
            self.open_traits_of(&collectible, AttributeKind::Backdrop, cx);
        }
    }

    fn demo_gift_value(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let view = std::env::var("QIRO_DEMO_GIFT_VALUE").unwrap_or_default();
        if matches!(view.as_str(), "card" | "traits") {
            self.demo_gift_card(view == "traits", cx);
            return;
        }
        let lookup = match view.as_str() {
            "row" => None,
            "loading" => self
                .demo_gift_value_lookup(None)
                .map(|lookup| GiftValueLookup {
                    stage: GiftValueStage::Loading(qiro::ids::RequestId(0)),
                    ..lookup
                }),
            "error" => self
                .demo_gift_value_lookup(None)
                .map(|lookup| GiftValueLookup {
                    stage: GiftValueStage::Failed(qiro::lang::tr_with(
                        qiro::lang::keys::Q_GIFT_VALUE_COULDNT_LOAD,
                        &[("reason", "STARGIFT_SLUG_INVALID")],
                    )),
                    ..lookup
                }),
            "average" => self
                .demo_gift_value_lookup(fixture(AVERAGE))
                .map(|mut lookup| {
                    lookup.reopen();
                    lookup
                }),
            _ => self
                .demo_gift_value_lookup(fixture(LAST))
                .map(|mut lookup| {
                    lookup.reopen();
                    lookup
                }),
        };
        if let Some(session) = self.demo_session.as_mut() {
            session.payments.hub.gift_value = lookup;
        }
        self.set_note(StatusNote::silent("screenshot demo — gift value"));
        cx.notify();
    }
}
