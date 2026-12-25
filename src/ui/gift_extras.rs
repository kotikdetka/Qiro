//! Smaller things on received gifts: "Gifted by …" kept on a collectible and
//! its removal, paying for the upgrade of someone else's gift, "Notify
//! About New Gifts" of a channel, and dragging the collection tabs (tdesktop
//! `settings_credits_graphics.cpp`, `boxes/star_gift_box.cpp` and
//! `info_peer_gifts_widget.cpp`).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::gift_manage_ui::stars;
use super::settings_window::rows;
use super::shell::DialogKind;
use super::status_note::StatusNote;
use gpui_kit::component::button::*;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::gift_manage::OriginalDetails;
use qiro::lang::{keys, tr, tr_with};
use qiro::premium_hub::ReceivedGift;
use qiro::premium_hub::gift_value::format_value_date;
use qiro::state::Session;
use qiro::telegram::envelope::MessageSender;

/// "Gifted by Ann to Bob on 5 May 2026 with the comment …".
fn original_text(session: &Session, details: &OriginalDetails) -> String {
    let from = details.sender.map(|who| session.sender_label(who));
    let to = session.sender_label(details.receiver);
    let date = format_value_date(i64::from(details.date));
    let key = match (from.is_some(), details.text.is_empty()) {
        (true, true) => keys::GIFT_UNIQUE_INFO_SENDER,
        (true, false) => keys::GIFT_UNIQUE_INFO_SENDER_COMMENT,
        (false, true) => keys::GIFT_UNIQUE_INFO_RECIEVER,
        (false, false) => keys::GIFT_UNIQUE_INFO_RECIEVER_COMMENT,
    };
    tr_with(
        key,
        &[
            ("from", &from.unwrap_or_default()),
            ("recipient", &to),
            ("date", &date),
            ("text", &details.text),
        ],
    )
}

/// The line under a collectible's table, with a bin for its owner.
pub(super) fn original_details_card(
    session: &Session,
    gift: &ReceivedGift,
    mine: bool,
    cx: &mut Context<QiroApp>,
) -> Option<AnyElement> {
    let details = gift.manage.original.as_ref()?;
    let id = gift.id.clone();
    let busy = session.payments.hub.received.op.is_mutating();
    let bin = gift.drop_details_cost(mine).map(|_| {
        Button::new("gift-details-remove")
            .icon(gpui_kit::assets::IconName::Trash)
            .ghost()
            .size(px(32.))
            .rounded(px(16.))
            .flex_none()
            .disabled(busy)
            .accessibility_label(tr(keys::GIFT_UNIQUE_INFO_REMOVE_TITLE))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.ask_drop_gift_details(&id, window, cx);
            }))
    });
    Some(
        rows::card(cx)
            .debug_selector(|| "gift-original-details".to_string())
            .px(px(14.))
            .py(px(10.))
            .flex()
            .items_center()
            .gap_2()
            .text_sm()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(original_text(session, details)),
            )
            .children(bin)
            .into_any_element(),
    )
}

/// "Upgrade for ⭐" under someone else's gift.
pub(super) fn gifted_upgrade_button(
    gift: &ReceivedGift,
    owner: Option<MessageSender>,
    cx: &mut Context<QiroApp>,
) -> Option<AnyElement> {
    let owner = owner?;
    let cost = gift.gifted_upgrade_cost(false)?;
    let hash = gift.manage.prepaid_upgrade_hash.clone();
    Some(
        Button::new("gift-gifted-upgrade")
            .label(tr_with(
                keys::GIFT_UPGRADE_BUTTON,
                &[("price", &stars(cost))],
            ))
            .primary()
            .w_full()
            .h(px(42.))
            .rounded(px(21.))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.ask_gifted_upgrade(owner, hash.clone(), cost, window, cx);
            }))
            .into_any_element(),
    )
}

/// "Notify About New Gifts", at the bottom of a channel's gifts.
pub(super) fn gift_notifications_row(
    session: &Session,
    cx: &mut Context<QiroApp>,
) -> Option<AnyElement> {
    session.gift_notifications_chat()?;
    Some(
        div()
            .flex()
            .justify_center()
            .pt_3()
            .child(
                Checkbox::new("gift-notifications")
                    .label(tr(keys::PEER_GIFTS_NOTIFY))
                    .checked(session.payments.hub.received.notifications)
                    .on_click(cx.listener(|this, on: &bool, _, cx| {
                        let on = *on;
                        if this.quick_edit(|driver| driver.set_gift_notifications(on), cx) && on {
                            this.set_note(StatusNote::info(tr(keys::PEER_GIFTS_NOTIFY_ENABLED)));
                        }
                    })),
            )
            .into_any_element(),
    )
}

/// A collection tab being dragged to another place.
#[derive(Debug, Clone)]
struct CollectionDrag {
    id: i32,
    name: SharedString,
}

impl Render for CollectionDrag {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        super::profile_stories::drag_chip(self.name.clone(), cx)
    }
}

/// `tab` of your own collection `id`, dragged onto another tab to take its
/// place.
pub(super) fn draggable_collection(
    id: i32,
    name: String,
    tab: Button,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let over = super::pressable::hover_fill(cx.theme());
    div()
        .id(("gift-collection-drag", id as u64))
        .rounded_full()
        .on_drag(
            CollectionDrag {
                id,
                name: name.into(),
            },
            |drag, _, _, cx| cx.new(|_| drag.clone()),
        )
        .drag_over::<CollectionDrag>(move |style, _, _, _| style.rounded_full().bg(over))
        .on_drop(cx.listener(move |this, drag: &CollectionDrag, _, cx| {
            this.drop_gift_collection(drag.id, id, cx);
        }))
        .child(tab)
        .into_any_element()
}

impl QiroApp {
    /// Who the gift in the profile's gift box belongs to: the profile it
    /// was opened from.
    pub(super) fn profile_gift_owner(&self) -> Option<MessageSender> {
        let session = self.session()?;
        let chat = session.media.shared_media.chat_id()?;
        let owner = match session.private_chat_user_id(chat) {
            Some(user_id) => MessageSender::User { user_id },
            None => MessageSender::Chat { chat_id: chat.0 },
        };
        let mine = matches!(owner, MessageSender::User { user_id }
            if session.my_user_id == Some(user_id));
        (!mine).then_some(owner)
    }

    fn drop_gift_collection(&mut self, moved: i32, over: i32, cx: &mut Context<Self>) {
        let ids: Vec<i32> = self
            .session()
            .map(|session| {
                let collections = session.payments.gifts_manage.collections();
                collections.iter().map(|c| c.id).collect()
            })
            .unwrap_or_default();
        let Some(order) = super::profile_stories::moved_to(&ids, moved, over) else {
            return;
        };
        self.quick_edit(|driver| driver.reorder_gift_collections(&order), cx);
    }

    fn ask_drop_gift_details(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((cost, text)) = self.session().and_then(|session| {
            let gift = session
                .payments
                .hub
                .received
                .rows
                .iter()
                .find(|gift| gift.id == id)?;
            let details = gift.manage.original.as_ref()?;
            Some((
                gift.drop_details_cost(true)?,
                original_text(session, details),
            ))
        }) else {
            return;
        };
        let app = self.scoped_app(cx);
        let id = id.to_string();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (app, id, text) = (app.clone(), id.clone(), text.clone());
            alert
                .title(tr(keys::GIFT_UNIQUE_INFO_REMOVE_TITLE))
                .description(tr(keys::GIFT_UNIQUE_INFO_REMOVE_TEXT))
                .content(move |content, _, cx| {
                    content.child(
                        rows::card(cx)
                            .px(px(14.))
                            .py(px(10.))
                            .text_sm()
                            .child(text.clone()),
                    )
                })
                .ok_text(tr_with(
                    keys::GIFT_UNIQUE_INFO_REMOVE_CONFIRM,
                    &[("cost", &stars(cost))],
                ))
                .cancel_text(tr(keys::CANCEL))
                .show_cancel(true)
                .on_ok(move |_, _, cx| {
                    let _ = app.update(cx, |this, cx| {
                        let sent = this.live.as_mut().is_some_and(|live| {
                            live.driver.drop_gift_original_details(&id).is_ok()
                        });
                        if !sent {
                            this.note_gift_refused(tr(keys::Q_MONEY_COULD_NOT_UPDATE_THE_GIFT));
                        }
                        cx.notify();
                    });
                    true
                })
        });
    }

    /// "Make Unique": what the payment does for the gift's owner, and its
    /// price on the button. The gift's own box closes once it went out.
    fn ask_gifted_upgrade(
        &mut self,
        owner: MessageSender,
        hash: String,
        cost: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(name) = self.session().map(|session| session.sender_label(owner)) else {
            return;
        };
        let about = match owner {
            MessageSender::User { .. } => keys::GIFT_UPGRADE_PREVIEW_ABOUT,
            MessageSender::Chat { .. } => keys::GIFT_UPGRADE_PREVIEW_ABOUT_CHANNEL,
        };
        let about = tr_with(about, &[("name", &name)]);
        let app = self.scoped_app(cx);
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (app, hash) = (app.clone(), hash.clone());
            alert
                .title(tr(keys::GIFT_UPGRADE_PREVIEW_TITLE))
                .description(about.clone())
                .ok_text(tr_with(
                    keys::GIFT_UPGRADE_BUTTON,
                    &[("price", &stars(cost))],
                ))
                .cancel_text(tr(keys::CANCEL))
                .show_cancel(true)
                .on_ok(move |_, window, cx| {
                    let _ = app.update(cx, |this, cx| {
                        let sent = this.live.as_mut().is_some_and(|live| {
                            live.driver.buy_gift_upgrade(owner, &hash, cost).is_ok()
                        });
                        if sent {
                            this.close_profile_gift(cx);
                            this.close_kit_dialog_if_done(DialogKind::ProfileGift, window, cx);
                        } else {
                            this.note_gift_refused(tr(keys::Q_MONEY_COULD_NOT_UPDATE_THE_GIFT));
                        }
                        cx.notify();
                    });
                    true
                })
        });
    }
}
