//! The call windows under the passcode lock: tdesktop's per-layer rule.
//! The call panel stays up and answerable (`LockRole::Unlocked` in
//! `passcode::lock_layer`), but `Application::lockByPasscode` hides its
//! layers (`Calls::Instance::hidePanelLayers`), and Add People and the share
//! link actions ask for the passcode first (`Panel::addPeople`,
//! `GroupPanel::addMembers`, `shareConferenceLink`). So at the lock every
//! box over a call window closes, the stream key is hidden again, and while
//! locked the openers of those boxes refuse and the stream URL and key are
//! not drawn. Mute, video, screen share, hang up and answer keep working.
#![deny(clippy::indexing_slicing)]

use super::super::app::QiroApp;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::StyledExt as _;
use gpui_kit::component::button::*;
use gpui_kit::*;
use qiro::lang::{keys, tr};

impl QiroApp {
    /// Called from `close_for_lock`.
    pub(in crate::ui) fn close_call_layers_for_lock(&mut self, cx: &mut Context<Self>) {
        self.end_call_add_people();
        self.close_call_box();
        self.screen_share.close_privacy();
        cx.notify();
    }
}

/// A call card on the main window's lock screen: a ringing call that the
/// locked window's kit box cannot show (the box is a layer of the locked
/// window, so it is not drawn). `locked_root` stacks the cards. Who calls
/// stands as in every confirm box: the 48 avatar beside the kind of call.
pub(in crate::ui) fn lock_call_card(
    id: &'static str,
    avatar: AnyElement,
    title: String,
    body: String,
    decline: Button,
    answer: Button,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let theme = cx.theme();
    div()
        .id(id)
        .w(crate::ui::confirm_boxes::CONFIRM_WIDTH)
        .p_4()
        .gap_4()
        .flex()
        .flex_col()
        .rounded(px(22.))
        .bg(theme.popover)
        .text_color(theme.popover_foreground)
        .shadow(crate::ui::chrome::frames::card_shadow(theme))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(avatar)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(16.))
                                .line_height(px(22.))
                                .font_semibold()
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(14.))
                                .text_color(theme.muted_foreground)
                                .child(body),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .gap_2()
                .child(decline.h(px(40.)).flex_1().rounded_full())
                .child(answer.h(px(40.)).flex_1().rounded_full()),
        )
        .into_any_element()
}

/// The element ids of one second-call card: the lock screen's and the
/// call window's are in different windows, and tests name each.
struct SwapCardIds {
    card: &'static str,
    decline: &'static str,
    answer: &'static str,
}

impl QiroApp {
    /// A second call ringing in during a call, on the lock screen. Its
    /// prompt is a kit box of the main window, not drawn while locked, and
    /// the call windows stay answerable under the lock, so this one must
    /// be too: Decline, or End & Answer.
    pub(in crate::ui) fn swap_call_lock_card(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.swap_call_card(
            SwapCardIds {
                card: "lock-swap-call",
                decline: "lock-swap-call-decline",
                answer: "lock-swap-call-answer",
            },
            cx,
        )
    }

    /// The same card over the call window, locked or not. The kit box
    /// (`CallSwap`) is session-wide and shows in the window of the last
    /// press, which can be a main window hidden to the tray or behind the
    /// call: the call window, where the user is during a call, answers
    /// the second call too.
    pub(in crate::ui) fn swap_call_window_card(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.swap_call_card(
            SwapCardIds {
                card: "call-window-swap-call",
                decline: "call-window-swap-call-decline",
                answer: "call-window-swap-call-answer",
            },
            cx,
        )
    }

    fn swap_call_card(&self, ids: SwapCardIds, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (title, caller) = self.swap_call_text()?;
        let avatar = self.swap_call_avatar()?;
        let decline = Button::new(ids.decline)
            .label(tr(keys::CALL_DECLINE))
            .danger()
            .on_click(cx.listener(|this, _, _, cx| this.decline_swap_call(cx)));
        let answer = Button::new(ids.answer)
            .label(tr(keys::Q_OPS_END_ANSWER))
            .primary()
            .on_click(cx.listener(|this, _, _, cx| this.answer_swap_call(cx)));
        Some(lock_call_card(
            ids.card, avatar, title, caller, decline, answer, cx,
        ))
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "lock_layers_tests.rs"]
mod tests;
