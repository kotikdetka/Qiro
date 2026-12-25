//! What a collectible can look like (tdesktop
//! `boxes/star_gift_preview_box.cpp`): the cover with the picked or
//! random look and its three attributes, the grid of models, backdrops or
//! symbols, and the three tabs under it.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::gift_backdrop::{GiftLook, Place};
use super::premium_ui::sticker_tile;
use super::profile_gift_box::{BOX_RADIUS, BOX_WIDTH, COVER_STICKER, cover_button};
use super::shell::{DialogKind, QiroShell};
use gpui_kit::assets::IconName;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::gift_market::{AttributeId, AttributeKind, GiftTraits, UpgradePreview};
use qiro::lang::format::split_bold;
use qiro::lang::{keys, tr, trn_decimal};
use qiro::local_time::now_unix;
use qiro::premium_hub::upgraded::{Collectible, Rarity};
use qiro::state::fetch::Fetch;
use qiro::telegram::envelope::StickerContent;
use std::cell::Cell;
use std::path::PathBuf;
use std::time::Duration;

const PER_ROW: usize = 3;
/// `giftBoxGiftSmall`, the gaps and `giftBoxGiftRadius`.
const TILE_HEIGHT: f32 = 108.;
const TILE_GAP: f32 = 12.;
const TILE_RADIUS: f32 = 16.;
const TILE_STICKER: f32 = 64.;
const SIDE: f32 = 16.;
/// The cover and the tabs under the list, which the list leaves room for.
const COVER_HEIGHT: f32 = 262.;
const TABS_HEIGHT: f32 = 54.;
const FADE: Duration = Duration::from_millis(250);

/// The open traits box.
pub(super) struct TraitsBox {
    pub(super) traits: GiftTraits,
    list: ListState,
    /// What the list was last laid out for.
    rows: (AttributeKind, bool, usize),
    /// The look on the cover, and the one it replaced.
    shown: Option<(u64, GiftLook)>,
    before: Option<GiftLook>,
    /// Counts the changes of the look: each one fades in once.
    turn: u64,
    hovered: Option<AttributeId>,
}

impl QiroApp {
    /// The traits box over `gift`, on the clicked row's tab.
    pub(super) fn open_traits_of(
        &mut self,
        gift: &Collectible,
        tab: AttributeKind,
        cx: &mut Context<Self>,
    ) {
        self.open_gift_traits(GiftTraits::of(gift, tab), cx);
    }

    pub(super) fn open_gift_traits(&mut self, traits: GiftTraits, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            let _ = live.driver.fetch_gift_upgrade_preview(traits.gift_id);
        }
        self.gift_market.traits = Some(TraitsBox {
            rows: (traits.tab, traits.crafted, 0),
            traits,
            list: ListState::new(1, ListAlignment::Top, px(TILE_HEIGHT * 2.)),
            shown: None,
            before: None,
            turn: 0,
            hovered: None,
        });
        self.open_box(DialogKind::GiftTraits);
        cx.notify();
    }

    fn close_gift_traits(&mut self, cx: &mut Context<Self>) {
        self.gift_market.traits = None;
        cx.notify();
    }

    fn edit_traits(&mut self, edit: impl FnOnce(&mut TraitsBox), cx: &mut Context<Self>) {
        if let Some(open) = self.gift_market.traits.as_mut() {
            edit(open);
        }
        cx.notify();
    }

    /// The list's stickers and the ones on the cover.
    pub(super) fn traits_stickers(&self) -> Vec<&StickerContent> {
        self.gift_market
            .traits
            .as_ref()
            .and_then(|open| self.traits_preview(open.traits.gift_id))
            .into_iter()
            .flat_map(|all| all.models.iter().chain(&all.symbols))
            .filter_map(|item| item.sticker.as_ref())
            .collect()
    }

    fn traits_fetch(&self, gift_id: i64) -> Option<&Fetch<UpgradePreview>> {
        self.session()?.payments.gift_market.previews.get(&gift_id)
    }

    fn traits_preview(&self, gift_id: i64) -> Option<&UpgradePreview> {
        self.traits_fetch(gift_id).and_then(Fetch::data)
    }

    /// A still sticker of a tile; the hovered one plays.
    fn trait_sticker(
        &self,
        id: AttributeId,
        sticker: Option<&StickerContent>,
        tint: Option<u32>,
        roots: &[PathBuf],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = match id {
            AttributeId::Model(id) | AttributeId::Symbol(id) => ("trait-sticker", id as u64),
            AttributeId::Backdrop(id) => ("trait-backdrop", id as u64),
        };
        let hovered = self
            .gift_market
            .traits
            .as_ref()
            .is_some_and(|open| open.hovered == Some(id));
        if hovered && tint.is_none() {
            return self.gift_sticker(key, sticker, TILE_STICKER, roots, cx);
        }
        match sticker.and_then(|s| self.sticker_still(s, TILE_STICKER, tint, cx)) {
            Some(frame) => img(ImageSource::Render(frame))
                .size(px(TILE_STICKER))
                .into_any_element(),
            None => {
                let empty = qiro::state::FileMap::default();
                let files = self.session().map_or(&empty, |s| &s.media.files);
                sticker_tile(key, sticker, files, roots, TILE_STICKER, "\u{1F381}")
            }
        }
    }

    fn traits_cover(&mut self, app: &Entity<Self>, cx: &mut Context<Self>) -> Div {
        let roots = self.media_display_roots();
        let Some(open) = self.gift_market.traits.as_ref() else {
            return div();
        };
        let empty = UpgradePreview::default();
        let all = self.traits_preview(open.traits.gift_id).unwrap_or(&empty);
        let step = open.traits.step(now_unix());
        let random = open.traits.is_random();
        let title = open.traits.title.clone();
        // The cover shows random looks one after another until one is picked.
        if random && !all.models.is_empty() {
            self.request_animation_tick(1, cx);
        }
        let look = open
            .traits
            .look(all, step)
            .map(|(model, symbol, backdrop)| (model.clone(), symbol.clone(), backdrop.clone()));
        let close_app = app.clone();
        let base = div()
            .relative()
            .flex_none()
            .h(px(COVER_HEIGHT))
            .rounded_t(px(BOX_RADIUS))
            .flex()
            .flex_col()
            .items_center()
            .pt(px(20.));
        let corners = Corners {
            top_left: px(BOX_RADIUS),
            top_right: px(BOX_RADIUS),
            ..Corners::default()
        };
        let background = cx.theme().tokens.background.color;
        let Some((model, symbol, backdrop)) = look else {
            let fg = cx.theme().foreground;
            return base
                .child(div().size(px(COVER_STICKER)))
                .child(cover_title(title))
                .child(traits_close(close_app, fg));
        };
        let drawn = self.gift_look(&symbol, &backdrop, cx);
        let key = {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::hash::DefaultHasher::new();
            (model.sticker_id, symbol.sticker_id, backdrop.id).hash(&mut hasher);
            hasher.finish()
        };
        let (mut turn, mut before) = (0, None);
        if let (Some(open), Some(drawn)) = (self.gift_market.traits.as_mut(), drawn.as_ref()) {
            match open.shown.take() {
                Some((shown, look)) if shown != key => {
                    open.before = Some(look);
                    open.turn += 1;
                }
                _ => {}
            }
            open.shown = Some((key, drawn.clone()));
            turn = open.turn;
            before = open.before.clone();
        }
        let still = super::motion::interface_animations_off();
        let place = Place::Cover(background);
        let text = rgb(backdrop.text);
        let sticker = div().child(self.gift_sticker(
            ("traits-cover", model.sticker_id as u64),
            model.sticker.as_ref(),
            COVER_STICKER,
            &roots,
            cx,
        ));
        let pills = [
            (&model.name, tr(keys::AUCTION_PREVIEW_MODEL), model.rarity),
            (
                &backdrop.name,
                tr(keys::AUCTION_PREVIEW_BACKDROP),
                backdrop.rarity,
            ),
            (
                &symbol.name,
                tr(keys::AUCTION_PREVIEW_SYMBOL),
                symbol.rarity,
            ),
        ]
        .map(|(name, kind, rarity)| cover_attribute(name, kind, rarity, backdrop.symbol, text));
        base.text_color(gpui_kit::white())
            .children(drawn.map(|look| look.layer(place, corners)))
            // The look it replaced fades out over it.
            .children(before.filter(|_| !still && turn > 0).map(|look| {
                div()
                    .absolute()
                    .inset_0()
                    .child(look.layer(place, corners))
                    .with_animation(("traits-look", turn), Animation::new(FADE), |old, t| {
                        old.opacity(1. - t)
                    })
            }))
            .child(if still || turn == 0 {
                sticker.into_any_element()
            } else {
                sticker
                    .with_animation(("traits-model", turn), Animation::new(FADE), |new, t| {
                        new.opacity(t)
                    })
                    .into_any_element()
            })
            .child(cover_title(title))
            .child(
                div()
                    .mt(px(4.))
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .text_color(text)
                    .child(if random {
                        tr(keys::AUCTION_PREVIEW_RANDOM)
                    } else {
                        tr(keys::AUCTION_PREVIEW_SELECTED)
                    }),
            )
            .child(
                div()
                    .mt(px(18.))
                    .w_full()
                    .px(px(SIDE))
                    .flex()
                    .gap(px(TILE_GAP))
                    .children(pills),
            )
            .child(traits_close(close_app, gpui_kit::white()))
    }

    /// The text over the grid, with the way to the other models.
    fn traits_about(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let Some(open) = self.gift_market.traits.as_ref() else {
            return div().into_any_element();
        };
        let gift_id = open.traits.gift_id;
        let place = div()
            .px(px(24.))
            .pt(px(24.))
            .pb(px(22.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .text_size(px(14.))
            .text_center()
            .text_color(muted);
        let Some(all) = self.traits_preview(gift_id) else {
            let failed = self
                .traits_fetch(gift_id)
                .is_some_and(|fetch| fetch.error().is_some());
            return if failed {
                place.child(self.retry_line(
                    "traits-retry",
                    move |this, cx| {
                        if let Some(live) = this.live.as_mut() {
                            let _ = live.driver.fetch_gift_upgrade_preview(gift_id);
                        }
                        cx.notify();
                    },
                    cx,
                ))
            } else {
                place.child(Spinner::new())
            }
            .into_any_element();
        };
        let crafted = open.traits.crafted;
        let (key, count) = match open.traits.tab {
            AttributeKind::Model if crafted => {
                (keys::AUCTION_PREVIEW_CRAFTED, open.traits.models(all).len())
            }
            AttributeKind::Model => (keys::AUCTION_PREVIEW_MODELS, open.traits.models(all).len()),
            AttributeKind::Backdrop => (
                keys::AUCTION_PREVIEW_BACKDROPS,
                open.traits.backdrops(all).len(),
            ),
            AttributeKind::Symbol => (
                keys::AUCTION_PREVIEW_SYMBOLS,
                open.traits.symbols(all).len(),
            ),
        };
        let (text, bold) = split_bold(&trn_decimal(key, count as i64));
        let bold = bold.into_iter().map(|range| {
            let style = HighlightStyle {
                font_weight: Some(FontWeight::SEMIBOLD),
                ..Default::default()
            };
            (range, style)
        });
        let others = open.traits.tab == AttributeKind::Model
            && all
                .models
                .iter()
                .any(|model| model.rarity.is_special() != crafted);
        place
            .child(StyledText::new(text).with_highlights(bold))
            .when(others, |place| {
                place.child(
                    div()
                        .id("traits-other-models")
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .text_color(cx.theme().link)
                        .hover(|s| s.opacity(0.85))
                        .role(Role::Button)
                        .child(if crafted {
                            tr(keys::AUCTION_PREVIEW_VIEW_PRIMARY)
                        } else {
                            tr(keys::AUCTION_PREVIEW_VIEW_CRAFTABLE)
                        })
                        .child(Icon::new(IconName::ChevronRight).size(px(14.)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.edit_traits(|open| open.traits.show_crafted(!crafted), cx);
                        })),
                )
            })
            .into_any_element()
    }

    /// Row `row` of the grid.
    fn traits_row(&self, row: usize, cx: &mut Context<Self>) -> AnyElement {
        let line = div()
            .w_full()
            .px(px(SIDE))
            .pb(px(TILE_GAP))
            .flex()
            .gap(px(TILE_GAP));
        let Some((open, all)) = self
            .gift_market
            .traits
            .as_ref()
            .and_then(|open| Some((open, self.traits_preview(open.traits.gift_id)?)))
        else {
            return line.into_any_element();
        };
        let traits = &open.traits;
        let Some((model, symbol, backdrop)) = traits.look(all, traits.step(now_unix())) else {
            return line.into_any_element();
        };
        let roots = self.media_display_roots();
        let skip = row * PER_ROW;
        let mut tiles: Vec<AnyElement> = match traits.tab {
            AttributeKind::Model => traits
                .models(all)
                .into_iter()
                .skip(skip)
                .take(PER_ROW)
                .map(|item| {
                    let id = AttributeId::Model(item.sticker_id);
                    let tone = super::chat_theme::gift_rarity(item.rarity).map(Hsla::from);
                    let picked = traits.is_picked(id);
                    let theme = cx.theme();
                    let accent = tone.unwrap_or(theme.primary);
                    let (ink, fill) = match tone {
                        Some(tone) => (tone, theme.background.blend(tone.opacity(0.15))),
                        None if picked => (theme.primary_foreground, theme.primary),
                        None => (theme.muted_foreground, theme.secondary),
                    };
                    let inner = theme.background;
                    let name = theme.foreground;
                    let sticker = self.trait_sticker(id, item.sticker.as_ref(), None, &roots, cx);
                    trait_tile(id, &item.name, picked, None, cx)
                        .bg(inner)
                        .text_color(name)
                        .child(sticker)
                        .child(tile_badge(item.rarity, ink, fill))
                        .when(picked, |tile| tile.child(tile_ring(accent, 0.)))
                        .into_any_element()
                })
                .collect(),
            AttributeKind::Backdrop => traits
                .backdrops(all)
                .into_iter()
                .skip(skip)
                .take(PER_ROW)
                .map(|item| {
                    let id = AttributeId::Backdrop(item.id);
                    let picked = traits.is_picked(id);
                    let look = self.gift_look(symbol, item, cx);
                    let sticker = self.trait_sticker(id, model.sticker.as_ref(), None, &roots, cx);
                    trait_tile(id, &item.name, picked, look, cx)
                        .text_color(gpui_kit::white())
                        .child(sticker)
                        .child(tile_badge(
                            item.rarity,
                            gpui_kit::white(),
                            rgb(item.symbol).into(),
                        ))
                        .when(picked, |tile| {
                            tile.child(tile_ring(cx.theme().background, 4.))
                        })
                        .into_any_element()
                })
                .collect(),
            AttributeKind::Symbol => traits
                .symbols(all)
                .into_iter()
                .skip(skip)
                .take(PER_ROW)
                .map(|item| {
                    let id = AttributeId::Symbol(item.sticker_id);
                    let picked = traits.is_picked(id);
                    let look = self.gift_look(item, backdrop, cx);
                    let sticker =
                        self.trait_sticker(id, item.sticker.as_ref(), Some(0xFF_FFFF), &roots, cx);
                    trait_tile(id, &item.name, picked, look, cx)
                        .text_color(gpui_kit::white())
                        .child(sticker)
                        .child(tile_badge(
                            item.rarity,
                            gpui_kit::white(),
                            rgb(backdrop.symbol).into(),
                        ))
                        .when(picked, |tile| {
                            tile.child(tile_ring(cx.theme().background, 4.))
                        })
                        .into_any_element()
                })
                .collect(),
        };
        // A short last row keeps its tiles' width.
        while tiles.len() < PER_ROW {
            tiles.push(div().flex_1().into_any_element());
        }
        line.children(tiles).into_any_element()
    }

    /// Models, Backdrops, Symbols under the grid.
    fn traits_tabs(&self, tab: AttributeKind, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let (on, on_ink) = (theme.primary, theme.primary_foreground);
        let (off, off_ink) = (theme.secondary, theme.foreground);
        div()
            .flex_none()
            .h(px(TABS_HEIGHT))
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(10.))
            .children(
                [
                    (
                        AttributeKind::Model,
                        "traits-models",
                        "icons/gem.svg",
                        tr(keys::AUCTION_PREVIEW_MODELS_BUTTON),
                    ),
                    (
                        AttributeKind::Backdrop,
                        "traits-backdrops",
                        "icons/palette.svg",
                        tr(keys::AUCTION_PREVIEW_BACKDROPS_BUTTON),
                    ),
                    (
                        AttributeKind::Symbol,
                        "traits-symbols",
                        "icons/all-media.svg",
                        tr(keys::AUCTION_PREVIEW_SYMBOLS_BUTTON),
                    ),
                ]
                .map(|(kind, id, icon, label)| {
                    let active = kind == tab;
                    let (fill, ink) = if active { (on, on_ink) } else { (off, off_ink) };
                    div()
                        .id(id)
                        .debug_selector(move || id.to_string())
                        .flex_1()
                        .min_w_0()
                        .h(px(34.))
                        .rounded(px(8.))
                        .bg(fill)
                        .text_color(ink)
                        .text_size(px(14.))
                        .font_semibold()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(4.))
                        .cursor_pointer()
                        .hover(|s| s.opacity(0.9))
                        .role(Role::Tab)
                        .aria_label(label)
                        .child(Icon::empty().path(icon).size(px(20.)).flex_none())
                        .child(div().min_w_0().truncate().child(label))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.edit_traits(|open| open.traits.tab = kind, cx);
                        }))
                }),
            )
    }

    fn build_gift_traits_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::GiftTraits, |this, _, cx| {
                this.close_gift_traits(cx);
            });
        app.update(cx, |this, cx| {
            let cover = this.traits_cover(app, cx);
            let Some(open) = this.gift_market.traits.as_ref() else {
                return dialog.on_close(on_close);
            };
            let traits = &open.traits;
            let (tab, crafted) = (traits.tab, traits.crafted);
            let items = this
                .traits_preview(traits.gift_id)
                .map_or(0, |all| match tab {
                    AttributeKind::Model => traits.models(all).len(),
                    AttributeKind::Backdrop => traits.backdrops(all).len(),
                    AttributeKind::Symbol => traits.symbols(all).len(),
                });
            let rows = items.div_ceil(PER_ROW);
            let list_state = open.list.clone();
            if open.rows != (tab, crafted, items) {
                list_state.reset(rows + 1);
                if let Some(open) = this.gift_market.traits.as_mut() {
                    open.rows = (tab, crafted, items);
                }
            }
            let tabs = this.traits_tabs(tab, cx);
            let (line, body_fill) = (cx.theme().border, cx.theme().secondary);
            let owner = cx.entity();
            let parts = Cell::new(Some((cover, tabs)));
            dialog
                .overlay(true)
                .centered()
                .close_button(false)
                .w(px(BOX_WIDTH))
                .p_0()
                .content(move |content, window, _| {
                    let Some((cover, tabs)) = parts.take() else {
                        return content;
                    };
                    let room = window.viewport_size().height
                        - px(COVER_HEIGHT + TABS_HEIGHT + 2. * TILE_GAP + 2. * SIDE);
                    let owner = owner.clone();
                    let grid = list(list_state.clone(), move |ix, _, cx| {
                        owner.update(cx, |this, cx| match ix.checked_sub(1) {
                            None => this.traits_about(cx),
                            Some(row) => this.traits_row(row, cx),
                        })
                    })
                    .size_full();
                    content.child(
                        div()
                            .debug_selector(|| "gift-traits-box".to_string())
                            .flex()
                            .flex_col()
                            .child(cover)
                            .child(
                                div()
                                    .relative()
                                    .h(room.clamp(px(160.), px(672.)))
                                    .border_t_1()
                                    .border_b_1()
                                    .border_color(line)
                                    .bg(body_fill)
                                    .child(grid)
                                    .child(gpui_kit::component::scroll::Scrollbar::vertical(
                                        &list_state,
                                    )),
                            )
                            .child(tabs),
                    )
                })
                .on_close(on_close)
        })
    }
}

fn cover_title(title: String) -> Div {
    div()
        .max_w_full()
        .px(px(SIDE))
        .mt(px(-2.))
        .truncate()
        .text_size(px(17.))
        .line_height(px(24.))
        .font_semibold()
        .child(title)
}

fn traits_close(app: Entity<QiroApp>, ink: Hsla) -> Stateful<Div> {
    cover_button(
        "traits-close",
        Icon::new(IconName::Close),
        tr(keys::CLOSE),
        ink,
    )
    .absolute()
    .top(px(8.))
    .right(px(8.))
    .on_click(move |_, window, cx| {
        app.update(cx, |this, cx| {
            this.close_gift_traits(cx);
            this.close_kit_dialog_if_done(DialogKind::GiftTraits, window, cx);
        });
    })
}

/// "Mocha Man / model" on the cover, its share over the corner.
fn cover_attribute(name: &str, kind: &'static str, rarity: Rarity, fill: u32, ink: Rgba) -> Div {
    let fill = Hsla::from(rgb(fill)).opacity(0.5);
    div()
        .relative()
        .flex_1()
        .min_w_0()
        .h(px(46.))
        .px(px(8.))
        .rounded(px(14.))
        .bg(fill)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .text_size(px(12.))
        .line_height(px(15.))
        .child(
            div()
                .max_w_full()
                .truncate()
                .font_semibold()
                .child(name.to_string()),
        )
        .child(div().text_color(ink).child(kind))
        .child(
            div()
                .absolute()
                .top(px(-9.))
                .right(px(-2.))
                .h(px(17.))
                .px(px(5.))
                .rounded_full()
                .bg(fill)
                .flex()
                .items_center()
                .text_color(ink)
                .child(rarity.label()),
        )
}

/// A tile of the grid with its name; the caller adds the fill, the
/// sticker, the share and the ring of a picked one.
fn trait_tile(
    id: AttributeId,
    name: &str,
    picked: bool,
    look: Option<GiftLook>,
    cx: &mut Context<QiroApp>,
) -> Stateful<Div> {
    let key = match id {
        AttributeId::Model(id) => format!("trait-model-{id}"),
        AttributeId::Backdrop(id) => format!("trait-backdrop-{id}"),
        AttributeId::Symbol(id) => format!("trait-symbol-{id}"),
    };
    let selector = key.clone();
    div()
        .id(SharedString::from(key))
        .debug_selector(move || selector)
        .relative()
        .flex_1()
        .min_w_0()
        .h(px(TILE_HEIGHT))
        .rounded(px(TILE_RADIUS))
        .flex()
        .flex_col()
        .items_center()
        .pt(px(12.))
        .cursor_pointer()
        .role(Role::Button)
        .aria_label(name.to_string())
        .aria_selected(picked)
        .children(look.map(|look| look.layer(Place::Tile, Corners::all(px(TILE_RADIUS)))))
        .child(
            div()
                .absolute()
                .top(px(83.))
                .left(px(6.))
                .right(px(6.))
                .text_size(px(12.))
                .line_height(px(16.))
                .font_semibold()
                .text_center()
                .truncate()
                .child(name.to_string()),
        )
        .on_hover(cx.listener(move |this, over: &bool, _, cx| {
            let over = *over;
            this.edit_traits(
                |open| {
                    if over {
                        open.hovered = Some(id);
                    } else if open.hovered == Some(id) {
                        open.hovered = None;
                    }
                },
                cx,
            );
        }))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.edit_traits(|open| open.traits.toggle(id, now_unix()), cx);
        }))
}

fn tile_badge(rarity: Rarity, ink: Hsla, fill: Hsla) -> Div {
    div()
        .absolute()
        .top(px(6.))
        .right(px(6.))
        .h(px(15.))
        .px(px(4.))
        .rounded(px(10.))
        .bg(fill)
        .flex()
        .items_center()
        .text_size(px(12.))
        .text_color(ink)
        .child(rarity.label())
}

/// The line around a picked tile, `inset` from its edge.
fn tile_ring(color: Hsla, inset: f32) -> Div {
    div()
        .absolute()
        .inset(px(inset))
        .rounded(px(TILE_RADIUS - inset))
        .border_2()
        .border_color(color)
}

crate::ui::shell::register_dialogs! {
    /// The models, backdrops and symbols of a collection, above the gift
    /// or auction box it was opened from.
    GiftTraits => DialogSpec::new(
        3854,
        |app| app.gift_market.traits.is_some(),
        QiroApp::build_gift_traits_dialog,
    )
    .close(|app, _, cx| app.close_gift_traits(cx)),
}
