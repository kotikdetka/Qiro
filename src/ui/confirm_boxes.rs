//! Stop Poll and Close Secret Chat confirmations as boxes
//! over the window, the way tdesktop asks (`Ui::MakeConfirmBox`). They used to be red banners squeezed in above
//! the composer. Enter confirms and Escape cancels, as in tdesktop.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::shell::{DialogKind, QiroShell};
use gpui_base::Disableable;
use gpui_kit::component::StyledExt as _;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::*;
use qiro::lang::{keys, tr};

/// Qiro's confirm box (DESIGN.md «Окно подтверждения», measured on mokaGram's
/// "Delete chat" box): 320 wide, a 48 avatar 12 before a 16 semibold title.
pub(crate) const CONFIRM_WIDTH: Pixels = px(320.);
pub(super) const CONFIRM_AVATAR: f32 = 48.;

/// The avatar beside the question's heading.
pub(super) fn confirm_head(avatar: Option<AnyElement>, title: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .children(avatar)
        .child(
            crate::ui::shell::dialog_heading(title)
                .min_w_0()
                .text_size(px(16.))
                .font_semibold()
                .line_height(px(22.)),
        )
}

/// What a confirm box holds: the heading, then `text`. More rows (a
/// checkbox, an error) go in as further children.
pub(super) fn confirm_body(
    avatar: Option<AnyElement>,
    title: Option<SharedString>,
    text: impl Into<SharedString>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .text_size(px(14.))
        .line_height(px(22.))
        .children(title.map(|title| confirm_head(avatar, title)))
        .child(div().whitespace_normal().child(text.into()))
}

/// A confirm box's button: a pill 34 high, semibold 14, its text accent, or
/// red for an answer that cannot be undone.
pub(super) fn box_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    danger: bool,
) -> Button {
    Button::new(id)
        .label(label)
        .ghost()
        .h(px(34.))
        .px(px(14.))
        .rounded_full()
        .font_semibold()
        .text_size(px(14.))
        .text_color(if danger {
            crate::ui::chat_theme::danger()
        } else {
            crate::ui::chat_theme::accent()
        })
}

/// The confirm box itself: 320 wide, centred, no ✕ and no window title.
pub(super) fn confirm_look(
    dialog: Dialog,
    body: impl IntoElement,
    footer: impl IntoElement,
) -> Dialog {
    dialog
        .overlay(true)
        .w(CONFIRM_WIDTH)
        .centered()
        .close_button(false)
        .content(crate::ui::shell::one_shot_dialog_content(
            body.into_any_element(),
        ))
        .footer(footer)
}

pub(super) type Step = fn(&mut QiroApp, &mut Context<QiroApp>);

/// What a confirm box asks: its title, the line under it and the button.
pub(super) struct Ask {
    pub(super) title: SharedString,
    pub(super) text: SharedString,
    pub(super) confirm: SharedString,
}

/// The shared shape: title, text, Cancel and a red confirm button; Enter
/// confirms, Escape cancels. The open flag clears in
/// `confirm` or `cancel`, and the shell closes the box from it.
pub(super) fn confirm_box(
    app: &Entity<QiroApp>,
    shell: &Entity<QiroShell>,
    dialog: Dialog,
    kind: DialogKind,
    ask: Ask,
    steps: (Step, Step),
    cx: &mut App,
) -> Dialog {
    confirm_box_sending(app, shell, dialog, kind, ask, steps, false, cx)
}

/// [`confirm_box`] with the confirmed request out: the red button shows
/// its spinner and waits for the answer; Cancel stays live.
#[allow(clippy::too_many_arguments)]
pub(super) fn confirm_box_sending(
    app: &Entity<QiroApp>,
    shell: &Entity<QiroShell>,
    dialog: Dialog,
    kind: DialogKind,
    ask: Ask,
    (cancel, confirm): (Step, Step),
    sending: bool,
    cx: &mut App,
) -> Dialog {
    let on_close = QiroShell::on_close_kind(app, shell, kind, move |this, _, cx| cancel(this, cx));
    let footer = app.update(cx, |_, cx| {
        div()
            .flex()
            .justify_end()
            .gap_2()
            .flex_wrap_reverse()
            .child(
                crate::ui::confirm_boxes::box_button("confirm-box-cancel", tr(keys::CANCEL), false)
                    .on_click(cx.listener(move |this, _, _, cx| cancel(this, cx))),
            )
            .child(
                crate::ui::confirm_boxes::box_button("confirm-box-ok", ask.confirm, true)
                    .loading(sending)
                    .disabled(sending)
                    .on_click(cx.listener(move |this, _, _, cx| confirm(this, cx))),
            )
    });
    let ok_app = app.clone();
    let body = confirm_body(None, Some(ask.title), ask.text);
    confirm_look(dialog, body, footer)
        // Enter confirms; returning false leaves the closing to the shell,
        // so `on_close` (which cancels) never runs after a confirm.
        .on_ok(move |_, _, cx| {
            ok_app.update(cx, confirm);
            false
        })
        .on_close(on_close)
}

impl QiroApp {
    /// TGX `StopPollWarn` / `StopQuizWarn`: nobody can vote afterwards.
    fn build_stop_poll_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let is_quiz = app
            .read(cx)
            .chat_ui
            .pending_stop_poll
            .is_some_and(|(_, _, is_quiz)| is_quiz);
        let ask = if is_quiz {
            Ask {
                title: tr(keys::Q_MEDIA_STOP_THIS_QUIZ).into(),
                text: tr(keys::Q_MEDIA_IF_YOU_STOP_THIS_QUIZ).into(),
                confirm: tr(keys::Q_MEDIA_STOP_QUIZ).into(),
            }
        } else {
            Ask {
                title: tr(keys::Q_MEDIA_STOP_THIS_POLL).into(),
                text: tr(keys::POLLS_STOP_WARNING).into(),
                confirm: tr(keys::POLLS_STOP).into(),
            }
        };
        confirm_box(
            app,
            shell,
            dialog,
            DialogKind::StopPollConfirm,
            ask,
            (Self::cancel_stop_poll, Self::confirm_stop_poll),
            cx,
        )
    }

    /// TGX `DeleteSecretChat{Pending,Closed,}Confirm`, keyed on the secret
    /// chat's state.
    fn build_close_secret_chat_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let (title, text, confirm) = app.read(cx).secret_close_copy();
        let ask = Ask {
            title: title.into(),
            text: text.into(),
            confirm: confirm.into(),
        };
        confirm_box(
            app,
            shell,
            dialog,
            DialogKind::CloseSecretChat,
            ask,
            (
                Self::cancel_close_secret_chat,
                Self::confirm_close_secret_chat,
            ),
            cx,
        )
    }
}

crate::ui::shell::register_dialogs! {
    StopPollConfirm => DialogSpec::new(
        2944,
        |app| app.chat_ui.pending_stop_poll.is_some(),
        QiroApp::build_stop_poll_dialog,
    )
    .per_window()
    .close(|app, _, cx| app.cancel_stop_poll(cx)),
    CloseSecretChat => DialogSpec::new(
        2945,
        |app| app.chat_list.pending_close_secret_chat.is_some(),
        QiroApp::build_close_secret_chat_dialog,
    )
    .close(|app, _, cx| app.cancel_close_secret_chat(cx)),
}
