//! ⋮ on a gift's box and the right click on its tile (tdesktop
//! `FillUniqueGiftMenu`, `boxes/transfer_gift_box.cpp` and
//! `settings_credits_graphics.cpp`): everything that can be done with the
//! gift. What is offered is decided from [`Facts`] alone.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::profile_panels::action_row::ProfilePeer;
use super::status_note::StatusNote;
use gpui_kit::component::Icon;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::*;
use qiro::gift_manage::{PinGate, ResaleGate, TransferGate, pinned_ids};
use qiro::lang::{keys, tr, tr_with};
use qiro::local_time::now_unix;
use qiro::premium_hub::ReceivedGift;
use qiro::premium_hub::gift_view::GiftForm;
use qiro::premium_hub::lists::GiftsFrom;
use qiro::premium_hub::upgraded::Collectible;
use std::rc::Rc;

/// Whose menu it is.
#[derive(Clone)]
pub(super) enum MenuOf {
    /// The gift in its box.
    Box,
    /// The tile of the gift with this id in the gifts list.
    Tile(String),
    /// A gift on sale.
    Sale(Rc<Collectible>),
}

/// What the menu depends on.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Facts {
    unique: bool,
    tile: bool,
    /// `None` where the number of pinned gifts is not known.
    pin: Option<PinGate>,
    /// Shown on the profile; `None` when that is not ours to change.
    shown: Option<bool>,
    resale: ResaleGate,
    listed: bool,
    offer: bool,
    craft: bool,
    transfer: TransferGate,
    /// Worn as the emoji status; `None` when it cannot be.
    worn: Option<bool>,
    delete: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Pin,
    Unpin,
    PinFull,
    CopyLink,
    Share,
    Show(bool),
    Sell,
    ChangePrice,
    SellLater(i32),
    SellTonOnly,
    Unlist,
    Offer,
    Craft,
    Transfer,
    TransferLater(i32),
    Wear(bool),
    Delete,
}

/// The rows in tdesktop's order.
fn entries(facts: &Facts) -> Vec<Act> {
    let mut acts = Vec::new();
    if facts.unique {
        match facts.pin {
            Some(PinGate::Pin) => acts.push(Act::Pin),
            Some(PinGate::Unpin) => acts.push(Act::Unpin),
            Some(PinGate::Full) => acts.push(Act::PinFull),
            Some(PinGate::Unavailable) | None => {}
        }
        acts.extend([Act::CopyLink, Act::Share]);
    }
    let mut sale = Vec::new();
    match facts.resale {
        ResaleGate::Ready if facts.listed => sale.extend([Act::ChangePrice, Act::Unlist]),
        ResaleGate::Ready => sale.push(Act::Sell),
        ResaleGate::Later(date) => sale.push(Act::SellLater(date)),
        ResaleGate::TonOnly => sale.push(Act::SellTonOnly),
        ResaleGate::Unavailable => {}
    }
    if facts.offer {
        sale.push(Act::Offer);
    }
    if facts.tile {
        acts.extend(facts.shown.map(|shown| Act::Show(!shown)));
        acts.append(&mut sale);
    }
    if facts.craft {
        acts.push(Act::Craft);
    }
    match facts.transfer {
        TransferGate::Ready { .. } => acts.push(Act::Transfer),
        TransferGate::Later(date) => acts.push(Act::TransferLater(date)),
        TransferGate::Unavailable => {}
    }
    acts.extend(facts.worn.map(|worn| Act::Wear(!worn)));
    acts.append(&mut sale);
    if facts.delete {
        acts.push(Act::Delete);
    }
    acts
}

impl Act {
    fn label(self) -> &'static str {
        tr(match self {
            Self::Pin | Self::PinFull => keys::CONTEXT_PIN_TO_TOP,
            Self::Unpin => keys::CONTEXT_UNPIN_FROM_TOP,
            Self::CopyLink => keys::CONTEXT_COPY_LINK,
            Self::Share => keys::CHAT_LINK_SHARE,
            Self::Show(true) => keys::GIFT_MENU_SHOW,
            Self::Show(false) => keys::GIFT_MENU_HIDE,
            Self::Sell | Self::SellLater(_) => keys::GIFT_TRANSFER_SELL,
            Self::ChangePrice | Self::SellTonOnly => keys::GIFT_TRANSFER_UPDATE,
            Self::Unlist => keys::GIFT_TRANSFER_UNLIST,
            Self::Offer => keys::GIFT_OFFER_BUTTON,
            Self::Craft => keys::GIFT_CRAFT_MENU_BUTTON,
            Self::Transfer | Self::TransferLater(_) => keys::GIFT_TRANSFER_BUTTON,
            Self::Wear(true) => keys::GIFT_TRANSFER_WEAR,
            Self::Wear(false) => keys::GIFT_TRANSFER_TAKE_OFF,
            Self::Delete => keys::GIFT_MENU_DELETE,
        })
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Pin | Self::PinFull => "icons/pin.svg",
            Self::Unpin => "icons/pin-off.svg",
            Self::CopyLink => "icons/link.svg",
            Self::Share => "icons/share-2.svg",
            Self::Show(true) => "icons/eye.svg",
            Self::Show(false) => "icons/eye-off.svg",
            Self::Sell | Self::ChangePrice | Self::SellLater(_) | Self::SellTonOnly => {
                "icons/tag.svg"
            }
            Self::Unlist => "icons/tag-x.svg",
            Self::Offer => "icons/earn.svg",
            Self::Craft => "icons/craft-start.svg",
            Self::Transfer | Self::TransferLater(_) => "icons/input-replace.svg",
            Self::Wear(true) => "icons/crown.svg",
            Self::Wear(false) => "icons/nft-takeoff.svg",
            Self::Delete => "icons/trash.svg",
        }
    }

    /// Changes the gift on the server, so it waits for a change on its way.
    fn changes_gift(self) -> bool {
        !matches!(
            self,
            Self::PinFull
                | Self::CopyLink
                | Self::Share
                | Self::SellLater(_)
                | Self::SellTonOnly
                | Self::Offer
                | Self::TransferLater(_)
                | Self::Wear(_)
        )
    }
}

/// What a click works on.
struct Target {
    /// Empty for a gift on sale.
    received: Option<ReceivedGift>,
    collectible: Option<Rc<Collectible>>,
    facts: Facts,
    busy: bool,
    /// (id, name, holds the gift) of the account's collections.
    collections: Vec<(i32, String, bool)>,
    /// The collection whose list the gift is in.
    shown_in: Option<i32>,
}

impl QiroApp {
    fn menu_target(&self, of: &MenuOf) -> Option<Target> {
        let session = self.session()?;
        let hub = &session.payments.hub;
        let (received, tile) = match of {
            MenuOf::Sale(gift) => {
                return Some(Target {
                    received: None,
                    collectible: Some(gift.clone()),
                    facts: Facts {
                        unique: true,
                        tile: false,
                        pin: None,
                        shown: None,
                        resale: ResaleGate::Unavailable,
                        listed: false,
                        offer: self.offer_owner(gift).is_some(),
                        craft: false,
                        transfer: TransferGate::Unavailable,
                        worn: None,
                        delete: false,
                    },
                    busy: false,
                    collections: Vec::new(),
                    shown_in: None,
                });
            }
            MenuOf::Box => (self.shown_profile_gift()?, false),
            MenuOf::Tile(id) => (hub.received.rows.iter().find(|g| &g.id == id)?, true),
        };
        let listed_here = tile || self.hub_gift_shown();
        let mine = listed_here && hub.gifts_are_mine(session.my_user_id);
        let manage = &session.payments.gifts_manage;
        let collectible = received.gift.collectible.as_deref();
        let now = now_unix();
        // Only the whole list says how many are pinned.
        let pins_known = match hub.received.from {
            GiftsFrom::List => {
                manage.active_collection == 0 && !hub.received.filter.skips_something()
            }
            GiftsFrom::Profile => true,
            GiftsFrom::Message => false,
        };
        let pin = (mine && pins_known && received.is_saved).then(|| {
            let pinned = pinned_ids(&hub.received.rows).len();
            received.pin_gate(mine, pinned, manage.limits.pinned())
        });
        let worn = collectible
            .filter(|_| mine && !received.held_outside_telegram())
            .map(|gift| {
                session
                    .my_user_id
                    .and_then(|me| self.worn_gift(ProfilePeer::User(me)))
                    .is_some_and(|worn| worn.name == gift.name)
            });
        let collections = if mine {
            manage
                .collections()
                .iter()
                .map(|c| (c.id, c.name.clone(), received.in_collection(c.id)))
                .collect()
        } else {
            Vec::new()
        };
        Some(Target {
            facts: Facts {
                unique: collectible.is_some(),
                tile,
                pin,
                shown: (mine && received.can_toggle()).then_some(received.is_saved),
                resale: received.resale_gate(mine, now),
                listed: received.manage.listed,
                offer: collectible.is_some_and(|gift| self.offer_owner(gift).is_some()),
                craft: mine && super::gift_craft_ui::craft_gift_of(received).is_some(),
                transfer: received.transfer_gate(mine, now),
                worn,
                delete: listed_here && received.can_delete(session.gifts_deletable()),
            },
            collectible: collectible.cloned().map(Rc::new),
            received: Some(received.clone()),
            busy: hub.received.op.is_mutating(),
            collections,
            shown_in: (mine && tile && manage.active_collection != 0)
                .then_some(manage.active_collection),
        })
    }

    /// Whether `of` has anything in its menu.
    pub(super) fn has_gift_menu(&self, of: &MenuOf) -> bool {
        self.menu_target(of)
            .is_some_and(|t| !entries(&t.facts).is_empty() || !t.collections.is_empty())
    }

    fn run_gift_act(
        &mut self,
        act: Act,
        received: Option<&ReceivedGift>,
        collectible: Option<&Collectible>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = received.map(|g| g.id.clone()).unwrap_or_default();
        let link = collectible.map(|c| format!("https://t.me/nft/{}", c.name));
        match act {
            Act::Pin => self.pin_received_gift(&id, true, cx),
            Act::Unpin => self.pin_received_gift(&id, false, cx),
            Act::PinFull => {
                let limit = self
                    .session()
                    .map_or(0, |s| s.payments.gifts_manage.limits.pinned());
                self.set_note(StatusNote::info(tr_with(
                    keys::Q_MONEY_YOU_CAN_PIN_UP_TO,
                    &[("limit", &limit.to_string())],
                )));
            }
            Act::CopyLink => {
                cx.write_to_clipboard(ClipboardItem::new_string(link.unwrap_or_default()));
                self.set_note(StatusNote::info(tr(keys::CHANNEL_PUBLIC_LINK_COPIED)));
            }
            Act::Share => {
                let link = link.unwrap_or_default();
                self.open_link(&format!("https://t.me/share/url?url={link}"), cx);
            }
            Act::Show(show) => self.toggle_gift(id, show, cx),
            Act::Sell | Act::ChangePrice => {
                self.select_gift(Some(id), cx);
                self.set_gift_form(Some(GiftForm::resale()), window, cx);
            }
            Act::Unlist => self.confirm_resale(&id, None, cx),
            Act::SellLater(date) => self.note_gift_locked(keys::GIFT_RESALE_EARLY, date),
            Act::TransferLater(date) => self.note_gift_locked(keys::GIFT_TRANSFER_EARLY, date),
            Act::SellTonOnly => {
                self.set_note(StatusNote::info(tr(keys::Q_MONEY_THIS_GIFT_IS_LISTED_FOR)));
            }
            Act::Offer => {
                if let Some(gift) = collectible {
                    self.open_gift_offer(gift, window, cx);
                }
            }
            Act::Craft => {
                if let Some(craft) = received.and_then(super::gift_craft_ui::craft_gift_of) {
                    self.open_craft_info(craft, cx);
                }
            }
            Act::Transfer => self.open_gift_transfer(&id, window, cx),
            Act::Wear(wear) => self.wear_gift(collectible.filter(|_| wear), cx),
            Act::Delete => self.ask_delete_gift(&id, window, cx),
        }
        cx.notify();
    }

    fn note_gift_locked(&mut self, key: qiro::lang::Key, date: i32) {
        let left = (i64::from(date) - now_unix()).max(60);
        self.set_note(StatusNote::info(tr_with(
            key,
            &[("duration", &qiro::boost_box::left_text(left))],
        )));
    }

    /// Put `gift` on as the emoji status; `None` takes the status off.
    fn wear_gift(&mut self, gift: Option<&Collectible>, cx: &mut Context<Self>) {
        let Some(gift) = gift else {
            self.change_emoji_status_for(None, 0, cx);
            return;
        };
        if !self.session().is_some_and(|s| s.is_premium()) {
            self.open_premium(cx);
            return;
        }
        let Some(live) = self.live.as_mut() else {
            return;
        };
        let note = match live.driver.wear_collectible(gift) {
            Ok(Some(_)) => StatusNote::silent(tr(keys::Q_MISC_UPDATING_EMOJI_STATUS)),
            Ok(None) => StatusNote::silent(tr(keys::Q_MISC_AN_EMOJI_STATUS_IS_ALREADY)),
            Err(_) => StatusNote::error(tr(keys::Q_MISC_COULD_NOT_UPDATE_EMOJI_STATUS)),
        };
        self.set_note(note);
    }
}

/// The rows of `of`'s menu, read as it opens.
pub(super) fn gift_menu(
    mut menu: PopupMenu,
    app: &WeakEntity<QiroApp>,
    of: &MenuOf,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let Some(target) = app.upgrade().and_then(|app| app.read(cx).menu_target(of)) else {
        return menu;
    };
    let Target {
        received,
        collectible,
        facts,
        busy,
        collections,
        shown_in,
    } = target;
    let id = received.as_ref().map(|g| g.id.clone()).unwrap_or_default();
    let received = Rc::new(received);
    let acts = entries(&facts);
    let (delete, acts): (Vec<Act>, Vec<Act>) = acts.into_iter().partition(|a| *a == Act::Delete);
    let item = |act: Act| {
        let (app, received, collectible) = (app.clone(), received.clone(), collectible.clone());
        let item = PopupMenuItem::new(act.label())
            .icon(Icon::empty().path(act.icon()))
            .disabled(busy && act.changes_gift())
            .on_click(move |_, window, cx| {
                let _ = app.update(cx, |this, cx| {
                    let (gift, unique) = (received.as_ref().as_ref(), collectible.as_deref());
                    this.run_gift_act(act, gift, unique, window, cx);
                });
            });
        if act == Act::Delete {
            item.danger()
        } else {
            item
        }
    };
    for act in acts {
        menu = menu.item(item(act));
    }
    let remove = shown_in.map(|collection| {
        let (app, id) = (app.clone(), id.clone());
        PopupMenuItem::new(tr(keys::GIFT_COLLECTION_REMOVE_FROM))
            .icon(Icon::empty().path("icons/folder.svg"))
            .danger()
            .disabled(busy)
            .on_click(move |_, _, cx| {
                let _ = app.update(cx, |this, cx| {
                    this.change_collection_membership(collection, &id, false, cx);
                });
            })
    });
    if !collections.is_empty() {
        let app = app.clone();
        menu = menu.submenu_with_icon(
            Some(Icon::empty().path("icons/folder.svg")),
            tr(keys::GIFT_COLLECTION_ADD_TO),
            window,
            cx,
            move |mut menu, _, _| {
                for (collection, name, inside) in collections.clone() {
                    let (app, id) = (app.clone(), id.clone());
                    menu = menu.item(
                        PopupMenuItem::new(name)
                            .checked(inside)
                            .disabled(busy)
                            .on_click(move |_, _, cx| {
                                let _ = app.update(cx, |this, cx| {
                                    this.change_collection_membership(collection, &id, !inside, cx);
                                });
                            }),
                    );
                }
                menu
            },
        );
    }
    if let Some(remove) = remove {
        menu = menu.item(remove);
    }
    for act in delete {
        menu = menu.item(item(act));
    }
    menu
}

#[cfg(test)]
#[path = "gift_box_menu_tests.rs"]
mod tests;
