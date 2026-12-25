//! What a collectible can look like: the list behind "Models",
//! "Backdrops" and "Symbols" and the traits picked in it (tdesktop
//! `boxes/star_gift_preview_box.cpp`).

use super::{AttributeId, AttributeKind, UpgradePreview};
use crate::premium_hub::upgraded::{Collectible, GiftAttribute, GiftBackdrop, Rarity};

/// Seconds one random look stays on the cover.
const LOOK_SECONDS: u64 = 3;

/// The model, symbol and backdrop the cover shows.
pub type GiftTraitsLook<'a> = (&'a GiftAttribute, &'a GiftAttribute, &'a GiftBackdrop);

/// The traits box of one collection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiftTraits {
    pub gift_id: i64,
    pub title: String,
    pub tab: AttributeKind,
    /// The Models tab lists the models only crafting gives.
    pub crafted: bool,
    /// The gift the box was opened from: its traits lead their lists.
    own: Option<Box<Collectible>>,
    /// At most one per kind. While any is picked the look stands still.
    picked: Vec<AttributeId>,
    /// The step the look stopped at with the first pick.
    held: u64,
}

fn step(now: i64) -> u64 {
    u64::try_from(now).unwrap_or(0) / LOOK_SECONDS
}

/// `list` with `own` first; a named rarity shows only next to its likes.
fn led_by<'a, T>(
    list: &'a [T],
    own: Option<&'a T>,
    special: bool,
    id: impl Fn(&T) -> AttributeId,
    rarity: impl Fn(&T) -> Rarity,
) -> Vec<&'a T> {
    let own = own.filter(|own| rarity(own).is_special() == special);
    own.into_iter()
        .chain(list.iter().filter(|item| {
            rarity(item).is_special() == special && own.is_none_or(|own| id(own) != id(item))
        }))
        .collect()
}

impl GiftTraits {
    pub fn new(gift_id: i64, title: String, tab: AttributeKind) -> Self {
        Self {
            gift_id,
            title,
            tab,
            crafted: false,
            own: None,
            picked: Vec::new(),
            held: 0,
        }
    }

    /// The box over `gift`, with its own traits picked.
    pub fn of(gift: &Collectible, tab: AttributeKind) -> Self {
        Self {
            crafted: gift.model.rarity.is_special(),
            picked: vec![
                AttributeId::Model(gift.model.sticker_id),
                AttributeId::Backdrop(gift.backdrop.id),
                AttributeId::Symbol(gift.symbol.sticker_id),
            ],
            own: Some(Box::new(gift.clone())),
            ..Self::new(gift.regular_gift_id, gift.title.clone(), tab)
        }
    }

    pub fn models<'a>(&'a self, all: &'a UpgradePreview) -> Vec<&'a GiftAttribute> {
        led_by(
            &all.models,
            self.own.as_deref().map(|own| &own.model),
            self.crafted,
            |model| AttributeId::Model(model.sticker_id),
            |model| model.rarity,
        )
    }

    pub fn symbols<'a>(&'a self, all: &'a UpgradePreview) -> Vec<&'a GiftAttribute> {
        let own = self.own.as_deref().map(|own| &own.symbol);
        led_by(
            &all.symbols,
            own,
            own.is_some_and(|own| own.rarity.is_special()),
            |symbol| AttributeId::Symbol(symbol.sticker_id),
            |symbol| symbol.rarity,
        )
    }

    pub fn backdrops<'a>(&'a self, all: &'a UpgradePreview) -> Vec<&'a GiftBackdrop> {
        let own = self.own.as_deref().map(|own| &own.backdrop);
        led_by(
            &all.backdrops,
            own,
            own.is_some_and(|own| own.rarity.is_special()),
            |backdrop| AttributeId::Backdrop(backdrop.id),
            |backdrop| backdrop.rarity,
        )
    }

    pub fn is_picked(&self, id: AttributeId) -> bool {
        self.picked.contains(&id)
    }

    /// Nothing is picked: the cover walks through random looks.
    pub fn is_random(&self) -> bool {
        self.picked.is_empty()
    }

    /// Which look of the cycle shows at `now`.
    pub fn step(&self, now: i64) -> u64 {
        if self.is_random() {
            step(now)
        } else {
            self.held
        }
    }

    /// The look of `step`: the picked traits, the others from the cycle.
    pub fn look<'a>(&'a self, all: &'a UpgradePreview, step: u64) -> Option<GiftTraitsLook<'a>> {
        fn at<'a, T>(
            list: &[&'a T],
            step: u64,
            stride: u64,
            picked: impl Fn(&T) -> bool,
        ) -> Option<&'a T> {
            let turn = step
                .wrapping_mul(stride)
                .checked_rem(u64::try_from(list.len()).ok()?)?;
            list.iter()
                .copied()
                .find(|item| picked(item))
                .or_else(|| list.get(usize::try_from(turn).ok()?).copied())
        }
        Some((
            at(&self.models(all), step, 1, |model| {
                self.is_picked(AttributeId::Model(model.sticker_id))
            })?,
            at(&self.symbols(all), step, 3, |symbol| {
                self.is_picked(AttributeId::Symbol(symbol.sticker_id))
            })?,
            at(&self.backdrops(all), step, 7, |backdrop| {
                self.is_picked(AttributeId::Backdrop(backdrop.id))
            })?,
        ))
    }

    /// A tile was clicked: picked, or let go when it already was.
    pub fn toggle(&mut self, id: AttributeId, now: i64) {
        self.held = self.step(now);
        let was = self.is_picked(id);
        self.picked.retain(|other| other.kind() != id.kind());
        if !was {
            self.picked.push(id);
        }
    }

    /// The other half of the models; the picked one is not in it.
    pub fn show_crafted(&mut self, crafted: bool) {
        self.crafted = crafted;
        self.picked.retain(|id| id.kind() != AttributeKind::Model);
    }
}
