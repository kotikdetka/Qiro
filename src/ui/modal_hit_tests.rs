//! A window's close button is what assistive technology finds under the
//! pointer, not the chat header painted beneath the window: the hit test
//! here walks the accessibility tree the way AccessKit answers Windows'
//! `ElementProviderFromPoint` (children last to first, hidden subtrees
//! skipped, a node's own rectangle tried after its children). Over the
//! `ready-birthday-gift` demo; nothing reaches Telegram.
#![cfg(test)]
#![cfg(feature = "demo-capture")]

use crate::ui::app::QiroApp;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use gpui_kit::component::Root;
use gpui_kit::{
    A11yNodeSnapshot, A11yTreeSnapshot, AppContext, Entity, Pixels, Point, Role, TestAppContext,
    VisualTestContext, px, size,
};
use std::collections::HashMap;

fn new_app(cx: &mut TestAppContext) -> (Entity<QiroApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(800.)), move |window, cx| {
        let demo = ScreenshotDemo::named("ready-birthday-gift");
        let view = cx.new(|cx| QiroApp::new_with_demo(window, cx, None, Some(demo)));
        *slot_in.borrow_mut() = Some(view.clone());
        let shell = cx.new(|_| QiroShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<QiroApp> = slot.borrow().clone().expect("app");
    let vcx = VisualTestContext::from_window(handle.into(), cx);
    (app, vcx)
}

/// The tree once open animations have finished.
fn settled_tree(vcx: &mut VisualTestContext) -> A11yTreeSnapshot {
    vcx.run_until_parked();
    vcx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    vcx.update(|window, cx| {
        window.set_a11y_forced(true);
        window.draw(cx).clear(cx);
        window.draw(cx).clear(cx);
        window.a11y_tree_snapshot().expect("a tree")
    })
}

/// AccessKit's `node_at_point` over the snapshot.
fn node_at(tree: &A11yTreeSnapshot, at: Point<Pixels>) -> Option<&A11yNodeSnapshot> {
    let by_id: HashMap<_, _> = tree.nodes.iter().map(|node| (node.id, node)).collect();
    fn visit<'a>(
        id: gpui_kit::accesskit::NodeId,
        by_id: &HashMap<gpui_kit::accesskit::NodeId, &'a A11yNodeSnapshot>,
        at: Point<Pixels>,
    ) -> Option<&'a A11yNodeSnapshot> {
        let node = *by_id.get(&id)?;
        if node.hidden {
            return None;
        }
        for child in node.children.iter().rev() {
            if let Some(hit) = visit(*child, by_id, at) {
                return Some(hit);
            }
        }
        let transparent = matches!(node.role, Role::GenericContainer | Role::TextRun);
        (!transparent && node.bounds.is_some_and(|b| b.contains(&at))).then_some(node)
    }
    visit(tree.root, &by_id, at)
}

fn labelled<'a>(tree: &'a A11yTreeSnapshot, label: &str) -> Vec<&'a A11yNodeSnapshot> {
    (tree.nodes.iter())
        .filter(|node| node.label.as_deref() == Some(label))
        .collect()
}

/// The topmost node labelled `label` is what a point on it finds.
fn assert_found_under_pointer(tree: &A11yTreeSnapshot, label: &str) {
    let candidates = labelled(tree, label);
    let Some(target) = candidates.last() else {
        panic!("no node labelled {label:?}");
    };
    let centre = target.bounds.expect("bounds").center();
    let hit = node_at(tree, centre);
    assert_eq!(
        hit.map(|node| node.id),
        Some(target.id),
        "a point on {label:?} finds {:?}",
        hit.map(|node| (&node.role, &node.label))
    );
}

#[gpui_kit::test]
fn the_gift_window_close_is_found_under_the_pointer(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    vcx.run_until_parked();
    app.update_in(&mut vcx, |app, window, cx| {
        app.open_gift_recipients(window, cx)
    });
    let tree = settled_tree(&mut vcx);
    // The kit's close button, named in the kit's own locale table; the
    // locale is one per process and the language tests change it.
    let close = ["Close", "Закрыть", "Fechar", "Chiudi"]
        .into_iter()
        .find(|label| !labelled(&tree, label).is_empty())
        .expect("the gift window's close button");
    assert_found_under_pointer(&tree, close);
}

#[gpui_kit::test]
fn the_settings_close_is_found_under_the_pointer(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    vcx.run_until_parked();
    app.update(&mut vcx, |app, cx| app.open_settings(None, cx));
    let tree = settled_tree(&mut vcx);
    let back = qiro::lang::tr(qiro::lang::keys::Q_SETTINGS_BACK_TO_CHATS).to_string();
    assert_found_under_pointer(&tree, &back);
}

/// The tree a reader already connected sees: built since the chat list,
/// then kept up by the frames opening Settings draws on its own.
#[gpui_kit::test]
fn the_settings_close_is_found_in_the_tree_kept_up_since_the_chats(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    vcx.update(|window, cx| {
        window.set_a11y_forced(true);
        window.draw(cx).clear(cx);
    });
    vcx.run_until_parked();
    app.update(&mut vcx, |app, cx| app.open_settings(None, cx));
    // A test window draws only when asked: one ordinary frame per step,
    // cached views replaying what they drew before, as a live window does.
    for _ in 0..10 {
        vcx.executor()
            .advance_clock(std::time::Duration::from_millis(40));
        vcx.run_until_parked();
        vcx.update(|window, cx| window.draw(cx).clear(cx));
    }
    let tree = vcx.update(|window, _| window.a11y_tree_snapshot().expect("a tree"));
    let back = qiro::lang::tr(qiro::lang::keys::Q_SETTINGS_BACK_TO_CHATS).to_string();
    assert_found_under_pointer(&tree, &back);
}
