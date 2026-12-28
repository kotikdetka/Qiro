#![cfg(test)]
#![cfg(feature = "demo-capture")]
//! "Add to folder" for the checked chats.

use crate::ui::app::QiroApp;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use gpui_kit::component::Root;
use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, px, size};
use qiro::telegram::envelope::ChatFolderInfo;

/// The ready chat list with folder 7 "Design" and its first two chats checked.
fn open(cx: &mut TestAppContext) -> (Entity<QiroApp>, VisualTestContext, Vec<i64>) {
    cx.update(gpui_kit::init);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(800.)), move |window, cx| {
        let view = cx.new(|cx| {
            QiroApp::new_with_demo(window, cx, None, Some(ScreenshotDemo::named("ready-chats")))
        });
        *slot_in.borrow_mut() = Some(view.clone());
        let shell = cx.new(|_| QiroShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<QiroApp> = slot.borrow().clone().expect("app");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    vcx.run_until_parked();
    let ids = app.update(&mut vcx, |app, _| {
        let session = app.demo_session.as_mut().expect("a demo session");
        session.chat_list.chat_folders = vec![ChatFolderInfo {
            id: 7,
            name: "Design".into(),
            icon_name: String::new(),
            color_id: -1,
            name_entities: Vec::new(),
            is_shareable: false,
            has_my_invite_links: false,
        }];
        let mut ids: Vec<i64> = session
            .chats
            .values()
            .filter(|chat| chat.in_main_list() && chat.supported())
            .map(|chat| chat.id.0)
            .collect();
        ids.sort_unstable();
        ids.truncate(2);
        for id in &ids {
            if let Some(chat) = session.chats.get_mut(id) {
                chat.folder_positions.clear();
            }
        }
        app.chat_list.selected = ids.iter().copied().collect();
        ids
    });
    assert_eq!(ids.len(), 2, "two chats to add");
    (app, vcx, ids)
}

fn put_in_folder(app: &mut QiroApp, id: i64) {
    let session = app.demo_session.as_mut().expect("a demo session");
    let chat = session.chats.get_mut(&id).expect("the chat");
    chat.folder_positions.insert(7, Default::default());
}

#[gpui_kit::test]
fn adding_the_checked_chats_says_how_many_and_ends_the_selection(cx: &mut TestAppContext) {
    let (app, mut vcx, _) = open(cx);
    app.update(&mut vcx, |app, cx| {
        assert!(!app.selected_folder_choices()[0].holds_all);
        app.add_selected_to_folder(7, cx);
        assert_eq!(
            app.screen.connection.status_note(),
            "2 chats added to Design folder"
        );
        assert!(app.chat_list.selected.is_empty());
    });
}

#[gpui_kit::test]
fn chats_already_in_the_folder_are_left_out(cx: &mut TestAppContext) {
    let (app, mut vcx, ids) = open(cx);
    app.update(&mut vcx, |app, cx| {
        put_in_folder(app, ids[0]);
        assert!(
            !app.selected_folder_choices()[0].holds_all,
            "one is missing"
        );
        put_in_folder(app, ids[1]);
        assert!(app.selected_folder_choices()[0].holds_all);
        app.add_selected_to_folder(7, cx);
        assert_eq!(app.chat_list.selected.len(), 2, "nothing to add: no change");
    });
}
