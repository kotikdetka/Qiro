//! The box over a collectible username or phone number (tdesktop
//! `ui/boxes/collectible_info_box.cpp`): who owns it, when it was bought on
//! Fragment and for how much, "Learn More" to Fragment and a copy button.
//!
//! A tap on the username or phone row of a profile asks TDLib
//! `getCollectibleItemInfo`; the box opens when the answer arrives. A
//! username that turns out not to be a collectible one is copied as a link
//! instead (tdesktop `ShowCollectibleUsername`).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::chat_row::chat_avatar;
use super::group_panels::format_phone;
use super::lottie_once::LottieOnce;
use super::shell::{DialogKind, QiroShell};
use super::status_note::StatusNote;
use crate::ui::os_open::open_link_in;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::collectible_info::{
    CollectibleInfo, CollectibleKind, CollectibleLookup, LookupSpec, copy_label, crypto_text,
    fiat_text, format_entity, info_words, title, word_range,
};
use qiro::ids::ChatId;
use qiro::lang::{keys, tr};
use qiro::local_time::{civil_local, now_unix, sentence_stamp};
use std::cell::Cell;
use std::rc::Rc;

/// The error text `COLLECTIBLE_NOT_FOUND` leaves in a failed lookup.
const NOT_FOUND: &str = "COLLECTIBLE_NOT_FOUND";

/// The box and its parts (mokaGram `collectible_info_box.cpp`,
/// `collectibleInfo*` in `boxes.style`).
const BOX_WIDTH: f32 = 364.;
const ICON_CIRCLE: f32 = 72.;
const ICON_SIZE: f32 = 64.;
const PILL_HEIGHT: f32 = 32.;
const BUTTON_HEIGHT: f32 = 36.;
const BUTTON_RADIUS: f32 = 6.;

const USERNAME_ANIMATION: &[u8] =
    include_bytes!("../../assets/animations/collectible_username.tgs");
const PHONE_ANIMATION: &[u8] = include_bytes!("../../assets/animations/collectible_phone.tgs");

/// The entity as the box writes it: "@name" or "+888 0123 4567".
fn shown_entity(lookup: &CollectibleLookup) -> String {
    match lookup.kind {
        CollectibleKind::Username => format_entity(lookup.kind, &lookup.entity),
        CollectibleKind::Phone => format_phone(&lookup.entity),
    }
}

/// The accent circle with the "@" or the handset playing once in it.
fn animated_icon(kind: CollectibleKind, cx: &App) -> Div {
    let (id, file, shift) = match kind {
        CollectibleKind::Username => ("collectible-username-icon", USERNAME_ANIMATION, 0.),
        CollectibleKind::Phone => ("collectible-phone-icon", PHONE_ANIMATION, 2.),
    };
    div()
        .size(px(ICON_CIRCLE))
        .rounded_full()
        .bg(cx.theme().primary)
        .flex()
        .items_center()
        .justify_center()
        .child(div().relative().top(px(shift)).child(LottieOnce {
            id,
            file,
            size: px(ICON_SIZE),
            color: gpui_kit::white(),
        }))
}

/// "This username was bought on **Fragment** on {date} for {price}", word
/// by word, so that the gem and the amounts stand in the line.
fn info_line(kind: CollectibleKind, info: &CollectibleInfo, cx: &App) -> Div {
    let date = sentence_stamp(&civil_local(info.purchase_date), &civil_local(now_unix()));
    let words = info_words(kind, &date).into_iter().map(|word| {
        if word.starts_with("{price}") {
            let mut price = div().flex().items_center().gap(px(2.));
            if info.crypto_currency == "TON" {
                price = price.child(
                    Icon::empty()
                        .path("icons/ton-gem.svg")
                        .size(px(16.))
                        .text_color(cx.theme().foreground),
                );
            }
            return price
                .child(div().font_semibold().child(crypto_text(info)))
                .child(div().pl(px(2.)).child(format!("({})", fiat_text(info))));
        }
        match word
            .strip_prefix("**")
            .and_then(|word| word.strip_suffix("**"))
        {
            Some(bold) => div().font_semibold().child(bold.to_string()),
            None => div().child(word),
        }
    });
    div()
        .flex()
        .flex_wrap()
        .justify_center()
        .gap_x(px(4.))
        .text_size(px(13.))
        .line_height(px(18.))
        .children(words)
}

impl QiroApp {
    /// Ask for a tapped collectible item; the box opens with the answer.
    pub(in crate::ui) fn open_collectible_info(
        &mut self,
        entity: &str,
        owner_name: &str,
        owner_chat: Option<ChatId>,
        copy_text: String,
        cx: &mut Context<Self>,
    ) {
        let lookup = LookupSpec::new(entity, owner_name, owner_chat, copy_text);
        if let Some(live) = self.live.as_mut()
            && live.driver.request_collectible_info(lookup).is_err()
        {
            self.set_note(StatusNote::error(tr(
                keys::Q_MONEY_COULD_NOT_LOAD_THE_COLLECTIBLE,
            )));
            cx.notify();
            return;
        }
        self.open_box(crate::ui::shell::DialogKind::CollectibleInfo);
        cx.notify();
    }

    /// A lookup that failed: a username that is not a collectible one is
    /// copied as a link; any other failure says so in a status note, so the
    /// tap is not silently dead.
    pub(super) fn pump_collectible_info(&mut self, cx: &mut Context<Self>) {
        let failed = self
            .session()
            .and_then(|s| s.payments.hub.collectible.as_ref())
            .is_some_and(|lookup| lookup.failure().is_some());
        if !failed {
            return;
        }
        let Some(live) = self.live.as_mut() else {
            return;
        };
        let Some(lookup) = live.driver.session.payments.hub.collectible.take() else {
            return;
        };
        if lookup.kind == CollectibleKind::Username
            && lookup.failure() == Some(NOT_FOUND)
            && !lookup.copy_text.is_empty()
        {
            self.copy_profile_text(&lookup.copy_text, tr(keys::STICKERS_COPIED), cx);
        } else {
            self.set_note(StatusNote::error(tr(
                keys::Q_MONEY_COULD_NOT_LOAD_THE_COLLECTIBLE,
            )));
        }
        cx.notify();
    }

    pub(super) fn close_collectible_info(&mut self, cx: &mut Context<Self>) {
        if let Some(hub) = self.session_hub_mut() {
            hub.collectible = None;
        }
        cx.notify();
    }

    fn session_hub_mut(&mut self) -> Option<&mut qiro::premium_hub::PremiumHub> {
        if let Some(live) = self.live.as_mut() {
            Some(&mut live.driver.session.payments.hub)
        } else {
            self.demo_session.as_mut().map(|s| &mut s.payments.hub)
        }
    }

    /// The copy button and the header: tdesktop's `copyCallback`.
    fn copy_collectible(&mut self, lookup: &CollectibleLookup, link: bool, cx: &mut Context<Self>) {
        let formatted = shown_entity(lookup);
        let text = if lookup.copy_text.is_empty() || !link {
            formatted
        } else {
            lookup.copy_text.clone()
        };
        let toast = match (lookup.kind, link) {
            (CollectibleKind::Phone, _) => tr(keys::COLLECTIBLE_PHONE_COPIED),
            (CollectibleKind::Username, true) => tr(keys::STICKERS_COPIED),
            (CollectibleKind::Username, false) => tr(keys::USERNAME_TEXT_COPIED),
        };
        self.copy_profile_text(&text, toast, cx);
    }

    pub(super) fn build_collectible_info_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::CollectibleInfo, |this, _, cx| {
                this.close_collectible_info(cx);
            });
        app.update(cx, |this, cx| {
            let Some(lookup) = this
                .session()
                .and_then(|s| s.payments.hub.collectible.clone())
            else {
                return dialog.on_close(on_close);
            };
            let Some(info) = lookup.info().cloned() else {
                return dialog.on_close(on_close);
            };
            let entity = shown_entity(&lookup);
            let photo = lookup.owner_chat.and_then(|chat| {
                let roots = this.media_display_roots();
                this.session()
                    .and_then(|s| s.chat_photo_path(chat))
                    .and_then(|path| qiro::local_path::sandboxed_display_path(path, &roots))
            });

            // The entity in the title copies itself on a click.
            let heading = title(lookup.kind, &entity);
            let range = word_range(&heading, &entity).unwrap_or_default();
            let link = HighlightStyle {
                color: Some(cx.theme().primary),
                ..Default::default()
            };
            let header_lookup = lookup.clone();
            let owner = cx.entity().downgrade();
            let header = InteractiveText::new(
                "collectible-header",
                StyledText::new(heading).with_highlights(vec![(range.clone(), link)]),
            )
            .on_click(vec![range], move |_, _, cx| {
                let lookup = header_lookup.clone();
                let _ = owner.update(cx, |this, cx| this.copy_collectible(&lookup, false, cx));
            });

            let pill = div()
                .flex()
                .items_center()
                .gap(px(6.))
                .h(px(PILL_HEIGHT))
                .pr(px(12.))
                .rounded_full()
                .bg(cx.theme().secondary)
                .child(chat_avatar(
                    &lookup.owner_name,
                    photo.as_deref(),
                    PILL_HEIGHT,
                ))
                .child(
                    div()
                        .text_size(px(13.))
                        .max_w(px(240.))
                        .truncate()
                        .child(lookup.owner_name.clone()),
                );

            let plate = |id: &'static str, label: &'static str| {
                div()
                    .id(id)
                    .w_full()
                    .h(px(BUTTON_HEIGHT))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(14.))
                    .font_semibold()
                    .cursor_pointer()
                    .role(Role::Button)
                    .aria_label(label)
                    .tab_index(0)
                    .child(label)
            };
            let learn_url = info.url.clone();
            let learn_app = app.downgrade();
            let copy_lookup = lookup.clone();
            let theme = cx.theme();
            let (hover, active) = (theme.primary_hover, theme.secondary_hover);
            let buttons = div()
                .w_full()
                .pt(px(12.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(
                    plate("collectible-learn-more", tr(keys::COLLECTIBLE_LEARN_MORE))
                        .rounded(px(BUTTON_RADIUS))
                        .bg(theme.primary)
                        .text_color(theme.primary_foreground)
                        .hover(move |s| s.bg(hover))
                        .on_click(move |_, _, cx| open_link_in(&learn_app, &learn_url, cx)),
                )
                .child(
                    plate("collectible-copy", copy_label(lookup.kind))
                        .rounded(px(BUTTON_RADIUS))
                        .bg(theme.secondary)
                        .text_color(theme.primary)
                        .hover(move |s| s.bg(active))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.copy_collectible(&copy_lookup, true, cx);
                        })),
                );
            let close = Button::new("collectible-close")
                .icon(gpui_kit::assets::IconName::Close)
                .ghost()
                .size(px(36.))
                .rounded_full()
                .accessibility_label(tr(keys::CLOSE))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.close_collectible_info(cx);
                    this.close_kit_dialog_if_done(DialogKind::CollectibleInfo, window, cx);
                }));
            let body = div()
                .id("collectible-info")
                .relative()
                .flex()
                .flex_col()
                .items_center()
                .px(px(24.))
                .pt(px(32.))
                .pb(px(24.))
                .child(animated_icon(lookup.kind, cx))
                .child(
                    div()
                        .pt(px(28.))
                        .pb(px(12.))
                        .text_size(px(16.))
                        .line_height(px(21.))
                        .font_semibold()
                        .text_center()
                        .child(header),
                )
                .child(div().pt(px(4.)).pb(px(8.)).child(pill))
                .child(div().py(px(12.)).child(info_line(lookup.kind, &info, cx)))
                .child(buttons)
                .child(div().absolute().top(px(12.)).right(px(12.)).child(close))
                .into_any_element();
            // One-shot hand-over; `Cell::take` cannot panic on re-entry.
            let body = Rc::new(Cell::new(Some(body)));
            dialog
                .overlay(true)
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
}

#[cfg(feature = "demo-capture")]
mod demo;

crate::ui::shell::register_dialogs! {
    /// A collectible username or phone number bought on Fragment.
    CollectibleInfo => DialogSpec::new(
        4025,
        |app| {
            app.session().is_some_and(|s| {
                s.payments
                    .hub
                    .collectible
                    .as_ref()
                    .is_some_and(|lookup| lookup.info().is_some())
            })
        },
        QiroApp::build_collectible_info_dialog,
    )
    .close(|app, _, cx| app.close_collectible_info(cx)),
}
