//! qiro: a row whose whole area flips the one switch in it.

use std::{cell::Cell, rc::Rc};

use gpui::{
    AnyElement, App, Bounds, CursorStyle, Element, ElementId, GlobalElementId, Hitbox,
    HitboxBehavior, InspectorElementId, IntoElement, LayoutId, MouseButton, MouseDownEvent,
    MouseUpEvent, Pixels, Window,
};

type OnChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// A switch laid out inside a row; `on_change` is `None` when it is disabled.
pub(crate) struct RowSwitch {
    pub(crate) id: ElementId,
    pub(crate) checked: bool,
    pub(crate) on_change: Option<OnChange>,
}

thread_local! {
    /// The switches of the row being laid out; `None` outside a row.
    static ROW: Cell<Option<Vec<RowSwitch>>> = const { Cell::new(None) };
}

/// Tells the row being laid out about its switch; whether there is a row.
pub(crate) fn report(switch: RowSwitch) -> bool {
    let Some(mut switches) = ROW.take() else {
        return false;
    };
    switches.push(switch);
    ROW.set(Some(switches));
    true
}

/// A click anywhere in the element flips the switch in it, unless a control
/// inside took the click. Does nothing when it holds no switch or several.
pub trait SwitchRowExt: IntoElement + Sized {
    /// Makes the whole element flip its switch.
    fn switch_row(self) -> SwitchRow {
        SwitchRow(self.into_any_element())
    }
}

impl<E: IntoElement> SwitchRowExt for E {}

/// See [`SwitchRowExt::switch_row`]. Adds no layout node of its own.
pub struct SwitchRow(AnyElement);

pub struct Flip {
    next: bool,
    on_change: OnChange,
    pressed: Rc<Cell<bool>>,
}

impl Element for SwitchRow {
    type RequestLayoutState = Option<Flip>;
    type PrepaintState = Option<Hitbox>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Option<Flip>) {
        let outer = ROW.replace(Some(Vec::new()));
        let layout = self.0.request_layout(window, cx);
        let mut switches = ROW.replace(outer).unwrap_or_default();
        let only = if switches.len() == 1 {
            switches.pop()
        } else {
            None
        };
        let flip = only.and_then(|switch| {
            let on_change = switch.on_change?;
            let pressed = window
                .use_keyed_state((switch.id, "row"), cx, |_, _| Rc::new(Cell::new(false)))
                .read(cx)
                .clone();
            Some(Flip {
                next: !switch.checked,
                on_change,
                pressed,
            })
        });
        (layout, flip)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        flip: &mut Option<Flip>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Hitbox> {
        // Before the children, so it lies under them.
        let hitbox = flip
            .is_some()
            .then(|| window.insert_hitbox(bounds, HitboxBehavior::Normal));
        self.0.prepaint(window, cx);
        hitbox
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        flip: &mut Option<Flip>,
        hitbox: &mut Option<Hitbox>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let (Some(flip), Some(hitbox)) = (flip.take(), hitbox.take()) {
            window.set_cursor_style(CursorStyle::PointingHand, &hitbox);
            let Flip {
                next,
                on_change,
                pressed,
            } = flip;
            // Listeners bubble last to first: the controls painted after
            // these get the event before the row does.
            window.on_mouse_event({
                let (hitbox, pressed) = (hitbox.clone(), pressed.clone());
                move |event: &MouseDownEvent, phase, window, _| {
                    pressed.set(
                        phase.bubble()
                            && event.button == MouseButton::Left
                            && hitbox.is_hovered(window),
                    );
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase.bubble()
                    && event.button == MouseButton::Left
                    && pressed.take()
                    && hitbox.is_hovered(window)
                {
                    cx.stop_propagation();
                    on_change(&next, window, cx);
                }
            });
        }
        self.0.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Disableable as _, switch::Switch};
    use gpui::{
        Context, InteractiveElement as _, Modifiers, ParentElement as _, Render, Styled as _,
        TestAppContext, VisualTestContext, div, px,
    };

    struct Rows {
        on: bool,
        flips: usize,
    }

    impl Render for Rows {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let row = |name: &'static str, disabled: bool, cx: &mut Context<Self>| {
                div()
                    .debug_selector(|| name.into())
                    .w(px(300.))
                    .flex()
                    .justify_between()
                    .child(
                        div()
                            .debug_selector(move || format!("{name}-label"))
                            .child("Label"),
                    )
                    .child(
                        div()
                            .debug_selector(move || format!("{name}-switch"))
                            .child(
                                Switch::new(name)
                                    .checked(self.on)
                                    .disabled(disabled)
                                    .on_click(cx.listener(|this, &on, _, cx| {
                                        this.on = on;
                                        this.flips += 1;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .switch_row()
            };
            div()
                .child(row("live", false, cx))
                .child(row("dead", true, cx))
        }
    }

    #[gpui::test]
    fn a_click_on_the_label_flips_an_enabled_switch_once(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (rows, cx) = cx.add_window_view(|_, _| Rows {
            on: false,
            flips: 0,
        });
        let click = |name: &'static str, cx: &mut VisualTestContext| {
            cx.run_until_parked();
            let bounds = cx.debug_bounds(name).expect("painted");
            cx.simulate_click(bounds.center(), Modifiers::default());
            rows.read_with(cx, |rows, _| (rows.on, rows.flips))
        };
        assert_eq!(click("live-label", cx), (true, 1));
        assert_eq!(click("live-switch", cx), (false, 2));
        assert_eq!(click("dead-label", cx), (false, 2));
    }
}
