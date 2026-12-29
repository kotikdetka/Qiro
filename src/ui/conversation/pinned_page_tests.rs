//! The pinned-messages page: opened from the bar, left by back, Escape, a
//! reply, a jump or the last unpin.

use super::*;
// `super::*` brings gpui's `test` attribute; the plain one is meant.
use crate::ui::keybindings::bind_keys;
use crate::ui::pinned_page_demo::PINNED;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use core::prelude::v1::test;
use gpui_kit::component::Root;
use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::{Entity, Focusable, TestAppContext, VisualTestContext, size};

const CHAT: ChatId = ChatId(11);

/// The demo with its pinned page opened from the bar.
fn open_page(cx: &mut TestAppContext, kind: &'static str) -> (Entity<QiroApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(900.)), move |window, cx| {
        let demo = ScreenshotDemo::named(kind);
        let view = cx.new(|cx| QiroApp::new_with_demo(window, cx, None, Some(demo)));
        *slot_in.borrow_mut() = Some(view.clone());
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        let shell = cx.new(|_| QiroShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<QiroApp> = slot.borrow().clone().expect("the app view");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    settle(&mut vcx);
    vcx.update(|window, cx| window.click("pinned-bar-list", cx));
    settle(&mut vcx);
    (app, vcx)
}

fn settle(vcx: &mut VisualTestContext) {
    for _ in 0..2 {
        vcx.update(|window, cx| window.render_frame(cx));
        vcx.run_until_parked();
    }
    vcx.update(|window, cx| window.render_frame(cx));
}

fn shown(vcx: &mut VisualTestContext, id: &'static str) -> bool {
    vcx.update(|window, _| window.try_find(id).is_some())
}

fn page(app: &Entity<QiroApp>, vcx: &mut VisualTestContext) -> Option<ChatId> {
    app.read_with(vcx, |app, _| app.pinned_page())
}

#[gpui_kit::test]
fn the_page_lists_only_the_pins_oldest_first(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_page(cx, "ready-pinned-page");
    let vcx = &mut vcx;
    assert_eq!(page(&app, vcx), Some(CHAT));
    assert!(shown(vcx, "pinned-back"));
    assert!(shown(vcx, "pinned-page-action"));
    assert!(!shown(vcx, "pinned-bar-list"), "the bar is not on its page");
    let rows: Vec<i64> = app.read_with(vcx, |app, _| {
        app.history
            .rows
            .iter()
            .filter_map(HistoryRow::first_id)
            .map(|id| id.0)
            .collect()
    });
    assert_eq!(rows, PINNED);
}

#[gpui_kit::test]
fn back_and_escape_return_to_the_chat(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_page(cx, "ready-pinned-page");
    let vcx = &mut vcx;
    vcx.update(|window, cx| window.click("pinned-back", cx));
    settle(vcx);
    assert_eq!(page(&app, vcx), None);
    // Opened while typing: the composer that had the keys is gone.
    app.update_in(vcx, |app, window, cx| {
        app.focus_opened_chat(window, cx);
        assert!(app.composer.read(cx).focus_handle(cx).is_focused(window));
    });
    settle(vcx);
    vcx.update(|window, cx| window.click("pinned-bar-list", cx));
    settle(vcx);
    assert_eq!(page(&app, vcx), Some(CHAT));
    vcx.simulate_keystrokes("escape");
    settle(vcx);
    assert_eq!(page(&app, vcx), None);
    let open = app.read_with(vcx, |app, _| app.session().and_then(|s| s.open_chat_id()));
    assert_eq!(open, Some(CHAT), "Escape closes the page, not the chat");
}

#[gpui_kit::test]
fn a_reply_or_a_jump_shows_the_chat(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_page(cx, "ready-pinned-page");
    let vcx = &mut vcx;
    app.update_in(vcx, |app, window, cx| {
        app.begin_reply_from_message(CHAT, MessageId(203), window, cx);
    });
    settle(vcx);
    assert_eq!(page(&app, vcx), None);
    app.update(vcx, |app, cx| {
        app.set_pinned_list_open(CHAT, true);
        assert_eq!(app.pinned_page(), Some(CHAT), "a reply already there stays");
        app.go_to_pinned(CHAT, MessageId(203), cx);
    });
    settle(vcx);
    assert_eq!(page(&app, vcx), None);
}

#[gpui_kit::test]
fn the_last_unpin_closes_the_page(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_page(cx, "ready-pinned-page");
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        let history = app
            .session_mut()
            .and_then(|session| session.histories.get_mut(&CHAT.0))
            .expect("history");
        for id in PINNED {
            history.messages.remove(&id);
        }
        cx.notify();
    });
    settle(vcx);
    assert!(app.read_with(vcx, |app, _| app.history.pinned_list_open.is_none()));
}

#[gpui_kit::test]
fn a_reader_hides_the_bar_and_is_never_offered_to_unpin(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_page(cx, "ready-pinned-page-reader");
    let vcx = &mut vcx;
    assert_eq!(page(&app, vcx), Some(ChatId(13)));
    let label = tr(keys::PINNED_HIDE_ALL);
    assert!(vcx.update(|window, _| window.try_find_by_label(label).is_some()));
}
