//! Connect driver: the ads over a channel's videos.
use super::*;

impl<S: JsonSender> ConnectDriver<S> {
    /// A video starts: a channel's ads go on, or are asked for when the
    /// last list is older than five minutes. `Ok(None)` sends nothing.
    pub fn video_ads_start(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
    ) -> Result<Option<RequestId>, ConnectSendError> {
        let channel = self.session.chats.get(&chat_id.0).is_some_and(|chat| {
            matches!(
                chat.kind,
                ChatKind::Supergroup {
                    is_channel: true,
                    ..
                }
            )
        });
        if !channel
            || !self.chats_path_active()
            || crate::extras::hides_sponsored()
            || self.session.sponsored_hidden()
            || self
                .session
                .requests
                .has_purpose_for_chat(RequestPurpose::GetVideoAds, chat_id)
            || !self
                .session
                .begin_video_ads(chat_id, std::time::Instant::now())
        {
            return Ok(None);
        }
        let extra = self
            .session
            .request(RequestPurpose::GetVideoAds, Some(chat_id));
        self.send_json_request(
            extra,
            &get_video_message_advertisements(extra, chat_id, message_id.0),
        )
        .map(Some)
    }

    /// The ad came on screen.
    pub fn view_video_ad(&mut self, unique_id: i64) -> Result<RequestId, ConnectSendError> {
        let extra = self.session.request(RequestPurpose::ViewVideoAd, None);
        self.send_json_request(extra, &view_video_message_advertisement(extra, unique_id))
    }

    /// The user opened the ad.
    pub fn click_video_ad(&mut self, unique_id: i64) -> Result<RequestId, ConnectSendError> {
        let extra = self.session.request(RequestPurpose::ClickVideoAd, None);
        self.send_json_request(extra, &click_video_message_advertisement(extra, unique_id))
    }
}
