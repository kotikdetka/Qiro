//! The two paged lists of the hub, each one value that is replaced whole
//! when its owner changes: the Stars history of one filter, and the
//! received gifts of one owner. What was a row of fields kept in step by
//! hand (rows, cursor, page stage, selection, notice) is one struct whose
//! constructors and `restart` methods are the only places that reset it.
#![deny(clippy::indexing_slicing)]

use super::gift_view::GiftView;
use super::page_stage::PageStage;
use super::{ReceivedGift, StarTx, TxFilter};
use crate::state::fetch::ListOp;
use crate::telegram::envelope::MessageSender;

/// "Buy more Stars" in the Stars box: folded, or expanded to the pack list.
/// It lives inside the open stages of [`StarsView`], so closing the box
/// folds it again without a second reset.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PacksView {
    #[default]
    Folded,
    Expanded,
}

/// What the Stars box shows: closed, the list, or one transaction's details.
/// The selection and the packs section exist only while the box is open, so
/// closing takes them along.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum StarsView {
    #[default]
    Closed,
    List {
        packs: PacksView,
    },
    /// The details box of the transaction with this id, over the list.
    Detail {
        id: String,
        packs: PacksView,
    },
    /// Where the Stars went (mokaGram "Траты звёзд"), over the list.
    Spending {
        packs: PacksView,
    },
}

/// The Stars history of one filter. A filter change replaces it whole
/// ([`StarsHistory::switch_filter`]); the history outlives the box so a
/// balance refresh does not start from nothing.
#[derive(Debug, Clone, Default)]
pub struct StarsHistory {
    pub view: StarsView,
    pub filter: TxFilter,
    pub rows: Vec<StarTx>,
    /// Where the next page starts; empty when there is none.
    pub offset: String,
    /// The history request: only the newest one's answer counts (a filter
    /// switched mid-flight drops older ones).
    pub page: PageStage,
}

impl StarsHistory {
    /// The Stars box is open.
    pub fn is_open(&self) -> bool {
        self.view != StarsView::Closed
    }

    pub fn open(&mut self) {
        if self.view == StarsView::Closed {
            self.view = StarsView::List {
                packs: PacksView::Folded,
            };
        }
    }

    /// Close the box; a transaction's details and the packs go with it.
    pub fn close(&mut self) {
        self.view = StarsView::Closed;
    }

    /// The transaction whose details are showing.
    pub fn selected(&self) -> Option<&str> {
        match &self.view {
            StarsView::Detail { id, .. } => Some(id),
            StarsView::Closed | StarsView::List { .. } | StarsView::Spending { .. } => None,
        }
    }

    /// Show (`Some`) or hide (`None`) a transaction's details. Nothing to
    /// show while the box is closed.
    pub fn select(&mut self, id: Option<String>) {
        let Some(packs) = self.packs() else {
            return;
        };
        self.view = match id {
            Some(id) => StarsView::Detail { id, packs },
            None => StarsView::List { packs },
        };
    }

    /// Show or leave the spending summary of the open box.
    pub fn show_spending(&mut self, on: bool) {
        let Some(packs) = self.packs() else {
            return;
        };
        self.view = if on {
            StarsView::Spending { packs }
        } else {
            StarsView::List { packs }
        };
    }

    /// The spending summary is showing.
    pub fn spending_shown(&self) -> bool {
        matches!(self.view, StarsView::Spending { .. })
    }

    /// The packs section of the open box.
    fn packs(&self) -> Option<PacksView> {
        match &self.view {
            StarsView::Closed => None,
            StarsView::List { packs }
            | StarsView::Detail { packs, .. }
            | StarsView::Spending { packs } => Some(*packs),
        }
    }

    /// "Buy more Stars" shows its packs.
    pub fn packs_expanded(&self) -> bool {
        self.packs() == Some(PacksView::Expanded)
    }

    /// Fold or expand the packs; returns whether they show now. Nothing to
    /// do while the box is closed.
    pub fn toggle_packs(&mut self) -> bool {
        let expand = !self.packs_expanded();
        self.set_packs(if expand {
            PacksView::Expanded
        } else {
            PacksView::Folded
        });
        self.packs_expanded()
    }

    /// Expand the packs of the open box (a reaction that needs more Stars).
    pub fn expand_packs(&mut self) {
        self.set_packs(PacksView::Expanded);
    }

    fn set_packs(&mut self, to: PacksView) {
        match &mut self.view {
            StarsView::Closed => {}
            StarsView::List { packs }
            | StarsView::Detail { packs, .. }
            | StarsView::Spending { packs } => *packs = to,
        }
    }

    /// Another tab: the history starts over, still open if it was, with no
    /// transaction selected and the packs as they were.
    pub fn switch_filter(&mut self, filter: TxFilter) {
        let view = match self.packs() {
            None => StarsView::Closed,
            Some(packs) => StarsView::List { packs },
        };
        *self = Self {
            view,
            filter,
            ..Self::default()
        };
    }
}

/// What opened the received gifts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GiftsFrom {
    /// The list's own box.
    #[default]
    List,
    /// One gift's box over the profile's Gifts tab: `rows` are its tiles.
    Profile,
    /// One gift's box over the chat: `rows` is that gift alone.
    Message,
}

/// The received gifts of one owner, with the panel over them and the
/// changes under way. Opening it for an owner replaces it whole
/// ([`ReceivedGifts::opened_for`]) and closing empties it, keeping only the
/// lock of a change still out; `view` says whether the box is open.
#[derive(Debug, Clone, Default)]
pub struct ReceivedGifts {
    /// What the gifts on hand came from.
    pub from: GiftsFrom,
    pub owner: Option<MessageSender>,
    pub rows: Vec<ReceivedGift>,
    pub total: i32,
    /// "Notify About New Gifts" of a channel's list.
    pub notifications: bool,
    /// Where the next page starts; empty when there is none.
    pub offset: String,
    /// The list request: only the newest one's answer counts.
    pub page: PageStage,
    /// Why the last toggle, sale or management request failed.
    pub notice: Option<String>,
    /// Closed, the list alone, a gift's panel or its convert confirmation.
    pub view: GiftView,
    /// The list's changes: one mutation in flight under its request (the
    /// controls stay off), or the list marked to be fetched again.
    pub op: ListOp,
    /// The order and kinds the list is asked for with.
    pub filter: GiftFilter,
    /// "Add Gifts" of a collection: the list shows every gift to pick from.
    pub pick: Option<GiftPick>,
}

impl ReceivedGifts {
    /// The list's box is open.
    pub fn is_open(&self) -> bool {
        self.from == GiftsFrom::List && self.view.is_open()
    }

    /// The box of the gift `id` alone, without a list under it: closing it
    /// closes everything. A change still out keeps its lock.
    pub fn one_gift(
        from: GiftsFrom,
        owner: MessageSender,
        rows: Vec<ReceivedGift>,
        id: String,
        mut op: ListOp,
    ) -> Self {
        op.refetched();
        Self {
            from,
            owner: Some(owner),
            rows,
            view: GiftView::Detail(id),
            op,
            ..Self::default()
        }
    }

    /// The gift's box closed: back to the list, or to nothing when there
    /// was none.
    pub fn close_gift(&mut self) {
        match self.from {
            GiftsFrom::List => self.view.select(None),
            GiftsFrom::Profile | GiftsFrom::Message => self.close(),
        }
    }

    /// Open the box on the list as it is.
    pub fn open(&mut self) {
        if self.view == GiftView::Closed {
            self.view = GiftView::List;
        }
    }

    /// The list of `owner`, opened: nothing loaded yet. A change still out
    /// keeps its lock until its own answer (another request would pay
    /// twice); a refetch owed to the old list is no longer owed.
    pub fn opened_for(owner: MessageSender, mut op: ListOp) -> Self {
        op.refetched();
        Self {
            owner: Some(owner),
            view: GiftView::List,
            op,
            ..Self::default()
        }
    }

    /// The same owner's list from the top (another collection): rows,
    /// cursor, stage, notice and panel start over; the change in flight
    /// stays.
    pub fn restart(&mut self) {
        let op = self.op;
        *self = Self {
            owner: self.owner,
            view: GiftView::List,
            op,
            filter: self.filter,
            pick: self.pick.take(),
            ..Self::default()
        };
    }

    /// Show every gift to pick the ones of `collection`.
    pub fn begin_pick(&mut self, collection: i32) {
        self.pick = Some(GiftPick {
            collection,
            added: Vec::new(),
            removed: Vec::new(),
            before: std::mem::take(&mut self.filter),
        });
        self.restart();
    }

    /// Back to the collection as it was looked at; what was picked.
    pub fn end_pick(&mut self) -> Option<GiftPick> {
        let pick = self.pick.take()?;
        self.filter = pick.before;
        self.restart();
        Some(pick)
    }

    /// The box closed: no owner, list, page or refetch mark outlives it, so
    /// nothing asks for or mutates a list nobody sees. A change in flight
    /// keeps its lock until its own answer (its late `changed` mark is
    /// dropped by the next open).
    pub fn close(&mut self) {
        let mut op = self.op;
        op.refetched();
        *self = Self {
            op,
            ..Self::default()
        };
    }
}

/// A kind of gift the list can leave out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum GiftKind {
    Unlimited = 1,
    Limited = 2,
    Upgradable = 4,
    Unique = 8,
    /// Shown on the profile.
    Saved = 16,
    /// Hidden from it.
    Unsaved = 32,
}

/// How the gifts list is sorted and what it leaves out (Telegram Desktop
/// `Info::PeerGifts::Filter`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GiftFilter {
    /// By value instead of by date.
    pub by_price: bool,
    /// The [`GiftKind`] bits left out.
    skipped: u8,
}

impl GiftFilter {
    pub fn shows(self, kind: GiftKind) -> bool {
        self.skipped & kind as u8 == 0
    }

    /// Only collectibles.
    pub fn only_unique() -> Self {
        use GiftKind::{Limited, Unlimited, Upgradable};
        Self {
            by_price: false,
            skipped: Unlimited as u8 | Limited as u8 | Upgradable as u8,
        }
    }

    /// The same order with every kind shown.
    pub fn with_all(self) -> Self {
        Self { skipped: 0, ..self }
    }

    pub fn sorted_by_price(self, by_price: bool) -> Self {
        Self { by_price, ..self }
    }

    pub fn skips_something(self) -> bool {
        self.skipped != 0
    }

    /// `kind` switched. A choice that would leave nothing to show switches
    /// another kind back on.
    pub fn toggled(mut self, kind: GiftKind) -> Self {
        use GiftKind::{Limited, Saved, Unique, Unlimited, Unsaved, Upgradable};
        self.skipped ^= kind as u8;
        let all_off = |kinds: &[GiftKind]| kinds.iter().all(|kind| !self.shows(*kind));
        let back = match kind {
            Unlimited => all_off(&[Unlimited, Limited, Unique]).then_some(Limited),
            Limited | Upgradable | Unique => {
                all_off(&[Unlimited, Limited, Upgradable, Unique]).then_some(Unlimited)
            }
            Saved => all_off(&[Saved, Unsaved]).then_some(Unsaved),
            Unsaved => all_off(&[Saved, Unsaved]).then_some(Saved),
        };
        if let Some(back) = back {
            self.skipped &= !(back as u8);
        }
        self
    }
}

/// The gifts being picked for a collection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiftPick {
    pub collection: i32,
    pub added: Vec<String>,
    pub removed: Vec<String>,
    /// The filter of the list it was opened from.
    before: GiftFilter,
}

impl GiftPick {
    pub fn is_picked(&self, gift: &ReceivedGift) -> bool {
        if gift.in_collection(self.collection) {
            !self.removed.contains(&gift.id)
        } else {
            self.added.contains(&gift.id)
        }
    }

    pub fn toggle(&mut self, gift: &ReceivedGift) {
        let changed = if gift.in_collection(self.collection) {
            &mut self.removed
        } else {
            &mut self.added
        };
        match changed.iter().position(|id| *id == gift.id) {
            Some(at) => {
                changed.remove(at);
            }
            None => changed.push(gift.id.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_filter_never_hides_every_gift() {
        use GiftKind::*;
        let all = GiftFilter::default();
        assert!(!all.skips_something());
        let only_unlimited = all.toggled(Limited).toggled(Unique);
        let turned = only_unlimited.toggled(Unlimited);
        assert!(!turned.shows(Unlimited) && turned.shows(Limited) && !turned.shows(Unique));
        let only_unique = all.toggled(Unlimited).toggled(Limited).toggled(Upgradable);
        let turned = only_unique.toggled(Unique);
        assert!(turned.shows(Unlimited) && !turned.shows(Unique));
        let hidden = all.toggled(Saved);
        assert!(!hidden.shows(Saved) && hidden.shows(Unsaved));
        let shown = hidden.toggled(Unsaved);
        assert!(shown.shows(Saved) && !shown.shows(Unsaved));
    }

    #[test]
    fn a_pick_keeps_only_what_changes_and_gives_the_filter_back() {
        let filter = GiftFilter::default().toggled(GiftKind::Unique);
        let mut list = ReceivedGifts {
            filter,
            ..ReceivedGifts::default()
        };
        list.begin_pick(4);
        assert_eq!(list.filter, GiftFilter::default());
        let gift = |id: &str, collections: &[i32]| {
            let row = json!({"received_gift_id": id, "collection_ids": collections});
            super::super::received_gift(&row, &json!({}))
        };
        let (inside, outside) = (gift("a", &[4]), gift("b", &[]));
        if let Some(pick) = list.pick.as_mut() {
            assert!(pick.is_picked(&inside) && !pick.is_picked(&outside));
            pick.toggle(&inside);
            pick.toggle(&outside);
            assert!(!pick.is_picked(&inside) && pick.is_picked(&outside));
            pick.toggle(&inside);
        }
        let pick = list.end_pick();
        assert_eq!(
            pick.map(|p| (p.added, p.removed)),
            Some((vec!["b".to_string()], vec![]))
        );
        assert_eq!(list.filter, filter);
    }
}
