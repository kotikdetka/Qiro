//! One gift in its own box (tdesktop `boxes/star_gift_cover_box.cpp`
//! `AddUniqueGiftCover` and `AddUniqueGiftPropertyRows`): the cover with
//! the backdrop, its pattern and the playing sticker, the name with its
//! number, then a table of owner, model, symbol, backdrop, quantity and
//! value, and OK. A plain gift shows who sent it, when and what it is
//! worth. The box shows and reads; managing your own gifts stays in the
//! received-gifts list.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::gift_backdrop::Place;
use super::message_text::format_unix_date_time;
use super::premium_ui::sticker_tile;
use super::shell::{DialogKind, QiroShell};
use super::status_emoji::{STATUS_SIZE, StatusGlyph, StatusSurface, status_element};
use super::sticker_player::{ViewAsk, panel_sticker_head};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr, tr_with};
use qiro::power_saving;
use qiro::premium_hub::upgraded::{Collectible, Rarity};
use qiro::premium_hub::{ReceivedGift, group_digits};
use qiro::state::{InfoPanelTarget, Session, SharedMediaTab, SharedMediaVisual};
use qiro::telegram::envelope::{MessageSender, StickerContent, StickerFormat};
use std::path::PathBuf;

/// tdesktop `boxWideWidth`.
const BOX_WIDTH: f32 = 364.;
/// The box's own corners, which the cover follows.
const BOX_RADIUS: f32 = 28.;
/// The sticker on the cover.
const COVER_STICKER: f32 = 120.;
/// Owner avatar in the table (tdesktop `giftBoxUserpicSize`).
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

    /// The gift its box shows: a clicked one, else the one behind a
    /// clicked emoji status.
    fn shown_profile_gift(&self) -> Option<&ReceivedGift> {
        self.payments
            .profile_gift
            .as_deref()
            .or_else(|| self.session()?.payments.hub.worn_gift.gift())
    }

    pub(super) fn close_profile_gift(&mut self, cx: &mut Context<Self>) {
        self.payments.profile_gift = None;
        if let Some(hub) = self.hub_mut() {
            hub.worn_gift = Default::default();
        }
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
            let Some(gift) = this.shown_profile_gift().cloned() else {
                return dialog.on_close(on_close);
            };
            let roots = this.media_display_roots();
            let cover = this.profile_gift_cover(&gift, &roots, close_app, cx);
            let table = this.profile_gift_table(&gift, cx);
            let ok = Button::new("profile-gift-ok")
                .label(tr(keys::BOX_OK))
                .primary()
                .w_full()
                .h(px(42.))
                .rounded(px(21.))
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
                            .px(px(24.))
                            .pt(px(16.))
                            .pb(px(22.))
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

    /// The cover: the backdrop with its pattern (a quiet fill for a plain
    /// gift), the playing sticker, the title with the number, the line
    /// under it, ✕ in the corner.
    fn profile_gift_cover(
        &self,
        gift: &ReceivedGift,
        roots: &[PathBuf],
        close_app: Entity<QiroApp>,
        cx: &mut Context<Self>,
    ) -> Div {
        let collectible = gift.gift.collectible.as_deref();
        let look = self.gift_info_look(&gift.gift, cx);
        let fg = match look {
            Some(_) => gpui_kit::white(),
            None => cx.theme().foreground,
        };
        let title = collectible
            .map(|c| c.title.clone())
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| gift.headline());
        let number = collectible.filter(|c| c.number > 0 && !c.title.is_empty());
        let subtitle = collectible.map(|c| self.gift_cover_subtitle(c, cx));
        let close = div()
            .id("profile-gift-close")
            .absolute()
            .top(px(8.))
            .right(px(8.))
            .size(px(36.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|s| s.bg(fg.opacity(0.14)))
            .role(gpui_kit::Role::Button)
            .aria_label(tr(keys::CLOSE))
            .child(Icon::new(IconName::Close).size(px(18.)).text_color(fg))
            .on_click(move |_, window, cx| {
                close_app.update(cx, |this, cx| {
                    this.close_profile_gift(cx);
                    this.close_kit_dialog_if_done(DialogKind::ProfileGift, window, cx);
                });
            });
        let cover = div().relative().rounded_t(px(BOX_RADIUS));
        let cover = match look {
            Some(look) => cover.child(look.layer(
                Place::Cover(cx.theme().tokens.background.color),
                Corners {
                    top_left: px(BOX_RADIUS),
                    top_right: px(BOX_RADIUS),
                    ..Corners::default()
                },
            )),
            None => cover.bg(cx.theme().secondary),
        };
        cover
            .flex()
            .flex_col()
            .items_center()
            .pt(px(20.))
            .pb(px(14.))
            .px_4()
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
                    .max_w_full()
                    .flex()
                    .items_baseline()
                    .justify_center()
                    .gap(px(5.))
                    .font_semibold()
                    .child(div().min_w_0().truncate().text_size(px(17.)).child(title))
                    .children(number.map(|c| {
                        div()
                            .flex_none()
                            .text_size(px(13.))
                            .text_color(rgb(c.backdrop.text))
                            .child(format!("#{}", group_digits(i64::from(c.number))))
                    })),
            )
            .children(subtitle)
            .child(close)
    }

    /// The line under a collectible's name: its price while it is on
    /// sale, else who released it, else its model.
    fn gift_cover_subtitle(&self, gift: &Collectible, cx: &mut Context<Self>) -> AnyElement {
        let ink = rgb(gift.backdrop.text);
        let pill = div()
            .mt(px(6.))
            .px(px(8.))
            .py(px(2.))
            .rounded_full()
            .bg(rgb(gift.backdrop.symbol).opacity(0.5))
            .text_size(px(11.))
            .text_color(ink);
        if let Some(price) = qiro::gift_market::listing_price(gift, false) {
            return pill
                .child(tr_with(
                    keys::GIFT_ON_SALE_FOR,
                    &[("price", &price.label())],
                ))
                .into_any_element();
        }
        let publisher = self
            .session()
            .filter(|_| gift.publisher_chat_id != 0)
            .and_then(|session| publisher_name(session, ChatId(gift.publisher_chat_id)));
        if let Some(name) = publisher {
            let chat = gift.publisher_chat_id;
            return pill
                .id("profile-gift-publisher")
                .cursor_pointer()
                .hover(|s| s.opacity(0.85))
                .child(tr_with(keys::GIFT_RELEASED_BY, &[("name", &name)]))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_gift_peer(MessageSender::Chat { chat_id: chat }, window, cx);
                }))
                .into_any_element();
        }
        div()
            .mt(px(4.))
            .text_size(px(13.))
            .text_color(ink)
            .child(gift.model.name.clone())
            .into_any_element()
    }

    /// The box gives way to the profile of someone it names.
    fn open_gift_peer(&mut self, who: MessageSender, window: &mut Window, cx: &mut Context<Self>) {
        let target = match who {
            MessageSender::User { user_id } => Some(InfoPanelTarget::User(user_id)),
            MessageSender::Chat { chat_id } => self
                .session()
                .and_then(|session| session.chat_info_target(ChatId(chat_id))),
        };
        let Some(target) = target else {
            return;
        };
        self.close_profile_gift(cx);
        self.close_kit_dialog_if_done(DialogKind::ProfileGift, window, cx);
        self.open_info_panel_target(target, window, cx);
    }

    /// The table under the cover.
    fn profile_gift_table(
        &self,
        gift: &ReceivedGift,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let session = self.session()?;
        let mut rows: Vec<(String, AnyElement)> = Vec::new();
        match gift.gift.collectible.as_deref() {
            Some(c) => {
                if let Some(owner) = self.owner_value(session, c, cx) {
                    rows.push((tr(keys::GIFT_UNIQUE_OWNER).to_string(), owner));
                }
                for (label, name, rarity) in [
                    (keys::GIFT_RESALE_MODEL, &c.model.name, c.model.rarity),
                    (keys::GIFT_RESALE_SYMBOL, &c.symbol.name, c.symbol.rarity),
                    (
                        keys::GIFT_RESALE_BACKDROP,
                        &c.backdrop.name,
                        c.backdrop.rarity,
                    ),
                ] {
                    rows.push((tr(label).to_string(), rarity_cell(name, rarity, cx)));
                }
                if c.total_upgraded > 0 && c.max_upgraded > 0 {
                    rows.push((
                        tr(keys::Q_MONEY_AUCTION_QUANTITY).to_string(),
                        text_cell(tr_with(
                            keys::GIFT_UNIQUE_AVAILABILITY,
                            &[
                                ("count", &group_digits(c.total_upgraded)),
                                ("amount", &group_digits(c.max_upgraded)),
                            ],
                        )),
                    ));
                }
                if let Some(value) = super::gift_value_ui::gift_value_cell(session, c, cx) {
                    rows.push((tr(keys::GIFT_UNIQUE_VALUE).to_string(), value));
                }
            }
            None => {
                if let Some(sender) = gift.sender.filter(|_| !gift.is_private) {
                    rows.push((
                        tr(keys::Q_MONEY_FROM).to_string(),
                        self.peer_cell(session, sender, cx),
                    ));
                }
                rows.push((
                    tr(keys::GIFT_RESALE_DATE).to_string(),
                    text_cell(format_unix_date_time(i64::from(gift.date))),
                ));
                if gift.gift.star_count > 0 {
                    rows.push((
                        tr(keys::Q_MONEY_VALUE).to_string(),
                        text_cell(tr_with(
                            keys::Q_MONEY_STARS_3,
                            &[("star_count", &group_digits(gift.gift.star_count))],
                        )),
                    ));
                }
            }
        }
        Some(
            super::ton_wallet_details::facts(rows)
                .label_width(px(104.))
                .cell_padding(px(13.), px(8.)),
        )
    }
}

/// "@name" of the chat that released a gift, else its title; `None` for a
/// chat this session does not know.
fn publisher_name(session: &Session, chat: ChatId) -> Option<String> {
    let username = session
        .chat_usernames(chat)
        .and_then(|names| names.active.first())
        .map(|name| format!("@{name}"));
    username.or_else(|| {
        let title = session.chats.get(&chat.0)?.title.clone();
        (!title.is_empty()).then_some(title)
    })
}

impl QiroApp {
    /// Who owns a collectible: the account, else the name or the blockchain
    /// address it is kept under.
    fn owner_value(
        &self,
        session: &Session,
        gift: &Collectible,
        cx: &mut Context<QiroApp>,
    ) -> Option<AnyElement> {
        if let Some(owner) = gift.owner {
            return Some(self.peer_cell(session, owner, cx));
        }
        [&gift.owner_name, &gift.owner_address]
            .into_iter()
            .find(|name| !name.is_empty())
            .map(|name| text_cell(name.clone()))
    }

    /// An avatar, the name and the emoji status; a click opens the profile.
    fn peer_cell(
        &self,
        session: &Session,
        who: MessageSender,
        cx: &mut Context<QiroApp>,
    ) -> AnyElement {
        let peer = match who {
            MessageSender::User { user_id } => user_id,
            MessageSender::Chat { chat_id } => chat_id,
        };
        let status = session
            .peer_status(who)
            .filter(|id| *id != 0)
            .and_then(|id| self.status_image(StatusSurface::GiftBox, peer, id, STATUS_SIZE, cx))
            .map(|frame| status_element(StatusGlyph::Frame(frame)));
        div()
            .id("profile-gift-peer")
            .min_w_0()
            .flex()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .hover(|s| s.opacity(0.85))
            .child(super::shared_media_profile::gift_sender_avatar_sized(
                session,
                who,
                OWNER_USERPIC,
            ))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(cx.theme().link)
                    .child(session.sender_label(who)),
            )
            .children(status)
            .on_click(cx.listener(move |this, _, window, cx| this.open_gift_peer(who, window, cx)))
            .into_any_element()
    }
}

fn text_cell(text: String) -> AnyElement {
    div().min_w_0().truncate().child(text).into_any_element()
}

/// "Black Panther  2.5%": the name, then the rarity.
fn rarity_cell(name: &str, rarity: Rarity, cx: &App) -> AnyElement {
    div()
        .min_w_0()
        .flex()
        .items_center()
        .gap_2()
        .child(div().min_w_0().truncate().child(name.to_string()))
        .child(super::gift_resale_buy::rarity_pill(rarity, cx))
        .into_any_element()
}

crate::ui::shell::register_dialogs! {
    /// One gift of a profile's Gifts grid.
    ProfileGift => DialogSpec::new(
        3859,
        |app| app.shown_profile_gift().is_some(),
        QiroApp::build_profile_gift_dialog,
    )
    .close(|app, _, cx| app.close_profile_gift(cx)),
}
