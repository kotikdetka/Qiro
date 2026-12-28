//! Drag a folder to its place among the others: in the strip above the chat
//! list, in the folder column and in Settings > Folders (tdesktop
//! `ChatsFiltersTabsReorder` and `VerticalLayoutReorder` in
//! `ui/widgets/chat_filters_tabs_strip.cpp` and
//! `window/window_filters_menu.cpp`). "All chats" moves too with Premium;
//! without it, it stays first and nothing can take its slot
//! (`qiro::folder_order`).

use super::app::QiroApp;
use super::folder_tabs::FolderSlotKind;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use qiro::folder_order::{FolderOrder, FolderTab};

/// Where the folders are being dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DragPlace {
    Strip,
    Rail,
    /// The list in Settings > Folders.
    Settings,
}

/// The folder in hand, as it follows the pointer.
#[derive(Clone)]
pub(super) struct FolderTabDrag {
    place: DragPlace,
    tab: FolderTab,
    name: SharedString,
}

impl FolderTabDrag {
    pub(super) fn new(place: DragPlace, kind: FolderSlotKind, name: &str) -> Self {
        Self {
            place,
            tab: slot_tab(kind),
            name: name.to_string().into(),
        }
    }
}

/// The order shown while a folder is dragged: the others make room for it
/// as it passes them. It ends with the button (`folder_drop_area`), and a
/// new drag starts afresh.
pub(super) struct FolderReorder {
    pub place: DragPlace,
    pub tab: FolderTab,
    pub order: FolderOrder,
}

impl Render for FolderTabDrag {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .px_3()
            .py_1()
            .rounded(px(16.))
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .shadow_md()
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .child(self.name.clone())
    }
}

pub(super) fn slot_tab(kind: FolderSlotKind) -> FolderTab {
    match kind {
        FolderSlotKind::All => FolderTab::Main,
        FolderSlotKind::Folder(id) => FolderTab::Folder(id),
    }
}

/// Whether the pointer is far enough over a neighbour to change places with
/// it: at its middle or past it, coming from the side the dragged one is on. Then the
/// two do not swap back and forth when their sizes differ.
pub(super) fn passed_middle(before: bool, pointer: Pixels, start: Pixels, length: Pixels) -> bool {
    let middle = start + length / 2.;
    if before {
        pointer >= middle
    } else {
        pointer <= middle
    }
}

/// Makes a folder's tab or row draggable onto, and a drop target for, the
/// others. Without Premium "All chats" is neither.
pub(super) fn folder_tab_drag<E>(
    element: E,
    drag: FolderTabDrag,
    dragged: Option<FolderTab>,
    premium: bool,
    weak: &WeakEntity<QiroApp>,
) -> E
where
    E: StatefulInteractiveElement + Styled,
{
    let (place, tab) = (drag.place, drag.tab);
    if !FolderOrder::can_drag(tab, premium) {
        return element;
    }
    let element = if dragged == Some(tab) {
        element.opacity(0.4)
    } else {
        element
    };
    let (start, over, drop) = (weak.clone(), weak.clone(), weak.clone());
    element
        .on_drag(drag, move |drag: &FolderTabDrag, _, _, cx| {
            let _ = start.update(cx, |this, cx| this.start_folder_drag(place, tab, cx));
            cx.new(|_| drag.clone())
        })
        .on_drag_move(move |event: &DragMoveEvent<FolderTabDrag>, _, cx| {
            let (at, bounds) = (event.event.position, event.bounds);
            if !bounds.contains(&at) || event.drag(cx).place != place {
                return;
            }
            let _ = over.update(cx, |this, cx| {
                this.drag_folder_over(tab, cx, |before| match place {
                    DragPlace::Strip => {
                        passed_middle(before, at.x, bounds.left(), bounds.size.width)
                    }
                    DragPlace::Rail | DragPlace::Settings => {
                        passed_middle(before, at.y, bounds.top(), bounds.size.height)
                    }
                });
            });
        })
        .on_drop(move |drag: &FolderTabDrag, _, cx| {
            let moved = drag.tab;
            let _ = drop.update(cx, |this, cx| {
                if !this.finish_folder_drag(cx) {
                    this.drop_folder_tab(moved, tab, cx);
                }
            });
        })
}

/// The strip, column or list around the draggable folders: letting go
/// between them or outside keeps the order shown (tdesktop does too).
pub(super) fn folder_drop_area<E>(element: E, place: DragPlace, weak: &WeakEntity<QiroApp>) -> E
where
    E: InteractiveElement,
{
    let (inside, outside) = (weak.clone(), weak.clone());
    element
        .on_drop(move |_: &FolderTabDrag, _, cx| {
            let _ = inside.update(cx, |this, cx| this.finish_folder_drag(cx));
        })
        .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
            let _ = outside.update(cx, |this, cx| {
                if this
                    .folders
                    .reorder
                    .as_ref()
                    .is_some_and(|r| r.place == place)
                {
                    this.finish_folder_drag(cx);
                }
            });
        })
}

impl QiroApp {
    /// The folders' order on screen: the one a drag is making, or the
    /// account's.
    pub(super) fn shown_folder_order(&self) -> FolderOrder {
        let account = self.session().map(|s| s.chat_list.folder_order());
        match (&self.folders.reorder, account) {
            // A folder made or deleted meanwhile ends the preview.
            (Some(drag), Some(account)) if drag.order.same_folders(&account) => drag.order.clone(),
            (_, account) => account.unwrap_or(FolderOrder {
                folder_ids: Vec::new(),
                main_position: 0,
            }),
        }
    }

    fn start_folder_drag(&mut self, place: DragPlace, tab: FolderTab, cx: &mut Context<Self>) {
        self.folders.reorder = None;
        let order = self.shown_folder_order();
        self.folders.reorder = Some(FolderReorder { place, tab, order });
        cx.notify();
    }

    /// The dragged folder is over `onto`; `passed` says whether it is far
    /// enough, given whether it stands before it.
    fn drag_folder_over(
        &mut self,
        onto: FolderTab,
        cx: &mut Context<Self>,
        passed: impl Fn(bool) -> bool,
    ) {
        let premium = self.session().is_some_and(|s| s.my_is_premium());
        let Some(drag) = self.folders.reorder.as_mut() else {
            return;
        };
        let tabs = drag.order.tabs();
        let at = |tab| tabs.iter().position(|t| *t == tab);
        let (Some(from), Some(to)) = (at(drag.tab), at(onto)) else {
            return;
        };
        if from != to
            && passed(from < to)
            && let Some(order) = drag.order.moved(drag.tab, onto, premium)
        {
            drag.order = order;
            cx.notify();
        }
    }

    /// The button went up: saves the order shown. False when the drag
    /// changed nothing.
    fn finish_folder_drag(&mut self, cx: &mut Context<Self>) -> bool {
        let shown = self.shown_folder_order();
        self.folders.reorder = None;
        cx.notify();
        let changed = self
            .session()
            .is_some_and(|s| s.chat_list.folder_order().tabs() != shown.tabs());
        if changed {
            self.send_folder_order(&shown, cx);
        }
        changed
    }

    fn drop_folder_tab(&mut self, moved: FolderTab, onto: FolderTab, cx: &mut Context<Self>) {
        let Some(session) = self.session() else {
            return;
        };
        let premium = session.my_is_premium();
        let Some(order) = session.chat_list.folder_order().moved(moved, onto, premium) else {
            return;
        };
        self.send_folder_order(&order, cx);
    }

    fn demo_folder_tabs(&mut self) {
        let position = std::env::var("QIRO_DEMO_MAIN_LIST_POSITION")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(0);
        if std::env::var_os("QIRO_DEMO_FOLDER_RAIL").is_some() {
            self.appearance.folder_tabs_view = qiro::folder_icons::FolderTabsView::Left;
        }
        if std::env::var_os("QIRO_DEMO_FOLDER_ICONS").is_some() {
            self.appearance.folder_tabs_mode = qiro::folder_icons::FolderTabsMode::TextAndIcons;
        }
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        session.payments.premium_option = Some(true);
        session.chat_list.chat_folders = [
            (1, "Work", "Work"),
            (2, "Family", "Love"),
            (3, "News", "Channels"),
        ]
        .into_iter()
        .map(
            |(id, name, icon)| qiro::telegram::envelope::ChatFolderInfo {
                id,
                name: name.into(),
                icon_name: icon.into(),
                color_id: -1,
                name_entities: Vec::new(),
                is_shareable: false,
                has_my_invite_links: false,
            },
        )
        .collect();
        session.chat_list.main_list_position = position;
        if std::env::var_os("QIRO_DEMO_FOLDER_ICONS").is_some() {
            // Counters on the tabs, one of them on the selected tab.
            let pair = |n| qiro::state::UnreadPair { all: n, unmuted: n };
            session.chat_list.unread_totals.main.chats = Some(pair(3));
            session.chat_list.folder_unread_chats.insert(1, pair(12));
        }
    }
}

crate::ui::screenshot_demo::register_demos![
    // `QIRO_DEMO_MAIN_LIST_POSITION` places "All chats" among the folders;
    // `QIRO_DEMO_FOLDER_RAIL=1` shows the folder column,
    // `QIRO_DEMO_FOLDER_ICONS=1` icons beside the tab names.
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-folder-tabs")
        .setup(|app, _, _| app.demo_folder_tabs()),
];

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "folder_tabs_drag_tests.rs"]
mod tests;
