//! What a window stops showing fades out from its last frame, and every
//! picture taken for that is dropped when the fade ends or the app locks.

use super::Layer;
use crate::ui::app::QiroApp;
use crate::ui::appearance::own_appearance_prefs;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use crate::ui::surface_reveal::{ENTER, EXIT};
use gpui_kit::base::PopupsClosed;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext, Entity, Focusable, TestAppContext, VisualTestContext, px, size};
use qiro::layout_style::LayoutStyle;
use std::time::Duration;

const PAST: Duration = Duration::from_millis(20);

fn new_app(cx: &mut TestAppContext) -> (Entity<QiroApp>, VisualTestContext) {
    qiro::settings::use_isolated_app_root(qiro::scratch::process_dir("qiro-layer-fade"));
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1200.), px(800.)), move |window, cx| {
        window.set_test_snapshots_supported(true);
        let view = cx.new(|cx| {
            QiroApp::new_with_demo(window, cx, None, Some(ScreenshotDemo::named("ready-chats")))
        });
        *slot_in.borrow_mut() = Some(view.clone());
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        let shell = cx.new(|_| QiroShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<QiroApp> = slot.borrow().clone().expect("app");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    app.update(&mut vcx, |app, cx| {
        app.set_appearance(cx, |appearance| appearance.layout = LayoutStyle::Classic);
    });
    frames(&mut vcx);
    vcx.run_until_parked();
    pass(&mut vcx, ENTER);
    assert!(!fading(&app, &mut vcx), "nothing opened yet");
    (app, vcx)
}

fn frames(vcx: &mut VisualTestContext) {
    for _ in 0..2 {
        vcx.update(|window, cx| window.render_frame(cx));
    }
}

fn pass(vcx: &mut VisualTestContext, time: Duration) {
    vcx.executor().advance_clock(time + PAST);
    frames(vcx);
}

fn fading(app: &Entity<QiroApp>, vcx: &mut VisualTestContext) -> bool {
    app.read_with(vcx, |app, _| app.frame.surfaces.layers.run.is_some())
}

#[gpui_kit::test]
fn settings_fade_in_and_out_and_leave_no_picture(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("qiro-layer-fade-settings");
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    let before = vcx.update(|window, _| window.live_snapshot_count());
    app.update(vcx, |app, cx| {
        app.open_settings(None, cx);
        cx.notify();
    });
    frames(vcx);
    assert!(fading(&app, vcx));
    let rise = app.read_with(vcx, |app, cx| app.layer_rise(Layer::Settings, cx));
    assert!(rise > px(0.), "the box starts below its place");
    pass(vcx, ENTER);
    assert!(!fading(&app, vcx));
    app.update(vcx, |app, cx| {
        app.close_settings();
        cx.notify();
    });
    frames(vcx);
    assert!(fading(&app, vcx), "closing fades too");
    pass(vcx, EXIT);
    assert!(!fading(&app, vcx));
    frames(vcx);
    assert_eq!(
        vcx.update(|window, _| window.live_snapshot_count()),
        before,
        "every picture dropped"
    );
}

#[gpui_kit::test]
fn another_chat_fades_in_the_lines_look(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("qiro-layer-fade-chat");
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        if let Some(session) = app.demo_session.as_mut() {
            let open = session.open_chat_id().map(|chat| chat.0);
            let next = session.chats.keys().copied().find(|id| Some(*id) != open);
            session.open_chat(qiro::ids::ChatId(next.expect("another chat")));
        }
        cx.notify();
    });
    frames(vcx);
    assert!(fading(&app, vcx));
    pass(vcx, ENTER);
    assert!(!fading(&app, vcx));
}

#[gpui_kit::test]
fn a_closed_popup_of_the_kit_fades(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("qiro-layer-fade-popup");
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    vcx.update(|window, cx| PopupsClosed::note(window, cx));
    vcx.run_until_parked();
    frames(vcx);
    assert!(fading(&app, vcx));
    pass(vcx, EXIT);
    assert!(!fading(&app, vcx));
}

/// The sign-in screen's entrance hides the form until it ends, so it asks
/// for its frames behind another app too.
#[gpui_kit::test]
fn a_covering_run_ticks_behind_another_app(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("qiro-layer-fade-behind");
    let (app, mut vcx) = new_app(cx);
    app.update(&mut vcx, |app, cx| {
        app.frame.window_active.set(false);
        app.frame.animation_demand.set(0);
        app.request_app_tick(60, cx);
        assert_eq!(app.frame.animation_demand.get(), 0, "motion rests there");
        app.request_app_tick_to_end(60, cx);
        assert_eq!(app.frame.animation_demand.get(), 60);
    });
}
