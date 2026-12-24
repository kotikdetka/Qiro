//! `ready-premium-preview`: the Premium dialog on one feature's preview over
//! the ready chat list (injected, no live Telegram). `QIRO_DEMO_PREMIUM`
//! picks the upsell: unset or `box` for the emoji status box (one Unlock
//! button), `to-buy` for the Business links preview with the plans, `gifts`
//! for the Gifts explainer, `business` for the Business hub of a free
//! account, `overview` for the Premium page, `status` for the page a click
//! on someone's emoji status opens, `stars` for the Stars box; `QIRO_DEMO_FROM_SETTINGS=1` opens it from
//! Settings. The GPUI tests in `preview_tests.rs` drive the same pages.
#![deny(clippy::indexing_slicing)]

use crate::ui::app::QiroApp;
use crate::ui::demo::{demo_file_json, demo_media_allowlist};
use crate::ui::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::*;
use qiro::ids::FileId;
use qiro::premium_hub::premium_box::StatusOf;
use qiro::premium_hub::promo::PromoFeature;
use qiro::premium_hub::{
    BusinessFeature, PremiumFeature, parse_premium_features, parse_premium_state,
};
use qiro::state::PackTitle;
use qiro::telegram::client::copy_and_parse;
use qiro::telegram::envelope::{StickerFormat, StickerItem};
use std::sync::atomic::Ordering;

register_demos![
    DemoSpec::chats(
        "ready-premium-preview",
        "screenshot demo — a Premium upsell opens its feature's preview (injected, no live Telegram)"
    )
    .setup(QiroApp::demo_premium_preview),
];

/// A few spends over two months, for the Stars box and its spending page.
fn demo_star_spends() -> Vec<qiro::premium_hub::StarTx> {
    let now = i32::try_from(qiro::local_time::now_unix()).unwrap_or(0);
    [
        (-250, 2, "starTransactionTypeGiftPurchase", "Gift"),
        (
            -40,
            5,
            "starTransactionTypeChannelPaidReactionSend",
            "Paid reaction",
        ),
        (
            -120,
            12,
            "starTransactionTypeBotPaidMediaPurchase",
            "Paid media",
        ),
        (-300, 45, "starTransactionTypeGiftPurchase", "Gift"),
        (500, 50, "starTransactionTypeFragmentDeposit", "Top-up"),
    ]
    .into_iter()
    .enumerate()
    .map(
        |(i, (stars, days, kind, title))| qiro::premium_hub::StarTx {
            id: i.to_string(),
            amount: qiro::premium_hub::StarAmount { stars, nanos: 0 },
            is_refund: false,
            date: now - days * 86_400,
            title: title.into(),
            detail: String::new(),
            peer: None,
            kind: kind.into(),
            gift_sticker: None,
        },
    )
    .collect()
}

const STATUS_SET: i64 = 88;

impl QiroApp {
    /// Someone's animated status from a set whose title is known.
    fn demo_premium_status(&mut self, cx: &mut Context<Self>) {
        let emoji = 4343;
        if let Some(session) = self.demo_session.as_mut() {
            self.demo_ui.seq.store(session.last_seq, Ordering::SeqCst);
            let sink: std::sync::Arc<dyn qiro::diagnostics::DiagnosticSink> =
                self.demo_ui.sink.clone();
            let path = demo_media_allowlist().join("demo-sticker-60.tgs");
            let json = format!(
                r#"{{"@type":"updateFile","file":{}}}"#,
                demo_file_json(4343, &path.to_string_lossy(), true)
            );
            if let Some(owned) = copy_and_parse(&json, &self.demo_ui.seq, &sink) {
                session.apply(owned);
            }
            session.stickers.emoji.custom_emoji_stickers.update(|list| {
                list.push(StickerItem {
                    custom_emoji_id: Some(emoji),
                    id: emoji,
                    set_id: STATUS_SET,
                    emoji: "\u{1F600}".into(),
                    width: 512,
                    height: 512,
                    format: StickerFormat::Tgs,
                    file_id: FileId(4343),
                    thumb_file_id: None,
                    thumb_width: 0,
                    thumb_height: 0,
                    needs_repainting: false,
                    premium: None,
                });
            });
            session
                .stickers
                .emoji_pack_titles
                .insert(STATUS_SET, PackTitle::Known("Stars".into()));
        }
        let of = StatusOf {
            peer: 77,
            name: "Alice Petrova".into(),
            emoji,
        };
        self.open_premium_status(of, cx);
    }

    fn demo_premium_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(session) = self.demo_session.as_mut() {
            let hub = &mut session.payments.hub;
            hub.premium
                .succeed(parse_premium_features(&serde_json::json!({
                    "features": [
                        {"@type": "premiumFeatureIncreasedLimits"},
                        {"@type": "premiumFeatureVoiceRecognition"},
                        {"@type": "premiumFeatureDisabledAds"},
                        {"@type": "premiumFeatureUniqueReactions"},
                        {"@type": "premiumFeatureEmojiStatus"},
                        {"@type": "premiumFeatureAccentColor"},
                    ],
                    "limits": [],
                })));
            hub.premium_state =
                qiro::state::fetch::Fetch::Ready(parse_premium_state(&serde_json::json!({
                    "state": {"text": "", "entities": []},
                    "payment_options": [
                        {"payment_option": {"currency": "USD", "amount": 499,
                            "discount_percentage": 0, "month_count": 1}},
                        {"payment_option": {"currency": "USD", "amount": 2999,
                            "discount_percentage": 50, "month_count": 12}},
                    ],
                })));
        }
        // QIRO_DEMO_FROM_SETTINGS=1: the same box opened from Settings.
        if std::env::var("QIRO_DEMO_FROM_SETTINGS").is_ok_and(|v| v == "1") {
            self.open_settings(None, cx);
        }
        match std::env::var("QIRO_DEMO_PREMIUM").as_deref() {
            Ok("to-buy") => self.open_premium_to_buy(BusinessFeature::AccountLinks, cx),
            Ok("gifts") => self.open_premium_at(PromoFeature::Gifts, cx),
            Ok("business") => self.open_business(window, cx),
            Ok("overview") => self.open_premium(cx),
            Ok("status") => self.demo_premium_status(cx),
            Ok(mode @ ("stars" | "spending")) => {
                self.open_stars(cx);
                let spending = mode == "spending";
                if let Some(hub) = self.hub_mut() {
                    hub.stars.open();
                    hub.stars.rows = demo_star_spends();
                    hub.stars.show_spending(spending);
                }
            }
            _ => self.open_premium_at(PremiumFeature::EmojiStatus, cx),
        }
        cx.notify();
    }
}
