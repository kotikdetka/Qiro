//! The message field as an element: the kit `Textarea` over the composer's
//! state with what is drawn on it (the inline bot's hint, spelling
//! underlines as text decorations, the words that have an emoji). One state, drawn in one
//! place at a time: the composer bar, or the send box while picked files
//! wait in it, where the field is the caption (`send_card`).

use super::*;
use qiro::lang::{keys, tr};

impl QiroApp {
    pub(in crate::ui) fn composer_field(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        // Red wavy underlines under the misspelled words.
        self.sync_spellcheck_decorations(cx);
        div()
            .id("composer-field")
            .relative()
            .flex_1()
            .min_w_0()
            // A field shorter than the buttons beside it is centred on them.
            .when_some(self.density().composer_field_min_h, |field, height| {
                field.min_h(px(height)).flex().items_center()
            })
            .map(|field| self.emoji_words_hover(field, cx))
            // tdesktop hides the field behind a rich draft's preview.
            .when(self.shown_rich_draft().is_some(), |field| field.hidden())
            // Scopes Cmd/Ctrl+K to "edit link" here (see
            // `composer_bindings`).
            .key_context(super::keybindings::COMPOSER_CONTEXT)
            .child(
                Textarea::new(&self.composer)
                    .with_size(self.control_size())
                    .appearance(false)
                    .bordered(false)
                    // Under the record bar: nothing types into it unseen.
                    .readonly(self.composer_records())
                    .aria_label(tr(keys::SR_CHAT_COLUMN_MESSAGE))
                    // Custom emoji drawn inline (codex:composer-input).
                    .token(self.composer_token_renderer(cx))
                    // codex:spellcheck-native: suggestions / Add to
                    // Dictionary / Ignore on a misspelled word.
                    .context_menu({
                        let owner = cx.entity().downgrade();
                        move |_, window, cx| {
                            QiroApp::composer_context_menu(owner.clone(), window, cx)
                        }
                    }),
            )
            // The inline bot's hint after `@bot `.
            .when_some(self.inline_bot_hint_overlay(cx), |wrap, hint| {
                wrap.child(hint)
            })
            // Qiro's inline answer: «= 8» after a draft like 2+2*3.
            .when_some(self.inline_answer_overlay(cx), |wrap, answer| {
                wrap.child(answer)
            })
            // Words that have an emoji.
            .when_some(self.emoji_word_highlights(cx), |wrap, wash| {
                wrap.child(wash)
            })
    }

    /// What stands at the field's right end, left to right.
    pub(in crate::ui) fn composer_field_tools(
        &mut self,
        show_attach: bool,
        sendable: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut tools = Vec::new();
        // Scheduled-messages button while the chat has
        // any (`updateChatHasScheduledMessages`).
        tools.extend(self.scheduled_messages_button(cx));
        // Show / hide the bot's reply keyboard.
        tools.extend(
            self.keyboard_toggle_button(cx)
                .map(IntoElement::into_any_element),
        );
        tools.extend(
            self.suggest_post_toggle(cx)
                .map(IntoElement::into_any_element),
        );
        // "Send as" identity of the chat (`chat.message_sender_id`).
        tools.extend(self.send_as_button(cx));
        if show_attach {
            if !sendable {
                tools.extend(self.group_commands_button(cx));
            }
            // tdesktop keeps the emoji button on the right, by Send;
            // the panel opens over it.
            tools.push(
                Button::new("composer-emoji")
                    .icon(IconName::FaceSlightlySmiling)
                    .custom(crate::ui::composer_ui::still_icon_button(cx))
                    .tooltip(if self.sticker_panel_open() {
                        tr(keys::Q_CHAT_CLOSE_STICKERS)
                    } else {
                        tr(keys::Q_CHAT_STICKERS)
                    })
                    .accessibility_label(tr(keys::Q_CHAT_STICKERS))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toggle_media_panel(crate::ui::media_panel::PanelTab::Emoji, cx);
                    }))
                    .into_any_element(),
            );
        }
        tools
    }

    /// «/» in a group whose bots have commands, while there is nothing to
    /// send (`updateCmdStartShown`): types the `/`, which lists them.
    fn group_commands_button(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let session = self.session()?;
        let chat = self.viewed_chat()?;
        if !session.group_has_bot_commands(chat) || self.open_chat_custom_keyboard().is_some() {
            return None;
        }
        Some(
            Button::new("composer-commands")
                .icon(Icon::empty().path("icons/composer-command.svg"))
                .custom(crate::ui::composer_ui::still_icon_button(cx))
                .tooltip(tr(keys::BOT_COMMANDS_START))
                .accessibility_label(tr(keys::BOT_COMMANDS_START))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.start_bot_command(window, cx);
                }))
                .into_any_element(),
        )
    }
}
