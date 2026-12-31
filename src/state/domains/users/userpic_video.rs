//! Video userpics: a peer's video photo plays wherever their userpic is
//! drawn. tdesktop does it for Premium users beside messages and in the
//! chat list only (`validateVideoUserpic`); here everyone's plays.
#![deny(clippy::indexing_slicing)]

use crate::ids::{FileId, RequestId};
use crate::state::{PhotoOwner, Session};
use crate::telegram::envelope::{ChatKind, ParsedProfilePhoto};
use std::time::{Duration, Instant};

/// What a small userpic of a user shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserpicVideo {
    /// The still photo: no video photo, or clips are off.
    Still,
    /// A video photo whose clips are not known yet: they come with the
    /// user's full info (tdesktop `updateFullForced`).
    Unknown,
    /// The clip to play, `small_animation` first.
    Clip(FileId),
}

impl Session {
    /// What `owner`'s small userpic shows. Like the profile cover, the
    /// still stays while "Autoplay GIFs" is off or data saver is on.
    pub fn userpic_video(&self, owner: PhotoOwner) -> UserpicVideo {
        let prefs = &self.settings.media_prefs;
        if !prefs.autoplay_gifs || prefs.data_saver {
            return UserpicVideo::Still;
        }
        match owner {
            PhotoOwner::User(user_id) => self.user_userpic_video(user_id),
            PhotoOwner::Chat(chat_id) => {
                if !self
                    .chats
                    .get(&chat_id.0)
                    .is_some_and(|chat| chat.photo_has_animation)
                {
                    return UserpicVideo::Still;
                }
                match self.users_state.chat_current_photos.get(&chat_id.0) {
                    Some(photo) => photo
                        .as_ref()
                        .and_then(|photo| photo.animation)
                        .map_or(UserpicVideo::Still, |clip| {
                            UserpicVideo::Clip(clip.userpic_file_id())
                        }),
                    None => UserpicVideo::Unknown,
                }
            }
        }
    }

    /// Whose video photo has its downloaded small file named `file_name`
    /// (TDLib names a photo's file after the photo). `None` for a still
    /// one's.
    pub fn video_userpic_owner(&self, file_name: &std::ffi::OsStr) -> Option<PhotoOwner> {
        let is_it = |file: Option<i32>| {
            file.and_then(|id| self.media.files.get(&id))
                .and_then(|file| file.usable_path())
                .is_some_and(|path| std::path::Path::new(path).file_name() == Some(file_name))
        };
        let user = self
            .users
            .values()
            .find(|user| user.photo_has_animation && is_it(Some(user.photo_small_file_id)))
            .map(|user| PhotoOwner::User(user.id));
        user.or_else(|| {
            self.chats
                .values()
                .find(|chat| chat.photo_has_animation && is_it(chat.photo_file_id))
                .map(|chat| match chat.kind {
                    ChatKind::Private { user_id } => PhotoOwner::User(user_id.0),
                    _ => PhotoOwner::Chat(chat.id),
                })
        })
    }

    fn user_userpic_video(&self, user_id: i64) -> UserpicVideo {
        let Some(user) = self.users.get(&user_id) else {
            return UserpicVideo::Still;
        };
        if !user.photo_has_animation || user.photo_id == 0 {
            return UserpicVideo::Still;
        }
        match self.current_full_photo(user_id, user.photo_id) {
            Some(photo) => photo.animation.map_or(UserpicVideo::Still, |clip| {
                UserpicVideo::Clip(clip.userpic_file_id())
            }),
            None => UserpicVideo::Unknown,
        }
    }

    /// The full `chatPhoto` of the user's current photo, from their full
    /// info: the personal, main or public photo with that id.
    fn current_full_photo(&self, user_id: i64, photo_id: i64) -> Option<&ParsedProfilePhoto> {
        let extras = &self.user_full_info(user_id)?.extras;
        [&extras.personal_photo, &extras.photo, &extras.public_photo]
            .into_iter()
            .flatten()
            .find(|photo| photo.id == photo_id)
    }

    /// Whether the user's full info should be asked for now to learn the
    /// clips of their current photo: once per photo while the ask is out
    /// or answered (an answer that still lacks the clip never loops), and
    /// again once a failed ask has waited out [`USERPIC_INFO_RETRY`] or an
    /// ask's request is gone with no answer.
    pub fn userpic_full_info_due(&self, user_id: i64, now: Instant) -> bool {
        if self.userpic_video(PhotoOwner::User(user_id)) != UserpicVideo::Unknown {
            return false;
        }
        let photo_id = self.users.get(&user_id).map_or(0, |user| user.photo_id);
        match self.users_state.userpic_full_info.get(&user_id) {
            Some(ask) if ask.photo_id == photo_id => match ask.stage {
                UserpicInfoStage::Asked { request } => self.requests.get(request).is_none(),
                UserpicInfoStage::Answered => false,
                UserpicInfoStage::Failed { until } => now >= until,
            },
            _ => true,
        }
    }

    /// The ask for the user's current photo went out under `request`.
    pub fn userpic_full_info_sent(&mut self, user_id: i64, request: RequestId) {
        let photo_id = self.users.get(&user_id).map_or(0, |user| user.photo_id);
        self.users_state.userpic_full_info.insert(
            user_id,
            UserpicInfoAsk {
                photo_id,
                stage: UserpicInfoStage::Asked { request },
            },
        );
    }

    /// `request` came back with the full info (whether or not it names the
    /// clip): its ask is over, and it is not repeated.
    pub fn userpic_full_info_answered(&mut self, request: RequestId) {
        if let Some(ask) = self.userpic_ask_of(request) {
            ask.stage = UserpicInfoStage::Answered;
        }
    }

    /// `request` came back with an error: the ask is repeated once
    /// [`USERPIC_INFO_RETRY`] has passed, not on every frame.
    pub fn userpic_full_info_failed(&mut self, request: RequestId, now: Instant) {
        if let Some(ask) = self.userpic_ask_of(request) {
            ask.stage = UserpicInfoStage::Failed {
                until: now.checked_add(USERPIC_INFO_RETRY).unwrap_or(now),
            };
        }
    }

    fn userpic_ask_of(&mut self, request: RequestId) -> Option<&mut UserpicInfoAsk> {
        self.users_state.userpic_full_info.values_mut().find(
            |ask| matches!(ask.stage, UserpicInfoStage::Asked { request: asked } if asked == request),
        )
    }
}

/// How long a refused ask for a video userpic's clips waits before the
/// next draw asks again.
pub const USERPIC_INFO_RETRY: Duration = Duration::from_secs(60);

/// A user's ask for the clips of their video userpic, for the photo it
/// was made for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UserpicInfoAsk {
    pub photo_id: i64,
    pub stage: UserpicInfoStage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserpicInfoStage {
    /// `getUserFullInfo` is out under this request.
    Asked { request: RequestId },
    /// It answered; the photo's clips are known or the server has none.
    Answered,
    /// It failed: asked again once `until` has passed.
    Failed { until: Instant },
}
