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
        let panel = self.quick_reply_emoji_active().then(|| {
            self.media_panel_popover("quick-replies-emoji-cover", cx, |this, cx| {
                this.close_quick_reply_emoji(cx)
            })
        });
        div()
            .relative()
            .child(toggle)
            .children(panel)
            .into_any_element()
    }
}
