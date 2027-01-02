//! What the panel is open as: closed, composing (over the composer, the
//! story viewer's reply bar or a title box), or one of the two selectors
//! that reuse it, the reaction selector and the emoji status selector.
//!
//! One value, so the panel cannot be both selectors at once (opening the
//! reaction selector over the status selector left the status target set,
//! and the readers disagreed on which one won), nor a selector while
//! closed.
#![deny(clippy::indexing_slicing)]

use super::status::StatusTarget;
use super::*;

/// The panel's mode; see the module docs.
#[derive(Clone, Copy, Default, PartialEq)]
pub(in crate::ui) enum PanelMode {
    #[default]
    Closed,
    /// The emoji / sticker / GIF panel, composing.
    Compose,
    /// Standard emoji only, dropping down from the group Edit box's name
    /// field: the panel's owner is the open Edit box, so the box needs no
    /// flag of its own.
    GroupTitle,
    /// Standard emoji only, rising from a quick reply's message field.
    QuickReply,
    /// Stickers only, rising from the business start page's sticker row.
    StartPageSticker,
    /// Inside a profile screenshot's box, picking the emoji of its
    /// background: every emoji and pack, on the box's own colors.
    ProfileBackground,
    /// Over the photo or story editor: stickers and masks (only emoji while
    /// a text is typed), dark in both themes as the editor is.
    Editor,
    /// Picking a reaction for a message (tdesktop's expanded reaction
    /// selector), anchored where the message menu was.
    Reaction(ReactionTarget),
    /// The emoji status selector, anchored at the main menu's corner.
    Status(StatusTarget),
}

/// What an open panel lists, for the rows' key: the kind of a mode
/// without its anchor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PanelUse {
    Compose,
    Reaction,
    Status,
    Background,
    Editor,
}

impl PanelMode {
    fn selector(self) -> bool {
        matches!(self, Self::Reaction(_) | Self::Status(_))
    }
}

impl MediaPanel {
    pub(in crate::ui) fn is_open(&self) -> bool {
        self.panel_mode != PanelMode::Closed
    }

    /// The panel is open for the group Edit box's name field.
    pub(in crate::ui) fn for_group_title(&self) -> bool {
        self.panel_mode == PanelMode::GroupTitle
    }

    /// The panel is open for a quick reply's message field.
    pub(in crate::ui) fn for_quick_reply(&self) -> bool {
        self.panel_mode == PanelMode::QuickReply
    }

    /// The panel is open for the business start page's sticker.
    pub(in crate::ui) fn for_start_page_sticker(&self) -> bool {
        self.panel_mode == PanelMode::StartPageSticker
    }

    /// The panel is open in a profile screenshot's box.
    pub(in crate::ui) fn for_profile_background(&self) -> bool {
        self.panel_mode == PanelMode::ProfileBackground
    }

    /// The panel is open over the photo or story editor.
    pub(in crate::ui) fn for_editor(&self) -> bool {
        self.panel_mode == PanelMode::Editor
    }

    /// Composing, on the emoji tab: all the send box shows of the panel.
    pub(in crate::ui) fn composing_emoji(&self) -> bool {
        self.panel_mode == PanelMode::Compose && self.tab == PanelTab::Emoji
    }

    /// The message the reaction selector picks for.
    pub(in crate::ui) fn reaction(&self) -> Option<ReactionTarget> {
        match self.panel_mode {
            PanelMode::Reaction(target) => Some(target),
            _ => None,
        }
    }

    /// Where the status selector is anchored.
    pub(in crate::ui) fn status(&self) -> Option<StatusTarget> {
        match self.panel_mode {
            PanelMode::Status(target) => Some(target),
            _ => None,
        }
    }

    /// What the open panel lists (closed: what it listed composing).
    pub(super) fn usage(&self) -> PanelUse {
        match self.panel_mode {
            PanelMode::Reaction(_) => PanelUse::Reaction,
            PanelMode::Status(_) => PanelUse::Status,
            PanelMode::Closed
            | PanelMode::Compose
            | PanelMode::GroupTitle
            | PanelMode::QuickReply
            | PanelMode::StartPageSticker => PanelUse::Compose,
            PanelMode::ProfileBackground => PanelUse::Background,
            PanelMode::Editor => PanelUse::Editor,
        }
    }

    /// Where the panel shows when it is a selector (reaction or status).
    pub(in crate::ui) fn selector_anchor(&self) -> Option<Point<Pixels>> {
        match self.panel_mode {
            PanelMode::Reaction(target) => Some(target.position),
            PanelMode::Status(target) => Some(target.position),
            PanelMode::Closed
            | PanelMode::Compose
            | PanelMode::GroupTitle
            | PanelMode::QuickReply
            | PanelMode::StartPageSticker
            | PanelMode::ProfileBackground
            | PanelMode::Editor => None,
        }
    }
}

impl QiroApp {
    /// The open panel rising from the top-right corner of a box's control,
    /// and a cover under it that closes it on a press anywhere else. The
    /// control's wrapper is `relative()`.
    pub(in crate::ui) fn media_panel_popover(
        &mut self,
        cover_id: &'static str,
        cx: &mut Context<Self>,
        close: fn(&mut Self, &mut Context<Self>),
    ) -> AnyElement {
        let panel = self.media_panel(cx);
        // The box builder has no window to size the cover by, so it reaches
        // far past any screen from the button. A press-outside listener would
        // not do: it runs before the panel's own buttons see the press.
        let cover = deferred(
            div()
                .id(cover_id)
                .absolute()
                .left(px(-10_000.))
                .top(px(-10_000.))
                .size(px(20_000.))
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| close(this, cx)),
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
                        .child(panel)
                        .with_animation(
                            "media-panel-popover-in",
                            Animation::new(crate::ui::surface_reveal::ENTER),
                            |panel, shown| panel.opacity(shown),
                        ),
                ),
        )
        .with_priority(gpui_base::POPUP_PRIORITY);
        // A point at the control's top-right corner to hang the panel from.
        div()
            .absolute()
            .top_0()
            .right_0()
            .size_0()
            .child(cover)
            .child(popup)
            .into_any_element()
    }

    /// Open a selector (reactions, statuses): its mode, on the emoji tab,
    /// from the first section. The GIF gate follows the tab, so a panel
    /// that was on the GIFs tab stops downloading them.
    pub(in crate::ui) fn enter_selector_mode(&mut self, mode: PanelMode) {
        self.set_media_panel_mode(mode);
        self.pickers.media_panel.show(PanelTab::Emoji, None);
        self.sync_gif_downloads();
    }

    /// The one writer of the panel's mode. Leaving a selector drops the
    /// rows it listed; leaving the status selector also stops resolving
    /// its choices.
    pub(in crate::ui) fn set_media_panel_mode(&mut self, mode: PanelMode) {
        let old = std::mem::replace(&mut self.pickers.media_panel.panel_mode, mode);
        // A poll option waiting for a sticker or emoji waits on the compose
        // panel: any other mode (closed, reactions, status) ends the wait.
        if !matches!(mode, PanelMode::Compose) {
            self.end_poll_option_waits();
        }
        // Opening the panel again retries a failed category strip.
        if old == PanelMode::Closed
            && let Some(session) = self.session_mut()
        {
            session.stickers.emoji.sticker_categories.clear_error();
        }
        // The reaction selector was the last user of the options it asked
        // for: it ends on a pick, a close, or the window going away.
        if let PanelMode::Reaction(target) = old
            && !matches!(mode, PanelMode::Reaction(next)
                if next.chat_id == target.chat_id && next.message_id == target.message_id)
        {
            self.forget_message_reactions(target.chat_id, target.message_id);
        }
        if old.selector() && std::mem::discriminant(&old) != std::mem::discriminant(&mode) {
            self.pickers.media_panel.key = None;
        }
        if matches!(old, PanelMode::Status(_))
            && !matches!(mode, PanelMode::Status(_))
            && let Some(live) = self.live.as_mut()
        {
            live.driver.close_emoji_status_choices();
        }
    }
}
