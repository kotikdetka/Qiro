//! The cards over the chat list: one asked at a time, and only over the
//! main list.

use super::*;
// `super::*` brings gpui's `test` attribute; the plain one is meant.
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use core::prelude::v1::test;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{Entity, TestAppContext, VisualTestContext, size};
use qiro::state::{UnconfirmedAlert, UnconfirmedEntry};

fn open(cx: &mut TestAppContext, kind: &'static str) -> (Entity<QiroApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(700.)), move |window, cx| {
        let demo = ScreenshotDemo::named(kind);
        let view = cx.new(|cx| QiroApp::new_with_demo(window, cx, None, Some(demo)));
        *slot_in.borrow_mut() = Some(view.clone());
        let shell = cx.new(|_| QiroShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<QiroApp> = slot.borrow().clone().expect("the app view");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    settle(&mut vcx);
    (app, vcx)
}

fn settle(vcx: &mut VisualTestContext) {
    for _ in 0..2 {
        vcx.update(|window, cx| window.render_frame(cx));
        vcx.run_until_parked();
        vcx.executor()
            .advance_clock(std::time::Duration::from_millis(400));
    }
    vcx.update(|window, cx| window.render_frame(cx));
}

fn shown(vcx: &mut VisualTestContext, id: &'static str) -> bool {
    vcx.update(|window, _| window.try_find(id).is_some())
}

fn new_login(app: &mut QiroApp) {
    if let Some(session) = app.session_mut() {
        session.settings.notices.unconfirmed = Some(UnconfirmedAlert {
            first: None,
            count: 1,
            entries: vec![UnconfirmedEntry {
                id: 1,
                bot: false,
                device: "Example Desktop".into(),
                location: "Springfield".into(),
            }],
        });
    }
}

#[gpui_kit::test]
fn the_new_login_card_stays_inside_the_chat_list(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, "ready-new-login");
    let vcx = &mut vcx;
    let list = app.read_with(vcx, |app, _| app.list_width());
    let card = vcx
        .debug_bounds("unconfirmed-login-card")
        .expect("the login card");
    assert!(card.right() <= list, "{card:?} is wider than {list:?}");
    assert!(shown(vcx, "unconfirmed-login-yes"));
    assert!(shown(vcx, "unconfirmed-login-no"));
}

#[gpui_kit::test]
fn a_new_login_goes_before_an_auction_and_an_auction_before_a_suggestion(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, "ready-gift-auction");
    app.update_in(&mut vcx, |app, _, cx| {
        if let Some(session) = app.session_mut() {
            session
                .chat_list
                .suggestions
                .add_action(qiro::chatlist_suggestions::ACTION_PHOTO);
        }
        assert!(matches!(app.asked_notice(cx), Some(ListNotice::Auction(_))));
        new_login(app);
        assert!(matches!(app.asked_notice(cx), Some(ListNotice::Login(_))));
        if let Some(session) = app.session_mut() {
            session.settings.notices.unconfirmed = None;
        }
        if let Some(market) = app.gift_market_mut() {
            market.active.clear();
        }
        assert!(matches!(
            app.asked_notice(cx),
            Some(ListNotice::Suggestion(_))
        ));
    });
}

#[gpui_kit::test]
fn the_archive_shows_no_card(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, "ready-new-login");
    let vcx = &mut vcx;
    assert!(shown(vcx, "unconfirmed-login-yes"));
    app.update(vcx, |app, cx| {
        app.set_chat_list_view(ChatListFilter::Archived, None);
        cx.notify();
    });
    settle(vcx);
    assert!(!shown(vcx, "unconfirmed-login-yes"));
}
