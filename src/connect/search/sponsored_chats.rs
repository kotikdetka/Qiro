//! Connect driver: sponsored chats in the global search.
use super::*;
use crate::search_tabs::SearchTab;
use crate::state::{ReportedAd, SPONSORED_QUERY_MIN, SponsoredChatReport, SponsoredChatReportPage};

impl<S: JsonSender> ConnectDriver<S> {
    /// The ads of a typed search, next to its other requests. Telegram asks
    /// only for a query of four characters or more that is not a tag. A
    /// send that does not leave shows the results without ads.
    pub(super) fn send_sponsored_search(&mut self, query: &str) {
        if SearchTab::of(&self.session.search.search.filters) != SearchTab::Chats
            || query.chars().count() < SPONSORED_QUERY_MIN
            || crate::search_filters::tag_query(query).is_some()
            || crate::extras::hides_sponsored()
            || self.session.sponsored_hidden()
        {
            return;
        }
        let extra = self
            .session
            .request_search(RequestPurpose::GetSponsoredChats);
        if self
            .send_json_request(extra, &get_search_sponsored_chats(extra, query))
            .is_err()
        {
            self.session.search.search.sponsored.found.cancel();
        }
    }

    /// The ad's row is seen in full: told to the server once.
    pub fn view_sponsored_chat(&mut self, unique_id: i64) {
        if !self.chats_path_active() || !self.session.search.search.sponsored.first_view(unique_id)
        {
            return;
        }
        let extra = self
            .session
            .request(RequestPurpose::ViewSponsoredChat, None);
        let _ = self.send_json_request(extra, &view_sponsored_chat(extra, unique_id));
    }

    /// The user opened the ad's chat.
    pub fn open_sponsored_chat(&mut self, unique_id: i64) -> Result<RequestId, ConnectSendError> {
        if !self.chats_path_active() {
            return Err(ConnectSendError::InvalidRequest);
        }
        let extra = self
            .session
            .request(RequestPurpose::OpenSponsoredChat, None);
        self.send_json_request(extra, &open_sponsored_chat(extra, unique_id))
    }

    /// "Report Ad": the server answers with the first question.
    pub fn report_ad(&mut self, ad: ReportedAd) -> Result<RequestId, ConnectSendError> {
        self.send_sponsored_chat_report(ad, Vec::new(), "")
    }

    /// An answer picked in the report box; `None` when no question shows.
    pub fn pick_sponsored_chat_report(
        &mut self,
        option_id: &str,
    ) -> Result<Option<RequestId>, ConnectSendError> {
        let SponsoredChatReport::Picking { ad, pages } =
            self.session.search.search.sponsored.report.clone()
        else {
            return Ok(None);
        };
        self.send_sponsored_chat_report(ad, pages, option_id)
            .map(Some)
    }

    fn send_sponsored_chat_report(
        &mut self,
        ad: ReportedAd,
        pages: Vec<SponsoredChatReportPage>,
        option_id: &str,
    ) -> Result<RequestId, ConnectSendError> {
        if !self.chats_path_active() {
            return Err(ConnectSendError::InvalidRequest);
        }
        let extra = self
            .session
            .request(RequestPurpose::ReportSponsoredChat, None);
        let json = match &ad {
            ReportedAd::Chat(ad) => report_sponsored_chat(extra, ad.unique_id, option_id),
            ReportedAd::Video { unique_id, .. } => {
                report_video_message_advertisement(extra, *unique_id, option_id)
            }
        };
        self.send_json_request(extra, &json)?;
        self.session.search.search.sponsored.report = SponsoredChatReport::Asking {
            ad,
            pages,
            request: extra,
        };
        Ok(extra)
    }

    /// "Hide ads" on an ad of the search: Premium turns ads off, anyone
    /// else sees what Premium gives (`Ok(None)`, nothing is sent).
    pub fn hide_sponsored_chats(
        &mut self,
        chat_id: ChatId,
    ) -> Result<Option<RequestId>, ConnectSendError> {
        if !self.chats_path_active() {
            return Err(ConnectSendError::InvalidRequest);
        }
        if !self.session.my_is_premium() {
            self.session.request_no_ads_preview(chat_id);
            return Ok(None);
        }
        let extra = self
            .session
            .request(RequestPurpose::HideSponsoredChats, None);
        self.send_json_request(extra, &toggle_has_sponsored_messages_enabled(extra, false))
            .map(Some)
    }
}
