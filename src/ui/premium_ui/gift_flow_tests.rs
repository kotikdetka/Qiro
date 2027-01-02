//! Gift boxes act for the gift and the recipient they were opened for:
//! picking another gift drops the first one's Upgrade confirmation.

use crate::ui::app::QiroApp;
use crate::ui::screenshot_demo::ScreenshotDemo;
use gpui_kit::{TestAppContext, WindowHandle};
use qiro::premium_hub::gift_view::GiftForm;

fn demo(cx: &mut TestAppContext) -> WindowHandle<QiroApp> {
    cx.update(gpui_kit::init);
    cx.add_window(|window, cx| {
        QiroApp::new_with_demo(window, cx, None, Some(ScreenshotDemo::named("ready-chats")))
    })
}

#[gpui_kit::test]
fn another_gift_drops_the_first_gifts_upgrade_box(cx: &mut TestAppContext) {
    let window = demo(cx);
    window
        .update(cx, |app, window, cx| {
            if let Some(hub) = app.hub_mut() {
                hub.received.open();
            }
            app.select_gift(Some("first".into()), cx);
            app.set_gift_form(Some(GiftForm::upgrade(true)), window, cx);
            let form =
                |app: &mut QiroApp| app.hub_mut().and_then(|h| h.received.view.form().cloned());
            assert!(form(app).is_some(), "the box opens");
            app.select_gift(Some("first".into()), cx);
            assert!(form(app).is_some(), "the same gift keeps its box");
            app.select_gift(Some("second".into()), cx);
            assert_eq!(form(app), None);
            app.set_gift_form(Some(GiftForm::resale()), window, cx);
            app.select_gift(None, cx);
            assert_eq!(form(app), None, "closing the panel closes the form");
        })
        .unwrap();
}
