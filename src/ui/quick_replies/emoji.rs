//! The 😊 in a quick reply's message field (mokaGram's shortcut chat): the
//! shared emoji panel rises above the button, standard emoji only, and a
//! picked emoji goes in at the cursor.

use super::super::app::QiroApp;
use super::super::media_panel::{PanelMode, PanelTab};
use gpui_base::Disableable;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::{Selectable, Sizable};
use gpui_kit::*;
use qiro::lang::{keys, tr};

impl QiroApp {
    /// The emoji panel is open for the quick reply field. Only the main
    /// window draws the box.
    pub(in crate::ui) fn quick_reply_emoji_active(&self) -> bool {
        !self.windows.in_window()
            && self.dialogs.quick_replies_dialog.is_some()
            && self.pickers.media_panel.for_quick_reply()
    }

    /// The panel is open for a plain text field (a group name or a quick
    /// reply): standard emoji only, no stickers or GIFs.
    pub(in crate::ui) fn text_field_emoji_active(&self) -> bool {
        self.group_title_emoji_active() || self.quick_reply_emoji_active()
    }

    fn toggle_quick_reply_emoji(&mut self, cx: &mut Context<Self>) {
        if self.quick_reply_emoji_active() {
            self.close_quick_reply_emoji(cx);
            return;
        }
        self.open_media_panel(PanelTab::Emoji, cx);
        self.set_media_panel_mode(PanelMode::QuickReply);
    }

    pub(super) fn close_quick_reply_emoji(&mut self, cx: &mut Context<Self>) {
        if self.quick_reply_emoji_active() {
            self.close_media_panel(cx);
        }
    }

    /// An emoji picked in the panel. `true` when it went to the field.
    pub(in crate::ui) fn route_quick_reply_emoji(
        &mut self,
        emoji: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.quick_reply_emoji_active() {
            return false;
        }
        let Some(field) = self
            .dialogs
            .quick_replies_dialog
            .as_ref()
            .map(|dialog| dialog.text_input.clone())
        else {
            return false;
        };
        field.update(cx, |input, cx| {
            input.replace(emoji.to_string(), window, cx);
            input.focus(window, cx);
        });
        cx.notify();
        true
    }

    /// The 😊 button, with the open panel rising from its top-right
    /// corner; a press anywhere else closes the panel.
    pub(super) fn quick_reply_emoji_toggle(
        &mut self,
        disabled: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let toggle = Button::new("quick-replies-emoji")
            .icon(IconName::FaceSlightlySmiling)
            .ghost()
            .small()
            .disabled(disabled)
            .selected(self.quick_reply_emoji_active())
            .tooltip(tr(keys::SWITCH_EMOJI))
            .accessibility_label(tr(keys::SWITCH_EMOJI))
            .on_click(cx.listener(|this, _, _, cx| this.toggle_quick_reply_emoji(cx)));
        div()
            .relative()
            .child(toggle)
            .children(self.quick_reply_emoji_layer(cx))
            .into_any_element()
    }

    /// The open panel over the box, and a cover under it that closes it on
    /// a press anywhere else.
    fn quick_reply_emoji_layer(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.quick_reply_emoji_active() {
            return None;
        }
        let panel = self.media_panel(cx);
        // The box builder has no window to size the cover by, so it reaches
        // far past any screen from the button. A press-outside listener would
        // not do: it runs before the panel's own emoji buttons see the press.
        let cover = deferred(
            div()
                .id("quick-replies-emoji-cover")
                .absolute()
                .left(px(-10_000.))
                .top(px(-10_000.))
                .size(px(20_000.))
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| this.close_quick_reply_emoji(cx)),
                ),
        )
        .with_priority(gpui_base::POPUP_PRIORITY - 1);
        let popup = deferred(
            anchored()
                .anchor(Anchor::BottomRight)
                .offset(point(px(0.), px(-8.)))
                .snap_to_window_with_margin(px(8.))
                .child(
                    div()
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(panel),
                ),
        )
        .with_priority(gpui_base::POPUP_PRIORITY);
        // A point at the button's top-right corner to hang the panel from.
        Some(
            div()
                .absolute()
                .top_0()
                .right_0()
                .size_0()
                .child(cover)
                .child(popup)
                .into_any_element(),
        )
    }
}
