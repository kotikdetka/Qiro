//! The bot's Edit box: it opens filled, Save with no change and Cancel
//! close it, an empty name keeps it open with the reason.

use crate::ui::app::QiroApp;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::{DialogKind, QiroShell};
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, Focusable as _, TestAppContext, VisualTestContext, px, size};

fn frames(vcx: &mut VisualTestContext) {
    vcx.run_until_parked();
    for _ in 0..3 {
        vcx.update(|window, cx| window.render_frame(cx));
    }
}

fn open_demo(cx: &mut TestAppContext) -> (Entity<QiroApp>, Entity<QiroShell>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let demo = ScreenshotDemo::named("ready-bot-edit-box");
    let handle = cx.open_window(size(px(1200.), px(1000.)), move |window, cx| {
        let view = cx.new(|cx| QiroApp::new_with_demo(window, cx, None, Some(demo)));
        let shell = cx.new(|_| QiroShell::new(view.clone()));
        *slot_in.borrow_mut() = Some((view, shell.clone()));
        Root::new(shell, window, cx)
    });
    let (app, shell) = slot.borrow().clone().expect("app");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    frames(&mut vcx);
    (app, shell, vcx)
}

fn texts(app: &Entity<QiroApp>, vcx: &mut VisualTestContext) -> Option<(String, String)> {
    app.read_with(vcx, |app, cx| {
        app.dialogs.bot_edit_dialog.as_ref().map(|edit| {
            (
                edit.name.read(cx).value().to_string(),
                edit.about.read(cx).value().to_string(),
            )
        })
    })
}

#[gpui_kit::test]
fn the_box_opens_filled_and_an_unchanged_save_closes_it(cx: &mut TestAppContext) {
    let (app, shell, mut vcx) = open_demo(cx);
    let vcx = &mut vcx;
    assert!(shell.read_with(vcx, |s, _| s.open_dialog == Some(DialogKind::BotEdit)));
    let (name, about) = texts(&app, vcx).expect("open box");
    assert_eq!(name, "Palette Bot");
    assert!(about.starts_with("Send a photo"));
    // The name holds the focus, though the photo button comes first.
    let name = app.read_with(vcx, |app, _| {
        app.dialogs
            .bot_edit_dialog
            .as_ref()
            .map(|edit| edit.name.clone())
    });
    let name = name.expect("open box");
    assert!(vcx.update(|window, cx| name.focus_handle(cx).is_focused(window)));
    for id in ["bot-edit-photo", "bot-edit-save", "bot-edit-cancel"] {
        assert!(
            vcx.update(|window, _| window.try_find(id).is_some()),
            "{id}"
        );
    }
    vcx.update(|window, cx| window.click("bot-edit-save", cx));
    frames(vcx);
    assert!(texts(&app, vcx).is_none());
    assert!(shell.read_with(vcx, |s, _| s.open_dialog.is_none()));
}

#[gpui_kit::test]
fn cancel_closes_the_box(cx: &mut TestAppContext) {
    let (app, shell, mut vcx) = open_demo(cx);
    let vcx = &mut vcx;
    vcx.update(|window, cx| window.click("bot-edit-cancel", cx));
    frames(vcx);
    assert!(texts(&app, vcx).is_none());
    assert!(shell.read_with(vcx, |s, _| s.open_dialog.is_none()));
}

#[gpui_kit::test]
fn an_empty_name_keeps_the_box_open(cx: &mut TestAppContext) {
    let (app, _shell, mut vcx) = open_demo(cx);
    let vcx = &mut vcx;
    vcx.update(|window, cx| {
        app.update(cx, |app, cx| {
            if let Some(edit) = app.dialogs.bot_edit_dialog.as_ref() {
                edit.name
                    .update(cx, |input, cx| input.set_value("   ", window, cx));
            }
        });
    });
    frames(vcx);
    vcx.update(|window, cx| window.click("bot-edit-save", cx));
    frames(vcx);
    assert!(app.read_with(vcx, |app, _| matches!(
        app.dialogs.bot_edit_dialog.as_ref().map(|edit| &edit.stage),
        Some(super::EditStage::Editing(super::SaveCheck::Rejected { .. }))
    )));
}
