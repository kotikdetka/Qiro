//! The small "give it a name" box of story albums and gift collections
//! (Telegram Desktop `NewAlbumBox` / `NewCollectionBox` and their rename
//! boxes).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::gift_manage::{COLLECTION_NAME_MAX, valid_collection_name};
use qiro::lang::{keys, tr};
use std::rc::Rc;

/// The counter shows once this few characters are left.
const SHOW_LEFT_FROM: usize = 6;

/// What the box asks for.
pub(super) struct AskName {
    pub title: &'static str,
    /// What the name is for; a rename says nothing.
    pub about: Option<&'static str>,
    pub placeholder: &'static str,
    /// The name it starts with.
    pub value: String,
    pub ok: &'static str,
}

/// The name field with how many characters are left.
struct NameField {
    input: Entity<InputState>,
    about: Option<&'static str>,
    label: &'static str,
    _typed: Subscription,
}

/// Characters left of the longest name; `None` while there are plenty.
fn left(name: &str) -> Option<i64> {
    let used = name.trim().chars().count();
    (used + SHOW_LEFT_FROM >= COLLECTION_NAME_MAX).then(|| COLLECTION_NAME_MAX as i64 - used as i64)
}

impl Render for NameField {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let left = left(&self.input.read(cx).value());
        let theme = cx.theme();
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .children(self.about.map(|about| div().child(about)))
            .child(
                div()
                    .relative()
                    .child(Input::new(&self.input).aria_label(self.label).pr(px(34.)))
                    .when_some(left, |this, left| {
                        this.child(
                            div()
                                .absolute()
                                .right(px(12.))
                                .top_0()
                                .bottom_0()
                                .flex()
                                .items_center()
                                .text_sm()
                                .text_color(if left < 0 {
                                    theme.danger
                                } else {
                                    theme.muted_foreground
                                })
                                .child(left.to_string()),
                        )
                    }),
            )
    }
}

impl QiroApp {
    /// Ask for a name; `on_ok` gets it trimmed and never empty or too long.
    pub(super) fn ask_name(
        &mut self,
        ask: AskName,
        on_ok: impl Fn(&mut Self, String, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ask.placeholder)
                .default_value(ask.value)
        });
        let field = cx.new(|cx| NameField {
            _typed: cx.observe(&input, |_, _, cx| cx.notify()),
            input: input.clone(),
            about: ask.about,
            label: ask.placeholder,
        });
        let app = self.scoped_app(cx);
        let on_ok = Rc::new(on_ok);
        let (title, ok) = (ask.title, ask.ok);
        let named = input.clone();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (app, on_ok, field) = (app.clone(), on_ok.clone(), field.clone());
            let named = named.clone();
            alert
                .title(title)
                .content(move |content, _, _| content.child(field.clone()))
                .ok_text(ok)
                .cancel_text(tr(keys::CANCEL))
                .show_cancel(true)
                .on_ok(move |_, window, cx| {
                    let name = named.read(cx).value().trim().to_string();
                    if !valid_collection_name(&name) {
                        return false;
                    }
                    let _ = app.update(cx, |this, cx| on_ok(this, name, window, cx));
                    true
                })
        });
        window.defer(cx, move |window, cx| {
            input.update(cx, |input, cx| input.focus(window, cx));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::left;
    use core::prelude::v1::test;

    #[test]
    fn the_counter_shows_near_the_limit_and_goes_below_zero() {
        assert_eq!(left("Trip"), None);
        assert_eq!(left("Summer"), Some(6));
        assert_eq!(left("Summer trips!"), Some(-1));
    }
}
