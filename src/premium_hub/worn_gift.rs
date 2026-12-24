//! The gift someone wears as their emoji status, asked for by a click on
//! that status (tdesktop `ResolveAndShowUniqueGift`).
use super::ReceivedGift;
use crate::ids::RequestId;

#[derive(Debug, Clone, Default, PartialEq)]
pub enum WornGiftLookup {
    #[default]
    Idle,
    /// `getUpgradedGift` is out; only its own answer opens the box.
    Loading(RequestId),
    Open(Box<ReceivedGift>),
}

impl WornGiftLookup {
    pub fn gift(&self) -> Option<&ReceivedGift> {
        match self {
            Self::Open(gift) => Some(gift),
            Self::Idle | Self::Loading(_) => None,
        }
    }

    pub fn waits_for(&self, request: RequestId) -> bool {
        matches!(self, Self::Loading(id) if *id == request)
    }
}
