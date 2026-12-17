//! A Qiro dialog is named by its title, so a screen reader says which
//! dialog opened. Over the `ready-chat-setting-dialog` demo (the
//! notifications box); nothing reaches Telegram.
#![cfg(test)]
#![cfg(feature = "demo-capture")]

use crate::ui::app::QiroApp;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use gpui_kit::component::Root;
use gpui_kit::{AppContext, Entity, Role, TestAppContext, VisualTestContext, px, size};

#[gpui_kit::test]
fn an_open_dialog_is_named_by_its_title(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(800.)), move |window, cx| {
        let demo = ScreenshotDemo::named("ready-chat-setting-dialog");
        let view = cx.new(|cx| QiroApp::new_with_demo(window, cx, None, Some(demo)));
        *slot_in.borrow_mut() = Some(view.clone());
        let shell = cx.new(|_| QiroShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<QiroApp> = slot.borrow().clone().expect("app");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    vcx.run_until_parked();

    let title = app.read_with(&vcx, |app, _| app.mute_menu_title());
    let dialogs: Vec<Option<String>> = vcx.update(|window, cx| {
        window.set_a11y_forced(true);
        window.draw(cx).clear(cx);
        let tree = window.a11y_tree_snapshot().expect("a tree");
        (tree.nodes.into_iter())
            .filter(|node| node.role == Role::Dialog)
            .map(|node| node.label)
            .collect()
    });
    assert_eq!(dialogs, [Some(title)]);
}
