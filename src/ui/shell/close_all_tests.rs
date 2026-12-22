//! A press on empty space closes the box and Settings under it; Escape
//! closes the box alone.
use crate::ui::app::QiroApp;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AppContext, Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px, size,
};
use qiro::settings_catalog::Page;

fn box_over_settings(cx: &mut TestAppContext) -> (Entity<QiroApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(800.)), move |window, cx| {
        let view = cx.new(|cx| {
            QiroApp::new_with_demo(window, cx, None, Some(ScreenshotDemo::named("ready-chats")))
        });
        *slot_in.borrow_mut() = Some(view.clone());
        let shell = cx.new(|_| QiroShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<QiroApp> = slot.borrow().clone().expect("the app");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    vcx.run_until_parked();
    app.update(&mut vcx, |app, cx| {
        app.open_settings(Some(Page::Account), cx);
        app.open_accounts(cx);
    });
    frames(&mut vcx);
    assert!(box_open(&app, &mut vcx));
    (app, vcx)
}

fn frames(vcx: &mut VisualTestContext) {
    for _ in 0..3 {
        vcx.run_until_parked();
        vcx.executor()
            .advance_clock(std::time::Duration::from_millis(300));
        vcx.update(|window, cx| window.render_frame(cx));
    }
}

fn box_open(app: &Entity<QiroApp>, vcx: &mut VisualTestContext) -> bool {
    app.read_with(vcx, |app, _| {
        !matches!(
            app.account.accounts.dialog,
            crate::ui::accounts::AccountsDialog::Closed
        )
    })
}

#[gpui_kit::test]
fn a_press_on_empty_space_closes_the_box_and_settings(cx: &mut TestAppContext) {
    let (app, mut vcx) = box_over_settings(cx);
    let vcx = &mut vcx;
    let empty = point(px(40.), px(700.));
    vcx.simulate_mouse_down(empty, MouseButton::Left, Modifiers::default());
    vcx.simulate_mouse_up(empty, MouseButton::Left, Modifiers::default());
    frames(vcx);
    assert!(!box_open(&app, vcx));
    app.read_with(vcx, |app, _| assert!(!app.settings.open()));
}

#[gpui_kit::test]
fn escape_closes_the_box_alone(cx: &mut TestAppContext) {
    let (app, mut vcx) = box_over_settings(cx);
    let vcx = &mut vcx;
    vcx.simulate_keystrokes("escape");
    frames(vcx);
    assert!(!box_open(&app, vcx));
    app.read_with(vcx, |app, _| assert!(app.settings.open()));
}
