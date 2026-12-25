//! Connect driver: the media previews of a bot
//! (`state/domains/bots/previews.rs` holds the stage).
use super::*;
use crate::ids::{FileId, RequestId};
use crate::state::{BotPreviews, BotsPurpose, PreviewsStage, RequestPurpose};
use crate::story_composer::StoryMediaKind;
use crate::telegram::requests::{
    PreviewsOf, add_bot_media_preview, delete_bot_media_previews, edit_bot_media_preview,
    get_bot_media_preview_info, get_bot_media_previews, reorder_bot_media_previews,
};

impl<S: JsonSender> ConnectDriver<S> {
    /// Sends one request of the open page and moves its stage; one that
    /// never left leaves the stage as it was.
    fn send_previews(
        &mut self,
        purpose: BotsPurpose,
        json: impl FnOnce(RequestId, &PreviewsOf) -> String,
        stage: impl FnOnce(RequestId) -> PreviewsStage,
    ) -> Result<RequestId, ConnectSendError> {
        let Some(of) = self.open_previews().map(|open| open.of.clone()) else {
            return Err(ConnectSendError::InvalidRequest);
        };
        if !self.chats_path_active() {
            return Err(ConnectSendError::InvalidRequest);
        }
        let extra = self.session.request(RequestPurpose::Bots(purpose), None);
        let sent = self.send_json_request(extra, &json(extra, &of));
        if sent.is_ok()
            && let Some(open) = self.session.bots.previews.open.as_mut()
        {
            open.stage = stage(extra);
        }
        sent
    }

    fn open_previews(&self) -> Option<&BotPreviews> {
        self.session.bots.previews.open.as_ref()
    }

    /// Opens the previews of a bot; a change still on its way keeps the
    /// page it belongs to.
    pub fn open_bot_previews(&mut self, bot_user_id: i64) -> Result<(), ConnectSendError> {
        let editable = self.session.can_manage_bot_previews(bot_user_id);
        let busy = self.open_previews().is_some_and(|open| {
            open.of.bot_user_id == bot_user_id
                && !matches!(
                    open.stage,
                    PreviewsStage::Stale | PreviewsStage::Failed | PreviewsStage::Ready
                )
        });
        if !busy {
            self.session.bots.previews.open = Some(BotPreviews::new(bot_user_id, editable));
        }
        self.reload_bot_previews()
    }

    /// Asks for the list shown when it is not there or no longer true.
    pub fn reload_bot_previews(&mut self) -> Result<(), ConnectSendError> {
        let Some(open) = self.open_previews() else {
            return Err(ConnectSendError::InvalidRequest);
        };
        if !matches!(open.stage, PreviewsStage::Stale | PreviewsStage::Failed) {
            return Ok(());
        }
        let editable = open.editable;
        let sent = self.send_previews(
            BotsPurpose::LoadMediaPreviews,
            move |extra, of| {
                if editable {
                    get_bot_media_preview_info(extra, of)
                } else {
                    get_bot_media_previews(extra, of.bot_user_id)
                }
            },
            |request| PreviewsStage::Loading { request },
        );
        // Not asked again on its own: the page offers Retry.
        if sent.is_err()
            && let Some(open) = self.session.bots.previews.open.as_mut()
        {
            open.stage = PreviewsStage::Failed;
        }
        sent.map(|_| ())
    }

    /// The next request an answer called for: a stale list, or an order
    /// changed while the last one was saved.
    pub(super) fn maybe_continue_bot_previews(&mut self) -> Result<(), ConnectSendError> {
        if !self.chats_path_active() {
            return Ok(());
        }
        match self.open_previews().map(|open| &open.stage) {
            Some(PreviewsStage::Stale) => self.reload_bot_previews(),
            Some(PreviewsStage::OrderChanged) => self.save_bot_previews_order(),
            _ => Ok(()),
        }
    }

    /// Another language's list.
    pub fn show_bot_previews_language(&mut self, language: &str) -> Result<(), ConnectSendError> {
        let switched = self
            .session
            .bots
            .previews
            .open
            .as_mut()
            .is_some_and(|open| open.switch_language(language));
        if switched {
            self.reload_bot_previews()
        } else {
            Ok(())
        }
    }

    /// Publishes a photo or video, in the place of `replaces` when given.
    pub fn publish_bot_preview(
        &mut self,
        path: &str,
        replaces: Option<FileId>,
    ) -> Result<RequestId, ConnectSendError> {
        let limit = self.session.bots.previews.limit;
        let kind = StoryMediaKind::detect(path);
        let allowed = self.open_previews().is_some_and(|open| match replaces {
            Some(file) => open.can_change() && open.files().contains(&file),
            None => open.can_add(limit),
        });
        if !allowed || kind == StoryMediaKind::Unknown {
            return Err(ConnectSendError::InvalidRequest);
        }
        self.send_previews(
            BotsPurpose::PublishMediaPreview,
            |extra, of| match replaces {
                Some(file) => edit_bot_media_preview(extra, of, file, kind, path),
                None => add_bot_media_preview(extra, of, kind, path),
            },
            |request| PreviewsStage::Uploading { request, replaces },
        )
    }

    /// Deletes previews of the language shown; with all of them the
    /// language goes too. One with nothing in it goes at once.
    pub fn delete_bot_previews(&mut self, files: &[FileId]) -> Result<(), ConnectSendError> {
        let Some(open) = self
            .session
            .bots
            .previews
            .open
            .as_mut()
            .filter(|open| open.can_delete())
        else {
            return Err(ConnectSendError::InvalidRequest);
        };
        if open.items.is_empty() && !open.general() {
            open.drop_language();
            return self.reload_bot_previews();
        }
        let known = open.files();
        if files.is_empty() || !files.iter().all(|file| known.contains(file)) {
            return Err(ConnectSendError::InvalidRequest);
        }
        let all = files.len() == known.len();
        self.send_previews(
            BotsPurpose::SaveMediaPreviews,
            |extra, of| delete_bot_media_previews(extra, of, files),
            |request| PreviewsStage::Deleting { request, all },
        )
        .map(|_| ())
    }

    /// Saves the order on screen, unless that very order is on its way.
    pub fn save_bot_previews_order(&mut self) -> Result<(), ConnectSendError> {
        let Some(open) = self.open_previews() else {
            return Err(ConnectSendError::InvalidRequest);
        };
        let due = match open.stage {
            PreviewsStage::Ready => open.reordering(),
            PreviewsStage::OrderChanged => true,
            _ => false,
        };
        if !due {
            return Ok(());
        }
        let files = open.files();
        let sent = files.clone();
        self.send_previews(
            BotsPurpose::SaveMediaPreviews,
            |extra, of| reorder_bot_media_previews(extra, of, &files),
            |request| PreviewsStage::SavingOrder { request, sent },
        )
        .map(|_| ())
    }
}
