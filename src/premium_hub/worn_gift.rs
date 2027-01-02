//! The gift someone wears as their emoji status, asked for by a click on
//! that status (tdesktop `ResolveAndShowUniqueGift`), or the gift of a chat
//! message, asked for by its View button (tdesktop `OpenStarGiftLink`).
use super::ReceivedGift;
use crate::ids::RequestId;

#[derive(Debug, Clone, Default, PartialEq)]
pub enum WornGiftLookup {
    #[default]
    Idle,
    /// `getUpgradedGift` is out; only its own answer opens the box.
    Loading(RequestId),
    /// `getReceivedGift` is out for the gift of a message; should it fail,
    /// the box shows what the message itself says.
    Message {
        request: RequestId,
        gift: Box<ReceivedGift>,
    },
    Open(Box<ReceivedGift>),
}

impl WornGiftLookup {
    pub fn gift(&self) -> Option<&ReceivedGift> {
        match self {
            Self::Open(gift) => Some(gift),
            Self::Idle | Self::Loading(_) | Self::Message { .. } => None,
        }
    }

    pub fn waits_for(&self, request: RequestId) -> bool {
        matches!(self, Self::Loading(id) if *id == request)
    }

    /// The message's gift that `request` was about; the wait is over.
    pub fn take_message(&mut self, request: RequestId) -> Option<Box<ReceivedGift>> {
        match std::mem::take(self) {
            Self::Message { request: id, gift } if id == request => Some(gift),
            other => {
                *self = other;
                None
            }
        }
    }
}
