use super::{MENU_RADIUS, menu_shadow, note_drawn_window};
use gpui_kit::component::popover_shape::{MenuEnter, popover_shape};
use gpui_kit::{AnyWindowHandle, AppContext as _, Empty, TestAppContext, px};
use qiro::layout_style::Look;

fn open(cx: &mut TestAppContext) -> AnyWindowHandle {
    cx.add_window(|_, _| Empty).into()
}

#[gpui_kit::test]
fn a_menu_takes_the_shape_of_the_window_it_is_in(cx: &mut TestAppContext) {
    let cards = open(cx);
    let lines = open(cx);
    let shape_in = |handle: AnyWindowHandle, cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| popover_shape(window, cx))
            .ok()
            .flatten()
    };
    cx.update(|cx| {
        note_drawn_window(cards.window_id(), Look::Cards, cx);
        note_drawn_window(lines.window_id(), Look::Lines, cx);
    });
    let cards = shape_in(cards, cx);
    let lines = shape_in(lines, cx);
    // Qiro's menus in both looks: radius 26, no edge, the menu shadow.
    for shape in [&cards, &lines] {
        assert_eq!(shape.as_ref().map(|s| s.radius), Some(px(MENU_RADIUS)));
        assert_eq!(shape.as_ref().and_then(|s| s.edge), None);
        assert_eq!(
            shape.as_ref().map(|s| s.shadow.clone()),
            Some(menu_shadow(false))
        );
    }
    assert_eq!(cards.map(|s| s.enter), Some(MenuEnter::Pop));
    assert_eq!(lines.map(|s| s.enter), Some(MenuEnter::FadeSlide));
}
