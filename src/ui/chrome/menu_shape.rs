//! Menus in both looks wear Qiro's pop-up menu (`lib_ui.patch`):
//! radius 26, no border, a soft shadow, rows clipped to the corners.
//! Classic's dialogs take Qiro's box radius, 28.
//!
//! In dark a 15% black shadow does not show, so the shadow deepens there;
//! Floating's dark menu also takes a fill a step lighter than its
//! near-black cards.
//!
//! Every window notes its look (`QiroApp::note_window_width`) before it
//! builds anything else, and a menu reads the look of the window it is in:
//! its shape here, its entrance in `menu_pop`.

use gpui_kit::component::popover_shape::{MenuEnter, PopoverShape, PopoverShapeHook};
use gpui_kit::component::theme::Theme;
use gpui_kit::*;
use qiro::layout_style::Look;
use std::collections::HashMap;

/// Qiro's menu corner radius (`defaultPopupMenu`, `innerDropdownRadius`
/// in `lib_ui.patch`).
pub(in crate::ui) const MENU_RADIUS: f32 = 26.;

/// Qiro's box corner radius (`kBoxRadius`), Classic's dialogs.
const BOX_RADIUS: f32 = 28.;

/// Each open window's look, as its last frame noted it.
#[derive(Default)]
struct WindowLooks(HashMap<WindowId, Look>);

impl Global for WindowLooks {}

/// The look of `window`: Classic's until it has drawn.
fn look_of(window: &Window, cx: &App) -> Look {
    cx.try_global::<WindowLooks>()
        .and_then(|looks| looks.0.get(&window.window_handle().window_id()).copied())
        .unwrap_or(Look::Lines)
}

/// Web K's menu shadow; deeper in dark, where its 15% black would not show.
pub(in crate::ui) fn menu_shadow(dark: bool) -> Vec<BoxShadow> {
    if dark {
        return vec![BoxShadow {
            color: hsla(0., 0., 0., 0.55),
            offset: point(px(0.), px(4.)),
            blur_radius: px(18.),
            spread_radius: px(0.),
            inset: false,
        }];
    }
    vec![BoxShadow {
        color: hsla(0., 0., 0., 0.15),
        offset: point(px(0.), px(0.)),
        blur_radius: px(10.),
        spread_radius: px(0.),
        inset: false,
    }]
}

/// How much lighter a dark Floating menu is than the theme's popover fill,
/// so it does not merge with the near-black cards under it.
const DARK_MENU_LIFT: f32 = 0.10;

/// The theme is dark (light when no theme is set).
fn is_dark(cx: &App) -> bool {
    cx.try_global::<Theme>()
        .is_some_and(|theme| theme.is_dark())
}

/// A dark Floating menu's fill (`None` in light).
fn lifted_fill(cx: &App) -> Option<Hsla> {
    let theme = cx.try_global::<Theme>().filter(|theme| theme.is_dark())?;
    let base = theme.popover;
    Some(hsla(base.h, base.s, (base.l + DARK_MENU_LIFT).min(1.), 1.))
}

/// The shape menus in `window` take.
pub(in crate::ui) fn menu_shape(window: &Window, cx: &App) -> Option<PopoverShape> {
    menu_shape_in(look_of(window, cx), cx)
}

/// The shape menus take in a window with this look: Qiro's
/// `defaultPopupMenu` in both, radius 26, no edge, the menu shadow.
/// Classic keeps the theme's dialog and settings-section corners.
pub(in crate::ui) fn menu_shape_in(look: Look, cx: &App) -> Option<PopoverShape> {
    let (fill, dialog, section) = match look {
        Look::Lines => (
            None,
            px(BOX_RADIUS),
            cx.try_global::<Theme>()
                .map_or(px(SECTION_RADIUS), |theme| theme.radius),
        ),
        // Qiro boxes are never under `kBoxRadius` (28).
        Look::Cards => (
            lifted_fill(cx),
            dialog_radius(look, cx).max(px(BOX_RADIUS)),
            px(SECTION_RADIUS),
        ),
    };
    Some(PopoverShape {
        radius: px(MENU_RADIUS),
        shadow: menu_shadow(is_dark(cx)),
        fill,
        edge: None,
        enter: menu_entrance(look),
        dialog_radius: dialog,
        section_radius: section,
    })
}

/// A settings group's corners: Web K's `$border-radius-medium` (16).
/// Its sections are rounder (`$section-rounded-border-radius`, 24) but
/// run edge to edge; Qiro's group holds rows inset by 4 pt whose hover
/// fill has its own small radius, and 16 keeps the two concentric.
const SECTION_RADIUS: f32 = 16.;

/// A dialog's corners in a window with this look: the card radius, so a
/// box over the wallpaper is rounded as the cards around it (Web K's
/// popups are rounder still, `--popup-border-radius: 2.5rem`).
fn dialog_radius(look: Look, cx: &App) -> Pixels {
    match cx.try_global::<Theme>() {
        Some(theme) => super::radius::card_in(qiro::layout_style::metrics_of(look), theme),
        None => px(MENU_RADIUS),
    }
}

/// How menus in a window with this look enter.
pub(in crate::ui) fn menu_entrance(look: Look) -> MenuEnter {
    match look {
        Look::Cards => MenuEnter::Pop,
        Look::Lines => MenuEnter::FadeSlide,
    }
}

/// `window` is about to draw with this look; the kit's popovers ask
/// through the same answer. A window seen for the first time drops the
/// looks of windows that have closed.
pub(in crate::ui) fn note_drawn_window(window: WindowId, look: Look, cx: &mut App) {
    if !cx.has_global::<PopoverShapeHook>() {
        cx.set_global(PopoverShapeHook(menu_shape));
    }
    let known = cx
        .try_global::<WindowLooks>()
        .and_then(|looks| looks.0.get(&window).copied());
    match known {
        Some(known) if known == look => {}
        Some(_) => {
            cx.default_global::<WindowLooks>().0.insert(window, look);
        }
        None => {
            let open: Vec<WindowId> = cx.windows().iter().map(|w| w.window_id()).collect();
            let looks = &mut cx.default_global::<WindowLooks>().0;
            looks.retain(|id, _| open.contains(id));
            looks.insert(window, look);
        }
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "menu_shape_tests.rs"]
mod tests;
