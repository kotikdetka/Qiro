//! The resale box: the listings of one collection with the sort and
//! attribute filter pills (tdesktop `boxes/star_gift_resale_box.cpp`,
//! `GiftResaleBox`). A listing opens the buy box (`gift_resale_buy.rs`).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::gift_market_state::MarketBox;
use super::gift_market_ui::{BoxView, GRID_TILE_HEIGHT, collectible_grid, sale_tile};
use super::gift_send_ui::waiting_tiles;
use super::image_budget::{Fit, sized_media};
use super::scroll_load::{load_due, scrolled_near_end, watch_scroll};
use crate::ui::status_note::StatusNote;
use gpui_kit::component::button::*;
use gpui_kit::component::menu::{DropdownMenu, PopupMenu, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::gift_market::{
    AttributeId, AttributeKind, ResaleFilter, ResaleSort, listing_price, resale_count_label,
};
use qiro::lang::{keys, tr};
use qiro::local_path::sandboxed_display_path;
use qiro::premium_hub::group_digits;
use qiro::state::Session;
use qiro::telegram::envelope::StickerContent;
use std::path::PathBuf;

/// One row of an attribute menu, captured for the menu builder.
#[derive(Clone)]
struct AttributeRow {
    id: AttributeId,
    name: String,
    count: i32,
    /// The sticker image for models and symbols.
    sticker: Option<(PathBuf, Option<(i32, i32)>)>,
    /// The center color for backdrops.
    color: Option<u32>,
}

/// The sticker file on disk, when downloaded and inside the media roots.
pub(super) fn sticker_file(
    sticker: Option<&StickerContent>,
    session: &Session,
    roots: &[PathBuf],
) -> Option<(PathBuf, Option<(i32, i32)>)> {
    let sticker = sticker?;
    [sticker.display_file_id(), sticker.thumb_file_id]
        .into_iter()
        .flatten()
        .filter_map(|id| session.media.files.get(&id.0)?.usable_path())
        .find_map(|path| sandboxed_display_path(path, roots))
        .map(|path| (path, Some((sticker.width, sticker.height))))
}

/// A small sticker (or a gift glyph) for a menu row.
fn menu_icon(row: &AttributeRow) -> AnyElement {
    let frame = div()
        .size(px(20.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center();
    match (&row.sticker, row.color) {
        (Some((path, dims)), _) => frame
            .child(
                img(sized_media(path, (px(20.), px(20.)), *dims, Fit::Contain))
                    .size(px(20.))
                    .object_fit(ObjectFit::Contain),
            )
            .into_any_element(),
        (None, Some(color)) => frame
            .child(div().size(px(14.)).rounded_full().bg(rgb(color)))
            .into_any_element(),
        (None, None) => frame.text_xs().child("\u{1F381}").into_any_element(),
    }
}

impl QiroApp {
    /// Opens the listings of `gift_id` (the send box's "resale" tile).
    pub(super) fn open_gift_resale(&mut self, gift_id: i64, title: &str, cx: &mut Context<Self>) {
        let opened = match self.live.as_mut() {
            Some(live) => live.driver.open_gift_resale(gift_id, title).is_ok(),
            None => self
                .session()
                .and_then(|s| s.payments.gift_market.resale.as_ref())
                .is_some_and(|search| search.gift_id == gift_id),
        };
        if opened {
            if self.gift_market.stack.is_empty() {
                // Only an open send box names a recipient (its recipient
                // stays in the session after it closes).
                let recipient = self
                    .session()
                    .map(|s| &s.payments.gifts_manage.send)
                    .filter(|send| send.is_open())
                    .and_then(|send| send.recipient().cloned());
                self.gift_market.flow.set_recipient(recipient);
            }
            self.gift_market.resale_asked.reset();
            self.gift_market.push(MarketBox::Resale);
            self.open_box(crate::ui::shell::DialogKind::GiftMarket);
        } else {
            // The refused open already replaced the session's search: with
            // no resale box to show it, nothing is left to own it.
            if !self.gift_market.stack.contains(&MarketBox::Resale)
                && let Some(market) = self.gift_market_mut()
            {
                market.resale = None;
            }
            self.set_note(StatusNote::error(tr(
                keys::Q_MONEY_COULDNT_LOAD_THE_GIFTS_ON,
            )));
        }
        cx.notify();
    }

    fn set_resale_filter(&mut self, filter: ResaleFilter, cx: &mut Context<Self>) {
        match self.live.as_mut() {
            Some(live) => {
                let _ = live.driver.set_gift_resale_filter(filter);
            }
            None => {
                if let Some(search) = self.gift_market_mut().and_then(|m| m.resale.as_mut()) {
                    search.filter = filter;
                }
            }
        }
        cx.notify();
    }

    /// Changes the filter of the open resale list with `change`.
    pub(super) fn edit_resale_filter(
        &mut self,
        change: impl FnOnce(&mut ResaleFilter),
        cx: &mut Context<Self>,
    ) {
        let Some(mut filter) = self
            .session()
            .and_then(|s| s.payments.gift_market.resale.as_ref())
            .map(|search| search.filter.clone())
        else {
            return;
        };
        change(&mut filter);
        self.set_resale_filter(filter, cx);
    }

    fn more_resale(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            let _ = live.driver.load_more_gift_resale(false);
        }
        cx.notify();
    }

    pub(super) fn pick_resale_listing(&mut self, name: String, cx: &mut Context<Self>) {
        // The send box's recipient, or none for yourself.
        let recipient = self.gift_market.flow.recipient().cloned();
        let started = match self.live.as_mut() {
            Some(live) => {
                let started = live
                    .driver
                    .start_gift_resale_buy(&name, recipient, false)
                    .is_ok();
                if !started {
                    self.set_note(StatusNote::error(tr(
                        keys::Q_MONEY_COULDNT_START_THE_PURCHASE,
                    )));
                }
                started
            }
            None => {
                let me = self.session().and_then(|s| s.my_user_id).unwrap_or(0);
                self.gift_market_mut().is_some_and(|market| {
                    let listing = market
                        .resale
                        .as_ref()
                        .and_then(|s| s.listings.iter().find(|l| l.gift.name == name))
                        .cloned();
                    let recipient = recipient.unwrap_or(qiro::gift_manage::GiftRecipient {
                        sender: qiro::telegram::envelope::MessageSender::User { user_id: me },
                        name: String::new(),
                        is_self: true,
                        is_channel: false,
                    });
                    listing.is_some_and(|listing| {
                        market.buy =
                            Some(qiro::gift_market::ResaleBuy::new(listing, recipient, false));
                        true
                    })
                })
            }
        };
        if started {
            // The buy step starts with clean choices; the send box's
            // message stays for Back.
            self.reset_gift_choices(false);
            self.gift_market.push(MarketBox::Buy);
            self.open_box(crate::ui::shell::DialogKind::GiftMarket);
        }
        cx.notify();
    }

    pub(super) fn resale_box(&mut self, cx: &mut Context<Self>) -> BoxView {
        let roots = self.media_display_roots();
        let Some(session) = self.session() else {
            return BoxView::new(tr(keys::Q_REST_GIFTS_ON_SALE), div());
        };
        let Some(search) = session.payments.gift_market.resale.as_ref() else {
            return BoxView::new(tr(keys::Q_REST_GIFTS_ON_SALE), div());
        };
        let title = session
            .gift_market_title(search.gift_id)
            .unwrap_or_else(|| tr(keys::Q_MONEY_GIFTS_ON_SALE).into());
        let muted = cx.theme().muted_foreground;
        let filter = search.filter.clone();
        let mut body = div().flex().flex_col().gap(px(16.)).p(px(16.)).pt(px(4.));
        body = body.child(self.resale_pills(session, &filter, &roots, cx));
        if let Some(error) = search.load.error() {
            body = body.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(error.to_string()),
            );
        }
        if search.load.answered() && search.listings.is_empty() && !search.load.is_loading() {
            body = body.child(
                div()
                    .py_6()
                    .text_sm()
                    .text_center()
                    .text_color(muted)
                    .child(tr(keys::GIFT_RESALE_SEARCH_NONE)),
            );
        }
        let mut grid = collectible_grid();
        for listing in &search.listings {
            let gift = &listing.gift;
            let name = gift.name.clone();
            let price = listing_price(gift, false);
            let label = format!(
                "{}, {}",
                gift.full_name(),
                price.map(|price| price.label()).unwrap_or_default()
            );
            let id = ("resale-tile", gift.id as u64);
            let tile = sale_tile(self, id, gift, price, &roots, cx);
            grid = grid.child(
                div()
                    .id(SharedString::from(format!("resale-{name}")))
                    .rounded(px(16.))
                    .cursor_pointer()
                    .tab_index(0)
                    .role(Role::Button)
                    .aria_label(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.pick_resale_listing(name.clone(), cx);
                    }))
                    .child(tile),
            );
        }
        body = body.child(grid.when(search.load.is_loading(), |grid| {
            let blank = if search.listings.is_empty() { 12 } else { 3 };
            grid.children(waiting_tiles(blank, GRID_TILE_HEIGHT))
        }));
        let count = resale_count_label(search.total_count);
        let scroll = self.gift_market.resale_scroll.clone();
        let shell = div()
            .debug_selector(|| "gift-resale-box".to_string())
            .flex()
            .flex_col()
            .min_h_0()
            .child(
                div()
                    .flex_none()
                    .h(px(60.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .child(
                        Button::new("resale-back")
                            .icon(IconName::ArrowLeft)
                            .ghost()
                            .rounded_full()
                            .size(px(36.))
                            .bg(cx.theme().secondary)
                            .accessibility_label(tr(keys::Q_MONEY_BACK))
                            .on_click(cx.listener(|this, _, _, cx| this.market_back(cx))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_center()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(16.))
                                    .line_height(px(19.))
                                    .font_semibold()
                                    .child(title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(16.))
                                    .text_color(muted)
                                    .child(count),
                            ),
                    )
                    // As wide as the arrow, so the title stands in the middle.
                    .child(div().flex_none().w(px(36.))),
            )
            .child(
                div()
                    .relative()
                    .h(px(878.))
                    .min_h_0()
                    .child(
                        div()
                            .id("gift-resale-list")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&scroll)
                            .on_scroll(watch_scroll(cx, Self::resale_scrolled))
                            .child(body),
                    )
                    .child(gpui_kit::component::scroll::Scrollbar::vertical(&scroll)),
            );
        BoxView::new(title, shell).bare()
    }

    /// The next page, asked near the end of the list.
    fn resale_scrolled(&mut self, cx: &mut Context<Self>, scrolled: bool) {
        let Some(search) = self
            .session()
            .and_then(|s| s.payments.gift_market.resale.as_ref())
        else {
            return;
        };
        let near = scrolled_near_end(&self.gift_market.resale_scroll);
        if load_due(near, search.has_more(), search.load.is_loading())
            && self
                .gift_market
                .resale_asked
                .allow(search.listings.len(), scrolled)
        {
            self.more_resale(cx);
        }
    }

    /// The sort pill and the three attribute pills.
    fn resale_pills(
        &self,
        session: &Session,
        filter: &ResaleFilter,
        roots: &[PathBuf],
        cx: &mut Context<Self>,
    ) -> Div {
        let owner = cx.entity().downgrade();
        let sort = filter.sort;
        let stars_only = filter.stars_only;
        let sort_owner = owner.clone();
        let sort_pill = Button::new("resale-sort")
            .label(sort.label())
            .icon(Icon::empty().path("icons/order-price.svg").size(px(16.)))
            .map(|button| filter_pill(button, cx))
            .accessibility_label(sort.menu_label())
            .dropdown_menu(move |mut menu, _, _| {
                for choice in ResaleSort::ALL {
                    let owner = sort_owner.clone();
                    menu = menu.item(
                        PopupMenuItem::new(choice.menu_label())
                            .checked(choice == sort)
                            .on_click(move |_, _, cx| {
                                let _ = owner.update(cx, |this, cx| {
                                    this.edit_resale_filter(|f| f.sort = choice, cx);
                                });
                            }),
                    );
                }
                menu = menu.separator();
                for (label, only) in [
                    (tr(keys::GIFT_RESALE_ALL_LISTINGS), false),
                    (tr(keys::GIFT_RESALE_STARS_ONLY), true),
                ] {
                    let owner = sort_owner.clone();
                    menu = menu.item(
                        PopupMenuItem::new(label)
                            .checked(only == stars_only)
                            .on_click(move |_, _, cx| {
                                let _ = owner.update(cx, |this, cx| {
                                    this.edit_resale_filter(|f| f.stars_only = only, cx);
                                });
                            }),
                    );
                }
                menu
            });
        let mut row = div().flex().flex_wrap().gap(px(8.)).child(sort_pill);
        let Some(search) = session.payments.gift_market.resale.as_ref() else {
            return row;
        };
        let attributes = &search.attributes;
        for kind in AttributeKind::ALL {
            let rows: Vec<AttributeRow> = match kind {
                AttributeKind::Model => attributes
                    .models
                    .iter()
                    .map(|entry| AttributeRow {
                        id: AttributeId::Model(entry.item.sticker_id),
                        name: entry.item.name.clone(),
                        count: entry.count,
                        sticker: sticker_file(entry.item.sticker.as_ref(), session, roots),
                        color: None,
                    })
                    .collect(),
                AttributeKind::Backdrop => attributes
                    .backdrops
                    .iter()
                    .map(|entry| AttributeRow {
                        id: AttributeId::Backdrop(entry.item.id),
                        name: entry.item.name.clone(),
                        count: entry.count,
                        sticker: None,
                        color: Some(entry.item.center),
                    })
                    .collect(),
                AttributeKind::Symbol => attributes
                    .symbols
                    .iter()
                    .map(|entry| AttributeRow {
                        id: AttributeId::Symbol(entry.item.sticker_id),
                        name: entry.item.name.clone(),
                        count: entry.count,
                        sticker: sticker_file(entry.item.sticker.as_ref(), session, roots),
                        color: None,
                    })
                    .collect(),
            };
            if rows.is_empty() {
                continue;
            }
            row = row.child(attribute_pill(
                kind,
                rows,
                filter.clone(),
                owner.clone(),
                cx,
            ));
        }
        row
    }
}

/// The look of the pills over the list (tdesktop `CreateTabs`).
fn filter_pill(button: Button, cx: &mut App) -> Button {
    let ink = cx.theme().foreground;
    button
        .custom(
            ButtonCustomVariant::new(cx)
                .color(ink.opacity(0.12))
                .foreground(ink)
                .hover(ink.opacity(0.18))
                .active(ink.opacity(0.22)),
        )
        .xsmall()
        .h(px(20.))
        .px(px(8.))
        .rounded(px(10.))
        .text_size(px(13.))
        .font_semibold()
}

/// "Model" / "2 Models" with its checklist menu.
fn attribute_pill(
    kind: AttributeKind,
    rows: Vec<AttributeRow>,
    filter: ResaleFilter,
    owner: WeakEntity<QiroApp>,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let selected = filter.selected(kind);
    let id = match kind {
        AttributeKind::Model => "resale-models",
        AttributeKind::Backdrop => "resale-backdrops",
        AttributeKind::Symbol => "resale-symbols",
    };
    Button::new(id)
        .label(kind.tab_label(selected))
        .dropdown_caret(true)
        .map(|button| filter_pill(button, cx))
        .dropdown_menu(move |mut menu: PopupMenu, _, _| {
            menu = menu.max_h(px(360.)).scrollable(true);
            if selected > 0 {
                let owner = owner.clone();
                menu = menu
                    .item(
                        PopupMenuItem::new(tr(keys::GIFT_RESALE_FILTER_ALL)).on_click(
                            move |_, _, cx| {
                                let _ = owner.update(cx, |this, cx| {
                                    this.edit_resale_filter(|f| f.select_all(kind), cx);
                                });
                            },
                        ),
                    )
                    .separator();
            }
            for row in &rows {
                let owner = owner.clone();
                let id = row.id;
                let shown = row.clone();
                let label = format!("{} {}", row.name, group_digits(i64::from(row.count)));
                menu = menu.item(
                    PopupMenuItem::element(move |_, _| {
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(menu_icon(&shown))
                            .child(div().child(shown.name.clone()))
                            .child(
                                div()
                                    .font_semibold()
                                    .child(group_digits(i64::from(shown.count))),
                            )
                    })
                    .accessibility_label(label)
                    .checked(filter.is_checked(id))
                    .on_click(move |_, _, cx| {
                        let _ = owner.update(cx, |this, cx| {
                            this.edit_resale_filter(|f| f.toggle(id), cx);
                        });
                    }),
                );
            }
            menu
        })
}
