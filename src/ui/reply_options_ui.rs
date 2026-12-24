//! The composer reply bar's options, the "Reply to Message" window
//! (tdesktop `EditDraftOptions`,
//! `history/view/controls/history_view_draft_options.cpp`): the message with
//! the part to quote picked in it, Reply in Another Chat, Show in Chat and
//! Do Not Reply; and the chat chooser behind "Reply in Another Chat". See
//! `docs/decisions/codex-reply-elsewhere.md`.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::pressable::PressableDiv;
use super::*;
use crate::ui::chat_theme::{bg_bubble_incoming, bg_bubble_outgoing, tile_red, tile_teal};
use crate::ui::chrome::pills::{light_pill, pill_row};
use crate::ui::forward_box::{BOX_WIDTH, box_frame};
use crate::ui::shell::{DialogKind, QiroShell};
use crate::ui::status_note::StatusNote;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::composer::{ComposerReplyTo, QuoteSelection};
use qiro::ids::{ChatId, MessageId};
use qiro::lang::{keys, tr};
use qiro::quote_source::QuotableText;
use qiro::reply_options::{ReplyOption, reply_options};
use qiro::telegram::envelope::{ChatKind, MessageContent, MessageSender, effective_content};

/// Which panel of the reply bar is open: its options, or the chat
/// chooser behind "Reply in Another Chat". One value held by the reply bar
/// (`ChatUi`), so at most one is open and both go with the reply. The
/// chooser draws the share box's destinations: opening it ends the forward
/// box (`show_reply_panel`), and opening the forward box ends it
/// (`open_forward_picker`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) enum ReplyPanel {
    None,
    /// The options, with the quote they opened on: Cancel puts it back.
    Options {
        before: Option<QuoteSelection>,
    },
    /// The chooser, with its opening stage (its search field takes focus on
    /// the first draw after the dialog has mounted).
    Chooser(crate::ui::mount::Mount),
}

impl ReplyPanel {
    /// The chooser, just opened.
    pub(in crate::ui) fn chooser() -> Self {
        Self::Chooser(crate::ui::mount::Mount::Mounting)
    }
}

impl QiroApp {
    /// Open `panel` (or none) in place of the one open. The chooser's search
    /// field starts empty each time it opens and is emptied when it closes.
    pub(in crate::ui) fn show_reply_panel(
        &mut self,
        panel: ReplyPanel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let was_chooser = matches!(self.chat_ui.reply_panel(), ReplyPanel::Chooser(_));
        let chooser = matches!(panel, ReplyPanel::Chooser(_));
        if chooser {
            // The forward box ends as the chooser opens: both draw the share
            // box's destinations.
            self.share.forward.close_picker();
        }
        self.chat_ui.show_reply_panel(panel);
        if was_chooser || chooser {
            self.share
                .search_input
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        cx.notify();
    }

    /// "Reply in Another Chat"'s chooser is open.
    pub(in crate::ui) fn reply_chooser_open(&self) -> bool {
        matches!(self.chat_ui.reply_panel(), ReplyPanel::Chooser(_))
    }

    /// The quotable text of a loaded message, with its formatting.
    pub(in crate::ui) fn message_quotable(
        &self,
        chat_id: ChatId,
        message_id: MessageId,
    ) -> Option<QuotableText> {
        let message = self
            .session()?
            .histories
            .get(&chat_id.0)?
            .messages
            .get(&message_id.0)?;
        let content = effective_content(&message.content, message.ephemeral.as_ref());
        QuotableText::for_reply(content, Self::message_copyable_text(content))
    }

    /// The text of the message a reply points at, if it is loaded.
    pub(in crate::ui) fn reply_message_text(
        &self,
        reply: &ComposerReplyTo,
    ) -> Option<QuotableText> {
        self.message_quotable(reply.chat_id, reply.message_id)
    }

    /// Whether the reply's message may be answered in another chat:
    /// tdesktop offers it when the message allows forwarding (not in a
    /// protected chat) and never from or into secret chats. The message
    /// menu asks TDLib's `can_be_replied_in_another_chat` instead.
    pub(super) fn reply_elsewhere_allowed(&self, chat_id: ChatId, message_id: MessageId) -> bool {
        let Some(session) = self.session() else {
            return false;
        };
        message_id.0 > 0
            && !session.chat_has_protected_content(chat_id)
            && !session
                .chats
                .get(&chat_id.0)
                .is_some_and(|chat| matches!(chat.kind, ChatKind::Secret { .. }))
    }

    /// The name of who wrote the message.
    pub(super) fn reply_sender_name(&self, sender: MessageSender) -> Option<String> {
        let session = self.session()?;
        match sender {
            MessageSender::User { user_id } => session.user(user_id).map(|u| u.display_name()),
            MessageSender::Chat { chat_id } => session.chats.get(&chat_id).map(|c| c.title.clone()),
        }
    }

    /// Open the options of the composer's reply.
    pub(super) fn open_reply_options(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(reply) = self.chat_ui.reply() {
            let before = reply.quote.clone();
            self.show_reply_panel(ReplyPanel::Options { before }, window, cx);
        }
    }

    pub(super) fn apply_reply_option(
        &mut self,
        option: ReplyOption,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(reply) = self.chat_ui.reply().cloned() else {
            return;
        };
        match option {
            ReplyOption::ReplyInAnotherChat => {
                self.open_reply_elsewhere(window, cx);
            }
            ReplyOption::ShowInChat => {
                self.show_reply_panel(ReplyPanel::None, window, cx);
                self.jump_to_replied_message(reply.message_id, cx);
            }
            ReplyOption::DoNotReply => {
                self.clear_reply(cx);
            }
        }
        cx.notify();
    }

    /// "Reply in Another Chat" from the message menu: reply to the message,
    /// then ask where.
    pub(super) fn begin_reply_elsewhere(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.begin_reply_from_message(chat_id, message_id, window, cx);
        self.open_reply_elsewhere(window, cx);
    }

    /// Show the chat chooser for the composer's reply.
    pub(super) fn open_reply_elsewhere(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.chat_ui.reply().is_none() {
            return;
        }
        // One stage with the forward box: that box closes as this opens.
        self.show_reply_panel(ReplyPanel::chooser(), window, cx);
    }

    /// Close whichever panel is open; options left without Save put back
    /// the quote they opened on.
    pub(super) fn close_reply_panels(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let ReplyPanel::Options { before } = self.chat_ui.reply_panel()
            && let Some(reply) = self.chat_ui.reply().cloned()
            && reply.quote != before
        {
            self.chat_ui.set_reply(Some(reply.with_new_quote(before)));
            self.note_open_draft(true, cx);
        }
        self.show_reply_panel(ReplyPanel::None, window, cx);
    }

    /// A chat was picked: open it with the reply attached to its composer.
    pub(super) fn choose_reply_chat(
        &mut self,
        dest: ChatId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(reply) = self.chat_ui.reply().cloned() else {
            return;
        };
        let secret = self
            .session()
            .and_then(|s| s.chats.get(&dest.0))
            .is_some_and(|chat| matches!(chat.kind, ChatKind::Secret { .. }));
        if secret {
            self.set_note(StatusNote::error(tr(
                keys::Q_OPS_REPLIES_FROM_ANOTHER_CHAT_CANT,
            )));
            cx.notify();
            return;
        }
        if self.slow_mode_blocked(dest, cx) {
            cx.notify();
            return;
        }
        self.show_reply_panel(ReplyPanel::None, window, cx);
        // The reply leaves this composer and rides with the open to the
        // window that shows `dest`.
        self.chat_ui.set_reply(None);
        let open = crate::ui::chat_window::ChatOpen::new(dest).with_reply(reply.into_chat(dest));
        if self.select_chat_request(open, window, cx) {
            self.composer
                .update(cx, |input, cx| input.focus(window, cx));
        }
        self.set_note(StatusNote::silent(tr(
            keys::Q_OPS_REPLYING_FROM_ANOTHER_CHAT,
        )));
        cx.notify();
    }

    /// Enter in the chooser's search box picks the first match.
    pub(super) fn choose_first_reply_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.share.search_input.read(cx).value().to_string();
        let first = self
            .session()
            .and_then(|session| session.share_destinations(&query).into_iter().next())
            .map(|chat| chat.id);
        if let Some(first) = first {
            self.choose_reply_chat(first, window, cx);
        }
    }

    /// The part of the message was picked (or unpicked, back to the whole
    /// message).
    fn pick_reply_quote(&mut self, quote: QuoteSelection, cx: &mut Context<Self>) {
        let Some(reply) = self.chat_ui.reply().cloned() else {
            return;
        };
        let same = reply.quote.as_ref() == Some(&quote);
        self.chat_ui
            .set_reply(Some(reply.with_new_quote((!same).then_some(quote))));
        self.note_open_draft(true, cx);
        cx.notify();
    }

    /// The "Reply to Message" window is open.
    pub(in crate::ui) fn reply_options_open(&self) -> bool {
        matches!(self.chat_ui.reply_panel(), ReplyPanel::Options { .. })
    }

    /// The replied message as a bubble whose parts are picked with a click
    /// (tdesktop selects the quote in the message itself).
    /// shortcut: picks whole sentences and lines, free selection when the
    /// history's text selection can live in a dialog.
    fn reply_quote_bubble(
        &self,
        reply: &ComposerReplyTo,
        text: &QuotableText,
        cx: &mut Context<Self>,
    ) -> Div {
        let message = self
            .session()
            .and_then(|s| s.reply_target(reply.chat_id, reply.message_id));
        let mine = message.is_some_and(|message| message.is_outgoing);
        let name = message
            .and_then(|message| message.sender)
            .filter(|_| !mine)
            .and_then(|sender| self.reply_sender_name(sender));
        let theme = cx.theme();
        let (fill, ink, picked_fill) = if mine {
            let on_fill = Hsla::white();
            (bg_bubble_outgoing(), on_fill, on_fill.opacity(0.25))
        } else {
            (
                bg_bubble_incoming(),
                theme.foreground,
                theme.primary.opacity(0.35),
            )
        };
        let mut bubble = div()
            .id("reply-quote-list")
            .max_w_full()
            .max_h(px(260.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(1.))
            .px(px(6.))
            .py(px(6.))
            .rounded(px(super::bubble_theme::BUBBLE_RADIUS))
            .bg(fill)
            .text_size(px(14.))
            .line_height(px(18.))
            .text_color(ink)
            .children(name.map(|name| {
                div()
                    .px(px(5.))
                    .font_semibold()
                    .text_size(px(13.))
                    .text_color(accent())
                    .truncate()
                    .child(super::bidi_line::name_line(name))
            }));
        for (index, part) in text.segments().into_iter().enumerate() {
            let picked = reply
                .quote
                .as_ref()
                .is_some_and(|quote| quote.same_part(&part));
            let label = part.text.clone();
            bubble = bubble.child(
                div()
                    .id(("reply-quote-part", index as u64))
                    .px(px(5.))
                    .py(px(1.))
                    .rounded(px(6.))
                    .when(picked, |row| row.bg(picked_fill))
                    .role(gpui_kit::Role::Button)
                    .aria_label(format!(
                        "{}: {label}",
                        if picked {
                            tr(keys::Q_OPS_QUOTED)
                        } else {
                            tr(keys::Q_OPS_QUOTE)
                        }
                    ))
                    .tab_index(0)
                    .cursor_pointer()
                    .pressable(cx.theme())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.pick_reply_quote(part.clone(), cx);
                    }))
                    .test_support()
                    .child(label),
            );
        }
        // `msgMargin`: 16 on the bubble's side, 56 on the other.
        let row = div().flex().w_full();
        if mine {
            row.justify_end().pl(px(56.)).pr(px(16.))
        } else {
            row.pl(px(16.)).pr(px(56.))
        }
        .child(bubble)
    }

    fn reply_options_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(reply) = self.chat_ui.reply() else {
            return div().into_any_element();
        };
        let text = self.reply_message_text(reply);
        let has_text = text.is_some();
        let media = self
            .session()
            .and_then(|s| s.reply_target(reply.chat_id, reply.message_id))
            .is_some_and(|message| !matches!(message.content, MessageContent::Text(_)));
        let same_chat = reply.target_chat.is_none() && self.open_chat_id() == Some(reply.chat_id);
        let options = reply_options(
            self.reply_elsewhere_allowed(reply.chat_id, reply.message_id),
            same_chat,
        );
        let muted = cx.theme().muted_foreground;
        div()
            .flex()
            .flex_col()
            .pt(px(8.))
            .children(
                media
                    .then(|| self.reply_media_bubble(reply, BOX_WIDTH, cx))
                    .flatten(),
            )
            .children(text.map(|text| self.reply_quote_bubble(reply, &text, cx).mt(px(2.))))
            .child(super::forward_options::options_divider(cx))
            .children(options.into_iter().map(|option| {
                let (id, icon, tile) = match option {
                    ReplyOption::ReplyInAnotherChat => (
                        "reply-option-another-chat",
                        "icons/tile-reply.svg",
                        tile_teal(),
                    ),
                    ReplyOption::ShowInChat => {
                        ("reply-option-show", "icons/show-in-chat.svg", tile_teal())
                    }
                    ReplyOption::DoNotReply => {
                        ("reply-option-remove", "icons/tile-bin.svg", tile_red())
                    }
                };
                Self::forward_option_row(
                    id,
                    Icon::empty().path(icon),
                    tile,
                    option.label(),
                    option == ReplyOption::DoNotReply,
                    cx,
                    move |this, window, cx| this.apply_reply_option(option, window, cx),
                )
            }))
            .when(has_text, |this| {
                this.child(
                    div()
                        .pt(px(12.))
                        .px(px(22.))
                        .text_size(px(13.))
                        .line_height(px(16.))
                        .text_color(muted)
                        .child(tr(keys::REPLY_ABOUT_QUOTE)),
                )
            })
            .into_any_element()
    }

    fn build_reply_options_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::ReplyOptions, |this, window, cx| {
                this.close_reply_panels(window, cx)
            });
        let saver = app.downgrade();
        app.update(cx, |this, cx| {
            let body = this.reply_options_body(cx);
            let quoted = this
                .chat_ui
                .reply()
                .is_some_and(|reply| reply.quote.is_some());
            let title = tr(if quoted {
                keys::REPLY_OPTIONS_QUOTE
            } else {
                keys::Q_OPS_REPLY_OPTIONS
            });
            let footer = pill_row()
                .gap(px(6.))
                .px(px(10.))
                .child(
                    light_pill("reply-options-cancel", tr(keys::CANCEL), cx)
                        .h(px(34.))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.close_reply_panels(window, cx);
                        })),
                )
                .child(
                    light_pill("reply-options-save", tr(keys::SETTINGS_SAVE), cx)
                        .h(px(34.))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.show_reply_panel(ReplyPanel::None, window, cx);
                        })),
                );
            box_frame(dialog, title, 0.)
                .pb(px(10.))
                .content(crate::ui::shell::one_shot_dialog_content(body))
                .footer(footer)
                // Enter saves (`box->setSubmitCallback`).
                .on_ok(move |_, window, cx| {
                    let _ = saver.update(cx, |this, cx| {
                        this.show_reply_panel(ReplyPanel::None, window, cx);
                    });
                    true
                })
                .on_close(on_close)
        })
    }
}

crate::ui::shell::register_dialogs! {
    /// "Reply to Message": the reply bar's options (mokaGram).
    ReplyOptions => DialogSpec::new(
        2928,
        |app| app.reply_options_open(),
        QiroApp::build_reply_options_dialog,
    )
    .per_window()
    .close(|app, window, cx| app.close_reply_panels(window, cx)),
}
