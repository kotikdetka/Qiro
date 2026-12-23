//! One gift from a profile's Gifts grid, in its own box (Qiro's
//! unique gift box, `boxes/star_gift_box.cpp` `ShowUniqueGiftWearBox` /
//! `AddUniqueGiftCover` + `AddUniqueGiftPropertyRows`): the backdrop with
//! the playing sticker, the name and the model, then a table of owner,
//! model, symbol, backdrop and value, and OK. A plain gift shows who sent
//! it, when and what it is worth. The box shows and reads; managing your
//! own gifts stays in the received-gifts list.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::message_text::format_unix_date_time;
use super::premium_ui::sticker_tile;
use super::shell::{DialogKind, QiroShell};
use super::sticker_player::{ViewAsk, panel_sticker_head};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr, tr_with};
use qiro::power_saving;
use qiro::premium_hub::upgraded::Rarity;
use qiro::premium_hub::{ReceivedGift, group_digits};
use qiro::state::{SharedMediaTab, SharedMediaVisual};
use qiro::telegram::envelope::{MessageSender, StickerContent, StickerFormat};
use std::path::PathBuf;

/// Qiro `boxWideWidth`.
const BOX_WIDTH: f32 = 380.;
/// The sticker on the cover (`uniqueGiftModelTop` area, measured on
/// Qiro's box at 100%).
const COVER_STICKER: f32 = 140.;
/// Owner avatar in the table (Qiro `giftBoxUserpicSize`).
const OWNER_USERPIC: f32 = 24.;

impl QiroApp {
    /// A gift's sticker that plays (tgs / webm through the sticker
    /// player), or its still and then the `fallback` glyph while the file
    /// is not here or animations are off.
    pub(super) fn gift_sticker(
        &self,
        id: (&'static str, u64),
        sticker: Option<&StickerContent>,
        side: f32,
        roots: &[PathBuf],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.playing_sticker(id, sticker, side, roots, "\u{1F381}", cx)
    }

    /// [`Self::gift_sticker`] with another `fallback`.
    pub(super) fn playing_sticker(
        &self,
        id: (&'static str, u64),
        sticker: Option<&StickerContent>,
        side: f32,
        roots: &[PathBuf],
        fallback: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Battery and animations: the still.
        let playing = !power_saving::on(power_saving::Flag::StickersPanel);
        let animated = sticker
            .filter(|_| playing)
            .filter(|s| matches!(s.format, StickerFormat::Tgs | StickerFormat::Webm))
            .and_then(|s| {
                let head = panel_sticker_head(s.file_id);
                let mode = self.sticker_mode();
                self.sticker_view(ViewAsk::sticker(s.file_id, s.format, head, mode, side), cx)
            });
        match animated {
            // `frames`, not a frame's image: inside a cached slice (the
            // profile column) its layer plays it, and a long grid decodes
            // only the stickers in sight.
            Some(view) => div()
                .id(id)
                .size(px(side))
                .flex_none()
                .child(super::anim_layer::frames(view).size(px(side)))
                .into_any_element(),
            None => {
                let empty = qiro::state::FileMap::default();
                let files = self.session().map_or(&empty, |s| &s.media.files);
                sticker_tile(id, sticker, files, roots, side, fallback)
            }
        }
    }

    /// A tile of the profile's Gifts grid was clicked: that gift in its
    /// box (others' gifts carry no id, so the tile's place picks it).
    pub(super) fn open_profile_gift(&mut self, index: usize, cx: &mut Context<Self>) {
        let gift = self.session().and_then(|session| {
            let tab = session.media.shared_media.tab_at(SharedMediaTab::Gifts)?;
            match &tab.items.get(index)?.visual {
                SharedMediaVisual::Gift(gift) => Some(gift.clone()),
                _ => None,
            }
        });
        if let Some(gift) = gift {
            self.open_received_gift(*gift, cx);
        }
    }

    /// `gift` in its box.
    pub(super) fn open_received_gift(&mut self, gift: ReceivedGift, cx: &mut Context<Self>) {
        self.payments.profile_gift = Some(Box::new(gift));
        self.open_box(DialogKind::ProfileGift);
        cx.notify();
    }

    pub(super) fn close_profile_gift(&mut self, cx: &mut Context<Self>) {
        self.payments.profile_gift = None;
        cx.notify();
    }

    fn build_profile_gift_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::ProfileGift, |this, _, cx| {
                this.close_profile_gift(cx);
            });
        let close_app = app.clone();
        let ok_app = app.clone();
        app.update(cx, |this, cx| {
            let Some(gift) = this.payments.profile_gift.clone() else {
                return dialog.on_close(on_close);
            };
            let roots = this.media_display_roots();
            let cover = this.profile_gift_cover(&gift, &roots, close_app, cx);
            let table = this.profile_gift_table(&gift, cx);
            let ok = Button::new("profile-gift-ok")
                .label(tr(keys::BOX_OK))
                .primary()
                .w_full()
                .on_click(move |_, window, cx| {
                    ok_app.update(cx, |this, cx| {
                        this.close_profile_gift(cx);
                        this.close_kit_dialog_if_done(DialogKind::ProfileGift, window, cx);
                    });
                });
            let body = std::cell::Cell::new(Some(
                div()
                    .debug_selector(|| "profile-gift-box".to_string())
                    .flex()
                    .flex_col()
                    .child(cover)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .p_4()
                            .children(table)
                            .child(ok),
                    )
                    .into_any_element(),
            ));
            dialog
                .overlay(true)
                .centered()
                .close_button(false)
                .w(px(BOX_WIDTH))
                .p_0()
                .content(move |content, _, _| {
                    let body = body.take().unwrap_or_else(|| div().into_any_element());
                    content.child(body)
                })
                .on_close(on_close)
        })
    }

    /// The cover: the backdrop (or a quiet fill for a plain gift), the
    /// playing sticker, the title and the model under it, ✕ in the corner.
    fn profile_gift_cover(
        &self,
        gift: &ReceivedGift,
        roots: &[PathBuf],
        close_app: Entity<QiroApp>,
        cx: &mut Context<Self>,
    ) -> Div {
        let collectible = gift.gift.collectible.as_deref();
        let (fill, fg) = match gift.gift.backdrop {
            Some((center, edge)) => (
                Some(linear_gradient(
                    180.,
                    linear_color_stop(rgb(center), 0.),
                    linear_color_stop(rgb(edge), 1.),
                )),
                gpui_kit::white(),
            ),
            None => (None, cx.theme().foreground),
        };
        let title = match collectible {
            Some(c) if c.number > 0 => {
                format!("{} #{}", c.title, group_digits(i64::from(c.number)))
            }
            _ => gift.headline(),
        };
        let subtitle = collectible.map(|c| c.model.name.clone());
        let close = div()
            .id("profile-gift-close")
            .absolute()
            .top(px(12.))
            .right(px(12.))
            .size(px(32.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .bg(fg.opacity(0.14))
            .hover(|s| s.opacity(0.85))
            .role(gpui_kit::Role::Button)
            .aria_label(tr(keys::CLOSE))
            .child(Icon::new(IconName::Close).size(px(16.)).text_color(fg))
            .on_click(move |_, window, cx| {
                close_app.update(cx, |this, cx| {
                    this.close_profile_gift(cx);
                    this.close_kit_dialog_if_done(DialogKind::ProfileGift, window, cx);
                });
            });
        div()
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .pt(px(28.))
            .pb(px(20.))
            .px_4()
            .gap_1()
            .rounded_t(px(28.))
            .map(|this| match fill {
                Some(fill) => this.bg(fill),
                None => this.bg(cx.theme().secondary),
            })
            .text_color(fg)
            .child(self.gift_sticker(
                ("profile-gift-sticker", 0),
                gift.gift.sticker.as_ref(),
                COVER_STICKER,
                roots,
                cx,
            ))
            .child(
                div()
                    .mt_2()
                    .text_size(px(20.))
                    .font_semibold()
                    .text_center()
                    .child(title),
            )
            .when_some(subtitle, |this, model| {
                this.child(div().text_sm().opacity(0.7).child(model))
            })
            .child(close)
    }

    /// The table under the cover: label on the left, value on the right,
    /// rows split by hairlines in one rounded card (Qiro's gift box).
    fn profile_gift_table(&self, gift: &ReceivedGift, cx: &mut Context<Self>) -> Option<Div> {
        let session = self.session()?;
        let mut rows: Vec<(SharedString, AnyElement)> = Vec::new();
        match gift.gift.collectible.as_deref() {
            Some(c) => {
                if let Some(owner) = c.owner {
                    rows.push((
                        tr(keys::GIFT_UNIQUE_OWNER).into(),
                        owner_cell(session, owner, cx),
                    ));
                }
                rows.push((
                    tr(keys::GIFT_RESALE_MODEL).into(),
                    rarity_cell(&c.model.name, c.model.rarity, cx),
                ));
                rows.push((
                    tr(keys::GIFT_RESALE_SYMBOL).into(),
                    rarity_cell(&c.symbol.name, c.symbol.rarity, cx),
                ));
                rows.push((
                    tr(keys::GIFT_RESALE_BACKDROP).into(),
                    rarity_cell(&c.backdrop.name, c.backdrop.rarity, cx),
                ));
                if let Some(value) = super::gift_value_ui::gift_value_row(session, c, cx) {
                    // The value row draws its own label: it spans the card.
                    rows.push((SharedString::default(), value));
                }
            }
            None => {
                if let Some(sender) = gift.sender.filter(|_| !gift.is_private) {
                    rows.push((
                        tr(keys::Q_MONEY_FROM).into(),
                        owner_cell(session, sender, cx),
                    ));
                }
                rows.push((
                    tr(keys::GIFT_RESALE_DATE).into(),
                    div()
                        .child(format_unix_date_time(i64::from(gift.date)))
                        .into_any_element(),
                ));
                if gift.gift.star_count > 0 {
                    rows.push((
                        tr(keys::Q_MONEY_VALUE).into(),
                        div()
                            .child(tr_with(
                                keys::Q_MONEY_STARS_3,
                                &[("star_count", &group_digits(gift.gift.star_count))],
                            ))
                            .into_any_element(),
                    ));
                }
            }
        }
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let card = rows.into_iter().enumerate().fold(
            div()
                .flex()
                .flex_col()
                .rounded(px(14.))
                .border_1()
                .border_color(border)
                .overflow_hidden(),
            |card, (index, (label, value))| {
                let row = div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .py(px(10.))
                    .text_sm()
                    .when(index > 0, |row| row.border_t_1().border_color(border));
                let row = if label.is_empty() {
                    row.child(div().flex_1().child(value))
                } else {
                    row.child(div().w(px(96.)).flex_none().text_color(muted).child(label))
                        .child(div().flex_1().min_w_0().child(value))
                };
                card.child(row)
            },
        );
        Some(card)
    }
}

/// An avatar and the name, as a link-coloured value.
fn owner_cell(session: &qiro::state::Session, who: MessageSender, cx: &App) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(super::shared_media_profile::gift_sender_avatar_sized(
            session,
            who,
            OWNER_USERPIC,
        ))
        .child(
            div()
                .truncate()
                .text_color(cx.theme().link)
                .child(session.sender_label(who)),
        )
        .into_any_element()
}

/// "Black Panther  2.5%": the name, then the rarity in an accent pill.
fn rarity_cell(name: &str, rarity: Rarity, cx: &App) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(div().truncate().child(name.to_string()))
        .child(
            div()
                .flex_none()
                .px_1p5()
                .rounded_full()
                .bg(cx.theme().accent)
                .text_size(px(13.))
                .text_color(cx.theme().accent_foreground)
                .child(rarity.label()),
        )
        .into_any_element()
}

crate::ui::shell::register_dialogs! {
    /// One gift of a profile's Gifts grid.
    ProfileGift => DialogSpec::new(
        3859,
        |app| app.payments.profile_gift.is_some(),
        QiroApp::build_profile_gift_dialog,
    )
    .close(|app, _, cx| app.close_profile_gift(cx)),
}
