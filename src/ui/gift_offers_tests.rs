//! The offer boxes over the demo's cards. Nothing reaches Telegram: the
//! app has no connection.
use super::{GiftOffersUi, OfferPage};
use crate::ui::app::QiroApp;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, px, size};
use qiro::marketplace::GiftPrice;

fn new_app(cx: &mut TestAppContext, demo: &'static str) -> (Entity<QiroApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(800.)), move |window, cx| {
        let view = cx
            .new(|cx| QiroApp::new_with_demo(window, cx, None, Some(ScreenshotDemo::named(demo))));
        let shell = cx.new(|_| QiroShell::new(view.clone()));
        *slot_in.borrow_mut() = Some(view);
        Root::new(shell, window, cx)
    });
    let app = slot.borrow().clone().expect("the app view");
    let vcx = VisualTestContext::from_window(handle.into(), cx);
    vcx.run_until_parked();
    (app, vcx)
}

#[gpui_kit::test]
fn only_a_waiting_incoming_offer_has_buttons(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx, "ready-gift-offers");
    vcx.update(|window, cx| {
        window.render_frame(cx);
        let shown = |id: &str, window: &gpui_kit::Window| window.try_find(id.to_string()).is_some();
        assert!(shown("gift-offer-accept-930", window));
        assert!(!shown("gift-offer-accept-929", window));
        assert!(!shown("gift-offer-accept-928", window));
        window.click("gift-offer-reject-930", cx);
    });
    vcx.run_until_parked();
    app.update_in(&mut vcx, |app, _, _| {
        assert!(matches!(&app.gift_offers, GiftOffersUi::Answer(a) if !a.accept));
    });
}

#[gpui_kit::test]
fn an_offer_goes_from_price_to_confirmation_and_back(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx, "ready-gift-offer-make");
    let vcx = &mut vcx;
    let input = app.update_in(vcx, |app, _, cx| {
        // An empty price is refused in the box.
        app.submit_offer_price(cx);
        let offer = app.gift_offers.make_mut().expect("the offer box");
        assert!(matches!(offer.page, OfferPage::Price { error: Some(_) }));
        offer.input.clone()
    });
    vcx.update(|window, cx| {
        input.update(cx, |input, cx| input.set_value("200", window, cx));
    });
    app.update_in(vcx, |app, _, cx| {
        app.submit_offer_price(cx);
        let offer = app.gift_offers.make_mut().expect("the offer box");
        assert!(matches!(
            offer.page,
            OfferPage::Confirm {
                price: GiftPrice::Stars(200),
                ..
            }
        ));
        app.gift_offer_back(cx);
        let offer = app.gift_offers.make_mut().expect("still open");
        assert!(matches!(offer.page, OfferPage::Price { .. }));
        app.gift_offer_back(cx);
        assert!(!app.gift_offers.is_open());
    });
}
