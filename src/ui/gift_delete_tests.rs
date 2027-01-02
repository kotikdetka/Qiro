//! Delete Gift over the demo's gifts dialog: the entry is there only for a
//! gift TDLib lets the owner delete, it asks first, and confirming removes
//! the gift (needs the `demo-capture` feature for gpui-kit's test support).
//! The demo has no connection, so the recorded-request check lives in the
//! driver tests (`connect/tests/gift_manage.rs`).
use super::{DELETABLE, KEPT};
use crate::ui::app::QiroApp;
use crate::ui::gift_box_menu::MenuOf;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use gpui_kit::component::Root;
use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, px, size};

fn new_app(cx: &mut TestAppContext) -> (Entity<QiroApp>, VisualTestContext) {
    qiro::gift_market::set_gift_market_persistence(false);
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(800.)), move |window, cx| {
        let view = cx.new(|cx| {
            QiroApp::new_with_demo(
                window,
                cx,
                None,
                Some(ScreenshotDemo::named("ready-gift-delete")),
            )
        });
        let shell = cx.new(|_| QiroShell::new(view.clone()));
        *slot_in.borrow_mut() = Some(view);
        Root::new(shell, window, cx)
    });
    let app = slot.borrow().clone().expect("the app view");
    let vcx = VisualTestContext::from_window(handle.into(), cx);
    (app, vcx)
}

fn select(app: &Entity<QiroApp>, vcx: &mut VisualTestContext, id: &str) {
    app.update_in(vcx, |app, _, cx| {
        if let Some(session) = app.demo_session.as_mut() {
            session.payments.hub.received.view.select(Some(id.into()));
        }
        cx.notify();
    });
    vcx.run_until_parked();
}

/// A regular gift has nothing else in its ⋮ menu.
fn offers_delete(app: &Entity<QiroApp>, vcx: &mut VisualTestContext) -> bool {
    app.read_with(vcx, |app, _| app.has_gift_menu(&MenuOf::Box))
}

fn ids(app: &Entity<QiroApp>, vcx: &mut VisualTestContext) -> Vec<String> {
    app.read_with(vcx, |app, _| {
        app.session()
            .map(|s| {
                s.payments
                    .hub
                    .received
                    .rows
                    .iter()
                    .map(|g| g.id.clone())
                    .collect()
            })
            .unwrap_or_default()
    })
}

#[gpui_kit::test]
fn the_entry_appears_only_for_a_deletable_gift(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    vcx.run_until_parked();
    assert!(offers_delete(&app, vcx));
    select(&app, vcx, KEPT);
    assert!(!offers_delete(&app, vcx));
}

#[gpui_kit::test]
fn confirming_removes_the_gift_from_the_grid_and_the_box(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    vcx.run_until_parked();
    app.update_in(vcx, |app, window, cx| {
        app.ask_delete_gift(DELETABLE, window, cx)
    });
    vcx.run_until_parked();
    // The confirmation is up and nothing is gone yet.
    assert_eq!(ids(&app, vcx), [DELETABLE, KEPT]);
    // Let the alert finish sliding in and take focus.
    vcx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    vcx.run_until_parked();
    // Enter presses the alert's OK button, so this goes through `on_ok`.
    vcx.simulate_keystrokes("enter");
    vcx.run_until_parked();
    assert_eq!(ids(&app, vcx), [KEPT]);
    app.read_with(vcx, |app, _| {
        let hub = app.session().map(|s| &s.payments.hub);
        assert_eq!(
            hub.and_then(|h| h.received.view.selected().map(str::to_string)),
            None
        );
        assert_eq!(hub.map(|h| h.received.total), Some(1));
    });
}

fn new_with_owner(cx: &mut TestAppContext, owner: i64) -> (Entity<QiroApp>, VisualTestContext) {
    let (app, mut vcx) = new_app(cx);
    app.update_in(&mut vcx, |app, _, cx| {
        if let Some(session) = app.demo_session.as_mut() {
            session.payments.hub.received.owner =
                Some(qiro::telegram::envelope::MessageSender::Chat { chat_id: owner });
        }
        cx.notify();
    });
    vcx.run_until_parked();
    (app, vcx)
}

#[gpui_kit::test]
fn a_channel_you_created_offers_delete(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_with_owner(cx, super::CHANNEL);
    let vcx = &mut vcx;
    assert!(offers_delete(&app, vcx));
}

#[gpui_kit::test]
fn a_channel_you_only_administer_offers_no_delete(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_with_owner(cx, super::ADMIN_CHANNEL);
    let vcx = &mut vcx;
    assert!(!offers_delete(&app, vcx));
}
