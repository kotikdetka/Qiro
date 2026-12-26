//! What a message notification reveals: tdesktop's "Name" and "Text"
//! switches (`Core::Settings::NotifyView`), shown while desktop
//! notifications are on, and Qiro's "Show photo previews" (tdesktop shows
//! the sender's picture only).

use super::*;
use crate::ui::status_note::StatusNote;
use gpui_kit::component::switch_row::SwitchRowExt as _;
use qiro::lang::{keys, tr};
use qiro::notify::NotifyView;

impl QiroApp {
    pub(in crate::ui) fn notify_view(&self) -> NotifyView {
        self.session()
            .map(|s| s.settings.notify_view)
            .unwrap_or_default()
    }

    /// Save the view to `prefs.json` and the session mirror, so the next
    /// notification already follows it.
    pub(in crate::ui) fn set_notify_view(&mut self, view: NotifyView, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            live.driver.session.settings.notify_view = view;
            live.driver.save_notify_view();
        } else if let Some(demo) = self.demo_session.as_mut() {
            demo.settings.notify_view = view;
            self.set_note(StatusNote::silent(tr(
                keys::Q_PREFS_DEMO_NOTIFICATION_PREVIEW_SETTINGS_ARE,
            )));
        }
        cx.notify();
    }

    pub(in crate::ui) fn notify_photo_previews(&self) -> bool {
        self.session()
            .is_none_or(|s| s.settings.notify_photo_previews)
    }

    /// Save "Show photo previews" to `prefs.json` and the session mirror.
    pub(in crate::ui) fn set_notify_photo_previews(&mut self, on: bool, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            live.driver.session.settings.notify_photo_previews = on;
            live.driver.save_notify_photo_previews();
        } else if let Some(demo) = self.demo_session.as_mut() {
            demo.settings.notify_photo_previews = on;
            self.set_note(StatusNote::silent(tr(
                keys::Q_PREFS_DEMO_NOTIFICATION_PREVIEW_SETTINGS_ARE,
            )));
        }
        cx.notify();
    }

    /// "Show sender name" and "Show message text". As in tdesktop, the
    /// text needs the name: turning the name off turns the text off, and
    /// turning the text on turns the name on.
    pub(in crate::ui) fn notify_view_section(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.desktop_notifications_enabled() {
            return None;
        }
        let view = self.notify_view();
        let photos = self.notify_photo_previews();
        let row = |id: &'static str, label: &'static str, checked: bool, name: bool| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .py(px(6.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(crate::ui::settings_window::rows::ROW_TITLE_SIZE)
                        .child(label),
                )
                .child(
                    Switch::new(id)
                        .checked(checked)
                        .accessibility_label(label)
                        .on_click(cx.listener(move |this, &on, _, cx| {
                            let current = this.notify_view();
                            let next = current.toggled(name, on);
                            if next != current {
                                this.set_notify_view(next, cx);
                            }
                        })),
                )
                .switch_row()
        };
        Some(
            div()
                .id("notify-view-section")
                .flex()
                .flex_col()
                .gap_1()
                .pl(px(26.))
                .pr(px(22.))
                .py_3()
                .rounded(px(22.))
                .bg(cx.theme().tokens.group_box)
                .child(self.setting_spot(
                    &["notifications.sender_name"],
                    row(
                        "notify-view-name",
                        tr(keys::Q_PREFS_SHOW_SENDER_NAME),
                        view.shows_name(),
                        true,
                    ),
                    cx,
                ))
                .child(self.setting_spot(
                    &["notifications.message_text"],
                    row(
                        "notify-view-text",
                        tr(keys::Q_PREFS_SHOW_MESSAGE_TEXT),
                        view.shows_text(),
                        false,
                    ),
                    cx,
                ))
                .child(
                    self.setting_spot(
                        // The photo is part of the message: hidden with the text.
                        &["notifications.photo_previews"],
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .py(px(6.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(crate::ui::settings_window::rows::ROW_TITLE_SIZE)
                                    .child(tr(keys::Q_PREFS_SHOW_PHOTO_PREVIEWS)),
                            )
                            .child(
                                Switch::new("notify-view-photos")
                                    .checked(photos && view.shows_text())
                                    .disabled(!view.shows_text())
                                    .accessibility_label(tr(keys::Q_PREFS_SHOW_PHOTO_PREVIEWS))
                                    .on_click(cx.listener(|this, &on, _, cx| {
                                        this.set_notify_photo_previews(on, cx);
                                    })),
                            )
                            .switch_row(),
                        cx,
                    ),
                )
                .into_any_element(),
        )
    }
}
