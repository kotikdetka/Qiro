//! Stories on their way out (tdesktop `Api::Stories::uploads`,
//! `api/api_stories.cpp`). A pressed Post closes the composer at once and
//! the post goes on in the stories strip: the poster's avatar shows the
//! upload's progress, a hover offers to stop it, a failed one offers Try
//! Again and Remove, and a finished one turns into the poster's own unread
//! story.
//!
//! Each post is one [`StoryUpload`] whose [`UploadStage`] names the request
//! it waits for, so an answer moves only the post that asked for it.
#![deny(clippy::indexing_slicing)]

use crate::ids::{ChatId, RequestId};
use serde_json::Value;

/// One post, kept across its retries (tdesktop `StoryUpload::id`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UploadId(pub u64);

/// Where a post stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UploadStage {
    /// `postStory` is out; TDLib has not made the story yet.
    Sending { request: RequestId },
    /// TDLib made the story `story_id` (a temporary id) and sends its media.
    Uploading { request: RequestId, story_id: i32 },
    /// Stop was confirmed: `deleteStory` (`request`) cancels the upload of
    /// `story_id`. Its error puts the post back to `Uploading`; `post` is
    /// the answered `postStory` it goes back to.
    Stopping {
        request: RequestId,
        post: RequestId,
        story_id: i32,
    },
    /// Live as `story_id`: the strip plays the finish and then forgets it.
    Posted { story_id: i32 },
    /// Refused or lost; Try Again sends the same post again.
    Failed { message: String },
}

/// A post on its way out.
#[derive(Debug, Clone, PartialEq)]
pub struct StoryUpload {
    pub id: UploadId,
    /// The chat it is posted to: the user's own, or a channel.
    pub poster: ChatId,
    /// The `postStory` request as sent, without `@extra`: Try Again sends
    /// it again unchanged.
    pub post: Value,
    pub stage: UploadStage,
    /// The local draft it was posted from: the strip deletes it once the
    /// story is live (tdesktop `StoryUpload::draftId`).
    pub draft: Option<u64>,
}

impl StoryUpload {
    /// The `postStory` this post waits for, while it waits for one.
    fn post_request(&self) -> Option<RequestId> {
        match self.stage {
            UploadStage::Sending { request } | UploadStage::Uploading { request, .. } => {
                Some(request)
            }
            _ => None,
        }
    }

    /// The temporary story TDLib made for it, while it uploads.
    pub fn uploading_story(&self) -> Option<i32> {
        match self.stage {
            UploadStage::Uploading { story_id, .. } | UploadStage::Stopping { story_id, .. } => {
                Some(story_id)
            }
            _ => None,
        }
    }

    /// Still going: neither posted nor failed.
    pub fn is_active(&self) -> bool {
        matches!(
            self.stage,
            UploadStage::Sending { .. }
                | UploadStage::Uploading { .. }
                | UploadStage::Stopping { .. }
        )
    }

    /// The strip may offer Stop for it (tdesktop shows the cancel only for
    /// an upload that has not failed).
    pub fn can_stop(&self) -> bool {
        matches!(self.stage, UploadStage::Uploading { .. })
    }
}

/// The account's posts on their way out, oldest first.
#[derive(Debug, Clone, Default)]
pub struct StoryUploads {
    list: Vec<StoryUpload>,
    next: u64,
}

impl StoryUploads {
    pub fn list(&self) -> &[StoryUpload] {
        &self.list
    }

    pub fn get(&self, id: UploadId) -> Option<&StoryUpload> {
        self.list.iter().find(|upload| upload.id == id)
    }

    /// The newest post to `poster`: the one its avatar shows.
    pub fn latest_for(&self, poster: ChatId) -> Option<&StoryUpload> {
        self.list
            .iter()
            .rev()
            .find(|upload| upload.poster == poster)
    }

    /// The newest post to `poster` that is still going.
    pub fn active_for(&self, poster: ChatId) -> Option<&StoryUpload> {
        self.list
            .iter()
            .rev()
            .find(|upload| upload.poster == poster && upload.is_active())
    }

    /// Any post still going (tdesktop `Stories::posting`, asked before a
    /// log-out or quit).
    pub fn posting(&self) -> bool {
        self.list.iter().any(StoryUpload::is_active)
    }

    /// `postStory` (`request`) went out for `poster`.
    pub fn begin(&mut self, poster: ChatId, post: Value, request: RequestId) -> UploadId {
        self.next += 1;
        let id = UploadId(self.next);
        self.list.push(StoryUpload {
            id,
            poster,
            post: without_extra(post),
            stage: UploadStage::Sending { request },
            draft: None,
        });
        id
    }

    /// The post that `postStory` (`request`) sent came from draft `draft`.
    pub fn set_draft(&mut self, request: RequestId, draft: u64) {
        if let Some(upload) = self
            .list
            .iter_mut()
            .find(|upload| upload.post_request() == Some(request))
        {
            upload.draft = Some(draft);
        }
    }

    /// Try Again sent the post `id` again as `request`.
    pub fn resent(&mut self, id: UploadId, request: RequestId) {
        if let Some(upload) = self.find_mut(id) {
            upload.stage = UploadStage::Sending { request };
        }
    }

    /// The `postStory` answer: TDLib made the story `story_id`.
    pub fn made(&mut self, request: RequestId, story_id: i32) {
        if let Some(upload) = self
            .list
            .iter_mut()
            .find(|upload| upload.post_request() == Some(request))
        {
            upload.stage = UploadStage::Uploading { request, story_id };
        }
    }

    /// `postStory` (`request`) failed before TDLib made a story.
    pub fn refused(&mut self, request: RequestId, message: String) {
        if let Some(upload) = self
            .list
            .iter_mut()
            .find(|upload| upload.post_request() == Some(request))
        {
            upload.stage = UploadStage::Failed { message };
        }
    }

    /// `updateStoryPostSucceeded`: the temporary story `old_story_id` of
    /// `poster` is live as `story_id`.
    pub fn succeeded(&mut self, poster: ChatId, old_story_id: i32, story_id: i32) {
        if let Some(upload) = self.uploading_mut(poster, old_story_id) {
            upload.stage = UploadStage::Posted { story_id };
        }
    }

    /// `updateStoryPostFailed`: the temporary story `story_id` of `poster`
    /// was not posted. A post being stopped is gone, as asked.
    pub fn post_failed(&mut self, poster: ChatId, story_id: i32, message: String) {
        let Some(upload) = self.uploading_mut(poster, story_id) else {
            return;
        };
        if matches!(upload.stage, UploadStage::Stopping { .. }) {
            let id = upload.id;
            self.remove(id);
        } else {
            upload.stage = UploadStage::Failed { message };
        }
    }

    /// `updateStoryDeleted` for `story_id` of `poster`: a post stopped (here
    /// or on another client) is gone.
    pub fn deleted(&mut self, poster: ChatId, story_id: i32) {
        if let Some(id) = self.uploading_mut(poster, story_id).map(|upload| upload.id) {
            self.remove(id);
        }
    }

    /// Stop was confirmed for `id` and `deleteStory` went out as `request`.
    pub fn stopping(&mut self, id: UploadId, request: RequestId) {
        if let Some(upload) = self.find_mut(id)
            && let UploadStage::Uploading {
                request: post,
                story_id,
            } = upload.stage
        {
            upload.stage = UploadStage::Stopping {
                request,
                post,
                story_id,
            };
        }
    }

    /// The `deleteStory` (`request`) of a stop was answered: `ok` removes the
    /// post; an error (the upload had just finished, say) leaves it going.
    pub fn stop_answered(&mut self, request: RequestId, ok: bool) {
        let Some(upload) = self.list.iter_mut().find(|upload| {
            matches!(upload.stage, UploadStage::Stopping { request: asked, .. } if asked == request)
        }) else {
            return;
        };
        if ok {
            let id = upload.id;
            self.remove(id);
        } else if let UploadStage::Stopping { post, story_id, .. } = upload.stage {
            upload.stage = UploadStage::Uploading {
                request: post,
                story_id,
            };
        }
    }

    /// The request a stage waits for was dropped unanswered (the session
    /// lost it): the post failed and can be tried again.
    pub fn lost(&mut self, id: UploadId, message: String) {
        if let Some(upload) = self.find_mut(id) {
            upload.stage = match upload.stage {
                UploadStage::Stopping { post, story_id, .. } => UploadStage::Uploading {
                    request: post,
                    story_id,
                },
                _ => UploadStage::Failed { message },
            };
        }
    }

    /// Remove (a failed post) or forget (a finished one).
    pub fn remove(&mut self, id: UploadId) {
        self.list.retain(|upload| upload.id != id);
    }

    fn find_mut(&mut self, id: UploadId) -> Option<&mut StoryUpload> {
        self.list.iter_mut().find(|upload| upload.id == id)
    }

    fn uploading_mut(&mut self, poster: ChatId, story_id: i32) -> Option<&mut StoryUpload> {
        self.list
            .iter_mut()
            .find(|upload| upload.poster == poster && upload.uploading_story() == Some(story_id))
    }
}

/// `post` with its `@extra` taken out, so a resend gets a new one.
fn without_extra(mut post: Value) -> Value {
    if let Some(object) = post.as_object_mut() {
        object.remove("@extra");
    }
    post
}

#[cfg(test)]
#[path = "story_uploads_tests.rs"]
mod tests;
