//! While a context menu is open, a right press on another target closes it
//! and opens that target's menu at once, as macOS and tdesktop menus do:
//! chat row to chat row, message to message, across the two, in Classic and
//! Floating, Standard and Compact, solid and glass; and between Qiro's own
//! menus and the kit's context menus. Over the demo; nothing reaches
//! Telegram.

use crate::ui::app::QiroApp;
use crate::ui::appearance::own_appearance_prefs;
use crate::ui::dismiss_layer::DismissLayer;
use crate::ui::history::demo_chat::{A, frames, open, select};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    Bounds, Context, Entity, InteractiveElement, IntoElement, Modifiers, MouseButton,
    ParentElement, Pixels, Point, Render, Styled, TestAppContext, VisualTestContext, Window, div,
    point, px, size,
};
use qiro::density::Density;
use qiro::glass::Material;
use qiro::ids::{ChatId, MessageId};
use qiro::layout_style::LayoutStyle;
use std::cell::Cell;
use std::rc::Rc;

const LAST: MessageId = MessageId(2_039);
const ABOVE: MessageId = MessageId(2_037);

/// What the window shows as its menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    None,
    Row(ChatId),
    Message(MessageId),
}

fn shown(app: &Entity<QiroApp>, vcx: &VisualTestContext) -> Shown {
    app.read_with(vcx, |app, _| {
        let menu = &app.message_ui.menu;
        match (menu.row_copy(), menu.at()) {
            (Some(row), _) => Shown::Row(row.chat_id),
            (None, Some(at)) => Shown::Message(at.message_id),
            (None, None) => Shown::None,
        }
    })
}

fn right_press(vcx: &mut VisualTestContext, at: Point<Pixels>) {
    vcx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    vcx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    frames(vcx);
}

fn close(app: &Entity<QiroApp>, vcx: &mut VisualTestContext) {
    app.update(vcx, |app, cx| {
        app.message_ui.menu.close_menu();
        app.message_ui.menu.close_message();
        cx.notify();
    });
    frames(vcx);
}

/// Demo chat A open with its history, in `layout`, `density` and glass.
fn opened(
    cx: &mut TestAppContext,
    layout: LayoutStyle,
    density: Density,
    material: Material,
) -> (Entity<QiroApp>, VisualTestContext) {
    let (app, mut vcx) = open(cx, 40);
    select(&app, &mut vcx, A);
    app.update(&mut vcx, |app, cx| {
        app.set_appearance(cx, |appearance| {
            appearance.layout = layout;
            appearance.density = density;
        });
        crate::ui::glass::set_choice(material, Default::default(), false, cx);
    });
    frames(&mut vcx);
    (app, vcx)
}

/// Where Demo chat A's and Demo chat B's rows are drawn.
fn chat_rows(vcx: &mut VisualTestContext) -> [Bounds<Pixels>; 2] {
    vcx.update(|window, _| [11u64, 12].map(|chat| window.find(("chat-row", chat)).bounds()))
}

/// Where a press opens which menu, each from a closed window: the two
/// targets must be different.
fn targets(
    app: &Entity<QiroApp>,
    vcx: &mut VisualTestContext,
    first: Point<Pixels>,
    second: Point<Pixels>,
) -> (Shown, Shown) {
    let mut opened = [Shown::None; 2];
    for (slot, at) in opened.iter_mut().zip([first, second]) {
        right_press(vcx, at);
        *slot = shown(app, vcx);
        assert_ne!(*slot, Shown::None, "a right press at {at:?} opens a menu");
        close(app, vcx);
    }
    assert_ne!(opened[0], opened[1], "two different targets");
    (opened[0], opened[1])
}

fn assert_switches(
    app: &Entity<QiroApp>,
    vcx: &mut VisualTestContext,
    first: Point<Pixels>,
    second: Point<Pixels>,
    back: bool,
    case: &str,
) {
    let (one, two) = targets(app, vcx, first, second);
    right_press(vcx, first);
    assert_eq!(shown(app, vcx), one, "{case}: the first menu");
    right_press(vcx, second);
    assert_eq!(
        shown(app, vcx),
        two,
        "{case}: one right press closed the first menu and opened the second"
    );
    if back {
        right_press(vcx, first);
        assert_eq!(shown(app, vcx), one, "{case}: and back");
    }
    close(app, vcx);
}

/// The drawer covers the chat list: a right press on it opens no chat's menu.
#[gpui_kit::test]
fn a_right_press_on_the_main_menu_never_reaches_the_chats(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx, 40);
    let at = chat_rows(&mut vcx)[0].center();
    right_press(&mut vcx, at);
    assert!(
        matches!(shown(&app, &vcx), Shown::Row(_)),
        "without the drawer"
    );
    close(&app, &mut vcx);
    vcx.update(|window, cx| {
        app.update(cx, |app, cx| app.set_main_menu_open(true, window, cx));
    });
    frames(&mut vcx);
    right_press(&mut vcx, at);
    assert_eq!(shown(&app, &vcx), Shown::None);
}

#[gpui_kit::test]
fn a_right_press_moves_the_menu_to_the_next_target(cx: &mut TestAppContext) {
    // The layouts below are saved; keep them out of other tests' prefs.
    let _prefs = own_appearance_prefs("qiro-menu-switch");
    for (layout, density, material) in [
        (LayoutStyle::Classic, Density::Standard, Material::Solid),
        (LayoutStyle::Floating, Density::Standard, Material::Solid),
        (LayoutStyle::Classic, Density::Compact, Material::Glass),
        (LayoutStyle::Floating, Density::Compact, Material::Glass),
    ] {
        let case = format!("{layout:?} {density:?} {material:?}");
        let (app, mut vcx) = opened(cx, layout, density, material);
        let vcx = &mut vcx;
        let center = |vcx: &VisualTestContext, id| {
            app.read_with(vcx, |app, _| app.history.painted_row_center(id))
        };
        // Rows span the history, the menus open where pressed: pressing
        // far right, then far left, keeps each press off the other menu.
        let last = point(px(1_000.), center(vcx, LAST).y);
        let above = point(px(450.), center(vcx, ABOVE).y);
        // Two chat rows, the lower pressed toward its right end, so its
        // menu opens clear of the upper row's left end.
        let [high, low] = chat_rows(vcx);
        let low_row = point(low.left() + low.size.width * 0.7, low.center().y);
        let high_row = point(high.left() + px(30.), high.center().y);

        assert_switches(&app, vcx, last, above, true, &format!("{case} message"));
        // The upper row's menu covers the lower row: no way back by pointer.
        assert_switches(
            &app,
            vcx,
            low_row,
            high_row,
            false,
            &format!("{case} chat row"),
        );
        assert_switches(
            &app,
            vcx,
            low_row,
            last,
            true,
            &format!("{case} row, message"),
        );
    }
}

#[gpui_kit::test]
fn a_left_click_outside_still_only_closes_the_menu(cx: &mut TestAppContext) {
    let _prefs = own_appearance_prefs("qiro-menu-switch-left");
    let (app, mut vcx) = opened(cx, LayoutStyle::Classic, Density::Standard, Material::Solid);
    let vcx = &mut vcx;
    let last = app.read_with(vcx, |app, _| app.history.painted_row_center(LAST));
    right_press(vcx, point(px(1_000.), last.y));
    let selected = app.read_with(vcx, |app, _| app.open_chat_id());
    vcx.simulate_click(point(px(100.), px(170.)), Modifiers::default());
    frames(vcx);
    assert_eq!(shown(&app, vcx), Shown::None, "the menu closed");
    assert_eq!(
        app.read_with(vcx, |app, _| app.open_chat_id()),
        selected,
        "the click opened no chat"
    );
}

/// Kit context menu triggers side by side with a target that opens one of
/// Qiro's own menus (a `DismissLayer::menu`). Each kit menu's one item
/// records its trigger.
struct Mixed {
    qiro_menu: bool,
    picked: Rc<Cell<Option<usize>>>,
}

impl Render for Mixed {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kit = (0..2).map(|index| {
            let picked = self.picked.clone();
            div()
                .id(("kit-trigger", index))
                .w(px(300.))
                .h(px(300.))
                .context_menu(move |menu: PopupMenu, _, _| {
                    let picked = picked.clone();
                    menu.item(
                        PopupMenuItem::new("Pick").on_click(move |_, _, _| picked.set(Some(index))),
                    )
                })
        });
        div()
            .size_full()
            .flex()
            .flex_row()
            .children(kit)
            .child(
                div()
                    .id("qiro-target")
                    .w(px(300.))
                    .h(px(300.))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|this, _, _, cx| {
                            this.qiro_menu = true;
                            cx.notify();
                        }),
                    ),
            )
            .when(self.qiro_menu, |root| {
                root.child(
                    DismissLayer::menu(
                        "qiro-menu",
                        cx.listener(|this, _, _, cx| {
                            this.qiro_menu = false;
                            cx.notify();
                        }),
                    )
                    .anchored(
                        point(px(620.), px(10.)),
                        div().w(px(100.)).h(px(100.)),
                        qiro::layout_style::CLASSIC.look,
                        cx,
                    ),
                )
            })
    }
}

fn pick(vcx: &mut VisualTestContext, at: Point<Pixels>) {
    vcx.simulate_mouse_move(at, None, Modifiers::default());
    vcx.simulate_click(at, Modifiers::default());
    vcx.run_until_parked();
}

fn press(vcx: &mut VisualTestContext, at: Point<Pixels>) {
    vcx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    vcx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    vcx.run_until_parked();
    vcx.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui_kit::test]
fn kit_and_qiro_menus_hand_over_on_a_right_press(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let picked = Rc::new(Cell::new(None));
    let (view, vcx) = cx.add_window_view({
        let picked = picked.clone();
        move |_, _| Mixed {
            qiro_menu: false,
            picked,
        }
    });
    vcx.simulate_resize(size(px(900.), px(300.)));
    vcx.run_until_parked();
    let qiro_menu = |vcx: &mut VisualTestContext| view.read_with(vcx, |m, _| m.qiro_menu);

    // Kit to kit: the second trigger's menu, and the first one is gone.
    press(vcx, point(px(10.), px(10.)));
    press(vcx, point(px(310.), px(10.)));
    pick(vcx, point(px(40.), px(27.)));
    assert_eq!(picked.get(), None, "the first kit menu closed");
    press(vcx, point(px(10.), px(10.)));
    press(vcx, point(px(310.), px(10.)));
    pick(vcx, point(px(340.), px(27.)));
    assert_eq!(picked.get(), Some(1), "the second kit menu opened");

    // Kit to Qiro.
    press(vcx, point(px(10.), px(10.)));
    press(vcx, point(px(610.), px(200.)));
    assert!(qiro_menu(vcx), "Qiro's menu opened over the kit menu");
    picked.set(None);
    pick(vcx, point(px(40.), px(27.)));
    assert_eq!(picked.get(), None, "the kit menu closed");
    assert!(!qiro_menu(vcx), "that click outside closed Qiro's menu");

    // Qiro to kit.
    press(vcx, point(px(610.), px(200.)));
    assert!(qiro_menu(vcx));
    press(vcx, point(px(310.), px(10.)));
    assert!(!qiro_menu(vcx), "Qiro's menu closed");
    pick(vcx, point(px(340.), px(27.)));
    assert_eq!(picked.get(), Some(1), "and the kit menu opened at once");
}
