use super::super::app::QiroApp;
use gpui_kit::component::input::TextareaState;
use gpui_kit::*;
use qiro::lang::{keys, tr};

/// The composer's inline "Send Contact" panel (the attach menu's contact
/// chooser): the search over the address book.
pub struct ShareContentDialog {
    pub(crate) query: Entity<TextareaState>,
    /// Focus the search field once the dialog has mounted.
    pub(crate) mount: crate::ui::mount::Mount,
}

impl ShareContentDialog {
    pub(crate) fn contact(window: &mut Window, cx: &mut Context<QiroApp>) -> Self {
        Self {
            query: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .placeholder(tr(keys::Q_OPS_SEARCH_CONTACTS))
                    .search_field()
                    .auto_grow(1, 1)
                    .submit_on_enter(false)
            }),
            mount: crate::ui::mount::Mount::Mounting,
        }
    }
}
