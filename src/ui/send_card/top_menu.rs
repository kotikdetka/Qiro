//! The send box's top bar as Qiro draws it: Close on the left, the
//! title in the middle, ⋮ on the right with the send choices that have no
//! control of their own (silent, later, HD, caption above, spoiler).
#![deny(clippy::indexing_slicing)]

use super::options::Quality;
use crate::ui::app::QiroApp;
use crate::ui::scheduled::ScheduleTarget;
use crate::ui::shell::DialogKind;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::composer::AttachmentKind;
use qiro::lang::{keys, tr};

/// Read before the menu is built: it is built while the app is updated.
#[derive(Clone, Copy)]
struct TopMenuState {
    silent: bool,
    scheduled: bool,
    kind: qiro::schedule::ScheduleKind,
    hd: Option<bool>,
    caption_above: Option<bool>,
    spoiler: Option<bool>,
    /// Paid media can go here, with whether a price is set.
    price: Option<bool>,
}

impl QiroApp {
    fn send_box_top_state(&self) -> TopMenuState {
        let options = self.send_options_state();
        let tray = self.pending_attachments();
        let media =
            |kind: AttachmentKind| matches!(kind, AttachmentKind::Photo | AttachmentKind::Video);
        let any_media = tray.iter().any(|attachment| media(attachment.kind));
        TopMenuState {
            silent: options.silent,
            scheduled: options.scheduled,
            kind: options.kind,
            hd: self
                .send_card_quality()
                .filter(|(current, offered)| {
                    *current != Quality::File && offered.contains(&Quality::Hd)
                })
                .map(|(current, _)| current == Quality::Hd),
            caption_above: (any_media && !self.open_chat_is_secret())
                .then(|| self.pending_send().caption_above),
            spoiler: (any_media && !self.tray_paid_price_set()).then(|| {
                tray.iter()
                    .filter(|attachment| media(attachment.kind))
                    .all(|attachment| attachment.spoiler)
            }),
            price: self
                .paid_media_available()
                .then(|| self.tray_paid_price_set()),
        }
    }

    /// Every photo and video of the tray under a spoiler, or none.
    fn set_tray_spoiler(&mut self, hidden: bool, cx: &mut Context<Self>) {
        self.update_pending_attachments(|tray| {
            for attachment in tray.iter_mut() {
                if matches!(
                    attachment.kind,
                    AttachmentKind::Photo | AttachmentKind::Video
                ) {
                    attachment.spoiler = hidden;
                }
            }
        });
        cx.notify();
    }

    /// Close, the title, ⋮.
    pub(super) fn send_box_header(
        &self,
        title: SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let state = self.send_box_top_state();
        let owner = cx.entity().downgrade();
        // mokaGram `BoxParts::MakeRoundButton`: a 36 circle on the card
        // colour, ✕ on the left and ⋮ on the right, 10 from the edges.
        let round: Hsla = cx.theme().tokens.group_box.into();
        let close = Button::new("send-box-close")
            .debug_selector(|| "send-box-close".to_string())
            .icon(IconName::X)
            .ghost()
            .rounded_full()
            .w(px(ROUND_SIZE))
            .h(px(ROUND_SIZE))
            .bg(round)
            .tooltip(tr(keys::CANCEL))
            .accessibility_label(tr(keys::CANCEL))
            .on_click(cx.listener(|this, _, window, cx| {
                this.cancel_send_box(window, cx);
                this.close_kit_dialog_if_done(DialogKind::SendBox, window, cx);
                this.focus_caption(window, cx);
            }));
        let more = Button::new("send-box-more")
            .debug_selector(|| "send-box-more".to_string())
            .icon(IconName::EllipsisVertical)
            .ghost()
            .rounded_full()
            .w(px(ROUND_SIZE))
            .h(px(ROUND_SIZE))
            .bg(round)
            .tooltip(tr(keys::Q_CHAT_MORE))
            .accessibility_label(tr(keys::Q_CHAT_MORE))
            .dropdown_menu(move |menu, _, _| {
                let silent = owner.clone();
                let later = owner.clone();
                let hd = owner.clone();
                let above = owner.clone();
                let spoiler = owner.clone();
                let price = owner.clone();
                let menu = if state.kind == qiro::schedule::ScheduleKind::Reminder {
                    menu
                } else {
                    menu.item(
                        PopupMenuItem::new(tr(keys::SEND_SILENT_MESSAGE))
                            .icon(IconName::BellOff)
                            .checked(state.silent)
                            .on_click(move |_, _, cx| {
                                let _ = silent.update(cx, |this, cx| {
                                    this.toggle_composer_silent();
                                    cx.notify();
                                });
                            }),
                    )
                };
                menu.item(
                    PopupMenuItem::new(state.kind.menu_label(state.scheduled))
                        .icon(IconName::Calendar)
                        .on_click(move |_, window, cx| {
                            let _ = later.update(cx, |this, cx| {
                                this.open_schedule_picker(ScheduleTarget::Composer, window, cx);
                            });
                        }),
                )
                .when(
                    state.hd.is_some()
                        || state.caption_above.is_some()
                        || state.spoiler.is_some()
                        || state.price.is_some(),
                    |menu| menu.separator(),
                )
                .when_some(state.hd, |menu, on| {
                    menu.item(
                        PopupMenuItem::new(tr(keys::Q_CHAT_HIGH_QUALITY))
                            .icon(IconName::Image)
                            .checked(on)
                            .on_click(move |_, _, cx| {
                                let _ = hd.update(cx, |this, cx| {
                                    this.set_send_card_quality(
                                        if on { Quality::Compressed } else { Quality::Hd },
                                        cx,
                                    );
                                });
                            }),
                    )
                })
                .when_some(state.caption_above, |menu, on| {
                    menu.item(
                        PopupMenuItem::new(tr(keys::Q_CHAT_CAPTION_ABOVE_MEDIA))
                            .icon(IconName::ArrowUp)
                            .checked(on)
                            .on_click(move |_, _, cx| {
                                let _ = above.update(cx, |this, cx| {
                                    this.update_pending_send(|send| send.caption_above = !on);
                                    cx.notify();
                                });
                            }),
                    )
                })
                .when_some(state.spoiler, |menu, on| {
                    menu.item(
                        PopupMenuItem::new(tr(keys::Q_CHAT_HIDE_WITH_SPOILER))
                            .icon(IconName::EyeOff)
                            .checked(on)
                            .on_click(move |_, _, cx| {
                                let _ =
                                    spoiler.update(cx, |this, cx| this.set_tray_spoiler(!on, cx));
                            }),
                    )
                })
                .when_some(state.price, |menu, set| {
                    menu.item(
                        PopupMenuItem::new(if set {
                            tr(keys::Q_MONEY_CHANGE_PRICE)
                        } else {
                            tr(keys::Q_OPS_MAKE_PAID)
                        })
                        .icon(IconName::Star)
                        .on_click(move |_, window, cx| {
                            let _ = price.update(cx, |this, cx| this.open_price_dialog(window, cx));
                        }),
                    )
                })
            });
        div()
            .id("send-box-header")
            // The round buttons stand 10 from the box's edges.
            .mt(px(2.))
            .mx(px(-4.))
            .flex()
            .items_center()
            .gap_2()
            .child(close)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_center()
                    .text_base()
                    .font_semibold()
                    .truncate()
                    .child(title),
            )
            .child(more)
            .into_any_element()
    }
}

/// mokaGram `BoxParts::kRoundSize`.
const ROUND_SIZE: f32 = 36.;
