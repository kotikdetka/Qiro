use crate::ui::app::QiroApp;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use crate::ui::status_note::UNDO_TIME;
use gpui_kit::component::Root;
use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, px, size};
use qiro::ids::{ChatId, MessageId};

const CHAT: ChatId = ChatId(11);

fn new_app(cx: &mut TestAppContext) -> (Entity<QiroApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let demo = ScreenshotDemo::named("ready-chats");
    let handle = cx.open_window(size(px(1100.), px(800.)), move |window, cx| {
        let view = cx.new(|cx| QiroApp::new_with_demo(window, cx, None, Some(demo)));
        *slot_in.borrow_mut() = Some(view.clone());
        let shell = cx.new(|_| QiroShell::new(view));
        Root::new(shell, window, cx)
    });
    let app = slot.borrow().clone().expect("the app view");
    let vcx = VisualTestContext::from_window(handle.into(), cx);
    vcx.run_until_parked();
    (app, vcx)
}

/// Delete the chat's newest message for the user only.
fn hold_newest(app: &Entity<QiroApp>, vcx: &mut VisualTestContext) -> MessageId {
    app.update(vcx, |app, cx| {
        let ids = app.loaded_ids(CHAT, |_| true);
        let id = ids.into_iter().max_by_key(|id| id.0).expect("a message");
        assert!(app.hold_messages(CHAT, &[id], false, cx));
        id
    })
}

fn state(app: &Entity<QiroApp>, vcx: &VisualTestContext, id: MessageId) -> (bool, bool) {
    app.read_with(vcx, |app, _| {
        let session = app.session().expect("a session");
        let date = session.histories[&CHAT.0]
            .messages
            .get(&id.0)
            .map(|message| message.date);
        let hidden = session
            .withheld
            .hides_message(CHAT, id, date.unwrap_or_default());
        (date.is_some(), hidden)
    })
}

#[gpui_kit::test]
fn a_removal_waits_for_its_toast_and_then_goes(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let id = hold_newest(&app, &mut vcx);
    assert_eq!(state(&app, &vcx, id), (true, true), "hidden, not deleted");
    vcx.executor().advance_clock(UNDO_TIME);
    vcx.run_until_parked();
    assert_eq!(state(&app, &vcx, id), (false, false), "deleted");
}

#[gpui_kit::test]
fn ctrl_z_brings_the_message_back_for_good(cx: &mut TestAppContext) {
    crate::ui::app_render::pin_toasts_for_tests();
    let (app, mut vcx) = new_app(cx);
    let id = hold_newest(&app, &mut vcx);
    app.update(&mut vcx, |app, cx| {
        assert!(app.undo_by_key(cx));
        assert!(!app.undo_by_key(cx), "its toast is gone");
    });
    assert_eq!(state(&app, &vcx, id), (true, false));
    vcx.executor().advance_clock(UNDO_TIME * 2);
    vcx.run_until_parked();
    assert_eq!(state(&app, &vcx, id), (true, false));
}

#[gpui_kit::test]
fn the_next_removal_sends_the_one_before(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let first = hold_newest(&app, &mut vcx);
    let second = app.update(&mut vcx, |app, cx| {
        let ids = app.loaded_ids(CHAT, |m| m.id != first);
        let id = ids.into_iter().max_by_key(|id| id.0).expect("another");
        assert!(app.hold_messages(CHAT, &[id], false, cx));
        id
    });
    assert_eq!(state(&app, &vcx, first), (false, false));
    assert_eq!(state(&app, &vcx, second), (true, true));
    // The account leaves the screen, or the app quits.
    app.update(&mut vcx, |app, _| app.commit_held_removal());
    assert_eq!(state(&app, &vcx, second), (false, false));
}

#[gpui_kit::test]
fn a_delete_for_everyone_is_not_held(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    app.update(&mut vcx, |app, cx| {
        let ids = app.loaded_ids(CHAT, |_| true);
        assert!(!app.hold_messages(CHAT, &ids, true, cx));
        assert!(!app.hold_messages(CHAT, &[MessageId(1)], false, cx));
    });
}
