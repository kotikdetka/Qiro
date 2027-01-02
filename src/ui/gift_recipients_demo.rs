//! `ready-birthday-gift`: two contacts celebrate today, so the chat list's
//! birthday card opens "Gift Premium or Stars"; one more had a birthday
//! yesterday and one has it tomorrow. `ready-birthday-gift-one`: only one
//! celebrates today, so the card opens the gift picker for them
//! (injected, no live Telegram). `ready-gift-send`: the gift picker with
//! Premium lengths and gifts for sale (`QIRO_DEMO_GIFT=<id>|premium` opens one,
//! `QIRO_DEMO_GIFT_TO=self` gives to oneself).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::demo::{demo_file_json, demo_media_allowlist, seed_ready_chats_session};
use super::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::{Context, Window};
use qiro::diagnostics::{DiagnosticSink, MemorySink};
use qiro::gift_manage::{
    GiftListFetch, SendPick, parse_available_gifts, parse_premium_gift_options,
};
use qiro::local_time::{civil_local, now_unix};
use qiro::premium_hub::StarAmount;
use qiro::state::Session;
use qiro::telegram::client::copy_and_parse;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

register_demos![
    DemoSpec::ready(
        "ready-birthday-gift",
        seed_birthdays,
        "screenshot demo — birthday gifts: two contacts celebrate today (injected, no live Telegram)"
    ),
    DemoSpec::ready(
        "ready-birthday-gift-one",
        seed_one_birthday,
        "screenshot demo — birthday gifts: one contact celebrates today (injected, no live Telegram)"
    ),
    DemoSpec::ready(
        "ready-gift-send",
        seed_one_birthday,
        "screenshot demo — gift picker (injected, no live Telegram)"
    )
    .setup(QiroApp::demo_gift_send),
];

impl QiroApp {
    fn demo_gift_send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let to = std::env::var("QIRO_DEMO_GIFT_TO").unwrap_or_default();
        self.open_send_gift_to_user(if to == "self" { ME } else { ADA }, window, cx);
        let sticker = |id: i32, name: &str| {
            let path = demo_media_allowlist().join(name);
            let file = demo_file_json(id, &path.to_string_lossy(), true);
            format!(
                r#"{{"@type":"sticker","id":"{id}","set_id":"1","width":512,"height":512,"emoji":"🎁","format":{{"@type":"stickerFormatTgs"}},"sticker":{file}}}"#
            )
        };
        let premium: Vec<String> = [(3, 1000, 0), (6, 1500, 25), (12, 2500, 37)]
            .into_iter()
            .map(|(months, stars, off)| {
                let sticker = sticker(880, "demo-gift-model.tgs");
                format!(
                    r#"{{"month_count":{months},"currency":"USD","amount":{stars},"star_count":{stars},"discount_percentage":{off},"sticker":{sticker}}}"#
                )
            })
            .collect();
        let gifts: Vec<String> = (1..=6)
            .map(|id| {
                let sticker = sticker(881, "demo-sticker.tgs");
                let stars = 25 * id;
                // The third is limited, the fourth sold out, the fifth for
                // Premium; the fourth and the sixth have resale tiles.
                let supply = match id {
                    3 | 5 => r#","overall_limits":{"total_count":5000,"remaining_count":1800}"#,
                    4 => r#","overall_limits":{"total_count":5000,"remaining_count":0}"#,
                    _ => "",
                };
                let premium = id == 5;
                let resale = if id == 4 || id == 6 { 12 } else { 0 };
                format!(
                    r#"{{"gift":{{"id":"{id}","star_count":{stars},"default_sell_star_count":{stars},"upgrade_star_count":25,"is_premium":{premium},"sticker":{sticker}{supply}}},"resale_count":{resale},"min_resale_star_count":700}}"#
                )
            })
            .collect();
        let json = |list: Vec<String>, key: &str| {
            serde_json::from_str(&format!(r#"{{"{key}":[{}]}}"#, list.join(",")))
                .unwrap_or_default()
        };
        let premium = parse_premium_gift_options(&json(premium, "options"));
        let gifts = parse_available_gifts(&json(gifts, "gifts"));
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        let files = premium.iter().flat_map(|option| &option.files);
        for file in files.chain(gifts.iter().flat_map(|gift| &gift.files)) {
            session.media.files.insert(file.clone());
        }
        let send = &mut session.payments.gifts_manage.send;
        send.set_premium_fetch(GiftListFetch::Answered(premium));
        send.set_gifts_fetch(GiftListFetch::Answered(gifts));
        #[cfg(feature = "demo-capture")]
        if std::env::var("QIRO_DEMO_GIFT_TAB").is_ok_and(|tab| tab == "my") {
            let gifts = super::gift_collections_demo::collectibles(ME);
            let files = gifts.iter().flat_map(|gift| &gift.gift.files);
            for file in files {
                session.media.files.insert(file.clone());
            }
            if let Some(mine) = send.mine_mut() {
                mine.items = gifts;
            }
            send.set_tab(qiro::gift_manage::GiftTab::My);
        }
        session.payments.gift_text_length_max = Some(255);
        let pick = match std::env::var("QIRO_DEMO_GIFT").as_deref() {
            Ok("premium") => Some(SendPick::Premium(6)),
            Ok(gift) => gift.parse().ok().map(SendPick::Gift),
            Err(_) => None,
        };
        if let Some(pick) = pick {
            send.set_pick(Some(pick));
            session.payments.hub.balance = Some(StarAmount {
                stars: 750,
                nanos: 0,
            });
        }
    }
}

/// The demo account.
pub(super) const ME: i64 = 900;
/// Contacts: today, today, yesterday, tomorrow, no birthday.
pub(super) const ADA: i64 = 901;
pub(super) const GRACE: i64 = 902;
pub(super) const ALAN: i64 = 903;
pub(super) const KATHERINE: i64 = 904;
pub(super) const LINUS: i64 = 905;

fn seed_birthdays(sink: Arc<MemorySink>) -> Session {
    seed(sink, &[ADA, GRACE])
}

fn seed_one_birthday(sink: Arc<MemorySink>) -> Session {
    seed(sink, &[ADA])
}

/// `today` celebrate today; Alan yesterday and Katherine tomorrow.
fn seed(sink: Arc<MemorySink>, today: &[i64]) -> Session {
    let dyn_sink: Arc<dyn DiagnosticSink> = sink.clone();
    let mut session = seed_ready_chats_session(sink);
    let seq = AtomicU64::new(session.last_seq);
    let mut apply = |json: &str| {
        if let Some(owned) = copy_and_parse(json, &seq, &dyn_sink) {
            session.apply(owned);
        }
    };
    let people = [
        (ME, "Qiro", "Demo"),
        (ADA, "Ada", "Lovelace"),
        (GRACE, "Grace", "Hopper"),
        (ALAN, "Alan", "Turing"),
        (KATHERINE, "Katherine", "Johnson"),
        (LINUS, "Linus", "Pauling"),
    ];
    for (id, first, last) in people {
        apply(&format!(
            r#"{{"@type":"updateUser","user":{{"@type":"user","id":{id},"first_name":"{first}","last_name":"{last}","is_contact":true,"type":{{"@type":"userTypeRegular"}}}}}}"#
        ));
    }
    apply(&format!(
        r#"{{"@type":"updateOption","name":"my_id","value":{{"@type":"optionValueInteger","value":"{ME}"}}}}"#
    ));
    // From local noon, so a day of 23 or 25 hours still lands on the next date.
    let now = now_unix();
    let clock = civil_local(now);
    let noon = now - i64::from(clock.hour) * 3_600 - i64::from(clock.minute) * 60 + 12 * 3_600;
    let date = |offset_days: i64| civil_local(noon.saturating_add(offset_days * 86_400));
    let mut birthdays: Vec<(i64, i64)> = today.iter().map(|id| (*id, 0)).collect();
    birthdays.extend([(ALAN, -1), (KATHERINE, 1)]);
    let entries: Vec<String> = birthdays
        .into_iter()
        .map(|(id, offset)| {
            let day = date(offset);
            format!(
                r#"{{"@type":"closeBirthdayUser","user_id":{id},"birthdate":{{"@type":"birthdate","day":{},"month":{},"year":0}}}}"#,
                day.day, day.month
            )
        })
        .collect();
    apply(&format!(
        r#"{{"@type":"updateContactCloseBirthdays","close_birthday_users":[{}]}}"#,
        entries.join(",")
    ));
    session.users_state.contacts =
        qiro::state::fetch::Fetch::Ready(vec![ADA, GRACE, ALAN, KATHERINE, LINUS]);
    session
}
