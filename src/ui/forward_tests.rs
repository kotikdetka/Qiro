//! The forward box follows tdesktop's `ShowForwardMessagesBox`: Enter and a
//! click take the chat at once, or tick it while others are ticked (needs
//! the `demo-capture` feature for gpui-kit's test support).
use crate::ui::app::QiroApp;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use gpui_kit::component::Root;
use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, px, size};
use qiro::composer::ForwardDraft;
use qiro::ids::{ChatId, MessageId};

fn new_app(cx: &mut TestAppContext) -> (Entity<QiroApp>, Entity<QiroShell>, VisualTestContext) {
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
                Some(ScreenshotDemo::named("ready-privacy")),
            )
        });
        let shell = cx.new(|_| QiroShell::new(view.clone()));
        *slot_in.borrow_mut() = Some((view, shell.clone()));
        Root::new(shell, window, cx)
    });
    let (app, shell) = slot.borrow().clone().unwrap();
    let vcx = VisualTestContext::from_window(handle.into(), cx);
    (app, shell, vcx)
}

#[gpui_kit::test]
fn enter_ticks_the_first_match_beside_other_ticks_and_never_sends(cx: &mut TestAppContext) {
    let (app, _shell, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    app.update_in(vcx, |app, window, cx| {
        // A message the history holds: a draft of a missing one is empty.
        let (first, message) = {
            let session = app.demo_session.as_ref().expect("demo session");
            let (chat, history) = session
                .histories
                .iter()
                .find(|(_, history)| !history.messages.is_empty())
                .expect("a chat with messages");
            let id = history.messages.keys().next().copied().expect("a message");
            (ChatId(*chat), MessageId(id))
        };
        app.share.forward =
            ForwardDraft::from_message(first, qiro::ids::TopicId::None, message, false).map_or(
                crate::ui::forward_stage::ForwardStage::None,
                crate::ui::forward_stage::ForwardStage::Selecting,
            );
        app.open_forward_picker(window, cx);
        assert_eq!(app.share.tick_count(), 0);
        // Ctrl+Enter with nothing ticked does nothing.
        app.submit_share_from_search(window, cx);
        assert!(app.share.forward.picker_open());
        let chats: Vec<ChatId> = {
            let session = app.demo_session.as_ref().expect("demo session");
            app.share_box_chats(session, "")
                .iter()
                .map(|chat| chat.id)
                .collect()
        };
        app.share.toggle_tick(chats[1]);
        app.activate_first_forward_destination(window, cx);
        assert!(app.share.is_ticked(chats[0]));
        app.activate_first_forward_destination(window, cx);
        assert!(!app.share.is_ticked(chats[0]));
        assert!(app.share.forward.picker_open());
        // With nothing ticked Enter takes the chat: its forward bar waits.
        app.share.toggle_tick(chats[1]);
        let target = chats
            .iter()
            .copied()
            .find(|id| {
                !app.demo_session
                    .as_ref()
                    .is_some_and(|session| session.is_saved_messages(*id))
            })
            .expect("a chat to forward to");
        app.pick_share_destination(target, window, cx);
        assert!(!app.share.forward.picker_open());
        assert!(matches!(
            app.share.forward,
            crate::ui::forward_stage::ForwardStage::Bar { dest, .. } if dest == target
        ));
    });
}

/// What was typed in the share box goes with the box, on whichever way out,
/// and the next box starts empty with nothing ticked.
#[gpui_kit::test]
fn the_share_boxs_text_and_ticks_go_with_the_box(cx: &mut TestAppContext) {
    let (app, _shell, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    app.update_in(vcx, |app, window, cx| {
        let (chat, message) = {
            let session = app.demo_session.as_ref().expect("demo session");
            let (chat, history) = session
                .histories
                .iter()
                .find(|(_, history)| !history.messages.is_empty())
                .expect("a chat with messages");
            let id = history.messages.keys().next().copied().expect("a message");
            (ChatId(*chat), MessageId(id))
        };
        app.share.forward =
            ForwardDraft::from_message(chat, qiro::ids::TopicId::None, message, false).map_or(
                crate::ui::forward_stage::ForwardStage::None,
                crate::ui::forward_stage::ForwardStage::Selecting,
            );
        app.open_forward_picker(window, cx);
        app.share.toggle_tick(chat);
        app.share
            .comment_input
            .update(cx, |input, cx| input.set_value("look", window, cx));
        app.share
            .search_input
            .update(cx, |input, cx| input.set_value("ann", window, cx));
        app.close_forward_picker(window, cx);
    });
    vcx.run_until_parked();
    vcx.simulate_resize(size(px(1101.), px(800.)));
    vcx.run_until_parked();
    app.update_in(vcx, |app, window, cx| {
        assert!(app.share.comment_input.read(cx).value().is_empty());
        assert!(app.share.search_input.read(cx).value().is_empty());
        app.open_forward_picker(window, cx);
        assert_eq!(app.share.tick_count(), 0, "a new box starts with no ticks");
    });
}

/// The Shift+click anchor is the selection's: a new selection starts with
/// none, not with the row an earlier one ended on.
#[gpui_kit::test]
fn a_new_selection_starts_without_the_old_ones_anchor(cx: &mut TestAppContext) {
    let (app, _shell, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    app.update_in(vcx, |app, window, cx| {
        let (chat, ids) = {
            let session = app.demo_session.as_ref().expect("demo session");
            let (chat, history) = session
                .histories
                .iter()
                .find(|(_, history)| history.messages.len() >= 2)
                .expect("a chat with two messages");
            let ids: Vec<MessageId> = history.messages.keys().map(|id| MessageId(*id)).collect();
            (ChatId(*chat), ids)
        };
        let (first, second) = (ids[0], ids[1]);
        app.toggle_forward_select(chat, first, false, cx);
        app.set_selection_anchor(first);
        assert_eq!(app.selection_anchor(), Some(first));
        app.end_selection(window, cx);
        assert_eq!(app.selection_anchor(), None, "the selection took it along");
        app.toggle_forward_select(chat, second, false, cx);
        assert_eq!(app.selection_anchor(), None, "a new selection has none yet");
    });
}
