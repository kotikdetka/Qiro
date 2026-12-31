//! The invite box: it opens over the call, a click picks, and picking
//! someone outside the group asks before anything is sent.
use super::{InviteStep, QiroApp};
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use gpui_kit::component::Root;
use gpui_kit::{AppContext, TestAppContext, VisualTestContext, px, size};

#[gpui_kit::test]
fn someone_outside_the_group_is_asked_about_first(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(800.)), move |window, cx| {
        let demo = Some(ScreenshotDemo::named("ready-group-call-invite"));
        let view = cx.new(|cx| QiroApp::new_with_demo(window, cx, None, demo));
        let shell = cx.new(|_| QiroShell::new(view.clone()));
        *slot_in.borrow_mut() = Some(view);
        Root::new(shell, window, cx)
    });
    let app = slot.borrow().clone().expect("the app");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    vcx.run_until_parked();
    app.update_in(&mut vcx, |app, window, cx| {
        let view = app.group_call_invite_view(cx).expect("the box is open");
        assert_eq!(view.first_pickable(), Some((4611, true)));
        assert!(view.people.rows.iter().all(|row| row.user_id != 4611));
        app.toggle_group_call_invite(4611, true, cx);
        app.toggle_group_call_invite(4621, false, cx);
        app.submit_group_call_invite(window, cx);
        assert!(app.invite_box().is_some_and(|open| {
            open.step == InviteStep::ConfirmAdd && open.picks.all() == [4611, 4621]
        }));
        app.close_group_call_invite(cx);
        assert!(!app.invite_open());
    });
}
