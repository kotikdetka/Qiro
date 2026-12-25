use super::*;
// `#[gpui_kit::test]` expands to a plain `#[test]`, which the glob above hides.
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use core::prelude::v1::test;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;

fn open(cx: &mut TestAppContext, stage: OauthStage) -> (Entity<QiroApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(800.)), move |window, cx| {
        let demo = Some(ScreenshotDemo::named("ready-oauth"));
        let view = cx.new(|cx| QiroApp::new_with_demo(window, cx, None, demo));
        let shell = cx.new(|_| QiroShell::new(view.clone()));
        *slot_in.borrow_mut() = Some(view);
        Root::new(shell, window, cx)
    });
    let app = slot.borrow().clone().expect("the app");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    app.update(&mut vcx, |app, cx| {
        *app.oauth_stage_mut().expect("a session") = stage;
        app.open_box(DialogKind::OauthLogin);
        cx.notify();
    });
    draw(&mut vcx);
    (app, vcx)
}

fn draw(vcx: &mut VisualTestContext) {
    for _ in 0..4 {
        vcx.run_until_parked();
        vcx.update(|window, _| window.refresh());
    }
    vcx.run_until_parked();
}

fn stage(app: &Entity<QiroApp>, vcx: &VisualTestContext) -> OauthStage {
    app.read_with(vcx, |app, _| {
        app.session().expect("a session").bots.oauth.clone()
    })
}

#[gpui_kit::test]
fn log_in_asks_for_the_emoji_and_cancel_returns_to_the_box(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, demo_stage(""));
    assert!(vcx.debug_bounds("oauth-box").is_some(), "the box shows");
    vcx.update(|window, cx| window.click("oauth-log-in", cx));
    draw(&mut vcx);
    assert!(matches!(stage(&app, &vcx), OauthStage::PickCode { .. }));
    vcx.update(|window, cx| window.click("oauth-code-cancel", cx));
    draw(&mut vcx);
    assert!(matches!(stage(&app, &vcx), OauthStage::Confirm { .. }));
    vcx.update(|window, cx| window.click("oauth-decline", cx));
    draw(&mut vcx);
    assert_eq!(stage(&app, &vcx), OauthStage::Idle);
    assert!(vcx.debug_bounds("oauth-box").is_none(), "Decline closes it");
}

#[gpui_kit::test]
fn a_sign_in_already_sent_keeps_its_box(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, demo_stage("busy"));
    vcx.simulate_keystrokes("escape");
    draw(&mut vcx);
    assert!(stage(&app, &vcx).accepting());
    assert!(vcx.debug_bounds("oauth-box").is_some());
}
