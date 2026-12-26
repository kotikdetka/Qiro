//! qiro: the buttons of a dialog's footer are mokaGram's box buttons
//! (`MakeActionButton`): pills 44 high that share the row, the secondary one
//! tonal instead of bare text. The footer marks itself while its buttons
//! render, so no dialog has to style them one by one.

use std::cell::Cell;

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Window,
};

thread_local! {
    static IN_FOOTER: Cell<bool> = const { Cell::new(false) };
}

/// Whether the button rendering now sits in a dialog's footer.
pub(crate) fn in_footer() -> bool {
    IN_FOOTER.get()
}

/// Puts the mark back when the footer is done, also after a panic.
struct Restore(bool);

impl Drop for Restore {
    fn drop(&mut self) {
        IN_FOOTER.set(self.0);
    }
}

pub(super) struct FooterPills(pub(super) AnyElement);

/// The same pills for a row of buttons a dialog draws in its body.
pub fn button_pills(row: impl IntoElement) -> AnyElement {
    FooterPills(row.into_any_element()).into_any_element()
}

impl Element for FooterPills {
    type RequestLayoutState = ();
    type PrepaintState = ();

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
    ) -> (LayoutId, ()) {
        let _restore = Restore(IN_FOOTER.replace(true));
        (self.0.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0.paint(window, cx);
    }
}
