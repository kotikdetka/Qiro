use super::super::app::QiroApp;
use super::super::message_text::looks_like_emoji;
use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::*;
use qiro::ids::ChatId;
/// Slice G1: what a `UsernameDialog` text prompt edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextPromptKind {
    /// `setChatMemberTag` custom title (schema 1.8.67, line 13598).
    CustomTitle { chat_id: ChatId, user_id: i64 },
    /// Slice G10: `setCommunityName` (schema 1.8.67, line 11811).
    CommunityName { community_id: i64 },
}

pub struct UsernameDialog {
    pub(crate) kind: TextPromptKind,
    pub(crate) input: Entity<TextareaState>,
    /// The last Save: the box closes on its answer, stays on its error.
    pub(crate) submit: qiro::state::Submit,
}

impl UsernameDialog {
    pub(crate) fn new(
        window: &mut Window,
        cx: &mut Context<QiroApp>,
        kind: TextPromptKind,
        current: &str,
        placeholder: &str,
    ) -> Self {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(placeholder)
                .auto_grow(1, 1)
                .submit_on_enter(true)
        });
        input.update(cx, |input, cx| {
            input.set_value(current, window, cx);
        });
        let tag = matches!(kind, TextPromptKind::CustomTitle { .. });
        cx.subscribe_in(
            &input,
            window,
            move |this, input, event: &InputEvent, window, cx| {
                match event {
                    InputEvent::Change if tag => {
                        let typed = input.read(cx).value().to_string();
                        let allowed = qiro::admin_extras::allowed_tag(&typed, looks_like_emoji);
                        if allowed != typed {
                            input.update(cx, |input, cx| input.set_value(allowed, window, cx));
                        }
                        // The example message and the counter follow the text.
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } => this.submit_username_dialog(cx),
                    _ => {}
                }
            },
        )
        .detach();
        Self {
            kind,
            input,
            submit: Default::default(),
        }
    }
}
