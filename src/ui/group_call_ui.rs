//! group call overlay rendering.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::chat_row::initials_avatar;
use super::dismiss_layer::DismissLayer;
use super::*;
use gpui_kit::component::button::*;
use gpui_kit::component::input::Textarea;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::lang::{keys, tr, tr_with};
use qiro::state::{ActiveGroupCall, HistoryMessage};
use qiro::telegram::envelope::{MessageSender, ParsedGroupCallParticipant};
/// A box over a call window: one card, dropped from the top and grown
/// down to its content, with the window showing around it. A click beside
/// it closes it.
pub(super) fn call_box(
    id: &'static str,
    content: AnyElement,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    DismissLayer::new(id, on_close)
        .layer(|layer| {
            layer
                .bg(crate::ui::app_theme::call_chrome::scrim())
                .flex()
                .items_start()
                .justify_center()
                .px(px(20.))
                .py(px(40.))
        })
        .content(
            div()
                .w_full()
                .max_w(px(360.))
                .max_h_full()
                .flex()
                .flex_col()
                .overflow_hidden()
                .rounded(px(28.))
                .bg(cx.theme().background)
                .text_color(cx.theme().foreground)
                .p(px(16.))
                .child(content),
        )
        .into_any_element()
}

impl QiroApp {
    /// Phase C3a: group-call overlay — the voice-chat card above
    /// everything else. **Signaling only**: no audio/video transport
    /// exists yet (Phase C2), so the card always carries the honest
    /// no-transport note.
    /// The group call lives in its own window now (`group_call_panel`).
    pub(super) fn group_call_overlay(&mut self, _cx: &mut Context<Self>) -> Option<AnyElement> {
        None
    }

    pub(super) fn group_call_participant_name(&self, sender: &MessageSender) -> String {
        match sender {
            MessageSender::User { user_id } => self
                .session()
                .and_then(|s| s.user(*user_id))
                .map(|u| u.display_name())
                .unwrap_or_else(|| tr_with(keys::Q_AV_USER, &[("user_id", &user_id.to_string())])),
            MessageSender::Chat { chat_id } => self
                .session()
                .and_then(|s| s.chats.get(chat_id))
                .map(|c| c.title.clone())
                .unwrap_or_else(|| tr_with(keys::Q_AV_CHAT, &[("chat_id", &chat_id.to_string())])),
        }
    }

    /// Slice calls-group-self-tile: the current user's tile content in
    /// the group grid. Camera on with a frame → the live preview (a live
    /// player over the call's local feed); camera on with no frame yet →
    /// "Starting camera…"; camera off → the initials avatar, consistent
    /// with every other tile.
    pub(super) fn group_self_tile_content(
        &mut self,
        call: &ActiveGroupCall,
        participant: &ParsedGroupCallParticipant,
        name: &str,
        cx: &mut App,
    ) -> AnyElement {
        if !matches!(participant.participant_id, MessageSender::User { .. }) {
            return div().child(initials_avatar(name, 56.)).into_any_element();
        }
        if !call.my_video.is_enabled() {
            return div().child(initials_avatar(name, 56.)).into_any_element();
        }
        let key = qiro::calls::live_video::LiveKey::Local { call_id: call.id };
        match self
            .group_tile_player(key, cx)
            .filter(|player| player.has_live_frame())
        {
            Some(player) => div()
                .w_full()
                .h(px(90.))
                .child(super::video_player::video_frame(&player).object_fit(ObjectFit::Contain))
                .into_any_element(),
            None => div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_1()
                .child(div().text_2xl().child("📹"))
                .child(
                    div()
                        .text_xs()
                        .text_color(text_faint())
                        .child(tr(keys::Q_AV_STARTING_CAMERA)),
                )
                .into_any_element(),
        }
    }

    /// Phase C2h: in-call group-chat section for the joined call card.
    pub(super) fn group_call_messages_section(
        &self,
        card: Stateful<Div>,
        call: &ActiveGroupCall,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if !call.are_messages_allowed
            && call.messages.is_empty()
            && !call.can_toggle_are_messages_allowed
        {
            return card;
        }
        let mut section = div()
            .w_full()
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            // DESIGN.md: a card in a box is 22, filled, no border.
            .rounded(px(22.))
            .bg(cx.theme().secondary)
            .child(div().text_xs().font_semibold().child(tr(keys::Q_AV_CHAT_2)));
        if !call.are_messages_allowed {
            section = section.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(keys::Q_AV_CHAT_IS_TURNED_OFF_IN)),
            );
        }
        if !call.messages.is_empty() {
            let mut list = div()
                .id("group-call-messages")
                .w_full()
                .flex()
                .flex_col()
                .gap_1()
                .max_h(px(180.))
                .overflow_y_scroll();
            for message in call.messages.iter().rev().take(50).rev() {
                let sender = self.group_call_participant_name(&message.sender_id);
                // The sender is isolated, so the message's own first letter sets
                // the line's direction and a Hebrew message reads right to left.
                let line = format!("{}: {}", qiro::text::isolate(&sender), message.text);
                list = list.child(super::bidi_line::aligned_block(line).text_xs());
            }
            section = section.child(list);
        }
        let composer = self.call_view().and_then(|view| view.composer.clone());
        if call.are_messages_allowed
            && call.can_send_messages
            && let Some(composer) = composer
        {
            section = section
                .child(
                    Textarea::new(&composer)
                        .aria_label(tr(keys::Q_AV_VOICE_CHAT_MESSAGE))
                        .h(px(40.)),
                )
                .child(
                    Button::new("group-call-message-send")
                        .label(tr(keys::Q_AV_SEND))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.send_group_call_message(window, cx);
                        })),
                );
        } else if call.are_messages_allowed {
            section = section.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(keys::Q_AV_YOU_CANT_SEND_MESSAGES_IN)),
            );
        }
        card.child(section)
    }

    /// `messageGroupCall`: a conference call's entry in the chat (schema
    /// 1.8.69). Incoming, not joined and not missed: Join / Decline.
    /// Anything else reads as tdesktop's group call entries ("Outgoing
    /// group call", "Missed group call", ...); TDLib updates refresh the
    /// row when it is joined or missed. While a join is on its way
    /// (`pending_conference`) neither button acts: the answer settles the row.
    pub(super) fn group_call_invitation_row(
        message: &HistoryMessage,
        is_active: bool,
        was_missed: bool,
        session: Option<&qiro::state::Session>,
        cx: &mut Context<QiroApp>,
    ) -> impl IntoElement {
        let joining = session.is_some_and(|s| s.calls.pending_conference.is_some());
        let mut inner = div().flex().flex_col().items_center().gap_2();
        if !message.is_outgoing && !is_active && !was_missed {
            let chat_id = message.chat_id;
            let message_id = message.id;
            inner = inner
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .child(tr(keys::CALL_GROUP_INCOMING)),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            Button::new(format!("gc-invite-accept-{}", message_id.0))
                                .label(tr(keys::GROUP_CALL_JOIN))
                                .disabled(joining)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.accept_group_call_invitation(chat_id, message_id, cx);
                                })),
                        )
                        .child(
                            Button::new(format!("gc-invite-decline-{}", message_id.0))
                                .label(tr(keys::CALL_DECLINE))
                                .ghost()
                                .disabled(joining)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.decline_group_call_invitation(chat_id, message_id, cx);
                                })),
                        ),
                );
        } else {
            let label = match (message.is_outgoing, was_missed) {
                (true, true) => tr(keys::CALL_GROUP_DECLINED),
                (true, false) => tr(keys::CALL_GROUP_OUTGOING),
                (false, true) => tr(keys::CALL_GROUP_MISSED),
                (false, false) => tr(keys::CALL_GROUP_INCOMING),
            };
            let state = if is_active && !was_missed {
                tr(keys::Q_AV_IN_PROGRESS)
            } else {
                ""
            };
            inner = inner.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("{label}{state}")),
            );
        }
        div()
            .id(("gc-invitation-row", message.id.0 as u64))
            .flex()
            .justify_center()
            .py_1()
            .child(inner)
    }

    // ── Phase C3a: group-call action handlers ──
}
