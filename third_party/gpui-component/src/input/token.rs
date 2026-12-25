use super::InlineTokenContext;
use super::state::TextInputState;
use super::{InlineToken, InputContent};
use crate::{ActiveTheme as _, Icon, StyledExt as _};
use gpui::{
    AnyElement, App, Global, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, StyleRefinement,
    Styled, Window, div, prelude::FluentBuilder as _,
};

use std::ops::Range;

/// Qiro: how the app draws emoji inside every text field. A field turns each
/// emoji `find` names into a token drawn by `draw`; its text stays the same.
#[derive(Clone, Copy)]
pub struct InlineEmoji {
    /// The byte ranges of the emoji to draw, in order.
    pub find: fn(&str) -> Vec<Range<usize>>,
    pub draw: fn(&InlineTokenContext) -> AnyElement,
}
impl Global for InlineEmoji {}

/// The id of every token [`InlineEmoji`] made.
const INLINE_EMOJI_ID: &str = "inline-emoji";

pub(super) fn is_inline_emoji(token: &InlineTokenContext) -> bool {
    token.token().id().as_ref() == INLINE_EMOJI_ID
}

/// `content` with its own tokens and one for each emoji `find` names now;
/// `None` when it already has them.
fn with_inline_emoji(
    content: &InputContent,
    find: fn(&str) -> Vec<Range<usize>>,
) -> Option<InputContent> {
    let text = content.text();
    let (old, own): (Vec<_>, Vec<_>) = content
        .tokens()
        .iter()
        .partition(|span| span.token().id().as_ref() == INLINE_EMOJI_ID);
    let mut wanted = find(text);
    wanted.retain(|range| {
        own.iter()
            .all(|own| own.range().end <= range.start || range.end <= own.range().start)
    });
    if old.iter().map(|span| span.range()).eq(wanted.iter().cloned()) {
        return None;
    }
    let own = own
        .into_iter()
        .map(|span| (span.range(), span.token().clone()));
    let emoji = wanted.into_iter().filter_map(|range| {
        let part = text.get(range.clone())?.to_string();
        Some((range, InlineToken::new(INLINE_EMOJI_ID, part)))
    });
    Some(InputContent::new(text.clone()).with_tokens(own.chain(emoji)))
}

/// Keep the field's emoji tokens current; cheap when there are none.
pub(super) fn sync_inline_emoji(state: &TextInputState, cx: &mut App) {
    let Some(find) = cx.try_global::<InlineEmoji>().map(|emoji| emoji.find) else {
        return;
    };
    macro_rules! sync {
        ($state:ident) => {
            if $state.read(cx).text().chunks().any(|chunk| !chunk.is_ascii()) {
                $state.update(cx, |state, cx| {
                    if let Some(next) = with_inline_emoji(&state.content(), find) {
                        // Refused while an input method composes or in a masked
                        // field: the plain text shows until the next render.
                        let _ = state.set_tokens(next, cx);
                    }
                });
            }
        };
    }
    match state {
        TextInputState::Input(state) => sync!(state),
        TextInputState::Textarea(state) => sync!(state),
        TextInputState::Editor(_) => {}
    }
}

/// The element an [`InlineToken`](super::InlineToken) renders as by default. Editing
/// and activation belong to the input.
#[derive(IntoElement)]
pub struct InputToken {
    context: InlineTokenContext,
    icon: Option<Icon>,
    style: StyleRefinement,
}
impl InputToken {
    pub fn new(context: &InlineTokenContext) -> Self {
        Self {
            context: context.clone(),
            icon: None,
            style: Default::default(),
        }
    }
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}
impl Styled for InputToken {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for InputToken {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .id("input-token")
            .flex()
            .items_center()
            .gap_1()
            .px_1()
            .h(self.context.line_height())
            .max_w(self.context.available_width())
            .rounded(cx.theme().radius)
            .border_1()
            .map(|this| {
                // The selection color is translucent as a fill; its opaque form
                // is the matching border.
                if self.context.is_selected() {
                    this.bg(cx.theme().selection)
                        .border_color(cx.theme().selection.alpha(1.))
                } else {
                    this.bg(cx.theme().muted).border_color(cx.theme().border)
                }
            })
            .text_color(cx.theme().foreground)
            .when(self.context.is_disabled(), |this| this.opacity(0.5))
            .when_some(self.icon, |this, icon| {
                this.child(icon.size_3().flex_shrink_0())
            })
            .child(
                div()
                    .min_w_0()
                    .text_ellipsis()
                    .child(self.context.token().label().clone()),
            )
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bangs(text: &str) -> Vec<Range<usize>> {
        text.match_indices('😳')
            .map(|(at, found)| at..at + found.len())
            .collect()
    }

    #[test]
    fn emoji_get_tokens_beside_the_fields_own() {
        let own = InputContent::new("😳 a 😳")
            .with_token(0..4, InlineToken::new("custom-emoji:7", "😳"))
            .unwrap();
        let next = with_inline_emoji(&own, bangs).unwrap();
        let ids: Vec<_> = next
            .tokens()
            .iter()
            .map(|span| (span.range(), span.token().id().to_string()))
            .collect();
        assert_eq!(
            ids,
            [
                (0..4, "custom-emoji:7".to_string()),
                (7..11, INLINE_EMOJI_ID.to_string())
            ]
        );
        assert_eq!(with_inline_emoji(&next, bangs), None);
        assert_eq!(with_inline_emoji(&next, |_| Vec::new()), Some(own));
    }
}
