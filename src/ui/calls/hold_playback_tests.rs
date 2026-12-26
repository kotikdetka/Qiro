//! A call pauses the song playing in chat 11 (`ready-audio`) and gives it
//! back at its end.
use super::*;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use core::prelude::v1::test;
use gpui_kit::{TestAppContext, VisualTestContext, px, size};

fn open_app(cx: &mut TestAppContext) -> (Entity<QiroApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(800.)), move |window, cx| {
        let view = cx.new(|cx| {
            QiroApp::new_with_demo(window, cx, None, Some(ScreenshotDemo::named("ready-audio")))
        });
        *slot_in.borrow_mut() = Some(view.clone());
        let shell = cx.new(|_| QiroShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<QiroApp> = slot.borrow().clone().expect("the app");
    let vcx = VisualTestContext::from_window(handle.into(), cx);
    vcx.run_until_parked();
    (app, vcx)
}

fn set_call(app: &Entity<QiroApp>, vcx: &mut VisualTestContext, on: bool) {
    app.update(vcx, |app, cx| {
        let state = CallState::Pending {
            is_created: false,
            is_received: false,
        };
        let session = app.session_mut().expect("a session");
        session.calls.active_call = on.then(|| ActiveCall::fresh(5, 41, true, false, state));
        app.sync_call_hold(cx);
    });
}

fn plays(app: &Entity<QiroApp>, vcx: &mut VisualTestContext) -> bool {
    app.read_with(vcx, |app, _| app.is_playing())
}

#[gpui_kit::test]
fn a_call_pauses_the_song_and_gives_it_back(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_app(cx);
    assert!(plays(&app, &mut vcx));
    set_call(&app, &mut vcx, true);
    assert!(!plays(&app, &mut vcx), "paused by the call");
    set_call(&app, &mut vcx, false);
    assert!(plays(&app, &mut vcx), "back after the call");
}

#[gpui_kit::test]
fn a_song_you_paused_stays_paused_after_a_call(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_app(cx);
    app.update(&mut vcx, |app, _| app.pause_active_playback());
    set_call(&app, &mut vcx, true);
    set_call(&app, &mut vcx, false);
    assert!(!plays(&app, &mut vcx));
}

#[gpui_kit::test]
fn a_song_played_and_paused_in_the_call_is_left_alone(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_app(cx);
    set_call(&app, &mut vcx, true);
    app.update(&mut vcx, |app, cx| {
        app.resume_active_playback(cx);
        app.sync_call_hold(cx);
        app.pause_active_playback();
    });
    set_call(&app, &mut vcx, false);
    assert!(!plays(&app, &mut vcx));
}
