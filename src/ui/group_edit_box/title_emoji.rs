//! The name field's emoji toggle (tdesktop `EditPeerInfoBox` with a
//! `TabbedPanel` in `Mode::PeerTitle`): the shared emoji panel drops down
//! under the toggle, standard emoji only, and a picked emoji goes in at the
//! cursor.

use crate::ui::app::QiroApp;
use crate::ui::media_panel::{PanelMode, PanelTab};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::input::{InputState, TextareaState};
use gpui_kit::component::{Selectable, Sizable};
use gpui_kit::*;
use qiro::lang::{keys, tr};

/// A field of a box that takes emoji from the shared panel.
enum EmojiField {
    Name(Entity<InputState>),
    Text(Entity<TextareaState>),
}

impl QiroApp {
    /// The field the panel writes to: the gift message's, over the bot
    /// box's name, over the group box's.
    fn title_emoji_field(&self) -> Option<EmojiField> {
        let sends_gift = self
            .session()
            .is_some_and(|s| s.payments.gifts_manage.send.pick().is_some());
        if sends_gift {
            return Some(EmojiField::Text(self.payments.gift_message_input.clone()));
        }
        self.dialogs
            .bot_edit_dialog
            .as_ref()
            .map(|dialog| dialog.name.clone())
            .or_else(|| self.group_edit_box().map(|edit| edit.title_input.clone()))
            .map(EmojiField::Name)
    }

    /// The emoji panel is open for an Edit box's name field. Only the
    /// main window draws the box, so a chat window's panel is never its.
    pub(in crate::ui) fn group_title_emoji_active(&self) -> bool {
        !self.windows.in_window()
            && self.title_emoji_field().is_some()
            && self.pickers.media_panel.for_group_title()
    }

    pub(in crate::ui) fn toggle_group_title_emoji(&mut self, cx: &mut Context<Self>) {
        if self.group_title_emoji_active() {
            self.close_group_title_emoji(cx);
            return;
        }
        if self.title_emoji_field().is_none() {
            return;
        }
        self.open_media_panel(PanelTab::Emoji, cx);
        self.set_media_panel_mode(PanelMode::GroupTitle);
    }

    pub(in crate::ui) fn close_group_title_emoji(&mut self, cx: &mut Context<Self>) {
        if self.group_title_emoji_active() {
            self.close_media_panel(cx);
        }
    }

    /// An emoji picked in the panel. `true` when it went to the name.
    pub(in crate::ui) fn route_group_title_emoji(
        &mut self,
        emoji: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.group_title_emoji_active() {
            return false;
        }
        let Some(field) = self.title_emoji_field() else {
            return false;
        };
        match field {
            EmojiField::Name(field) => field.update(cx, |input, cx| {
                input.replace(emoji.to_string(), window, cx);
                input.focus(window, cx);
            }),
            EmojiField::Text(field) => field.update(cx, |input, cx| {
                input.replace(emoji.to_string(), window, cx);
                input.focus(window, cx);
            }),
        }
        cx.notify();
        true
    }

    /// The toggle drawn inside the name field, with the open panel
    /// hanging from its bottom-right corner.
    pub(in crate::ui) fn group_title_emoji_toggle(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let toggle = Button::new("group-edit-title-emoji")
            .icon(IconName::FaceSlightlySmiling)
            .ghost()
            .xsmall()
            .selected(self.group_title_emoji_active())
            .tooltip(tr(keys::SWITCH_EMOJI))
            .accessibility_label(tr(keys::SWITCH_EMOJI))
            .on_click(cx.listener(|this, _, _, cx| this.toggle_group_title_emoji(cx)));
        div()
            .relative()
            .child(toggle)
            .children(self.group_title_emoji_layer(window, cx))
            .into_any_element()
    }

    /// The open panel, over the box, and a cover that closes it on a click
    /// anywhere else.
    fn group_title_emoji_layer(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.group_title_emoji_active() {
            return None;
        }
        let panel = self.media_panel(cx);
        let cover = deferred(
            anchored().position(point(px(0.), px(0.))).child(
                div()
                    .id("group-edit-title-emoji-cover")
                    .w(window.viewport_size().width)
                    .h(window.viewport_size().height)
                    .occlude()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.close_group_title_emoji(cx)),
                    ),
            ),
        )
        .with_priority(gpui_base::POPUP_PRIORITY - 1);
        let popup = deferred(
            anchored()
                .anchor(Anchor::TopRight)
                .offset(point(px(0.), px(8.)))
                .snap_to_window_with_margin(px(8.))
                .child(
                    div()
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(panel),
                ),
        )
        .with_priority(gpui_base::POPUP_PRIORITY);
        // A point at the toggle's bottom-right corner to hang the panel from.
        Some(
            div()
                .absolute()
                .top_full()
                .right_0()
                .size_0()
                .child(cover)
                .child(popup)
                .into_any_element(),
        )
    }
}
