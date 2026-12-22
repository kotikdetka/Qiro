//! Voice chat, video chat and live stream links
//! (`parity:deeplink-voice-chat`).
//!
//! tdesktop `SessionNavigation::joinVoiceChatFromLink`: a `?voicechat=`,
//! `?videochat=` or `?livestream=` link on a public group or channel opens
//! that chat, then looks at its call. With no call the toast says the link is
//! invalid or expired; with one, the join confirmation
//! (`JoinConfirm::Always`) is shown and the link's hash goes out with the
//! join. Qiro shows the call's join screen, whose Join button is the
//! confirmation, and sends the hash with `joinVideoChat`. Nothing joins until
//! that click, so the microphone never opens unasked.
//!
//! This module decides what the link does and holds the hash; the driver
//! (`connect::group_calls::link`) fetches the call.
#![deny(clippy::indexing_slicing)]

use crate::ids::RequestId;
use crate::lang::{keys, tr, tr_with};
use crate::telegram::envelope::ChatKind;

/// tdesktop `lng_group_invite_bad_link`.
pub fn bad_link_note() -> &'static str {
    tr(keys::Q_CORE_BAD_LINK_NOTE)
}

/// What a call link does once its chat is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallLinkStep {
    /// Not a group or channel (tdesktop only follows the hash for
    /// channels): the chat just opens.
    JustOpen,
    /// The chat has no call to join.
    NoCall,
    /// The call is already joined here.
    AlreadyJoined,
    /// Another call (a private one, or a call in another chat) is on.
    OtherCallOn,
    /// Fetch the call and show its join screen with the hash.
    Offer { group_call_id: i32 },
}

/// The call that is tracked or in use right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurrentCall {
    pub group_call_id: i32,
    /// The person is in the call, not merely looking at it: joined,
    /// reconnecting after a network loss, or its join is in flight.
    pub in_call: bool,
}

/// Decide what a call link does. `video_chat` is the chat's group call id,
/// `current` the tracked group call, and `private_call` says a 1:1 call is
/// on.
pub fn plan(
    kind: &ChatKind,
    video_chat: Option<i32>,
    current: Option<CurrentCall>,
    private_call: bool,
    mode: OfferMode,
) -> CallLinkStep {
    // A link's hash is only followed for supergroups and channels; the
    // Calls tab lists basic groups' calls too.
    let follows = match mode {
        OfferMode::OpenScreen => matches!(kind, ChatKind::Supergroup { .. }),
        OfferMode::Join => matches!(
            kind,
            ChatKind::Supergroup { .. } | ChatKind::BasicGroup { .. }
        ),
    };
    if !follows {
        return CallLinkStep::JustOpen;
    }
    let Some(id) = video_chat.filter(|id| *id != 0) else {
        return CallLinkStep::NoCall;
    };
    if private_call {
        return CallLinkStep::OtherCallOn;
    }
    match current {
        Some(call) if call.group_call_id == id && call.in_call => CallLinkStep::AlreadyJoined,
        Some(call) if call.in_call => CallLinkStep::OtherCallOn,
        _ => CallLinkStep::Offer { group_call_id: id },
    }
}

/// The line shown for a step that does not offer the call.
pub fn step_note(step: CallLinkStep, live_stream: bool) -> Option<String> {
    let what = if live_stream {
        tr(keys::Q_CORE_LIVE_STREAM)
    } else {
        tr(keys::Q_CORE_VOICE_CHAT)
    };
    match step {
        CallLinkStep::JustOpen | CallLinkStep::Offer { .. } => None,
        CallLinkStep::NoCall => Some(bad_link_note().into()),
        CallLinkStep::AlreadyJoined => Some(tr_with(
            keys::Q_CORE_YOU_ARE_ALREADY_IN_THIS,
            &[("what", &what.to_string())],
        )),
        // Busy: no note; the leave confirmation box answers it
        // (`CallLinkConfirm`).
        CallLinkStep::OtherCallOn => None,
    }
}

/// What the viewer is in now, when a call link arrives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaveKind {
    /// A 1:1 call.
    PrivateCall,
    /// A group call in a group (`current_is_channel` false) or channel.
    GroupCall { current_is_channel: bool },
}

/// tdesktop `Instance::confirmLeaveCurrent`: the question before leaving the
/// current call for the one a link offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallLinkConfirm {
    pub chat_id: i64,
    pub invite_hash: String,
    pub live_stream: bool,
    pub target_is_channel: bool,
    pub leave: LeaveKind,
    /// What the offer does once the old call ends.
    pub mode: OfferMode,
}

/// What an offered call does once it is tracked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfferMode {
    /// A call link: the call screen opens and its Join button joins (a
    /// stream joins in its window).
    OpenScreen,
    /// The Calls tab's Join: the call is joined whatever its kind.
    Join,
}

impl CallLinkConfirm {
    pub fn text(&self) -> &'static str {
        match (self.leave, self.target_is_channel) {
            (LeaveKind::PrivateCall, false) => tr(keys::CALL_LEAVE_TO_OTHER_SURE),
            (LeaveKind::PrivateCall, true) => tr(keys::CALL_LEAVE_TO_OTHER_SURE_CHANNEL),
            (
                LeaveKind::GroupCall {
                    current_is_channel: false,
                },
                false,
            ) => tr(keys::GROUP_CALL_LEAVE_TO_OTHER_SURE),
            (
                LeaveKind::GroupCall {
                    current_is_channel: false,
                },
                true,
            ) => tr(keys::GROUP_CALL_LEAVE_TO_OTHER_SURE_CHANNEL),
            (
                LeaveKind::GroupCall {
                    current_is_channel: true,
                },
                false,
            ) => tr(keys::GROUP_CALL_LEAVE_CHANNEL_TO_OTHER_SURE),
            (
                LeaveKind::GroupCall {
                    current_is_channel: true,
                },
                true,
            ) => tr(keys::GROUP_CALL_LEAVE_CHANNEL_TO_OTHER_SURE_CHANNEL),
        }
    }

    /// The confirm button (`lng_call_bar_hangup`, `lng_group_call_leave`).
    pub fn button(&self) -> &'static str {
        match self.leave {
            LeaveKind::PrivateCall => tr(keys::CALL_BAR_HANGUP),
            LeaveKind::GroupCall { .. } => tr(keys::GROUP_CALL_LEAVE),
        }
    }
}

/// A confirmed link waiting for the call it replaces to end. It is dropped
/// when that call's leave fails, or when another call takes its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallLinkLeaving {
    pub link: CallLinkConfirm,
    /// The call being left: a private call's id, or a group call's.
    pub leaving: LeavingCall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeavingCall {
    /// A private call, left by the hang-up sent as `request`: its refusal
    /// (matched by the request) drops the link waiting for the call.
    Private {
        call_id: i32,
        request: RequestId,
    },
    Group(i32),
}

/// The call a confirmed link offered once the old one ended, for the UI to
/// note (a stream opens in its window, the note says what opens).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OfferedCallLink {
    pub group_call_id: i32,
    pub live_stream: bool,
    pub mode: OfferMode,
}

/// Where a call link is: one stage, since each follows the last (asked,
/// waiting for the old call to end, offered, kept for the join).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum CallLinkStage {
    #[default]
    Idle,
    /// The question to leave the running call.
    Confirm(CallLinkConfirm),
    /// Confirmed; offered once the old call has ended.
    Leaving(CallLinkLeaving),
    /// What the offer found, until the UI takes it; the link's hash waits
    /// for the join.
    Offered {
        offered: OfferedCallLink,
        link: PendingCallLink,
    },
    /// The call the link offered is fetched; its hash goes out with the
    /// join. Left by leaving the call, or the fetch failing.
    Joinable(PendingCallLink),
}

impl CallLinkStage {
    pub fn confirm(&self) -> Option<&CallLinkConfirm> {
        match self {
            Self::Confirm(confirm) => Some(confirm),
            _ => None,
        }
    }

    /// The question's link; any other stage stays as it is.
    pub fn take_confirm(&mut self) -> Option<CallLinkConfirm> {
        match std::mem::take(self) {
            Self::Confirm(confirm) => Some(confirm),
            other => {
                *self = other;
                None
            }
        }
    }

    /// The offered call, once; its hash stays for the join. Any other
    /// stage stays as it is.
    pub fn take_offered(&mut self) -> Option<OfferedCallLink> {
        match std::mem::take(self) {
            Self::Offered { offered, link } => {
                *self = Self::Joinable(link);
                Some(offered)
            }
            other => {
                *self = other;
                None
            }
        }
    }

    /// The hash to send with a join of `group_call_id` (empty for any
    /// other call).
    pub fn hash_for(&self, group_call_id: i32) -> &str {
        match self {
            Self::Joinable(link) | Self::Offered { link, .. }
                if link.group_call_id == group_call_id =>
            {
                &link.invite_hash
            }
            _ => "",
        }
    }

    /// The call is left (or could not be fetched): its hash goes, a
    /// question or wait for another link stays. `group_call_id` limits it
    /// to one call.
    pub fn forget_hash(&mut self, group_call_id: Option<i32>) {
        if let Self::Joinable(link) | Self::Offered { link, .. } = self
            && group_call_id.is_none_or(|id| id == link.group_call_id)
        {
            *self = Self::Idle;
        }
    }

    /// The account is left: a question or wait is abandoned (it must not
    /// open a join screen after switching back), the hash is kept.
    pub fn abandon(&mut self) {
        *self = match std::mem::take(self) {
            Self::Offered { link, .. } => Self::Joinable(link),
            Self::Joinable(link) => Self::Joinable(link),
            Self::Idle | Self::Confirm(_) | Self::Leaving(_) => Self::Idle,
        };
    }

    /// The link waiting for the call left by hang-up `request` is dropped
    /// (the hang-up failed).
    pub fn drop_waiting_for(&mut self, request: RequestId) {
        if matches!(
            self,
            Self::Leaving(CallLinkLeaving {
                leaving: LeavingCall::Private { request: sent, .. },
                ..
            }) if *sent == request
        ) {
            *self = Self::Idle;
        }
    }
}

/// The invite hash of the call a link offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingCallLink {
    pub group_call_id: i32,
    pub invite_hash: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel() -> ChatKind {
        ChatKind::Supergroup {
            supergroup_id: 1,
            is_channel: true,
        }
    }

    fn call(id: i32) -> i32 {
        id
    }

    #[test]
    fn the_calls_tab_offers_a_basic_groups_call_a_link_does_not() {
        let basic = ChatKind::BasicGroup { basic_group_id: 3 };
        assert_eq!(
            plan(&basic, Some(call(4)), None, false, OfferMode::OpenScreen),
            CallLinkStep::JustOpen
        );
        assert_eq!(
            plan(&basic, Some(call(4)), None, false, OfferMode::Join),
            CallLinkStep::Offer { group_call_id: 4 }
        );
    }

    #[test]
    fn only_groups_and_channels_follow_the_link() {
        let user = ChatKind::Private {
            user_id: crate::ids::UserId(5),
        };
        assert_eq!(
            plan(&user, Some(call(4)), None, false, OfferMode::OpenScreen),
            CallLinkStep::JustOpen
        );
    }

    #[test]
    fn no_call_is_a_bad_link() {
        assert_eq!(
            plan(&channel(), None, None, false, OfferMode::OpenScreen),
            CallLinkStep::NoCall
        );
        assert_eq!(
            plan(
                &channel(),
                Some(call(0)),
                None,
                false,
                OfferMode::OpenScreen
            ),
            CallLinkStep::NoCall
        );
        assert_eq!(
            step_note(CallLinkStep::NoCall, false).as_deref(),
            Some(bad_link_note())
        );
    }

    #[test]
    fn a_call_is_offered_not_joined() {
        assert_eq!(
            plan(
                &channel(),
                Some(call(4)),
                None,
                false,
                OfferMode::OpenScreen
            ),
            CallLinkStep::Offer { group_call_id: 4 }
        );
        // The same call tracked but not joined yet still gets the offer.
        let tracked = CurrentCall {
            group_call_id: 4,
            in_call: false,
        };
        assert_eq!(
            plan(
                &channel(),
                Some(call(4)),
                Some(tracked),
                false,
                OfferMode::OpenScreen
            ),
            CallLinkStep::Offer { group_call_id: 4 }
        );
    }

    #[test]
    fn a_running_call_blocks_the_offer() {
        let in_call = |id| CurrentCall {
            group_call_id: id,
            in_call: true,
        };
        assert_eq!(
            plan(
                &channel(),
                Some(call(4)),
                Some(in_call(4)),
                false,
                OfferMode::OpenScreen
            ),
            CallLinkStep::AlreadyJoined
        );
        assert_eq!(
            plan(
                &channel(),
                Some(call(4)),
                Some(in_call(9)),
                false,
                OfferMode::OpenScreen
            ),
            CallLinkStep::OtherCallOn
        );
        assert_eq!(
            plan(&channel(), Some(call(4)), None, true, OfferMode::OpenScreen),
            CallLinkStep::OtherCallOn
        );
        assert_eq!(step_note(CallLinkStep::OtherCallOn, true), None);
    }

    #[test]
    fn the_confirmation_names_what_is_left() {
        let ask = |leave, target_is_channel| CallLinkConfirm {
            chat_id: 1,
            invite_hash: String::new(),
            live_stream: target_is_channel,
            target_is_channel,
            leave,
            mode: OfferMode::OpenScreen,
        };
        let private = ask(LeaveKind::PrivateCall, false);
        assert_eq!(private.button(), "End call");
        assert!(private.text().starts_with("End your active call"));
        let from_channel = ask(
            LeaveKind::GroupCall {
                current_is_channel: true,
            },
            true,
        );
        assert_eq!(from_channel.button(), "Leave");
        assert!(from_channel.text().contains("live stream in this channel"));
        let to_group = ask(
            LeaveKind::GroupCall {
                current_is_channel: false,
            },
            false,
        );
        assert!(to_group.text().ends_with("join this video chat?"));
    }

    #[test]
    fn the_hash_only_goes_with_its_own_call() {
        let stage = CallLinkStage::Joinable(PendingCallLink {
            group_call_id: 4,
            invite_hash: "abc".into(),
        });
        assert_eq!(stage.hash_for(4), "abc");
        assert_eq!(stage.hash_for(5), "");
        assert_eq!(CallLinkStage::Idle.hash_for(4), "");
    }
}
