//! The gifts page's collections, filter and "Add Gifts" (Telegram Desktop
//! `info_peer_gifts_widget.cpp` and `info_peer_gifts_collections.cpp`).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::name_box::AskName;
use super::profile_stories::{chip, drag_chip, moved_to};
use super::select_check::{Mark, picked_tile, tile_check};
use super::shared_media_profile::{GIFT_RADIUS, GIFT_TILE_H};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::gift_manage::GiftManageState;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr};
use qiro::premium_hub::{GiftFilter, GiftKind, ReceivedGift, ReceivedGifts};
use qiro::state::Session;

/// A collection tab being dragged to another place.
#[derive(Debug, Clone)]
struct CollectionDrag {
    id: i32,
    name: SharedString,
}

impl Render for CollectionDrag {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        drag_chip(self.name.clone(), cx)
    }
}

/// A gift being dragged to another place of its collection, or among the
/// pinned ones.
#[derive(Clone)]
struct GiftDrag {
    app: WeakEntity<QiroApp>,
    gift: ReceivedGift,
}

impl Render for GiftDrag {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let gift = self.gift.clone();
        let tile = self.app.update(cx, |app, cx| {
            let roots = app.media_display_roots();
            app.small_gift_tile(("gift-drag-sticker", 0), &gift, !gift.is_saved, &roots, cx)
        });
        div()
            .w(px(112.))
            .h(px(GIFT_TILE_H))
            .rounded(px(GIFT_RADIUS))
            .bg(cx.theme().popover)
            .shadow_md()
            .opacity(0.9)
            .children(tile.ok())
    }
}

/// The "All Gifts" tab and one per collection, with the owner's "Add
/// Collection" (`InnerWidget::refreshCollectionsTabs`).
pub(super) fn collection_tabs(
    app: &QiroApp,
    session: &Session,
    mine: bool,
    cx: &mut Context<QiroApp>,
) -> Option<AnyElement> {
    let manage = &session.payments.gifts_manage;
    if !manage.shows_collection_tabs(mine) {
        return None;
    }
    let active = manage.active_collection;
    let reordering = mine && app.payments.gift_collections_reorder;
    let mut row = div()
        .id("gift-collections")
        .flex()
        .flex_none()
        .min_w_full()
        .justify_center()
        .gap(px(2.))
        .role(Role::TabList)
        .child(
            chip(
                "gift-collection-all",
                tr(keys::GIFT_COLLECTION_ALL),
                active == 0,
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| this.pick_gift_collection(0, cx))),
        );
    for collection in manage.collections() {
        let id = collection.id;
        let name = SharedString::from(collection.name.clone());
        let tab = chip(
            ("gift-collection", id as u64),
            name.clone(),
            active == id,
            cx,
        )
        .on_click(cx.listener(move |this, _, _, cx| this.pick_gift_collection(id, cx)));
        let tab = if reordering {
            let over = super::pressable::hover_fill(cx.theme());
            tab.on_drag(CollectionDrag { id, name }, |drag, _, _, cx| {
                cx.new(|_| drag.clone())
            })
            .drag_over::<CollectionDrag>(move |style, _, _, _| style.rounded_full().bg(over))
            .on_drop(cx.listener(move |this, drag: &CollectionDrag, _, cx| {
                this.drop_gift_collection(drag.id, id, cx);
            }))
        } else {
            tab
        };
        row = row.child(if mine {
            let app = cx.weak_entity();
            tab.context_menu(move |menu, _, cx| tab_menu(menu, &app, id, cx))
                .into_any_element()
        } else {
            tab.into_any_element()
        });
    }
    if mine {
        row = row.child(
            chip(
                "gift-collection-new",
                format!("+{}", tr(keys::GIFT_COLLECTION_ADD)),
                false,
                cx,
            )
            .on_click(cx.listener(|this, _, window, cx| this.ask_new_gift_collection(window, cx))),
        );
    }
    // One line that scrolls sideways, centred while it fits.
    Some(
        div()
            .id("gift-collections-scroll")
            .flex()
            .w_full()
            .overflow_x_scroll()
            .child(row)
            .into_any_element(),
    )
}

/// A row of these menus that runs `act` on the app.
fn row(
    app: &WeakEntity<QiroApp>,
    label: &'static str,
    icon: impl Into<Icon>,
    act: impl Fn(&mut QiroApp, &mut Window, &mut Context<QiroApp>) + 'static,
) -> PopupMenuItem {
    let app = app.clone();
    PopupMenuItem::new(label)
        .icon(icon)
        .on_click(move |_, window, cx| {
            let _ = app.update(cx, |this, cx| act(this, window, cx));
        })
}

/// A right click on your own collection `id`.
fn tab_menu(menu: PopupMenu, app: &WeakEntity<QiroApp>, id: i32, cx: &App) -> PopupMenu {
    let Some((reordering, link)) = app.upgrade().map(|app| {
        let app = app.read(cx);
        let link = app
            .session()
            .and_then(|session| session.my_user_id)
            .and_then(|me| app.stories_username(ChatId(me)))
            .map(|name| format!("https://t.me/{name}/c/{id}"));
        (app.payments.gift_collections_reorder, link)
    }) else {
        return menu;
    };
    let reorder = |on: bool| {
        let (label, icon) = if on {
            (
                keys::GIFT_COLLECTION_REORDER,
                Icon::empty().path("icons/reorder.svg"),
            )
        } else {
            (
                keys::GIFT_COLLECTION_REORDER_EXIT,
                Icon::new(IconName::Check),
            )
        };
        row(app, tr(label), icon, move |this, _, cx| {
            this.payments.gift_collections_reorder = on;
            cx.notify();
        })
    };
    if reordering {
        return menu.item(reorder(false));
    }
    menu.item(row(
        app,
        tr(keys::GIFT_COLLECTION_ADD_BUTTON),
        IconName::Plus,
        move |this, _, cx| this.begin_gift_pick(id, cx),
    ))
    .when_some(link, |menu, link| {
        menu.item(row(
            app,
            tr(keys::GIFT_COLLECTION_SHARE),
            IconName::Share2,
            move |this, _, cx| this.share_profile_link(link.clone(), cx),
        ))
    })
    .item(row(
        app,
        tr(keys::GIFT_COLLECTION_EDIT),
        IconName::Pencil,
        move |this, window, cx| this.ask_rename_gift_collection(id, window, cx),
    ))
    .item(reorder(true))
    .item(delete_row(app, id))
}

fn delete_row(app: &WeakEntity<QiroApp>, id: i32) -> PopupMenuItem {
    row(
        app,
        tr(keys::GIFT_COLLECTION_DELETE),
        IconName::Trash,
        move |this, window, cx| this.ask_delete_gift_collection(id, window, cx),
    )
    .danger()
}

/// The ⋮ of the gifts page (`InnerWidget::fillMenu`).
pub(super) fn gifts_menu_button(mine: bool, cx: &mut Context<QiroApp>) -> AnyElement {
    let app = cx.weak_entity();
    Button::new("gifts-menu")
        .icon(IconName::EllipsisVertical)
        .ghost()
        .rounded_full()
        .tooltip(tr(keys::PROFILE_ACTION_SHORT_MORE))
        .dropdown_menu(move |menu, _, cx| gifts_menu(menu, &app, mine, cx))
        .into_any_element()
}

fn gifts_menu(mut menu: PopupMenu, app: &WeakEntity<QiroApp>, mine: bool, cx: &App) -> PopupMenu {
    let Some((filter, collection, picking)) = app.upgrade().and_then(|app| {
        let payments = &app.read(cx).session()?.payments;
        let received = &payments.hub.received;
        Some((
            received.filter,
            payments.gifts_manage.active_collection,
            received.pick.is_some(),
        ))
    }) else {
        return menu;
    };
    if collection == 0 || picking {
        let (label, icon) = if filter.by_price {
            (keys::PEER_GIFTS_FILTER_BY_DATE, IconName::Calendar)
        } else {
            (keys::PEER_GIFTS_FILTER_BY_VALUE, IconName::ChartLine)
        };
        let next = filter.sorted_by_price(!filter.by_price);
        menu = menu.item(row(app, tr(label), icon, move |this, _, cx| {
            this.set_gift_filter(next, cx)
        }));
        if mine && !picking {
            menu = menu.item(row(
                app,
                tr(keys::GIFT_COLLECTION_ADD),
                IconName::Plus,
                |this, window, cx| this.ask_new_gift_collection(window, cx),
            ));
        }
        menu = menu.separator();
    } else if mine {
        menu = menu
            .item(row(
                app,
                tr(keys::GIFT_COLLECTION_ADD_BUTTON),
                IconName::Plus,
                move |this, _, cx| this.begin_gift_pick(collection, cx),
            ))
            .item(delete_row(app, collection))
            .separator();
    }
    let kind = |kind: GiftKind, label: &'static str| {
        let app = app.clone();
        PopupMenuItem::new(label)
            .checked(filter.shows(kind))
            .on_click(move |_, _, cx| {
                let _ = app.update(cx, |this, cx| {
                    this.set_gift_filter(filter.toggled(kind), cx)
                });
            })
    };
    menu = menu
        .item(kind(
            GiftKind::Unlimited,
            tr(keys::PEER_GIFTS_FILTER_UNLIMITED),
        ))
        .item(kind(GiftKind::Limited, tr(keys::PEER_GIFTS_FILTER_LIMITED)))
        .item(kind(
            GiftKind::Upgradable,
            tr(keys::PEER_GIFTS_FILTER_UPGRADABLE),
        ))
        .item(kind(GiftKind::Unique, tr(keys::PEER_GIFTS_FILTER_UNIQUE)));
    if mine {
        menu = menu
            .separator()
            .item(kind(GiftKind::Saved, tr(keys::PEER_GIFTS_FILTER_SAVED)))
            .item(kind(GiftKind::Unsaved, tr(keys::PEER_GIFTS_FILTER_UNSAVED)));
    }
    menu
}

/// What an empty list says: nothing matches the filter, a collection to
/// fill, or no gifts at all.
pub(super) fn empty_gifts(session: &Session, mine: bool, cx: &mut Context<QiroApp>) -> AnyElement {
    let received = &session.payments.hub.received;
    let collection = session.payments.gifts_manage.active_collection;
    let note = |title: &'static str| {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .py_6()
            .px(px(22.))
            .text_center()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
    };
    if received.filter.skips_something() {
        let all = received.filter.with_all();
        return note(tr(keys::PEER_GIFTS_EMPTY_SEARCH))
            .child(
                Button::new("gifts-view-all")
                    .label(tr(keys::PEER_GIFTS_VIEW_ALL))
                    .link()
                    .on_click(cx.listener(move |this, _, _, cx| this.set_gift_filter(all, cx))),
            )
            .into_any_element();
    }
    if mine && collection != 0 && received.pick.is_none() {
        return note(tr(keys::GIFT_COLLECTION_EMPTY_TITLE))
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(keys::GIFT_COLLECTION_EMPTY_TEXT)),
            )
            .child(
                Button::new("gift-collection-fill")
                    .label(tr(keys::GIFT_COLLECTION_ADD_BUTTON))
                    .primary()
                    .rounded_full()
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.begin_gift_pick(collection, cx)),
                    ),
            )
            .into_any_element();
    }
    super::chrome::empty_state::empty_state(
        "gifts-empty",
        IconName::Gift,
        tr(keys::Q_MONEY_NO_GIFTS_YET),
        cx,
    )
    .into_any_element()
}

/// The button under "Add Gifts".
pub(super) fn pick_footer(
    received: &ReceivedGifts,
    cx: &mut Context<QiroApp>,
) -> Option<AnyElement> {
    let pick = received.pick.as_ref()?;
    let label = if pick.removed.is_empty() {
        keys::GIFT_COLLECTION_ADD_BUTTON
    } else {
        keys::SETTINGS_SAVE
    };
    Some(
        Button::new("gift-pick-save")
            .label(tr(label))
            .primary()
            .rounded_full()
            .w_full()
            .on_click(cx.listener(|this, _, _, cx| this.save_gift_pick(cx)))
            .into_any_element(),
    )
}

/// The check and ring of a gift in "Add Gifts".
pub(super) fn pick_marks(picked: bool, cx: &App) -> [Option<Div>; 2] {
    let mark = Mark::settled(picked);
    [
        picked_tile(mark, Corners::all(px(GIFT_RADIUS)), cx),
        tile_check(mark, cx),
    ]
}

/// Whether your own `gift` can be dragged: inside a collection, or a pinned
/// one among all gifts.
pub(super) fn draggable(session: &Session, gift: &ReceivedGift) -> bool {
    let received = &session.payments.hub.received;
    // A filter can hide a pinned gift, and the order sent names them all.
    let pinned = gift.is_pinned && !received.filter.skips_something();
    !gift.id.is_empty()
        && received.pick.is_none()
        && received.rows.len() > 1
        && !received.op.is_mutating()
        && (session.payments.gifts_manage.active_collection != 0 || pinned)
}

/// `tile` of `gift` that can be dragged onto another one's place.
pub(super) fn dragged_gift(
    tile: Stateful<Div>,
    gift: &ReceivedGift,
    cx: &mut Context<QiroApp>,
) -> Stateful<Div> {
    let over = super::pressable::hover_fill(cx.theme());
    let id = gift.id.clone();
    let drag = GiftDrag {
        app: cx.weak_entity(),
        gift: gift.clone(),
    };
    tile.on_drag(drag, |drag, _, _, cx| cx.new(|_| drag.clone()))
        .drag_over::<GiftDrag>(move |style, _, _, _| style.rounded(px(GIFT_RADIUS)).bg(over))
        .on_drop(cx.listener(move |this, drag: &GiftDrag, _, cx| {
            if drag.gift.id != id {
                this.quick_edit(|driver| driver.move_gift(&drag.gift.id, &id), cx);
            }
        }))
}

impl QiroApp {
    /// Change the offline demo's gifts, which has no connection to ask.
    fn demo_gifts(&mut self, change: impl FnOnce(&mut ReceivedGifts, &mut GiftManageState)) {
        if let Some(session) = self.demo_session.as_mut() {
            let payments = &mut session.payments;
            let (rows, page) = (
                payments.hub.received.rows.clone(),
                payments.hub.received.page.clone(),
            );
            change(&mut payments.hub.received, &mut payments.gifts_manage);
            payments.hub.received.rows = rows;
            payments.hub.received.page = page;
        }
    }

    pub(super) fn pick_gift_collection(&mut self, id: i32, cx: &mut Context<Self>) {
        match self.live.as_mut() {
            Some(live) => {
                if live.driver.select_gift_collection(id).is_err() {
                    self.note_gift_refused(tr(keys::Q_MONEY_COULD_NOT_OPEN_THE_COLLECTION));
                }
            }
            None => self.demo_gifts(|_, manage| manage.active_collection = id),
        }
        cx.notify();
    }

    fn set_gift_filter(&mut self, filter: GiftFilter, cx: &mut Context<Self>) {
        match self.live.as_mut() {
            Some(live) => {
                if live.driver.set_gift_filter(filter).is_err() {
                    self.note_gift_refused(tr(keys::Q_CORE_NOT_CONNECTED));
                }
            }
            None => self.demo_gifts(|received, _| received.filter = filter),
        }
        self.payments.gifts_scroll.set_offset(Point::default());
        cx.notify();
    }

    pub(super) fn begin_gift_pick(&mut self, collection: i32, cx: &mut Context<Self>) {
        match self.live.as_mut() {
            Some(live) => {
                if live.driver.begin_gift_pick(collection).is_err() {
                    self.note_gift_refused(tr(keys::Q_MONEY_COULD_NOT_CHANGE_THE_COLLECTION));
                }
            }
            None => self.demo_gifts(|received, _| received.begin_pick(collection)),
        }
        self.payments.gifts_scroll.set_offset(Point::default());
        cx.notify();
    }

    pub(super) fn toggle_picked_gift(&mut self, gift: &ReceivedGift, cx: &mut Context<Self>) {
        if let Some(pick) = self.hub_mut().and_then(|hub| hub.received.pick.as_mut()) {
            pick.toggle(gift);
        }
        cx.notify();
    }

    /// The page's back arrow: out of "Add Gifts", or out of the gifts.
    pub(super) fn gifts_back(&mut self, cx: &mut Context<Self>) {
        let picking = self
            .hub_mut()
            .is_some_and(|hub| hub.received.pick.is_some());
        if !picking {
            self.close_gifts(cx);
            return;
        }
        match self.live.as_mut() {
            // Refused only offline: the page is left all the same.
            Some(live) => drop(live.driver.cancel_gift_pick()),
            None => self.demo_gifts(|received, _| {
                received.end_pick();
            }),
        }
        cx.notify();
    }

    fn save_gift_pick(&mut self, cx: &mut Context<Self>) {
        match self.live.as_mut() {
            Some(live) => {
                if live.driver.save_gift_pick().is_err() {
                    self.note_gift_refused(tr(keys::Q_MONEY_COULD_NOT_CHANGE_THE_COLLECTION));
                }
            }
            None => self.demo_gifts(|received, _| {
                received.end_pick();
            }),
        }
        cx.notify();
    }

    fn drop_gift_collection(&mut self, moved: i32, over: i32, cx: &mut Context<Self>) {
        let ids: Vec<i32> = self
            .session()
            .map(|session| {
                let collections = session.payments.gifts_manage.collections();
                collections.iter().map(|c| c.id).collect()
            })
            .unwrap_or_default();
        let Some(order) = moved_to(&ids, moved, over) else {
            return;
        };
        self.quick_edit(|driver| driver.reorder_gift_collections(&order), cx);
    }

    fn ask_new_gift_collection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let full = self.session().is_some_and(|session| {
            let manage = &session.payments.gifts_manage;
            manage.collections().len() as i64 >= manage.limits.collections()
        });
        if full {
            window.open_alert_dialog(cx, |alert, _, _| {
                alert
                    .title(tr(keys::GIFT_COLLECTION_LIMIT_TITLE))
                    .description(tr(keys::GIFT_COLLECTION_LIMIT_TEXT))
                    .ok_text(tr(keys::BOX_OK))
            });
            return;
        }
        let ask = AskName {
            title: tr(keys::GIFT_COLLECTION_NEW_TITLE),
            about: Some(tr(keys::GIFT_COLLECTION_NEW_TEXT)),
            placeholder: tr(keys::GIFT_COLLECTION_NEW_PH),
            value: String::new(),
            ok: tr(keys::GIFT_COLLECTION_NEW_CREATE),
        };
        self.ask_name(
            ask,
            |this, name, _, cx| {
                this.quick_edit(|driver| driver.create_gift_collection(&name), cx);
            },
            window,
            cx,
        );
    }

    fn ask_rename_gift_collection(&mut self, id: i32, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.session().and_then(|session| {
            let collection = session.payments.gifts_manage.collection(id)?;
            Some(collection.name.clone())
        }) else {
            return;
        };
        let ask = AskName {
            title: tr(keys::GIFT_COLLECTION_EDIT),
            about: None,
            placeholder: tr(keys::GIFT_COLLECTION_NEW_PH),
            value: name,
            ok: tr(keys::SETTINGS_SAVE),
        };
        self.ask_name(
            ask,
            move |this, name, _, cx| {
                this.quick_edit(|driver| driver.rename_gift_collection(id, &name), cx);
            },
            window,
            cx,
        );
    }

    fn ask_delete_gift_collection(&mut self, id: i32, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_story_edit(
            tr(keys::GIFT_COLLECTION_DELETE_SURE),
            Some(tr(keys::GIFT_COLLECTION_DELETE_BUTTON)),
            move |this, cx| {
                this.quick_edit(|driver| driver.delete_gift_collection(id), cx);
            },
            window,
            cx,
        );
    }
}
