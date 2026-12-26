//! Methods moved out of `passcode.rs` to keep files under 1000 lines.

use super::*;
use crate::ui::settings_window::rows::{
    CARD_GAP, ROW_TEXT_X, ROW_TITLE_SIZE, action_row, card_note, choice_row, danger_row,
    field_block, group, icon_row, refusal_line, switch_row,
};
use gpui_kit::assets::IconName;
use gpui_kit::prelude::FluentBuilder as _;
use qiro::lang::{keys, tr};

impl QiroApp {
    pub(crate) fn build_passcode_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::Passcode, |this, window, cx| {
                this.close_passcode(window, cx);
            });
        app.update(cx, |this, cx| {
            let view = this.account.passcode.view();
            let body = this.passcode_body(cx);
            let main = this.passcode_main_button(cx);
            let title = match view {
                PasscodeView::Status => tr(keys::SETTINGS_PASSCODE_TITLE),
                PasscodeView::Create => tr(keys::PASSCODE_CREATE_TITLE),
                PasscodeView::Change => tr(keys::PASSCODE_CHANGE),
                PasscodeView::Remove => tr(keys::Q_PREFS_TURN_OFF_PASSCODE),
            };
            dialog
                .overlay(true)
                .title(crate::ui::shell::dialog_title(title))
                .content(crate::ui::shell::scrollable_dialog_content({
                    let body = Rc::new(Cell::new(Some(body.into_any_element())));
                    move |content, _, _| {
                        let body = body.take().unwrap_or_else(|| div().into_any_element());
                        content.child(body)
                    }
                }))
                .when_some(main, |dialog, main| dialog.footer(div().flex().child(main)))
                .when(view != PasscodeView::Status, |dialog| {
                    dialog.on_back(cx.listener(|this, _, window, cx| {
                        this.goto_passcode_view(PasscodeView::Status, window, cx)
                    }))
                })
                .on_close(on_close)
        })
    }

    fn passcode_field(
        &self,
        label: &'static str,
        input: &Entity<InputState>,
        cx: &App,
    ) -> impl IntoElement + use<> {
        field_block(
            label,
            Input::new(input)
                .aria_label(label)
                .content_type(InputContentType::Password)
                .h(px(40.)),
            cx,
        )
    }

    fn passcode_body(&mut self, cx: &mut Context<Self>) -> Div {
        let ui = &self.account.passcode;
        let view = ui.view();
        let error = ui.error().map(str::to_string).map(|error| {
            div()
                .id("passcode-error")
                .role(Role::Status)
                .child(refusal_line(error))
        });
        let body = div().flex().flex_col().gap(px(CARD_GAP)).w_full();
        let body = match view {
            // The refused setting is on this page: its line goes on top.
            PasscodeView::Status => {
                let body = body.children(error);
                return if ui.enabled {
                    self.passcode_enabled_cards(body, cx)
                } else {
                    body.child(card_note(tr(keys::Q_PREFS_WHEN_A_LOCAL_PASSCODE_IS), cx))
                        .child(card_note(tr(keys::Q_PREFS_NOTE_IF_YOU_FORGET_YOUR), cx))
                };
            }
            PasscodeView::Create => body
                .child(self.passcode_field(tr(keys::Q_PREFS_PASSCODE), &ui.new, cx))
                .child(self.passcode_field(tr(keys::Q_PREFS_CONFIRM_PASSCODE), &ui.confirm, cx))
                .child(card_note(
                    tr(keys::Q_PREFS_THE_PASSCODE_PROTECTS_YOUR_SAVED),
                    cx,
                )),
            PasscodeView::Change => body
                .child(self.passcode_field(tr(keys::Q_PREFS_CURRENT_PASSCODE), &ui.old, cx))
                .child(self.passcode_field(tr(keys::Q_PREFS_NEW_PASSCODE), &ui.new, cx))
                .child(self.passcode_field(
                    tr(keys::Q_PREFS_CONFIRM_NEW_PASSCODE),
                    &ui.confirm,
                    cx,
                )),
            PasscodeView::Remove => body
                .child(self.passcode_field(tr(keys::Q_PREFS_CURRENT_PASSCODE), &ui.old, cx))
                .child(card_note(
                    tr(keys::Q_PREFS_QIRO_WILL_OPEN_WITHOUT_ASKING),
                    cx,
                )),
        };
        body.children(error)
    }

    /// The wide button at the bottom: none while the passcode is on and the
    /// box shows its settings.
    fn passcode_main_button(&self, cx: &mut Context<Self>) -> Option<Button> {
        let ui = &self.account.passcode;
        let view = ui.view();
        if view == PasscodeView::Status {
            return (!ui.enabled).then(|| {
                Button::new("passcode-turn-on")
                    .label(tr(keys::Q_PREFS_TURN_ON_PASSCODE))
                    .primary()
                    .flex_1()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.goto_passcode_view(PasscodeView::Create, window, cx)
                    }))
            });
        }
        let busy = ui.job.is_running();
        let remove = view == PasscodeView::Remove;
        let label = if busy {
            tr(keys::Q_PREFS_WORKING)
        } else if remove {
            tr(keys::Q_PREFS_TURN_OFF_PASSCODE)
        } else {
            tr(keys::PASSCODE_CHANGE_BUTTON)
        };
        let submit = Button::new("passcode-submit")
            .label(label)
            .flex_1()
            .loading(busy)
            .disabled(busy)
            .on_click(cx.listener(|this, _, window, cx| this.submit_passcode_form(window, cx)));
        Some(if remove {
            submit.danger()
        } else {
            submit.primary()
        })
    }

    fn passcode_enabled_cards(&mut self, body: Div, cx: &mut Context<Self>) -> Div {
        // The settings wait for a running job (it saves the config it
        // loaded before hashing).
        let busy = self.account.passcode.job.is_running();
        let system_unlock = self.system_unlock_offered().then(|| {
            switch_row(
                "passcode-system-unlock",
                super::system_unlock::label(),
                Some(tr(keys::Q_PREFS_ENTER_YOUR_PASSCODE_ONCE_AFTER)),
                self.account.passcode.system_unlock.is_on(),
                cx.listener(|this, &on, _, cx| this.set_system_unlock(on, cx)),
                cx,
            )
        });
        let mut away = self.lock_inactive_rows(busy, cx);
        away.extend(system_unlock);
        body.child(group(
            None,
            [
                icon_row(
                    "passcode-change",
                    IconName::KeyRound,
                    tr(keys::PASSCODE_CHANGE),
                    IconName::ChevronRight,
                    cx.listener(|this, _, window, cx| {
                        this.goto_passcode_view(PasscodeView::Change, window, cx)
                    }),
                    cx,
                ),
                action_row(
                    "passcode-lock-now",
                    IconName::Lock,
                    tr(keys::Q_PREFS_LOCK_NOW),
                    cx.listener(|this, _, window, cx| {
                        this.close_passcode(window, cx);
                        this.close_kit_dialog_if_done(DialogKind::Passcode, window, cx);
                        this.lock_by_passcode(cx);
                    }),
                    cx,
                ),
            ],
        ))
        .child(card_note(tr(keys::Q_PREFS_WHEN_A_LOCAL_PASSCODE_IS), cx))
        .child(group(None, self.autolock_rows(busy, cx)))
        .child(card_note(
            tr(keys::Q_PREFS_CUSTOM_TIME_IS_HOURS_MINUTES),
            cx,
        ))
        .child(group(None, away))
        .child(card_note(tr(keys::Q_PREFS_LOCK_INACTIVE_NOTE), cx))
        .child(group(None, self.wipe_rows(busy, cx)))
        .child(card_note(tr(keys::Q_PREFS_WIPE_AFTER_NOTE), cx))
        .child(group(
            None,
            [danger_row(
                "passcode-remove",
                IconName::Trash,
                tr(keys::Q_PREFS_TURN_OFF_PASSCODE),
                cx.listener(|this, _, window, cx| {
                    this.goto_passcode_view(PasscodeView::Remove, window, cx)
                }),
                cx,
            )],
        ))
        .child(card_note(tr(keys::Q_PREFS_NOTE_IF_YOU_FORGET_YOUR), cx))
    }

    /// The auto-lock time: the presets, and a field for any other.
    fn autolock_rows(&self, busy: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let secs = self.account.passcode.autolock_secs;
        let mut times = AUTOLOCK_PRESETS.to_vec();
        if !times.contains(&secs) {
            times.push(secs);
        }
        let options = times
            .into_iter()
            .map(|secs| (secs, passcode::autolock_label(secs).into()))
            .collect();
        let owner = cx.entity().downgrade();
        let custom = tr(keys::Q_PREFS_SET_CUSTOM_TIME);
        vec![
            choice_row(
                "passcode-autolock",
                PasscodeUi::autolock_title(),
                options,
                secs,
                busy,
                move |secs, _, cx| {
                    let _ = owner.update(cx, |this, cx| {
                        this.account.passcode.set_error(None);
                        this.set_autolock_secs(secs, cx)
                    });
                },
                cx,
            ),
            div()
                .flex()
                .items_center()
                .gap_2()
                .w_full()
                .min_h(px(44.))
                .pl(px(ROW_TEXT_X))
                .pr(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(ROW_TITLE_SIZE)
                        .child(custom),
                )
                .child(
                    div().flex_none().w(px(80.)).child(
                        Input::new(&self.account.passcode.custom_time)
                            .disabled(busy)
                            .aria_label(tr(keys::Q_PREFS_CUSTOM_AUTO_LOCK_TIME_HOURS))
                            .h(px(32.)),
                    ),
                )
                .child(
                    Button::new("autolock-custom")
                        .icon(IconName::Check)
                        .primary()
                        .rounded_full()
                        .size(px(32.))
                        .accessibility_label(custom)
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, _, cx| this.apply_custom_autolock(cx))),
                )
                .into_any_element(),
        ]
    }
}
