//! The composer's inline answer (mokaGram `inline.*`, `qiro::inline_calc`):
//! a one-line draft that is a sum, a unit conversion or a time question
//! shows «= answer» beside the field; a click or Tab puts it in.

use super::QiroApp;
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::prelude::*;
use gpui_kit::*;
use qiro::lang::{keys, tr};

impl QiroApp {
    /// The answer for the draft as it stands, if it has one.
    fn inline_answer(&self, cx: &App) -> Option<String> {
        if self.chat_ui.rich.editor_open() {
            return None;
        }
        let text = self.composer.read(cx).value();
        qiro::inline_calc::evaluate(
            &text,
            qiro::inline_calc::current(),
            qiro::local_time::now_unix(),
        )
    }

    /// Tab, or a click on the chip: the draft becomes its answer.
    pub(in crate::ui) fn accept_inline_answer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.composer.read(cx).focus_handle(cx).is_focused(window) {
            return false;
        }
        let Some(answer) = self.inline_answer(cx) else {
            return false;
        };
        let len = self.composer.read(cx).value().len();
        self.replace_composer_text(0..len, &answer, window, cx);
        cx.notify();
        true
    }

    pub(in crate::ui) fn inline_answer_chip(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let answer = self.inline_answer(cx)?;
        let label = format!("= {answer}");
        Some(
            Button::new("composer-inline-answer")
                .ghost()
                .small()
                .compact()
                .max_w(px(220.))
                .child(
                    div()
                        .truncate()
                        .text_color(cx.theme().muted_foreground)
                        .child(label.clone()),
                )
                .tooltip(tr(keys::Q_EXTRAS_INLINE_ACCEPT))
                .accessibility_label(label)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.accept_inline_answer(window, cx);
                }))
                .into_any_element(),
        )
    }
}
