//! The schedule box and its date row on a demo `QiroApp`.
#![cfg(feature = "demo-capture")]

use super::DAY;
use crate::ui::app::QiroApp;
use crate::ui::scheduled::ScheduleTarget;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use crate::ui::wall_clock::WallClock;
use gpui_kit::component::{Root, WindowExt};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, Focusable, TestAppContext, VisualTestContext, px, size};
use qiro::schedule::MAX_SCHEDULE_SECS;

fn new_app(cx: &mut TestAppContext) -> (Entity<QiroApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(|cx| cx.set_global(WallClock::chicago_repeated_hour()));
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let demo = ScreenshotDemo::named("ready-chats");
    let handle = cx.open_window(size(px(1100.), px(700.)), move |window, cx| {
        let view = cx.new(|cx| QiroApp::new_with_demo(window, cx, None, Some(demo)));
        *slot_in.borrow_mut() = Some(view.clone());
        let shell = cx.new(|_| QiroShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<QiroApp> = slot.borrow().clone().unwrap();
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    frames(&mut vcx);
    (app, vcx)
}

fn frames(vcx: &mut VisualTestContext) {
    for _ in 0..4 {
        vcx.update(|window, cx| {
            window.render_frame(cx);
        });
        vcx.run_until_parked();
    }
}

#[gpui_kit::test]
fn a_day_stays_within_the_days_allowed_and_keeps_the_time(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    app.update_in(&mut vcx, |app, window, cx| {
        app.open_schedule_picker(ScheduleTarget::Composer, window, cx);
        let picker = app.chat_ui.schedule_picker.as_ref().expect("picker");
        let date = picker.date.clone();
        let before = date.shown(cx).expect("shown");
        let today = before.day_number();
        date.set_day(today + 3, window, cx);
        let after = date.shown(cx).expect("shown");
        assert_eq!(after.day_number(), today + 3);
        assert_eq!((after.hour, after.minute), (before.hour, before.minute));
        date.set_day(today - 40, window, cx);
        assert_eq!(date.shown(cx).map(|c| c.day_number()), Some(today));
        date.set_day(today + 4000, window, cx);
        let last = date.shown(cx).expect("shown").day_number();
        assert!((last - today - MAX_SCHEDULE_SECS / DAY).abs() <= 1);
    });
}

#[gpui_kit::test]
fn the_schedule_box_opens_in_the_middle_ready_to_type_a_time(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    app.update_in(&mut vcx, |app, window, cx| {
        app.open_schedule_picker(ScheduleTarget::Composer, window, cx);
    });
    frames(&mut vcx);
    let bounds = vcx.debug_bounds("dialog-0").expect("the box");
    assert!((bounds.center().x - px(550.)).abs() < px(2.), "{bounds:?}");
    assert!((bounds.center().y - px(350.)).abs() < px(2.), "{bounds:?}");
    let date = app.read_with(&vcx, |app, _| {
        let picker = app.chat_ui.schedule_picker.as_ref().expect("picker");
        picker.date.clone()
    });
    vcx.update(|window, cx| {
        let time = date.state.read(cx).time_field();
        assert!(time.read(cx).focus_handle(cx).is_focused(window));
    });
    // A click on the day opens the month over the box; a day closes it.
    let day = vcx.debug_bounds("date-time-day").expect("the day");
    vcx.simulate_click(day.center(), Default::default());
    frames(&mut vcx);
    vcx.update(|window, cx| {
        assert!(window.has_active_dialog(cx));
        window.close_dialog(cx);
    });
    frames(&mut vcx);
    app.read_with(&vcx, |app, _| {
        assert!(app.chat_ui.schedule_picker.is_some(), "the box stays");
    });
}
