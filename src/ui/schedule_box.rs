//! The schedule box (Telegram Desktop `ScheduleBox` over
//! `ChooseDateTimeBox`): its own box in the middle of the window with the
//! day and the time, the repeat and, beside the title, the notification
//! bell and "Send when online".
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::confirm_boxes::box_button;
use super::date_time_row::DateTimeRow;
use super::shell::{DialogKind, QiroShell, dialog_heading, one_shot_dialog_content};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::composer::ComposerScheduling;
use qiro::lang::{keys, tr};

impl QiroApp {
    /// The box's title with the bell and the menu at its right.
    fn schedule_box_title(&self, cx: &mut Context<Self>) -> AnyElement {
        let round = |id: &'static str, icon: IconName, name: &'static str| {
            Button::new(id)
                .icon(icon)
                .ghost()
                .size(px(36.))
                .rounded_full()
                .accessibility_label(name)
        };
        let target = self.chat_ui.schedule_picker.as_ref().map(|p| p.target);
        let bell = target.filter(|target| target.is_composer()).map(|_| {
            let (icon, tip) = if self.composer_effective_silent() {
                (IconName::BellOff, tr(keys::SCHEDULE_NOTIFY_OFF))
            } else {
                (IconName::Bell, tr(keys::SCHEDULE_NOTIFY_ON))
            };
            round("schedule-silent", icon, tip)
                .tooltip(tip)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.toggle_composer_silent();
                    cx.notify();
                }))
        });
        let online = target
            .filter(|_| self.can_send_when_online())
            .map(|target| {
                let owner = cx.entity().downgrade();
                round(
                    "schedule-more",
                    IconName::EllipsisVertical,
                    tr(keys::SCHEDULED_SEND_UNTIL_ONLINE),
                )
                .dropdown_menu(move |menu, _, _| {
                    let owner = owner.clone();
                    menu.item(
                        PopupMenuItem::new(tr(keys::SCHEDULED_SEND_UNTIL_ONLINE)).on_click(
                            move |_, window, cx| {
                                let _ = owner.update(cx, |this, cx| {
                                    this.apply_schedule(
                                        target,
                                        ComposerScheduling::SendWhenOnline,
                                        window,
                                        cx,
                                    );
                                    this.close_kit_dialog_if_done(DialogKind::Schedule, window, cx);
                                });
                            },
                        ),
                    )
                })
            });
        div()
            .w_full()
            .h(px(32.))
            .flex()
            .items_center()
            .text_size(px(16.))
            .font_semibold()
            .child(dialog_heading(self.schedule_kind().picker_title()).flex_1())
            .children(bell)
            .children(online)
            .into_any_element()
    }

    fn schedule_box_body(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let picker = self.chat_ui.schedule_picker.as_ref()?;
        Some(
            div()
                .id("schedule-box")
                .debug_selector(|| "schedule-box".into())
                .pt(px(12.))
                .pb(px(10.))
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(
                    DateTimeRow::new(&picker.date)
                        .invalid(picker.error.is_some())
                        .focused(),
                )
                .when_some(picker.error, |this, error| {
                    this.child(
                        div()
                            .id("schedule-error")
                            .text_center()
                            .text_size(px(13.))
                            .text_color(cx.theme().danger)
                            .child(error),
                    )
                })
                .children(self.schedule_repeat_row(picker.repeat, cx))
                .into_any_element(),
        )
    }

    fn build_schedule_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close = QiroShell::on_close_kind(app, shell, DialogKind::Schedule, |this, _, cx| {
            this.close_schedule_picker(cx);
        });
        let by_enter = app.downgrade();
        app.update(cx, |this, cx| {
            let Some(body) = this.schedule_box_body(cx) else {
                return dialog.on_close(on_close);
            };
            let footer = div()
                .flex()
                .justify_end()
                .gap_2()
                .child(
                    box_button("schedule-cancel", tr(keys::CANCEL), false).on_click(cx.listener(
                        |this, _, window, cx| {
                            this.close_schedule_picker(cx);
                            this.close_kit_dialog_if_done(DialogKind::Schedule, window, cx);
                        },
                    )),
                )
                .child(
                    box_button(
                        "schedule-confirm",
                        this.schedule_kind().submit_label(),
                        false,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.confirm_schedule_picker(window, cx);
                        this.close_kit_dialog_if_done(DialogKind::Schedule, window, cx);
                    })),
                );
            dialog
                .overlay(true)
                .w(px(super::forward_box::BOX_WIDTH))
                .px(px(24.))
                .pt(px(8.))
                .pb(px(14.))
                .centered()
                .close_button(false)
                .title(this.schedule_box_title(cx))
                .content(one_shot_dialog_content(body))
                .footer(footer)
                .on_ok(move |_, window, cx| {
                    let _ = by_enter.update(cx, |this, cx| {
                        this.confirm_schedule_picker(window, cx);
                        this.close_kit_dialog_if_done(DialogKind::Schedule, window, cx);
                    });
                    // The box closes once its time is taken.
                    false
                })
                .on_close(on_close)
        })
    }
}

crate::ui::shell::register_dialogs! {
    /// The schedule box (tdesktop `ScheduleBox`), over the box that opened it.
    Schedule => DialogSpec::new(
        2925,
        |app| app.chat_ui.schedule_picker.is_some(),
        QiroApp::build_schedule_dialog,
    )
    .per_window()
    .close(|app, _, cx| app.close_schedule_picker(cx)),
}
