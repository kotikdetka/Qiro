//! One gift in its own box (tdesktop `boxes/star_gift_cover_box.cpp`
//! `AddUniqueGiftCover` and `AddUniqueGiftPropertyRows`): the cover with
//! the backdrop, its pattern and the playing sticker, the name with its
//! number, then a table of owner, model, symbol, backdrop, quantity and
//! value, and OK. A plain gift shows who sent it, when and what it is
//! worth. The box shows and reads; managing your own gifts stays in the
//! received-gifts list.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::earn::stars_label;
use super::gift_backdrop::Place;
use super::message_text::format_unix_date_time;
use super::premium_ui::sticker_tile;
use super::shell::{DialogKind, QiroShell};
use super::status_emoji::{STATUS_SIZE, StatusGlyph, StatusSurface, status_element};
use super::status_note::StatusNote;
use super::sticker_player::{ViewAsk, panel_sticker_head};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::gift_market::AttributeKind;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr, tr_with};
use qiro::power_saving;
use qiro::premium_hub::upgraded::Collectible;
use qiro::premium_hub::{ReceivedGift, group_digits};
use qiro::state::{InfoPanelTarget, Session, SharedMediaTab, SharedMediaVisual};
use qiro::telegram::envelope::{MessageSender, StickerContent, StickerFormat};
use std::path::PathBuf;

/// tdesktop `boxWideWidth`.
pub(super) const BOX_WIDTH: f32 = 364.;
/// The box's own corners, which the cover follows.
pub(super) const BOX_RADIUS: f32 = 28.;
/// The sticker on the cover.
pub(super) const COVER_STICKER: f32 = 120.;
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
    pub(super) fn shown_profile_gift(&self) -> Option<&ReceivedGift> {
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
            let close = move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                close_app.update(cx, |this, cx| {
                    this.close_profile_gift(cx);
                    this.close_kit_dialog_if_done(DialogKind::ProfileGift, window, cx);
                });
            };
            let cover = this.gift_cover(
                gift.gift.collectible.as_deref(),
                gift.gift.sticker.as_ref(),
                gift.headline(),
                &roots,
                close,
                cx,
            );
            let table = this.profile_gift_table(&gift, cx);
            let details = this
                .session()
                .and_then(|s| super::gift_extras::original_details_card(s, &gift, false, cx));
            let upgrade =
                super::gift_extras::gifted_upgrade_button(&gift, this.profile_gift_owner(), cx);
            let unique = gift.gift.collectible.is_some();
            let markets = unique.then(|| market_buttons(cx));
            let ok = Button::new("profile-gift-ok")
                .label(tr(keys::BOX_OK))
                // One accent button per box: "Upgrade" when it is there.
                .map(|ok| {
                    if upgrade.is_some() {
                        ok.secondary()
                    } else {
                        ok.primary()
                    }
                })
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
                            .px(px(24.))
                            .pt(px(26.))
                            .pb(px(22.))
                            .children(table)
                            .children(details.map(|card| div().pt(px(12.)).child(card)))
                            .child(div().h(px(16.)).flex_none())
                            .children(markets)
                            .children(upgrade.map(|b| div().mx(px(-2.)).pb(px(8.)).child(b)))
                            .child(div().mx(px(-2.)).child(ok)),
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
    pub(super) fn gift_cover(
        &self,
        collectible: Option<&Collectible>,
        sticker: Option<&StickerContent>,
        headline: String,
        roots: &[PathBuf],
        on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) -> Div {
        let look = collectible.and_then(|c| self.gift_look(&c.symbol, &c.backdrop, cx));
        let fg = match look {
            Some(_) => gpui_kit::white(),
            None => cx.theme().foreground,
        };
        let title = collectible
            .map(|c| c.title.clone())
            .filter(|title| !title.is_empty())
            .unwrap_or(headline);
        let number = collectible.filter(|c| c.number > 0 && !c.title.is_empty());
        let subtitle = collectible.map(|c| self.gift_cover_subtitle(c, cx));
        let close = cover_button(
            "profile-gift-close",
            Icon::new(IconName::Close),
            tr(keys::CLOSE),
            fg,
        )
        .on_click(on_close);
        let menu = collectible.map(|c| self.gift_link_menu(c, fg, cx));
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
                sticker,
                COVER_STICKER,
                roots,
                cx,
            ))
            .child(
                div()
                    .max_w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(5.))
                    .mt(px(-2.))
                    .line_height(px(24.))
                    .font_semibold()
                    .child(div().min_w_0().truncate().text_size(px(17.)).child(title))
                    .children(number.map(|c| {
                        div()
                            .flex_none()
                            // On the title's baseline.
                            .relative()
                            .top(px(1.5))
                            .text_size(px(13.))
                            .text_color(rgb(c.backdrop.text))
                            .child(format!("#{}", group_digits(i64::from(c.number))))
                    })),
            )
            .children(subtitle)
            .child(
                div()
                    .absolute()
                    .top(px(8.))
                    .right(px(8.))
                    .flex()
                    .children(menu)
                    .child(close),
            )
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
            .mt(px(6.))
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
    ) -> Option<AnyElement> {
        let session = self.session()?;
        let mut rows: Vec<(String, AnyElement)> = Vec::new();
        match gift.gift.collectible.as_deref() {
            Some(c) => rows = self.collectible_rows(session, c, cx),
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
                        stars_label(13., group_digits(gift.gift.star_count)).into_any_element(),
                    ));
                }
            }
        }
        Some(gift_table(rows).into_any_element())
    }
}

impl QiroApp {
    /// Owner, model, symbol, backdrop, quantity and value of a collectible.
    pub(super) fn collectible_rows(
        &self,
        session: &Session,
        c: &Collectible,
        cx: &mut Context<Self>,
    ) -> Vec<(String, AnyElement)> {
        let mut rows = Vec::new();
        if let Some(owner) = self.owner_value(session, c, cx) {
            rows.push((tr(keys::GIFT_UNIQUE_OWNER).to_string(), owner));
        }
        rows.extend(trait_rows(c, cx));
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
        rows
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
            .map(|name| {
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(cx.theme().link)
                    .child(name.clone())
                    .into_any_element()
            })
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
            // The avatar does not make its row higher.
            .my(px(-2.))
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

pub(super) fn text_cell(text: String) -> AnyElement {
    div().min_w_0().truncate().child(text).into_any_element()
}

/// The model, symbol and backdrop rows of a collectible's table.
pub(super) fn trait_rows(
    gift: &Collectible,
    cx: &mut Context<QiroApp>,
) -> Vec<(String, AnyElement)> {
    [
        (keys::GIFT_RESALE_MODEL, AttributeKind::Model),
        (keys::GIFT_RESALE_SYMBOL, AttributeKind::Symbol),
        (keys::GIFT_RESALE_BACKDROP, AttributeKind::Backdrop),
    ]
    .into_iter()
    .map(|(label, kind)| (tr(label).to_string(), rarity_cell(gift, kind, cx)))
    .collect()
}

/// A gift's rows as its table.
pub(super) fn gift_table(
    rows: Vec<(String, AnyElement)>,
) -> gpui_kit::component::description_list::DescriptionList {
    super::ton_wallet_details::facts(rows)
        .label_width(px(100.))
        .cell_padding(px(13.), px(7.))
}

/// "Black Panther  2.5%" as a link to what else the collection has.
fn rarity_cell(gift: &Collectible, kind: AttributeKind, cx: &mut Context<QiroApp>) -> AnyElement {
    let (id, name, rarity) = match kind {
        AttributeKind::Model => ("profile-gift-model", &gift.model.name, gift.model.rarity),
        AttributeKind::Symbol => ("profile-gift-symbol", &gift.symbol.name, gift.symbol.rarity),
        AttributeKind::Backdrop => (
            "profile-gift-backdrop",
            &gift.backdrop.name,
            gift.backdrop.rarity,
        ),
    };
    let gift = gift.clone();
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(11.))
        .cursor_pointer()
        .hover(|s| s.opacity(0.85))
        .role(gpui_kit::Role::Button)
        .child(div().min_w_0().truncate().child(name.clone()))
        .child(
            div()
                .flex_none()
                .text_color(cx.theme().link)
                .child(rarity.label()),
        )
        .on_click(cx.listener(move |this, _, _, cx| this.open_traits_of(&gift, kind, cx)))
        .into_any_element()
}

/// A round button on a gift's cover.
pub(super) fn cover_button(
    id: &'static str,
    icon: Icon,
    label: &'static str,
    ink: Hsla,
) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(36.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |s| s.bg(ink.opacity(0.14)))
        .role(gpui_kit::Role::Button)
        .aria_label(label)
        .child(icon.size(px(18.)).text_color(ink))
}

impl QiroApp {
    /// ⋮ on the cover: the gift's link, copied or shared, and an offer to
    /// its owner.
    fn gift_link_menu(&self, gift: &Collectible, ink: Hsla, cx: &mut Context<Self>) -> AnyElement {
        let offered = self
            .offer_owner(gift)
            .map(|_| std::rc::Rc::new(gift.clone()));
        let link = format!("https://t.me/nft/{}", gift.name);
        let app = cx.entity();
        Button::new("profile-gift-menu")
            .custom(
                ButtonCustomVariant::new(cx)
                    .foreground(ink)
                    .hover(ink.opacity(0.14))
                    .active(ink.opacity(0.2)),
            )
            .icon(Icon::new(IconName::EllipsisVertical).text_color(ink))
            .size(px(36.))
            .rounded(px(18.))
            .accessibility_label(tr(keys::Q_CHAT_MORE))
            .dropdown_menu(move |menu, _, _| {
                let (copy, share) = (link.clone(), link.clone());
                let (copy_app, share_app) = (app.clone(), app.clone());
                let menu = menu
                    .item(
                        PopupMenuItem::new(tr(keys::CONTEXT_COPY_LINK))
                            .icon(Icon::empty().path("icons/link.svg"))
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                                copy_app.update(cx, |this, cx| {
                                    this.set_note(StatusNote::info(tr(
                                        keys::CHANNEL_PUBLIC_LINK_COPIED,
                                    )));
                                    cx.notify();
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new(tr(keys::PROXY_EDIT_SHARE))
                            .icon(Icon::empty().path("icons/share-2.svg"))
                            .on_click(move |_, _, cx| {
                                let url = format!("https://t.me/share/url?url={share}");
                                share_app.update(cx, |this, cx| this.open_link(&url, cx));
                            }),
                    );
                let Some(gift) = offered.clone() else {
                    return menu;
                };
                let app = app.clone();
                menu.item(
                    PopupMenuItem::new(tr(keys::GIFT_OFFER_BUTTON))
                        .icon(Icon::empty().path("icons/earn.svg"))
                        .on_click(move |_, window, cx| {
                            app.update(cx, |this, cx| this.open_gift_offer(&gift, window, cx));
                        }),
                )
            })
            .into_any_element()
    }
}

/// "Portals" and "MRKT": the two gift markets.
fn market_buttons(cx: &mut Context<QiroApp>) -> Div {
    let fill = cx.theme().secondary;
    let over = cx.theme().secondary_hover;
    div().flex().gap(px(12.)).pb(px(11.)).children(
        [
            (
                "profile-gift-portals",
                "Portals",
                "https://t.me/portals/market?startapp=porbjn",
            ),
            (
                "profile-gift-mrkt",
                "MRKT",
                "https://t.me/mrkt/app?startapp=6612638154",
            ),
        ]
        .map(|(id, name, url)| {
            div()
                .id(id)
                .flex_1()
                .h(px(42.))
                .rounded(px(21.))
                .bg(fill)
                .hover(move |s| s.bg(over))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.))
                .font_semibold()
                .cursor_pointer()
                .role(gpui_kit::Role::Button)
                .child(name)
                .on_click(cx.listener(move |this, _, _, cx| this.open_link(url, cx)))
        }),
    )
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
