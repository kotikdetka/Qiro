//! "Log out?" from the end of the Account page (tdesktop
//! `lng_sure_logout`), naming the account and what is lost on this device.
#![deny(clippy::indexing_slicing)]

use super::QiroApp;
use crate::ui::confirm_boxes::{CONFIRM_AVATAR, box_button, confirm_body, confirm_look};
use crate::ui::{DialogKind, QiroShell};
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::lang::{keys, tr};

impl QiroApp {
    fn build_log_out_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close = QiroShell::on_close_kind(app, shell, DialogKind::LogOut, |this, _, cx| {
            this.settings
                .set_box(crate::ui::settings_state::SettingsBox::LogOut, false);
            cx.notify();
        });
        app.update(cx, |this, cx| {
            let me = this.session().and_then(|s| s.user(s.my_user_id?));
            let head = me.map(|me| (me.id, me.display_name()));
            let body = match head {
                Some((id, name)) => confirm_body(
                    Some(this.user_avatar(id, &name, CONFIRM_AVATAR)),
                    Some(name.into()),
                    tr(keys::SURE_LOGOUT),
                ),
                None => confirm_body(None, None, tr(keys::SURE_LOGOUT)),
            }
            .child(
                div()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(keys::Q_SETTINGS_LOG_OUT_WARNING)),
            );
            let footer = div()
                .flex()
                .justify_end()
                .gap_2()
                .flex_wrap_reverse()
                .child(
                    box_button("log-out-cancel", tr(keys::CANCEL), false).on_click(cx.listener(
                        |this, _, window, cx| {
                            this.settings
                                .set_box(crate::ui::settings_state::SettingsBox::LogOut, false);
                            this.close_kit_dialog_if_done(DialogKind::LogOut, window, cx);
                            cx.notify();
                        },
                    )),
                )
                .child(
                    box_button("log-out-confirm", tr(keys::SETTINGS_LOGOUT), true).on_click(
                        cx.listener(|this, _, window, cx| {
                            // The box closes only when the request went out.
                            if this.submit_logout(cx) {
                                this.settings
                                    .set_box(crate::ui::settings_state::SettingsBox::LogOut, false);
                            }
                            this.close_kit_dialog_if_done(DialogKind::LogOut, window, cx);
                        }),
                    ),
                );
            confirm_look(dialog, body, footer).on_close(on_close)
        })
    }
}

crate::ui::shell::register_dialogs! {
    /// Log out confirmation from the settings window.
    LogOut => DialogSpec::new(
        7310,
        |app| app.settings.open() && app.settings.box_open(crate::ui::settings_state::SettingsBox::LogOut),
        QiroApp::build_log_out_dialog,
    )
    .close(|app, _, cx| { app.settings.set_box(crate::ui::settings_state::SettingsBox::LogOut, false); cx.notify(); }),
}
