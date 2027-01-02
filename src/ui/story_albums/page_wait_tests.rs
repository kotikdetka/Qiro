//! The story page's waits through the real app: the picker changes on the
//! answer to the call, not on the press.
#![deny(clippy::indexing_slicing)]

use crate::ui::app::QiroApp;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use crate::ui::story_page::{PageWait, StoryPage};
use gpui_kit::component::Root;
use gpui_kit::{AppContext, Entity, Focusable, TestAppContext, VisualTestContext, px, size};
use qiro::ids::{ChatId, RequestId};
use qiro::story_page::{StoryPageOp, StoryPageOpState};

const CHAT: ChatId = ChatId(1);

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
    let app: Entity<QiroApp> = slot.borrow().clone().expect("the window made the app");
    (app, VisualTestContext::from_window(handle.into(), cx))
}

fn set_op(app: &mut QiroApp, state: StoryPageOpState) {
    if let Some(session) = app.demo_session.as_deref_mut() {
        session.stories.page_ops.begin(StoryPageOp {
            kind: qiro::story_page::StoryPageOpKind::AddAlbumStories,
            state,
            chat_id: Some(CHAT),
        });
    }
}

/// The picker of album 3 with story 11 ticked, waiting on `wait`.
fn picking(
    app: &mut QiroApp,
    wait: PageWait,
    window: &mut gpui_kit::Window,
    cx: &mut gpui_kit::Context<QiroApp>,
) {
    app.stories.page = Some(StoryPage::new(CHAT, window, cx));
    app.open_album_picker(3, cx);
    app.toggle_picker_story(11, cx);
    if let Some(page) = app.stories.page.as_mut() {
        page.wait = wait;
    }
}

fn saving(request: RequestId) -> PageWait {
    PageWait::SavingPicker {
        album_id: 3,
        requests: vec![request],
    }
}

/// Save pressed with a story ticked: while the call is on its way, and
/// after it fails, the tick stays.
#[gpui_kit::test]
fn a_failed_save_keeps_the_picker_and_its_ticks(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let request = RequestId(700);
    app.update_in(&mut vcx, |app, window, cx| {
        picking(app, saving(request), window, cx);
        set_op(app, StoryPageOpState::Sending { request });
        app.story_page_upkeep(cx);
        let page = app.stories.page.as_ref().expect("the page");
        assert_eq!(page.wait, saving(request), "still waiting");
        set_op(
            app,
            StoryPageOpState::Failed {
                request,
                reason: "FLOOD".into(),
            },
        );
        app.story_page_upkeep(cx);
        let page = app.stories.page.as_ref().expect("the page");
        assert_eq!(page.wait, PageWait::Idle, "a failure ends the wait");
        assert_eq!(
            page.picker.as_ref().map(|picker| picker.added()),
            Some(vec![11])
        );
    });
}

#[gpui_kit::test]
fn a_saved_picker_goes_back_to_the_profile(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let request = RequestId(701);
    app.update_in(&mut vcx, |app, window, cx| {
        picking(app, saving(request), window, cx);
        set_op(app, StoryPageOpState::Succeeded { request });
        app.story_page_upkeep(cx);
        assert!(app.stories.page.is_none());
    });
}

/// The adds went out and the removes did not: the picker stays for a retry,
/// which no longer sends the adds.
#[gpui_kit::test]
fn a_partly_sent_save_does_not_send_its_adds_twice(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let request = RequestId(750);
    app.update_in(&mut vcx, |app, window, cx| {
        let wait = PageWait::SavingPickerPartly {
            album_id: 3,
            requests: vec![request],
            added: vec![11],
        };
        picking(app, wait, window, cx);
        set_op(app, StoryPageOpState::Succeeded { request });
        app.story_page_upkeep(cx);
        let page = app.stories.page.as_ref().expect("the page");
        let picker = page.picker.as_ref().expect("the picker");
        assert!(picker.added().is_empty());
        assert!(picker.is_selected(11));
    });
}

/// Nothing goes while another change of the chat's stories is in flight.
#[gpui_kit::test]
fn a_second_change_waits_for_the_first(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let request = RequestId(740);
    app.update_in(&mut vcx, |app, window, cx| {
        picking(app, PageWait::Idle, window, cx);
        set_op(app, StoryPageOpState::Sending { request });
        let sent = app.story_page_send("save", |_, _| panic!("not sent"), cx);
        assert!(matches!(sent, super::PageSend::Nothing));
    });
}

#[gpui_kit::test]
fn a_frame_with_the_call_still_out_does_not_ask_for_another(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let request = RequestId(730);
    app.update_in(&mut vcx, |app, window, cx| {
        picking(app, saving(request), window, cx);
        set_op(app, StoryPageOpState::Sending { request });
    });
    vcx.run_until_parked();
    let notified = std::rc::Rc::new(std::cell::Cell::new(0_u32));
    let counted = notified.clone();
    let _watch = vcx.update(|_, cx| cx.observe(&app, move |_, _| counted.set(counted.get() + 1)));
    app.update_in(&mut vcx, |app, _, cx| app.story_page_upkeep(cx));
    assert_eq!(notified.get(), 0, "no redraw while the call is out");
    app.update_in(&mut vcx, |app, _, cx| {
        set_op(app, StoryPageOpState::Succeeded { request });
        app.story_page_upkeep(cx);
    });
    assert!(notified.get() >= 1, "the answer redraws");
}
