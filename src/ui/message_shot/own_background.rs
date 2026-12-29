//! «Свой фон»: the two colours of the user's own background, over the
//! screenshot box. A colour counts as soon as it is whole.
#![deny(clippy::indexing_slicing)]

use super::super::QiroApp;
use crate::ui::shell::{DialogKind, QiroShell, dialog_title, one_shot_dialog_content};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::message_shot::parse_color;

pub(super) struct OwnBackground {
    fields: [Entity<InputState>; 2],
    _changes: [Subscription; 2],
}

impl QiroApp {
    pub(super) fn open_own_background(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let own = self.chat_prefs.message_shot.own;
        let [first, second] = own.map(|color| format!("#{color:06x}"));
        let mut field = |hint, value: String| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(tr(hint))
                    .default_value(value)
            })
        };
        let fields = [
            field(keys::Q_EXTRAS_SHOT_COLOR_1, first),
            field(keys::Q_EXTRAS_SHOT_COLOR_2, second),
        ];
        let changes = fields.each_ref().map(|field| {
            cx.subscribe_in(field, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.in_window_of(window, cx, |this, _, cx| this.take_own_background(cx));
                }
            })
        });
        if let Some(open) = self.message_ui.message_shot.as_mut() {
            open.own = Some(OwnBackground {
                fields,
                _changes: changes,
            });
        }
        cx.notify();
    }

    fn take_own_background(&mut self, cx: &mut Context<Self>) {
        let Some(own) = self
            .message_ui
            .message_shot
            .as_ref()
            .and_then(|open| open.own.as_ref())
        else {
            return;
        };
        let [first, second] = own
            .fields
            .each_ref()
            .map(|field| parse_color(field.read(cx).value().as_ref()));
        self.set_message_shot_look(cx, |look| {
            let [a, b] = look.own;
            look.own = [first.unwrap_or(a), second.unwrap_or(b)];
        });
    }

    fn close_own_background(&mut self, cx: &mut Context<Self>) {
        if let Some(open) = self.message_ui.message_shot.as_mut() {
            open.own = None;
        }
        cx.notify();
    }

    fn build_own_background_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let kind = DialogKind::ShotBackground;
        let on_close = QiroShell::on_close_kind(app, shell, kind, |this, _, cx| {
            this.close_own_background(cx);
        });
        app.update(cx, |this, cx| {
            let open = this.message_ui.message_shot.as_ref();
            let Some(own) = open.and_then(|open| open.own.as_ref()) else {
                return dialog.on_close(on_close);
            };
            let [first, second] = &own.fields;
            let body = v_flex()
                .gap_3()
                .child(Input::new(first).aria_label(tr(keys::Q_EXTRAS_SHOT_COLOR_1)))
                .child(Input::new(second).aria_label(tr(keys::Q_EXTRAS_SHOT_COLOR_2)))
                .into_any_element();
            let done = Button::new("shot-own-done")
                .label(tr(keys::ABOUT_DONE))
                .primary()
                .rounded_full()
                .on_click(cx.listener(|this, _, window, cx| {
                    this.close_own_background(cx);
                    this.close_kit_dialog_if_done(DialogKind::ShotBackground, window, cx);
                }));
            dialog
                .width(px(360.))
                .overlay(true)
                .title(dialog_title(tr(keys::Q_EXTRAS_SHOT_OWN)))
                .content(one_shot_dialog_content(body))
                .footer(h_flex().justify_end().child(done))
                .on_close(on_close)
        })
    }
}

crate::ui::shell::register_dialogs! {
    ShotBackground => DialogSpec::new(
        5475,
        |app| app.message_ui.message_shot.as_ref().is_some_and(|open| open.own.is_some()),
        QiroApp::build_own_background_dialog,
    )
    .per_window()
    .close(|app, _, cx| app.close_own_background(cx)),
}
