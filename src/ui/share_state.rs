//! Forwarding and the share box.
#![deny(clippy::indexing_slicing)]

use super::*;
use gpui_kit::component::input::TextareaState;
use gpui_kit::*;

pub(crate) struct ShareUi {
    /// The forward being built: the selection, the share box over it, the
    /// "Reply in Another Chat" chooser over it, or
    /// the forward bar it became (`ForwardStage`).
    pub(super) forward: super::forward_stage::ForwardStage,
    /// The share box's optional comment, sent before the forwards.
    pub(super) comment_input: Entity<TextareaState>,
    pub(super) search_input: Entity<TextareaState>,
    /// What the open chat chooser hands over.
    pub(super) choosing: Option<ShareChoice>,
}

/// What a chat is being chosen for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ShareChoice {
    /// Goes to the chosen chat's composer, never sent by itself.
    Text(String),
    /// A story of the profile, sent to the chosen chat.
    Story {
        poster: qiro::ids::ChatId,
        story: i32,
    },
}

impl ShareChoice {
    #[cfg(test)]
    pub(super) fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::Story { .. } => None,
        }
    }
}

impl ShareUi {
    /// Destinations ticked in the open share box: they live in its stage
    /// (`ForwardStage::Picking`), so every way out of the box drops them.
    pub(super) fn is_ticked(&self, chat: qiro::ids::ChatId) -> bool {
        self.forward
            .ticks()
            .is_some_and(|ticks| ticks.contains(chat))
    }

    pub(super) fn tick_count(&self) -> usize {
        self.forward
            .ticks()
            .map_or(0, qiro::share_box::ShareSelection::len)
    }

    /// The one ticked destination, when exactly one is.
    pub(super) fn single_tick(&self) -> Option<qiro::ids::ChatId> {
        self.forward
            .ticks()
            .and_then(qiro::share_box::ShareSelection::single)
    }

    /// Tick or untick `chat` in the open box; nothing when no box is open.
    pub(super) fn toggle_tick(&mut self, chat: qiro::ids::ChatId) {
        if let Some(ticks) = self.forward.ticks_mut() {
            ticks.toggle(chat);
        }
    }

    pub(super) fn new(
        window: &mut Window,
        cx: &mut Context<QiroApp>,
        forward_search_input: Entity<TextareaState>,
    ) -> Self {
        let share_comment_input = QiroApp::new_share_comment_field(window, cx);
        Self {
            forward: Default::default(),
            comment_input: share_comment_input,
            search_input: forward_search_input,
            choosing: None,
        }
    }
}

impl QiroApp {
    /// The share box's inputs follow the box: once neither it nor the reply
    /// chooser (which draws the same box and types in the same search field)
    /// is open, what was typed in it goes too (per frame, in every window:
    /// `per_window_upkeep`).
    pub(super) fn sync_share_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.share.forward.picker_open() || self.reply_chooser_open() {
            return;
        }
        for input in [&self.share.comment_input, &self.share.search_input] {
            if !input.read(cx).value().is_empty() {
                input.update(cx, |input, cx| input.set_value("", window, cx));
            }
        }
    }
}

/// Nothing to say: its state is the account's only app-side.
impl super::on_screen::Farewell for ShareUi {}
