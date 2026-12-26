//! custom reply keyboards.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::request_share::RequestShareKind;
use crate::ui::dialogs::poll::QuizLock;
use crate::ui::status_note::StatusNote;
use gpui_kit::component::button::*;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use qiro::composer::ComposerReplyTo;
use qiro::ids::{ChatId, MessageId};
use qiro::lang::{keys, tr};
use qiro::state::ForceReplyTarget;
use qiro::telegram::envelope::{KeyboardButton, KeyboardButtonType, ReplyKeyboard};

/// tdesktop `botKbButton.height`.
const KEYBOARD_BUTTON_HEIGHT: f32 = 38.;
/// The tallest the keyboard gets before it scrolls: tdesktop's
/// `historyComposeFieldMaxHeight` (224px) less a one-line field.
const KEYBOARD_MAX_HEIGHT: f32 = 176.;

impl QiroApp {
    /// B1: the active custom keyboard for the open chat, if any (live or
    /// demo session).
    pub(super) fn open_chat_custom_keyboard(&self) -> Option<(ChatId, MessageId, ReplyKeyboard)> {
        let session = self.session()?;
        let chat_id = session.open_chat_id()?;
        session.custom_keyboard_for_chat(chat_id, &self.message_ui.dismissed_keyboards)
    }

    /// The composer's keyboard button: shows or hides the bot keyboard
    /// (tdesktop `_botKeyboardShow` / `_botKeyboardHide`). `None` when the
    /// open chat has no keyboard.
    pub(super) fn keyboard_toggle_button(&self, cx: &mut Context<Self>) -> Option<Button> {
        let (chat_id, message_id, _) = self.open_chat_custom_keyboard()?;
        let hidden = self
            .message_ui
            .collapsed_keyboards
            .contains(&qiro::ids::ChatMessage::new(chat_id, message_id));
        let label = if hidden {
            tr(keys::BOT_KEYBOARD_SHOW)
        } else {
            tr(keys::BOT_KEYBOARD_HIDE)
        };
        Some(
            Button::new("composer-keyboard-toggle")
                .icon(if hidden {
                    gpui_kit::assets::IconName::Keyboard
                } else {
                    gpui_kit::assets::IconName::KeyboardOff
                })
                .ghost()
                .tooltip(label)
                .accessibility_label(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let key = qiro::ids::ChatMessage::new(chat_id, message_id);
                    if !this.message_ui.collapsed_keyboards.remove(&key) {
                        this.message_ui.collapsed_keyboards.insert(key);
                    }
                    cx.notify();
                })),
        )
    }

    /// B1: the custom keyboard panel rendered under the composer input, or
    /// `None` when the open chat has no active `replyMarkupShowKeyboard`.
    /// Sized like tdesktop's `BotKeyboard`: 38px buttons, at most
    /// [`KEYBOARD_MAX_HEIGHT`] tall with the rest scrolling; a keyboard
    /// without `resize_keyboard` fills that height and its rows stretch
    /// (`_maximizeSize`). `is_persistent` has no visual difference (it only
    /// tells TDLib to keep showing the keyboard).
    pub(super) fn custom_keyboard_panel(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (chat_id, message_id, keyboard) = self.open_chat_custom_keyboard()?;
        if self
            .message_ui
            .collapsed_keyboards
            .contains(&qiro::ids::ChatMessage::new(chat_id, message_id))
        {
            return None;
        }
        let fill = !keyboard.resize_keyboard;
        let mut grid = div()
            .id(("custom-keyboard-rows", message_id.0 as u64))
            .flex()
            .flex_col()
            // tdesktop `botKbButton.margin`.
            .gap(px(10.))
            .px(px(10.))
            .py_2()
            .when(fill, |grid| grid.min_h(px(KEYBOARD_MAX_HEIGHT)));
        for (row_index, row) in keyboard.rows.iter().enumerate() {
            if row.is_empty() {
                continue;
            }
            let mut line = div()
                .id(format!("custom-keyboard-row-{}-{row_index}", message_id.0))
                .flex()
                .gap(px(10.))
                .min_h(px(KEYBOARD_BUTTON_HEIGHT))
                .when(fill, |line| line.flex_1());
            for (button_index, button) in row.iter().enumerate() {
                let icon = self.keyboard_icon(button, cx);
                line = line.child(
                    Self::custom_keyboard_button(
                        chat_id,
                        message_id,
                        row_index,
                        button_index,
                        button,
                        keyboard.one_time,
                        icon,
                        cx,
                    )
                    .flex_1()
                    .min_w_0()
                    .h_auto()
                    .min_h(px(KEYBOARD_BUTTON_HEIGHT)),
                );
            }
            grid = grid.child(line);
        }
        Some(
            div()
                .id(("custom-keyboard", message_id.0 as u64))
                .flex()
                .flex_col()
                .max_h(px(KEYBOARD_MAX_HEIGHT))
                .child(grid)
                .overflow_y_scrollbar()
                .into_any_element(),
        )
    }

    /// B1: tap a `keyboardButtonTypeText` button: the button's text goes
    /// out as a message of its own, whatever the composer holds (tdesktop
    /// `sendBotCommand`). An edit, a forward bar, a tray or the rich
    /// editor in the composer stay as they are; the composer's path would
    /// have made the text the edited message's, the forward's comment or
    /// the files' caption. A one-time keyboard hides once the text went, locally and via
    /// `deleteChatReplyMarkup` (schema 1.8.67, line 13183).
    pub(super) fn press_custom_keyboard_text(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
        text: &str,
        one_time: bool,
        cx: &mut Context<Self>,
    ) {
        // Only a button whose text went out takes the keyboard with it: a
        // held-back send (slow mode, an error) leaves it to press again.
        if self.send_command_text(chat_id, text, cx) && one_time {
            self.dismiss_custom_keyboard(chat_id, message_id, cx);
        }
        cx.notify();
    }

    /// B1: hide a one-time custom keyboard locally and tell TDLib
    /// (`deleteChatReplyMarkup`). Best-effort: the local hide stands even
    /// when offline.
    pub(super) fn dismiss_custom_keyboard(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
        cx: &mut Context<Self>,
    ) {
        self.message_ui
            .dismissed_keyboards
            .insert(qiro::ids::ChatMessage::new(chat_id, message_id));
        if let Some(live) = self.live.as_mut() {
            let _ = live.driver.delete_chat_reply_markup(chat_id, message_id);
        }
        cx.notify();
    }

    /// B1: apply a drained force-reply target — set the composer's
    /// reply-to and focus the composer (TGX behavior for
    /// `replyMarkupForceReply`). Only when the target chat is open, the
    /// message still exists, and the user has no reply draft already.
    /// Returns whether the reply was armed; a target that was refused is
    /// still waiting for its turn.
    pub(super) fn apply_force_reply(
        &mut self,
        target: ForceReplyTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let ready = self
            .session()
            .filter(|session| session.open_chat_id() == Some(target.chat_id))
            .is_some_and(|session| {
                session
                    .reply_target(target.chat_id, target.message_id)
                    .is_some()
            });
        if !ready || self.chat_ui.has_reply() {
            return false;
        }
        self.begin_reply_to(
            ComposerReplyTo::new(target.chat_id, target.message_id),
            window,
            cx,
        );
        true
    }

    /// B1: set the status-bar note and refresh.
    /// A reply keyboard button's custom emoji, 18px: the frame due now
    /// (animated), the still meanwhile; None when it has none or it hasn't
    /// loaded.
    fn keyboard_icon(&self, button: &KeyboardButton, cx: &mut Context<Self>) -> Option<AnyElement> {
        let id = button.icon_custom_emoji_id;
        if id == 0 {
            return None;
        }
        let entity = qiro::text::TextEntity {
            utf8_start: 0,
            utf8_end: 0,
            kind: qiro::text::TextEntityKind::CustomEmoji {
                custom_emoji_id: id,
            },
        };
        let source = self
            .custom_emoji_images(
                &[entity],
                super::message_payments::keyboard_ink(button.style, cx),
                crate::ui::chatlist_style::PREVIEW_EMOJI,
                crate::ui::sticker_player::Part::Chrome,
                cx,
            )
            .remove(&id)?;
        Some(
            img(source)
                .flex_none()
                .size(px(18.))
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
        )
    }

    pub(super) fn set_status_note(&mut self, note: StatusNote, cx: &mut Context<Self>) {
        self.set_note(note);
        cx.notify();
    }

    /// B1: one custom keyboard button. `Text` sends the text; `WebApp` opens
    /// the mini app window (`ui/web_app_ui.rs`); the request buttons open
    /// their share boxes (`ui/request_share.rs`) or the poll box.
    pub(super) fn custom_keyboard_button(
        chat_id: ChatId,
        message_id: MessageId,
        row_index: usize,
        button_index: usize,
        button: &KeyboardButton,
        one_time: bool,
        // The button's custom emoji (`icon_custom_emoji_id`), before the text.
        icon: Option<AnyElement>,
        cx: &mut Context<QiroApp>,
    ) -> Button {
        let element = super::message_payments::keyboard_plate(format!(
            "kbd-btn-{}-{row_index}-{button_index}",
            message_id.0
        ));
        let has_icon = icon.is_some();
        // Same plates as the inline buttons (Qiro `botKb*Bg`).
        let element = super::message_payments::inline_keyboard_style(
            element,
            button.style,
            super::message_payments::KeyboardPlace::Field,
            cx,
        );
        let element = match icon {
            Some(icon) => element.accessibility_label(button.text.clone()).child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .min_w_0()
                    .child(icon)
                    .child(div().truncate().child(button.text.clone())),
            ),
            None => super::message_payments::emoji_label(element, &button.text),
        };
        let hint = Self::custom_keyboard_button_tooltip(&button.kind);
        let element = super::message_payments::keyboard_tooltip(
            element,
            &button.text,
            has_icon,
            (!hint.is_empty()).then(|| hint.to_string()),
        );
        match &button.kind {
            KeyboardButtonType::Text => {
                let text = button.text.clone();
                element.on_click(cx.listener(move |this, _, _, cx| {
                    this.press_custom_keyboard_text(chat_id, message_id, &text, one_time, cx);
                }))
            }
            KeyboardButtonType::WebApp { url } => {
                let url = url.clone();
                let text = button.text.clone();
                element.on_click(cx.listener(move |this, _, _, cx| {
                    this.open_simple_web_app(chat_id, &text, &url, cx);
                }))
            }
            KeyboardButtonType::RequestPhoneNumber => {
                element.on_click(cx.listener(move |this, _, _, cx| {
                    let bot = this.session().and_then(|s| s.bot_user_id_for_chat(chat_id));
                    match bot {
                        Some(bot_user_id) => this.open_request_share(
                            chat_id,
                            message_id,
                            RequestShareKind::Phone { bot_user_id },
                            cx,
                        ),
                        None => this.set_status_note(
                            StatusNote::info(tr(keys::Q_MISC_ONLY_A_BOT_CAN_ASK)),
                            cx,
                        ),
                    }
                }))
            }
            KeyboardButtonType::RequestLocation => {
                element.on_click(cx.listener(move |this, _, _, cx| {
                    this.press_request_location(chat_id, message_id, one_time, cx);
                }))
            }
            KeyboardButtonType::RequestUsers(spec) => {
                let spec = spec.clone();
                element.on_click(cx.listener(move |this, _, _, cx| {
                    this.open_request_share(
                        chat_id,
                        message_id,
                        RequestShareKind::users(spec.clone()),
                        cx,
                    );
                }))
            }
            KeyboardButtonType::RequestChat(spec) => {
                let spec = spec.clone();
                element.on_click(cx.listener(move |this, _, _, cx| {
                    this.open_request_share(
                        chat_id,
                        message_id,
                        RequestShareKind::chat(spec.clone()),
                        cx,
                    );
                }))
            }
            KeyboardButtonType::RequestManagedBot(spec) => {
                let spec = spec.clone();
                element.on_click(cx.listener(move |this, _, window, cx| {
                    this.press_request_managed_bot(
                        chat_id, message_id, &spec, one_time, window, cx,
                    );
                }))
            }
            KeyboardButtonType::RequestPoll(request) => {
                let lock = QuizLock::from_button(*request);
                element.on_click(cx.listener(move |this, _, window, cx| {
                    // A one-time keyboard hides when the poll is sent: a
                    // cancelled box leaves it.
                    let dismiss = one_time.then_some((chat_id, message_id));
                    this.open_poll_dialog_locked(lock, dismiss, window, cx);
                }))
            }
            _ => element.disabled(true),
        }
    }

    /// B1: short hint for unsupported custom keyboard buttons.
    pub(super) fn custom_keyboard_button_tooltip(kind: &KeyboardButtonType) -> &'static str {
        match kind {
            KeyboardButtonType::Text | KeyboardButtonType::WebApp { .. } => "",
            KeyboardButtonType::RequestPhoneNumber => tr(keys::Q_MISC_SHARE_YOUR_PHONE_NUMBER_WITH),
            KeyboardButtonType::RequestLocation => "",
            KeyboardButtonType::RequestPoll { .. } => "",
            KeyboardButtonType::RequestUsers(_) => tr(keys::Q_MISC_CHOOSE_USERS_TO_SHARE_WITH),
            KeyboardButtonType::RequestChat(_) => tr(keys::Q_MISC_CHOOSE_A_CHAT_TO_SHARE),
            KeyboardButtonType::RequestManagedBot(_) => tr(keys::Q_MISC_CREATE_A_BOT_THIS_BOT),
            KeyboardButtonType::Unknown { .. } => tr(keys::Q_MISC_UNSUPPORTED_BUTTON),
        }
    }
}
