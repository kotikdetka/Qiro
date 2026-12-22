//! Right-click menu of a story in the strip above the chat list (pure,
//! no UI).
//!
//! Telegram Desktop's `FillSourceMenu` (`dialogs/ui/dialogs_stories_content.cpp`)
//! offers, for another peer's stories: Send Message / Open Group / Open
//! Channel, View profile / group info / channel info, and "Hide Stories"
//! or "Unhide Stories" depending on which story list the peer is in. The
//! mute entry is an addition: TDLib keeps story notifications as a
//! per-chat setting (`mute_stories`), so the menu can flip it.
//!
//! Story posting adds its entries first, as tdesktop does: Stop uploading
//! for a post still on its way, Try Again and Remove for each failed one,
//! Post Story for a channel the user may post to, and for the user's own
//! stories Drafts and Return Story button.
#![deny(clippy::indexing_slicing)]

use crate::lang::{keys, tr};
use crate::state::UploadId;
use crate::telegram::envelope::ChatKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoryMenuAction {
    /// Open the chat.
    Open,
    /// Open the profile or group / channel info.
    Profile,
    /// The Stealth Mode box, which opens the stories once it is on;
    /// `locked` marks the entry for an account that cannot turn it on.
    ViewAnonymously { locked: bool },
    /// Move the poster's stories to the archive list, or back.
    ToggleHidden,
    /// Mute or unmute story notifications of the chat.
    ToggleMute,
    /// Ask to stop the post on its way (`lng_story_sure_stop_title`).
    StopUpload(UploadId),
    /// Send a failed post again.
    RetryUpload(UploadId),
    /// Forget a failed post.
    RemoveUpload(UploadId),
    /// Post a story to this channel.
    PostStory,
    /// The drafts box.
    Drafts,
    /// Show the Add Story button beside the search field again.
    ReturnAddStory,
    /// The user's own story page (posted stories and the archive).
    MyStories,
}

/// What story posting adds to the menu of one poster.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PostingFacts {
    /// The newest post to it still on its way.
    pub uploading: Option<UploadId>,
    /// Its failed posts, oldest first.
    pub failed: Vec<UploadId>,
    /// Another chat (a channel) the user may post stories to.
    pub can_post: bool,
    /// The user's own: there are local drafts.
    pub has_drafts: bool,
    /// The user's own: the Add Story button was hidden.
    pub add_story_hidden: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoryMenuItem {
    pub action: StoryMenuAction,
    pub label: &'static str,
}

pub struct StoryMenuFacts<'a> {
    pub kind: &'a ChatKind,
    /// The poster is the account itself: its menu has the story page.
    pub is_self: bool,
    /// The poster's stories are in the archive list.
    pub hidden: bool,
    /// Story notifications of the chat are muted.
    pub muted: bool,
    pub stealth: Option<crate::story_stealth::StealthEntry>,
    pub posting: PostingFacts,
}

pub fn story_menu(facts: &StoryMenuFacts<'_>) -> Vec<StoryMenuItem> {
    let item = |action, label| StoryMenuItem { action, label };
    let (open, profile) = match facts.kind {
        ChatKind::Supergroup {
            is_channel: true, ..
        } => (
            tr(keys::Q_CORE_OPEN_CHANNEL),
            tr(keys::Q_CHATLIST_CHANNEL_INFO),
        ),
        ChatKind::Supergroup { .. } | ChatKind::BasicGroup { .. } => {
            (tr(keys::Q_CORE_OPEN_GROUP), tr(keys::Q_CHATLIST_GROUP_INFO))
        }
        _ => (
            tr(keys::PROFILE_SEND_MESSAGE),
            tr(keys::CONTEXT_VIEW_PROFILE),
        ),
    };
    let posting = &facts.posting;
    let mut items = Vec::new();
    if let Some(id) = posting.uploading {
        items.push(item(
            StoryMenuAction::StopUpload(id),
            tr(keys::STORY_SURE_STOP_TITLE),
        ));
    }
    for &id in &posting.failed {
        items.push(item(
            StoryMenuAction::RetryUpload(id),
            tr(keys::STORY_UPLOAD_RETRY),
        ));
        items.push(item(
            StoryMenuAction::RemoveUpload(id),
            tr(keys::STORY_UPLOAD_CANCEL),
        ));
    }
    if !facts.is_self && posting.can_post {
        items.push(item(
            StoryMenuAction::PostStory,
            tr(keys::STORY_POST_BUTTON),
        ));
    }
    if facts.is_self {
        // tdesktop: Drafts, Story Archive and Posted Stories; Qiro's story
        // page holds both lists.
        if posting.has_drafts {
            items.push(item(StoryMenuAction::Drafts, tr(keys::STORY_DRAFTS_BUTTON)));
        }
        items.push(item(StoryMenuAction::MyStories, tr(keys::STORIES_MY_TITLE)));
        if posting.add_story_hidden {
            items.push(item(
                StoryMenuAction::ReturnAddStory,
                tr(keys::PROFILE_ACTION_RETURN_STORY_BUTTON),
            ));
        }
        return items;
    }
    items.push(item(StoryMenuAction::Open, open));
    items.push(item(StoryMenuAction::Profile, profile));
    if let Some(entry) = facts.stealth {
        items.push(item(
            StoryMenuAction::ViewAnonymously {
                locked: entry.locked,
            },
            crate::lang::tr(crate::lang::keys::STORIES_VIEW_ANONYMOUSLY),
        ));
    }
    items.push(item(
        StoryMenuAction::ToggleHidden,
        if facts.hidden {
            tr(keys::Q_CORE_UNHIDE_STORIES)
        } else {
            tr(keys::Q_EXTRAS_HIDE_STORIES)
        },
    ));
    items.push(item(
        StoryMenuAction::ToggleMute,
        if facts.muted {
            tr(keys::Q_CORE_UNMUTE_STORIES)
        } else {
            tr(keys::Q_CORE_MUTE_STORIES)
        },
    ));
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::UserId;

    fn labels(kind: ChatKind, is_self: bool, hidden: bool, muted: bool) -> Vec<&'static str> {
        story_menu(&StoryMenuFacts {
            kind: &kind,
            is_self,
            hidden,
            muted,
            stealth: None,
            posting: PostingFacts::default(),
        })
        .iter()
        .map(|i| i.label)
        .collect()
    }

    #[test]
    fn user_menu() {
        let user = ChatKind::Private { user_id: UserId(5) };
        assert_eq!(
            labels(user, false, false, false),
            [
                "Send Message",
                "View profile",
                "Hide stories",
                "Mute stories"
            ]
        );
    }

    #[test]
    fn hidden_and_muted_flip_the_toggles() {
        let user = ChatKind::Private { user_id: UserId(5) };
        let l = labels(user, false, true, true);
        assert_eq!(l[2], "Unhide Stories");
        assert_eq!(l[3], "Unmute stories");
    }

    #[test]
    fn channel_and_group_wording() {
        let channel = ChatKind::Supergroup {
            supergroup_id: 1,
            is_channel: true,
        };
        let group = ChatKind::Supergroup {
            supergroup_id: 2,
            is_channel: false,
        };
        let basic = ChatKind::BasicGroup { basic_group_id: 3 };
        assert_eq!(
            labels(channel, false, false, false)[..2],
            ["Open Channel", "View channel info"]
        );
        assert_eq!(
            labels(group, false, false, false)[..2],
            ["Open Group", "View group info"]
        );
        assert_eq!(
            labels(basic, false, false, false)[..2],
            ["Open Group", "View group info"]
        );
    }

    #[test]
    fn unread_stories_of_a_user_offer_view_anonymously() {
        let user = ChatKind::Private { user_id: UserId(5) };
        let items = story_menu(&StoryMenuFacts {
            kind: &user,
            is_self: false,
            hidden: false,
            muted: false,
            stealth: Some(crate::story_stealth::StealthEntry { locked: true }),
            posting: PostingFacts::default(),
        });
        let labels: Vec<_> = items.iter().map(|i| i.label).collect();
        assert_eq!(
            labels,
            [
                "Send Message",
                "View profile",
                "View Anonymously",
                "Hide stories",
                "Mute stories"
            ]
        );
        assert_eq!(
            items.get(2).map(|i| i.action),
            Some(StoryMenuAction::ViewAnonymously { locked: true })
        );
    }

    #[test]
    fn own_stories_open_the_story_page() {
        let me = ChatKind::Private { user_id: UserId(1) };
        assert_eq!(labels(me, true, false, false), ["Posted Stories"]);
    }

    #[test]
    fn posting_entries_come_first() {
        let me = ChatKind::Private { user_id: UserId(1) };
        let items = story_menu(&StoryMenuFacts {
            kind: &me,
            is_self: true,
            hidden: false,
            muted: false,
            stealth: None,
            posting: PostingFacts {
                uploading: Some(UploadId(3)),
                failed: vec![UploadId(1)],
                can_post: true,
                has_drafts: true,
                add_story_hidden: true,
            },
        });
        let actions: Vec<_> = items.iter().map(|i| i.action).collect();
        assert_eq!(
            actions,
            [
                StoryMenuAction::StopUpload(UploadId(3)),
                StoryMenuAction::RetryUpload(UploadId(1)),
                StoryMenuAction::RemoveUpload(UploadId(1)),
                StoryMenuAction::Drafts,
                StoryMenuAction::MyStories,
                StoryMenuAction::ReturnAddStory,
            ],
            "your own stories are not posted to with Post Story"
        );

        let channel = ChatKind::Supergroup {
            supergroup_id: 1,
            is_channel: true,
        };
        let items = story_menu(&StoryMenuFacts {
            kind: &channel,
            is_self: false,
            hidden: false,
            muted: false,
            stealth: None,
            posting: PostingFacts {
                can_post: true,
                has_drafts: true,
                ..PostingFacts::default()
            },
        });
        assert_eq!(
            items.first().map(|i| i.action),
            Some(StoryMenuAction::PostStory)
        );
        assert!(!items.iter().any(|i| i.action == StoryMenuAction::Drafts));
    }
}
