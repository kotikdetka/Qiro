//! The start page leads to the QR code and the arrow and Escape lead back.
#![deny(clippy::indexing_slicing)]

use super::{SignInBack, Welcome};
use crate::ui::app::QiroApp;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use crate::ui::signin_restart::OverQr;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext, px, size};

fn open(cx: &mut TestAppContext) -> (Entity<QiroApp>, VisualTestContext) {
    let root = qiro::scratch::process_dir("qiro-signin-welcome");
    qiro::settings::use_isolated_app_root(root);
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1000.), px(700.)), move |window, cx| {
        let view = cx.new(|cx| {
            let demo = ScreenshotDemo::named("signin-welcome");
            QiroApp::new_with_demo(window, cx, None, Some(demo))
        });
        let shell = cx.new(|_| QiroShell::new(view.clone()));
        *slot_in.borrow_mut() = Some(view);
        Root::new(shell, window, cx)
    });
    let app = slot.borrow().clone().expect("app view");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    frames(&mut vcx);
    (app, vcx)
}

fn frames(vcx: &mut VisualTestContext) {
    vcx.run_until_parked();
    for _ in 0..2 {
        vcx.update(|window, cx| window.render_frame(cx));
    }
}

fn click(vcx: &mut VisualTestContext, selector: &'static str) {
    let bounds = vcx.debug_bounds(selector).expect(selector);
    vcx.simulate_click(bounds.center(), Modifiers::default());
    frames(vcx);
}

#[gpui_kit::test]
fn the_start_page_leads_on_and_back_step_by_step(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx);
    let at = |vcx: &mut VisualTestContext| {
        vcx.update(|_, cx| {
            let app = app.read(cx);
            (app.auth_ui.signin.welcome, app.signin_back_to())
        })
    };
    assert_eq!(at(&mut vcx), (Welcome::Showing, None));
    click(&mut vcx, "signin-start");
    assert_eq!(at(&mut vcx), (Welcome::Passed, Some(SignInBack::Welcome)));

    // The phone form over the code: back to the QR code, then to the start.
    vcx.update(|_, cx| app.update(cx, |app, _| app.auth_ui.signin.over_qr = OverQr::PhoneForm));
    frames(&mut vcx);
    assert_eq!(at(&mut vcx).1, Some(SignInBack::Qr));
    click(&mut vcx, "signin-back");
    assert_eq!(at(&mut vcx).1, Some(SignInBack::Welcome));
    vcx.simulate_keystrokes("escape");
    frames(&mut vcx);
    assert_eq!(at(&mut vcx), (Welcome::Showing, None));

    // Enter does what the button does.
    vcx.simulate_keystrokes("enter");
    frames(&mut vcx);
    assert_eq!(at(&mut vcx).0, Welcome::Passed);
}
