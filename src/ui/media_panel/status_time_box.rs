//! The "Set Status for..." box (tdesktop `PickUntilBox` over
//! `Ui::TimePickerBox`): a drum of durations with the chosen one between
//! two lines, Set Status and Cancel. The wheel, a click and the arrow keys
//! move the drum (`crate::ui::drum`).
#![deny(clippy::indexing_slicing)]

use super::*;
use crate::ui::drum::Drum;
use crate::ui::shell::{DialogKind, QiroShell};
use gpui_kit::component::dialog::Dialog;
use qiro::emoji_status_selector::{format_mute_for, picker_start_index, time_picker_values};
use std::cell::Cell;
use std::rc::Rc;

/// Rows Page Up and Page Down turn.
const PAGE_ROWS: isize = 2;

/// The box while it is open: the status it sets and the drum's row.
pub(in crate::ui) struct StatusUntil {
    id: i64,
    pub(super) index: usize,
    focus: FocusHandle,
}

impl QiroApp {
    pub(super) fn open_status_time_box(
        &mut self,
        id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.pickers.media_panel.until = Some(StatusUntil {
            id,
            index: picker_start_index(&time_picker_values(), 0),
            focus,
        });
        cx.notify();
    }

    fn close_status_time_box(&mut self, cx: &mut Context<Self>) {
        self.pickers.media_panel.until = None;
        cx.notify();
    }

    /// Move the drum `rows` rows, clamped to the list.
    pub(super) fn step_status_drum(&mut self, rows: isize, cx: &mut Context<Self>) {
        if let Some(until) = self.pickers.media_panel.until.as_mut() {
            let last = time_picker_values().len().saturating_sub(1);
            until.index = until.index.saturating_add_signed(rows).min(last);
            cx.notify();
        }
    }

    fn set_status_drum(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(until) = self.pickers.media_panel.until.as_mut() {
            until.index = index.min(time_picker_values().len().saturating_sub(1));
            cx.notify();
        }
    }

    /// Set Status: the chosen duration from now.
    pub(super) fn confirm_status_time(&mut self, cx: &mut Context<Self>) {
        let Some(until) = self.pickers.media_panel.until.take() else {
            return;
        };
        let secs = time_picker_values().get(until.index).copied().unwrap_or(0);
        let premium = self.session().is_some_and(|s| s.my_is_premium());
        match qiro::emoji_status_selector::pick(Some(until.id), secs, premium) {
            qiro::emoji_status_selector::StatusPick::Set { id, secs } => {
                self.change_emoji_status_for(Some(id), secs, cx);
            }
            _ => self.open_premium_at(qiro::premium_hub::PremiumFeature::EmojiStatus, cx),
        }
        cx.notify();
    }

    fn status_drum(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(until) = self.pickers.media_panel.until.as_ref() else {
            return div().into_any_element();
        };
        let app = cx.entity().downgrade();
        let drum = Drum {
            id: "status-drum",
            chosen: until.index,
            count: time_picker_values().len(),
            label: Rc::new(|row| {
                format_mute_for(time_picker_values().get(row).copied().unwrap_or(0))
            }),
            on_pick: Rc::new(move |row, _, cx| {
                let _ = app.update(cx, |this, cx| this.set_status_drum(row, cx));
            }),
        };
        div()
            .id("status-drum-box")
            .role(gpui_kit::Role::Group)
            .aria_label(tr(keys::Q_EMOJI_STATUS_TIME_PICKER))
            .track_focus(&until.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                match event.keystroke.key.as_str() {
                    "up" => this.step_status_drum(-1, cx),
                    "down" => this.step_status_drum(1, cx),
                    "pageup" => this.step_status_drum(-PAGE_ROWS, cx),
                    "pagedown" => this.step_status_drum(PAGE_ROWS, cx),
                    "home" => this.set_status_drum(0, cx),
                    "end" => this.set_status_drum(usize::MAX, cx),
                    _ => {}
                }
            }))
            .child(drum)
            .into_any_element()
    }

    pub(in crate::ui) fn build_status_time_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::EmojiStatusUntil, |this, _, cx| {
                this.close_status_time_box(cx);
            });
        app.update(cx, |this, cx| {
            let body = Cell::new(Some(this.status_drum(cx)));
            let footer = div()
                .flex()
                .justify_end()
                .gap_2()
                .flex_wrap_reverse()
                .child(
                    Button::new("status-until-cancel")
                        .label(tr(keys::CANCEL))
                        .ghost()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.close_status_time_box(cx);
                            this.close_kit_dialog_if_done(DialogKind::EmojiStatusUntil, window, cx);
                        })),
                )
                .child(
                    Button::new("status-until-set")
                        .label(tr(keys::EMOJI_STATUS_FOR_SUBMIT))
                        .primary()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.confirm_status_time(cx);
                            this.close_kit_dialog_if_done(DialogKind::EmojiStatusUntil, window, cx);
                        })),
                );
            dialog
                .overlay(true)
                .title(crate::ui::shell::dialog_title(tr(
                    keys::EMOJI_STATUS_FOR_TITLE,
                )))
                .content(crate::ui::shell::scrollable_dialog_content(
                    move |content, _, _| {
                        content.child(body.take().unwrap_or_else(|| div().into_any_element()))
                    },
                ))
                .footer(footer)
                .on_close(on_close)
        })
    }
}

crate::ui::shell::register_dialogs! {
    /// tdesktop's "Set Status for..." box.
    EmojiStatusUntil => DialogSpec::new(
        5150,
        |app| app.pickers.media_panel.until.is_some(),
        QiroApp::build_status_time_dialog,
    )
    .per_window()
    .close(|app, _, cx| app.close_status_time_box(cx)),
}
