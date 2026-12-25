//! Dragging a pinned chat of Saved Messages to another place (Telegram
//! Desktop reorders the pinned rows of every list the same way).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

/// A pinned Saved Messages chat being dragged.
#[derive(Clone)]
struct SavedPinDrag {
    id: i64,
    name: SharedString,
}

impl Render for SavedPinDrag {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        super::profile_stories::drag_chip(self.name.clone(), cx)
    }
}

impl QiroApp {
    /// Lets the pinned `row` be dragged onto the other pinned rows.
    pub(super) fn draggable_saved_pin(
        &self,
        row: Stateful<Div>,
        id: i64,
        name: &str,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let over = cx.theme().list_active;
        let corners = self.list_row_corners(cx);
        row.on_drag(
            SavedPinDrag {
                id,
                name: name.to_string().into(),
            },
            |drag, _, _, cx| cx.new(|_| drag.clone()),
        )
        .drag_over::<SavedPinDrag>(move |style, _, _, _| style.rounded(corners).bg(over))
        .on_drop(cx.listener(move |this, drag: &SavedPinDrag, _, cx| {
            this.drop_saved_pin(drag.id, id, cx);
        }))
    }

    fn drop_saved_pin(&mut self, moved: i64, over: i64, cx: &mut Context<Self>) {
        let ids: Vec<i64> = self
            .session()
            .map(|session| {
                let topics = session.threads.saved.ordered_topics();
                let pinned = topics.iter().filter(|topic| topic.is_pinned);
                pinned.map(|topic| topic.id).collect()
            })
            .unwrap_or_default();
        if let Some(order) = super::profile_stories::moved_to(&ids, moved, over) {
            self.quick_edit(|driver| driver.reorder_pinned_saved_topics(&order), cx);
        }
    }
}
