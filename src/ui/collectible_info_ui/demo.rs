//! Demo: the box over a collectible username, or over a phone number with
//! `QIRO_DEMO_COLLECTIBLE=phone`.

use super::*;
use qiro::collectible_info::LookupStage;

crate::ui::screenshot_demo::register_demos![
    crate::ui::screenshot_demo::DemoSpec::chats(
        "ready-collectible-info",
        "Collectible username or phone"
    )
    .setup(QiroApp::demo_ready_collectible_info)
];

impl QiroApp {
    fn demo_ready_collectible_info(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let phone = std::env::var("QIRO_DEMO_COLLECTIBLE").is_ok_and(|kind| kind == "phone");
        let entity = if phone { "+88801234567" } else { "aurora" };
        let spec = LookupSpec::new(entity, "Aurora Lin", None, "https://t.me/aurora".into());
        if let Some(hub) = self.session_hub_mut() {
            hub.collectible = Some(spec.into_lookup(LookupStage::Ready(CollectibleInfo {
                purchase_date: 1_771_337_820,
                currency: "USD".into(),
                amount: 715,
                crypto_currency: "TON".into(),
                crypto_amount: 5_500_000_000,
                url: "https://fragment.com/username/aurora".into(),
            })));
        }
        self.open_box(DialogKind::CollectibleInfo);
        cx.notify();
    }
}
