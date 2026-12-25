//! The ads over each channel's videos and where their run stands
//! (`crate::video_ads`).
use super::*;
use crate::video_ads::{ShownVideoAd, VideoAdRun, VideoAds};

/// A channel's list and when it came: asked again after five minutes.
#[derive(Debug, Clone)]
pub struct ChatVideoAds {
    pub(crate) run: VideoAdRun,
    pub(crate) fetched_at: std::time::Instant,
}

impl Session {
    /// A video of the chat opens: its list goes on, or `true` when a new one
    /// is due.
    pub(crate) fn begin_video_ads(&mut self, chat_id: ChatId, now: std::time::Instant) -> bool {
        match self.messages.video_ads.get_mut(&chat_id.0) {
            Some(ads)
                if now.saturating_duration_since(ads.fetched_at) < SPONSORED_REFETCH_AFTER =>
            {
                ads.run.resume();
                false
            }
            _ => true,
        }
    }

    /// The ad over the chat's playing video; none once ads are hidden.
    pub fn video_ad(&self, chat_id: ChatId) -> Option<ShownVideoAd<'_>> {
        if self.sponsored_hidden() {
            return None;
        }
        self.messages.video_ads.get(&chat_id.0)?.run.showing()
    }

    /// The chat's video played for `ms` more.
    pub fn video_ads_played(&mut self, chat_id: ChatId, ms: i64) {
        if let Some(ads) = self.messages.video_ads.get_mut(&chat_id.0) {
            ads.run.played(ms);
        }
    }

    /// The shown ad goes, if it still is `unique_id`.
    pub fn end_video_ad(&mut self, chat_id: ChatId, unique_id: i64) {
        if let Some(ads) = self.messages.video_ads.get_mut(&chat_id.0)
            && ads
                .run
                .showing()
                .is_some_and(|shown| shown.ad.unique_id == unique_id)
        {
            ads.run.next();
        }
    }

    pub fn accept_video_ads(
        &mut self,
        chat_id: ChatId,
        list: VideoAds,
        files: &[crate::telegram::envelope::ParsedFile],
    ) {
        self.remember_files(files);
        self.messages.video_ads.insert(
            chat_id.0,
            ChatVideoAds {
                run: VideoAdRun::new(list),
                fetched_at: std::time::Instant::now(),
            },
        );
    }
}
