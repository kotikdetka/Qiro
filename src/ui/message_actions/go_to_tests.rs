//! UI integration tests of the mini chat a long press opens: it stays after
//! the release, closes on a press outside, and its "Go To Message" menu
//! opens the chat.

use crate::ui::app::QiroApp;
use crate::ui::chat_row::ChatPreviewState;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Entity, Focusable, Modifiers, MouseButton, TestAppContext, VisualTestContext,
    point, px, size,
};
use qiro::ids::ChatId;

fn new_app(cx: &mut TestAppContext) -> (Entity<QiroApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(700.)), move |window, cx| {
        let view = cx.new(|cx| {
            QiroApp::new_with_demo(window, cx, None, Some(ScreenshotDemo::named("ready-chats")))
        });
        *slot_in.borrow_mut() = Some(view.clone());
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        let shell = cx.new(|_| QiroShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<QiroApp> = slot.borrow().clone().unwrap();
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    for _ in 0..2 {
        vcx.update(|window, cx| window.render_frame(cx));
    }
    vcx.run_until_parked();
    (app, vcx)
}

#[gpui_kit::test]
fn preview_row_menu_opens_the_chat(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    let (open, other) = app.read_with(vcx, |app, _| {
        let session = app.session().expect("demo session");
        let open = session.open_chat_id().expect("the demo opens a chat");
        let other = session
            .histories
            .iter()
            .find(|(id, history)| **id != open.0 && !history.messages.is_empty())
            .map(|(id, _)| ChatId(*id))
            .expect("another chat has messages");
        (open, other)
    });
    assert_ne!(open, other);
    app.update(vcx, |app, cx| {
        app.message_ui
            .menu
            .open_peek(ChatPreviewState::new(other, point(px(300.), px(300.))));
        cx.notify();
    });
    for _ in 0..2 {
        vcx.update(|window, cx| window.render_frame(cx));
    }
    let row = vcx
        .debug_bounds("chat-preview-row")
        .expect("the preview paints its rows");
    let press = row.center();
    vcx.simulate_mouse_down(press, MouseButton::Right, Modifiers::default());
    vcx.simulate_mouse_up(press, MouseButton::Right, Modifiers::default());
    vcx.run_until_parked();
    for _ in 0..2 {
        vcx.update(|window, cx| window.render_frame(cx));
    }
    // The menu opens at the press; its first item sits inside the padding.
    let item = point(press.x + px(30.), press.y + px(17.));
    vcx.simulate_mouse_move(item, None, Modifiers::default());
    vcx.simulate_click(item, Modifiers::default());
    vcx.run_until_parked();
    app.read_with(vcx, |app, _| {
        assert!(app.message_ui.menu.peek_idle(), "the preview closes");
        assert_eq!(app.session().and_then(|s| s.open_chat_id()), Some(other));
    });
}

/// Another chat with messages, and its mini chat opened over the window.
fn open_peek(app: &Entity<QiroApp>, vcx: &mut VisualTestContext) -> ChatId {
    let chat = app.read_with(vcx, |app, _| {
        let session = app.session().expect("demo session");
        let open = session.open_chat_id().expect("the demo opens a chat");
        session
            .histories
            .iter()
            .find(|(id, history)| **id != open.0 && !history.messages.is_empty())
            .map(|(id, _)| ChatId(*id))
            .expect("another chat has messages")
    });
    app.update(vcx, |app, cx| {
        app.open_chat_preview(chat, point(px(300.), px(300.)), cx);
    });
    for _ in 0..2 {
        vcx.update(|window, cx| window.render_frame(cx));
    }
    chat
}

#[gpui_kit::test]
fn the_mini_chat_stays_after_the_release_and_a_press_outside_closes_it(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    let before = app.read_with(vcx, |app, _| app.session().and_then(|s| s.open_chat_id()));
    let chat = open_peek(&app, vcx);
    app.read_with(vcx, |app, _| {
        let peek = app.message_ui.menu.peek().expect("open");
        assert!(peek.list.row_count() > 0, "its messages are drawn");
        assert_eq!(peek.chat_id, chat);
    });
    // The release that ends the long press, over the pressed row.
    vcx.simulate_mouse_up(
        point(px(300.), px(300.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    app.read_with(vcx, |app, _| assert!(!app.message_ui.menu.peek_idle()));
    // A press on the messages keeps it too.
    let panel = vcx.debug_bounds("chat-preview-panel").expect("the panel");
    vcx.simulate_click(panel.center(), Modifiers::default());
    app.read_with(vcx, |app, _| assert!(!app.message_ui.menu.peek_idle()));
    let outside = point(panel.right() + px(40.), panel.center().y);
    vcx.simulate_click(outside, Modifiers::default());
    app.read_with(vcx, |app, _| {
        assert!(app.message_ui.menu.peek_idle(), "a press outside closes it");
        assert_eq!(app.session().and_then(|s| s.open_chat_id()), before);
    });
}

#[gpui_kit::test]
fn the_header_opens_the_profile_and_the_footer_marks_the_chat(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    for selector in ["chat-preview-header", "chat-preview-mark"] {
        open_peek(&app, vcx);
        let at = vcx.debug_bounds(selector).expect("in the panel").center();
        vcx.simulate_click(at, Modifiers::default());
        vcx.run_until_parked();
        app.read_with(vcx, |app, _| {
            assert!(app.message_ui.menu.peek_idle(), "{selector} closes it");
        });
    }
}
