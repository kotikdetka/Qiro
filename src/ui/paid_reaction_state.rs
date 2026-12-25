//! The Star reaction box's state (`paid_reaction_ui.rs`).
#![deny(clippy::indexing_slicing)]

use gpui_kit::component::slider::SliderState;
use gpui_kit::*;
use qiro::ids::{ChatId, MessageId};

/// The open box: how many Stars, and who they show as.
pub(crate) struct PaidBox {
    pub(super) chat_id: ChatId,
    pub(super) message_id: MessageId,
    pub(super) amount: i64,
    /// How the Stars show in Top Senders.
    pub(super) sender: qiro::paid_reaction::PaidSender,
    /// How the Stars already sent to the message show; `None` before the
    /// first ones.
    pub(super) shown_as: Option<qiro::paid_reaction::PaidSender>,
    pub(super) slider: Entity<SliderState>,
    /// Why the last Send was refused or could not go out; the box stays
    /// open with it.
    pub(super) error: Option<String>,
}

pub(crate) struct PaidReactionUi {
    pub(super) boxed: Option<PaidBox>,
}

impl crate::ui::on_screen::Farewell for PaidReactionUi {}

impl PaidReactionUi {
    pub(super) fn new() -> Self {
        Self { boxed: None }
    }
}
