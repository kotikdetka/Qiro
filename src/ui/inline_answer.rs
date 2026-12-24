//! The composer's inline answer (mokaGram `inline.*`, `qiro::inline_calc`):
//! a one-line draft that is a sum, a unit conversion or a time question
//! shows « = answer» right after the typed text; a click or Tab puts it in.

use super::QiroApp;
use crate::ui::composer::field_placeholder::{paint_after_text, shape_after_text};
use gpui_kit::component::*;
use gpui_kit::prelude::*;
use gpui_kit::*;
use qiro::dot_commands::DotCommand;
use qiro::lang::{keys, tr};

/// What the draft comes to.
#[derive(Debug, PartialEq, Eq)]
struct InlineAnswer {
    shown: String,
    /// What Tab or a click leaves in the field.
    accepted: String,
}

fn answer_for(text: &str, now_unix: i64) -> Option<InlineAnswer> {
    let prefs = qiro::inline_calc::current();
    // `.calc 2+2` answers whatever the switches say, and keeps the sum.
    if qiro::dot_commands::enabled()
        && let Some(DotCommand::Calc(expr)) = qiro::dot_commands::parse(text)
    {
        let prefs = qiro::inline_calc::InlinePrefs {
            enabled: true,
            ..prefs
        };
        let shown = qiro::inline_calc::evaluate(&expr, prefs, now_unix)?;
        return Some(InlineAnswer {
            accepted: format!("{expr} = {shown}"),
            shown,
        });
    }
    let shown = qiro::inline_calc::evaluate(text, prefs, now_unix)?;
    Some(InlineAnswer {
        accepted: shown.clone(),
        shown,
    })
}

impl QiroApp {
    /// The answer for the draft as it stands, if it has one.
    fn inline_answer(&self, cx: &App) -> Option<InlineAnswer> {
        if self.chat_ui.rich.editor_open() {
            return None;
        }
        answer_for(
            &self.composer.read(cx).value(),
            qiro::local_time::now_unix(),
        )
    }

    /// Tab, or a click on the answer: it goes into the field.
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
        self.replace_composer_text(0..len, &answer.accepted, window, cx);
        cx.notify();
        true
    }

    /// « = answer» painted after the typed text while the caret stands at
    /// its end (mokaGram `Hint::updatePosition`).
    pub(in crate::ui) fn inline_answer_overlay(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let answer = self.inline_answer(cx)?;
        let composer = self.composer.clone();
        let len = composer.read(cx).value().len();
        if composer.read(cx).selected_range() != (len..len) {
            return None;
        }
        // "2+2=" already has its sign.
        let label = if composer.read(cx).value().trim_end().ends_with('=') {
            format!(" {}", answer.shown)
        } else {
            format!(" = {}", answer.shown)
        };
        let color: Hsla = cx.theme().muted_foreground;
        let owner = cx.entity().downgrade();
        let text = label.clone();
        Some(
            div()
                .id("composer-inline-answer")
                .role(Role::Status)
                .aria_label(format!(
                    "{}. {}",
                    label.trim(),
                    tr(keys::Q_EXTRAS_INLINE_ACCEPT)
                ))
                .absolute()
                .inset_0()
                .child(
                    canvas(
                        move |clip, window, cx| {
                            if !composer.read(cx).focus_handle(cx).is_focused(window) {
                                return None;
                            }
                            let (line, at) =
                                shape_after_text(&composer, &text, color, clip, window, cx)?;
                            let hitbox = window.insert_hitbox(at, HitboxBehavior::Normal);
                            Some((line, at, hitbox))
                        },
                        move |clip, shaped, window, cx| {
                            let Some((line, at, hitbox)) = shaped else {
                                return;
                            };
                            paint_after_text(&line, at, clip, window, cx);
                            window.set_cursor_style(CursorStyle::PointingHand, &hitbox);
                            // Before the field moves its caret there.
                            window.on_mouse_event(
                                move |event: &MouseDownEvent, phase, window, cx| {
                                    if phase == DispatchPhase::Capture
                                        && event.button == MouseButton::Left
                                        && hitbox.is_hovered(window)
                                    {
                                        cx.stop_propagation();
                                        let _ = owner.update(cx, |app, cx| {
                                            app.accept_inline_answer(window, cx);
                                        });
                                    }
                                },
                            );
                        },
                    )
                    .size_full(),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // gpui brings its own `test` attribute; this one is plain.
    use core::prelude::v1::test;

    #[test]
    fn calc_keeps_the_sum_and_a_plain_sum_becomes_its_answer() {
        let answer = |text| answer_for(text, 1_797_500_000).map(|a| (a.shown, a.accepted));
        assert_eq!(answer("2+2*3"), Some(("8".into(), "8".into())));
        assert_eq!(answer(".calc 2+2"), Some(("4".into(), "2+2 = 4".into())));
        assert_eq!(answer(".calc soon"), None);
        assert_eq!(answer(".mute 2h"), None);
    }
}
