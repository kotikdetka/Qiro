//! The value of an upgraded gift (tdesktop `UniqueGiftValueBox`,
//! `settings/settings_credits_graphics.cpp`, and the "Value" row of the
//! unique gift box, `MakeUniqueGiftValueValue` in
//! `boxes/gift_premium_box.cpp`).
//!
//! The row shows the estimate ("~$2,487.50") with a "learn more" link; the
//! link asks `getUpgradedGiftValueInfo` and spins until the answer opens
//! the box. A failure shows under the row. The box: the gift's sticker,
//! the price in an accent pill, why it is that price, the sale table and
//! the "for sale on Telegram / Fragment" links.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::entity_links::OpenLinkConfirm;
use super::gift_resale_buy::table_pill;
use super::profile_gift_box::{BOX_WIDTH, COVER_STICKER};
use super::shell::{DialogKind, QiroShell};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::link_policy::{OpenDecision, open_decision};
use qiro::premium_hub::gift_value::{
    Availability, GiftValueLookup, GiftValueStage, Platform, ValueRow, about_text, availability,
    format_value_price, fragment_link, row_value, table_rows,
};
use qiro::premium_hub::upgraded::Collectible;
use qiro::state::Session;
use qiro::telegram::envelope::StickerContent;
use qiro::text::LinkTarget;
use std::path::PathBuf;

/// The value itself: the estimate and "learn more" as a link, a spinner
/// while the value loads, the error under it when the request failed.
/// `None` when the gift has no estimate (tdesktop shows the row only then).
pub(super) fn gift_value_cell(
    session: &Session,
    gift: &Collectible,
    cx: &mut Context<QiroApp>,
) -> Option<AnyElement> {
    let value = row_value(gift)?;
    let lookup = session
        .payments
        .hub
        .gift_value
        .as_ref()
        .filter(|lookup| lookup.name == gift.name);
    let loading = lookup.is_some_and(|lookup| lookup.is_loading());
    let error = lookup.and_then(|lookup| lookup.error().map(str::to_string));
    let target = GiftValueLookup::new(gift);
    let learn_more = div()
        .id("gift-value-learn-more")
        .debug_selector(|| "gift-value-learn-more".to_string())
        .text_color(cx.theme().link)
        .child(tr(keys::GIFT_UNIQUE_VALUE_LEARN_MORE))
        // Inert while loading; the spinner says why.
        .when(!loading, |link| {
            link.cursor_pointer()
                .hover(|s| s.opacity(0.85))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_gift_value(target.clone(), cx);
                }))
        });
    let cell = div()
        .id("gift-value-row")
        .debug_selector(|| "gift-value-row".to_string())
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(11.))
                .child(value)
                .when(loading, |cell| {
                    cell.child(
                        div()
                            .debug_selector(|| "gift-value-spinner".to_string())
                            .child(gpui_kit::component::spinner::Spinner::new().xsmall()),
                    )
                })
                .child(learn_more),
        )
        .when_some(error, |row, error| {
            row.child(
                div()
                    .id("gift-value-error")
                    .debug_selector(|| "gift-value-error".to_string())
                    .text_xs()
                    .text_color(cx.theme().danger)
                    .child(error),
            )
        });
    Some(cell.into_any_element())
}

/// `text` with `bold` (its first occurrence) in bold.
fn with_bold(text: String, bold: &str) -> StyledText {
    let highlights = match text.find(bold).filter(|_| !bold.is_empty()) {
        Some(start) => vec![(
            start..start.saturating_add(bold.len()),
            HighlightStyle {
                font_weight: Some(FontWeight::BOLD),
                ..Default::default()
            },
        )],
        None => Vec::new(),
    };
    StyledText::new(text).with_highlights(highlights)
}

impl QiroApp {
    fn gift_value_mut(&mut self) -> Option<&mut Option<GiftValueLookup>> {
        match self.live.as_mut() {
            Some(live) => Some(&mut live.driver.session.payments.hub.gift_value),
            None => self
                .demo_session
                .as_mut()
                .map(|session| &mut session.payments.hub.gift_value),
        }
    }

    /// "learn more": ask for the value (tdesktop asks once per box and
    /// reopens from what it has). Offline (demos), a known value reopens
    /// and anything else cannot be asked: the box says so, with a way out
    /// (it is not left on the loading pill for good).
    pub(super) fn open_gift_value(&mut self, lookup: GiftValueLookup, cx: &mut Context<Self>) {
        match self.live.as_mut() {
            Some(live) => {
                let _ = live.driver.request_gift_value(lookup);
            }
            None => {
                if let Some(slot) = self.gift_value_mut() {
                    match slot.as_mut() {
                        Some(known) if known.name == lookup.name && known.info().is_some() => {
                            known.reopen();
                        }
                        _ => {
                            *slot = Some(GiftValueLookup {
                                stage: GiftValueStage::Failed(qiro::lang::tr_with(
                                    qiro::lang::keys::Q_GIFT_VALUE_COULDNT_LOAD,
                                    &[("reason", tr(keys::Q_CORE_NOT_CONNECTED))],
                                )),
                                ..lookup
                            })
                        }
                    }
                }
            }
        }
        self.open_box(crate::ui::shell::DialogKind::GiftValue);
        cx.notify();
    }

    /// A "learn more" asked from a box that is gone (the gift box closed or
    /// another gift was picked, the resale buy box left) must not open the
    /// value box over whatever is on screen when its answer lands, and its
    /// error does not wait under a row nobody sees. The host must show this
    /// very gift: another gift's box does not keep it. A value that is already
    /// known stays for the next "learn more".
    pub(super) fn drop_orphaned_gift_value(&mut self) {
        let Some(session) = self.session() else {
            return;
        };
        let hub = &session.payments.hub;
        let name = hub.gift_value.as_ref().map(|lookup| lookup.name.as_str());
        let named =
            |gift: Option<&Collectible>| gift.is_some_and(|g| Some(g.name.as_str()) == name);
        let host_shown = named(
            hub.selected_gift()
                .and_then(|g| g.gift.collectible.as_deref()),
        ) || named(
            self.shown_profile_gift()
                .and_then(|g| g.gift.collectible.as_deref()),
        ) || (self.gift_market.top()
            == Some(&super::gift_market_state::MarketBox::Buy)
            && named(
                session
                    .payments
                    .gift_market
                    .buy
                    .as_ref()
                    .map(|buy| &buy.listing.gift),
            ));
        let pending = hub
            .gift_value
            .as_ref()
            .is_some_and(GiftValueLookup::is_pending);
        if host_shown || !pending {
            return;
        }
        if let Some(slot) = self.gift_value_mut() {
            *slot = None;
        }
    }

    /// Closes the box; the value stays known for the next "learn more".
    pub(super) fn close_gift_value(&mut self, cx: &mut Context<Self>) {
        if let Some(Some(lookup)) = self.gift_value_mut() {
            lookup.close();
        }
        cx.notify();
    }

    /// "{count} for sale on Telegram": the resale list of the gift, in
    /// place of this box (tdesktop `ShowStarGiftResale`).
    fn gift_value_open_resale(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = self
            .session()
            .and_then(|s| s.payments.hub.gift_value.as_ref())
            .map(|lookup| (lookup.regular_gift_id, lookup.title.clone()));
        self.close_gift_value(cx);
        self.close_kit_dialog_if_done(DialogKind::GiftValue, window, cx);
        if let Some((gift_id, title)) = target {
            self.open_gift_resale(gift_id, &title, cx);
        }
    }

    /// "{count} for sale on Fragment": Fragment's listings in the browser,
    /// https only and through the link policy.
    fn gift_value_open_fragment(&mut self, cx: &mut Context<Self>) {
        let Some(url) = self
            .session()
            .and_then(|s| s.payments.hub.gift_value.as_ref())
            .and_then(|lookup| lookup.info())
            .and_then(|info| fragment_link(info).map(str::to_string))
        else {
            return;
        };
        let link = LinkTarget::Url {
            url: url.clone(),
            label: None,
        };
        match open_decision(&link) {
            OpenDecision::Open => self.open_link(&url, cx),
            // A look-alike address asks first, in the same "Open this
            // link?" box a message link uses; its Open button opens it.
            OpenDecision::Confirm {
                url,
                shown,
                suspicious,
            } => {
                self.message_ui.open_link_confirm = Some(OpenLinkConfirm {
                    url,
                    shown,
                    suspicious,
                    from_poll_option: false,
                });
                cx.notify();
            }
        }
    }

    fn build_gift_value_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::GiftValue, |this, _, cx| {
                this.close_gift_value(cx);
            });
        app.update(cx, |this, cx| {
            let roots = this.media_display_roots();
            let Some(session) = this.session() else {
                return dialog.on_close(on_close);
            };
            let Some(lookup) = session.payments.hub.gift_value.clone() else {
                return dialog.on_close(on_close);
            };
            let Some(info) = lookup.info().cloned() else {
                return dialog.on_close(on_close);
            };
            let theme = cx.theme();
            let (link_color, accent, accent_ink) =
                (theme.link, theme.primary, theme.primary_foreground);

            // tdesktop's accent pill (`uniqueGiftValuePrice`).
            let price = div()
                .id("gift-value-price")
                .debug_selector(|| "gift-value-price".to_string())
                .h(px(36.))
                .px(px(12.))
                .rounded_full()
                .bg(accent)
                .flex()
                .items_center()
                .text_size(px(20.))
                .font_semibold()
                .text_color(accent_ink)
                .child(format_value_price(info.value, &info.currency, false));
            let (about, bold) = about_text(&info, &lookup.title, &lookup.full_name);
            let about = div()
                .id("gift-value-about")
                .debug_selector(|| "gift-value-about".to_string())
                .w_full()
                .text_size(px(13.))
                .line_height(px(16.))
                .text_center()
                .child(with_bold(about, &bold));

            let rows = table_rows(&info, &lookup.title);
            let table = super::ton_wallet_details::facts(
                rows.into_iter()
                    .map(|row| (row.label.clone(), value_cell(row, cx))),
            )
            .cell_padding(px(13.), px(7.))
            .label_width(px(150.));

            let owner = cx.entity().downgrade();
            let links = availability(&info)
                .into_iter()
                .map(|link| {
                    availability_button(
                        this,
                        link,
                        lookup.sticker.as_ref(),
                        &roots,
                        owner.clone(),
                        link_color,
                        cx,
                    )
                })
                .collect::<Vec<_>>();

            let ok_app = owner.clone();
            let ok = div()
                .self_stretch()
                .mx(px(-2.))
                .debug_selector(|| "gift-value-ok".to_string())
                .child(
                    Button::new("gift-value-ok")
                        .label(tr(keys::BOX_OK))
                        .primary()
                        .w_full()
                        .h(px(42.))
                        .rounded(px(21.))
                        .on_click(move |_, window, cx| {
                            let _ = ok_app.update(cx, |this, cx| {
                                this.close_gift_value(cx);
                                this.close_kit_dialog_if_done(DialogKind::GiftValue, window, cx);
                            });
                        }),
                );
            let body = div()
                .id("gift-value-box")
                .debug_selector(|| "gift-value-box".to_string())
                .flex()
                .flex_col()
                .items_center()
                .px(px(24.))
                .pt(px(12.))
                .pb(px(22.))
                .child(this.gift_sticker(
                    ("gift-value-sticker", 0),
                    lookup.sticker.as_ref(),
                    COVER_STICKER,
                    &roots,
                    cx,
                ))
                .child(div().mt(px(17.)).child(price))
                .child(div().w_full().mt(px(7.)).child(about))
                .child(div().w_full().mt(px(16.)).child(table))
                .child(
                    div()
                        .mt(px(11.))
                        .mb(px(11.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .children(links),
                )
                .child(ok)
                .into_any_element();
            dialog
                .overlay(true)
                .centered()
                .close_button(false)
                .w(px(BOX_WIDTH))
                .p_0()
                .content(crate::ui::shell::one_shot_dialog_content(body))
                .on_close(on_close)
        })
    }
}

/// The value side of a table row: the Star sign before the initial
/// price, the change pill after the last price, the "?" with its
/// explanation after the minimum and average prices.
fn value_cell(row: ValueRow, cx: &App) -> AnyElement {
    let id = row.kind.id();
    let (ink, fill) = (cx.theme().link, cx.theme().secondary);
    div()
        .flex()
        .items_center()
        .gap(px(5.))
        .when(row.stars_icon, |cell| {
            cell.child(super::earn::star_icon(14.))
        })
        .child(div().child(row.value))
        .when_some(row.change, |cell, change| {
            cell.child(table_pill(ink, fill).child(change))
        })
        .when_some(row.tooltip, |cell, tip| {
            let tip = SharedString::from(tip);
            cell.child(
                table_pill(ink, fill)
                    .id(SharedString::from(format!("gift-value-tip-{id}")))
                    .debug_selector(move || format!("gift-value-tip-{id}"))
                    .child("?")
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx)),
            )
        })
        .into_any_element()
}

/// "{count} {emoji} for sale on {platform} {arrow}" as a link:
/// the gift's sticker for `{emoji}`, a chevron for `{arrow}`.
fn availability_button(
    app: &QiroApp,
    link: Availability,
    sticker: Option<&StickerContent>,
    roots: &[PathBuf],
    owner: WeakEntity<QiroApp>,
    color: Hsla,
    cx: &mut Context<QiroApp>,
) -> Stateful<Div> {
    let (id, platform) = match link.platform {
        Platform::Telegram => ("gift-value-on-telegram", Platform::Telegram),
        Platform::Fragment => ("gift-value-on-fragment", Platform::Fragment),
    };
    let label = link
        .text
        .replace("{emoji}", "")
        .replace("{arrow}", "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let mut content = div().flex().items_center().gap(px(4.));
    let mut rest = link.text.as_str();
    while !rest.is_empty() {
        let next = [("{emoji}", 0), ("{arrow}", 1)]
            .into_iter()
            .filter_map(|(tag, which)| rest.find(tag).map(|at| (at, tag, which)))
            .min_by_key(|(at, _, _)| *at);
        let Some((at, tag, which)) = next else {
            content = content.child(rest.trim().to_string());
            break;
        };
        let before = rest.get(..at).unwrap_or_default().trim();
        if !before.is_empty() {
            content = content.child(before.to_string());
        }
        content = if which == 0 {
            content.child(app.gift_sticker((id, 1), sticker, 18., roots, cx))
        } else {
            content.child(Icon::new(IconName::ChevronRight).with_size(px(12.)))
        };
        rest = rest.get(at.saturating_add(tag.len())..).unwrap_or_default();
    }
    content
        .id(id)
        .debug_selector(move || id.to_string())
        .h(px(25.))
        .text_size(px(14.))
        .text_color(color)
        .cursor_pointer()
        .hover(|s| s.opacity(0.85))
        .tab_index(0)
        .role(Role::Link)
        .aria_label(label)
        .on_click(move |_, window, cx| {
            let _ = owner.update(cx, |this, cx| match platform {
                Platform::Telegram => this.gift_value_open_resale(window, cx),
                Platform::Fragment => this.gift_value_open_fragment(cx),
            });
        })
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "gift_value_ui_tests.rs"]
mod tests;

crate::ui::shell::register_dialogs! {
    /// The value of an upgraded gift, above the gift box or the market box
    /// it was opened from.
    GiftValue => DialogSpec::new(
        3858,
        |app| {
            app.session().is_some_and(|s| {
                s.payments
                    .hub
                    .gift_value
                    .as_ref()
                    .is_some_and(|lookup| lookup.is_open())
            })
        },
        QiroApp::build_gift_value_dialog,
    )
    .close(|app, _, cx| app.close_gift_value(cx)),
}
