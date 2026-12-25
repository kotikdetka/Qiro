//! Sponsored chats of the global search (`getSearchSponsoredChats`): what
//! the server sent for the typed query, and the report of one of them.
use super::fetch::Fetch;
use super::*;
use crate::lang::{keys, tr, tr_with};

/// Telegram asks for sponsored chats from this many characters on
/// (`kMinSponsoredQueryLength`).
pub const SPONSORED_QUERY_MIN: usize = 4;

/// One `sponsoredChat`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SponsoredChat {
    pub unique_id: i64,
    pub chat_id: ChatId,
    pub sponsor_info: String,
    pub additional_info: String,
}

/// One step of the report: its question and the answers to choose from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SponsoredChatReportPage {
    pub title: String,
    pub options: Vec<ReportOption>,
}

/// The ad a report is about: one found in the search or one over a
/// channel's video.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportedAd {
    Chat(SponsoredChat),
    Video { chat_id: ChatId, unique_id: i64 },
}

/// The report of an ad (`reportSponsoredChat`,
/// `reportVideoMessageAdvertisement`). `Asking` leaves
/// with the answer to `request`; closing the box leaves every stage.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum SponsoredChatReport {
    #[default]
    Idle,
    /// An answer is on its way. `pages` are the steps walked so far: none
    /// for the first request, so no box shows yet.
    Asking {
        ad: ReportedAd,
        pages: Vec<SponsoredChatReportPage>,
        request: RequestId,
    },
    /// The last page asks.
    Picking {
        ad: ReportedAd,
        pages: Vec<SponsoredChatReportPage>,
    },
}

impl SponsoredChatReport {
    /// The step on screen and whether an earlier one is under it.
    pub fn page(&self) -> Option<(&SponsoredChatReportPage, bool)> {
        match self {
            Self::Idle => None,
            Self::Asking { pages, .. } | Self::Picking { pages, .. } => {
                pages.last().map(|page| (page, pages.len() > 1))
            }
        }
    }
}

/// The sponsored chats of the global search.
#[derive(Debug, Clone, Default)]
pub struct SponsoredChats {
    /// The answer for the query on screen. Public results wait for it, so
    /// that rows do not jump when the ad arrives above them.
    pub found: Fetch<Vec<SponsoredChat>>,
    pub report: SponsoredChatReport,
    /// Chats whose ad was reported: not shown again this session.
    removed: std::collections::HashSet<ChatId>,
    /// Ads whose view was told to the server.
    viewed: std::collections::HashSet<i64>,
}

impl SponsoredChats {
    /// The first time this ad is seen in full.
    pub(crate) fn first_view(&mut self, unique_id: i64) -> bool {
        self.viewed.insert(unique_id)
    }

    /// Back to the previous step of the report.
    pub fn report_back(&mut self) {
        if let SponsoredChatReport::Asking { ad, mut pages, .. }
        | SponsoredChatReport::Picking { ad, mut pages } = std::mem::take(&mut self.report)
        {
            if pages.len() > 1 {
                pages.pop();
            }
            self.report = SponsoredChatReport::Picking { ad, pages };
        }
    }
}

impl SearchState {
    /// The ads to show, above the public chats: not the chats already found
    /// among the user's own, and not the reported ones.
    pub fn shown_sponsored(&self) -> Vec<&SponsoredChat> {
        let mine = self.merged_chat_ids();
        self.sponsored
            .found
            .items()
            .iter()
            .filter(|ad| {
                !mine.contains(&ad.chat_id) && !self.sponsored.removed.contains(&ad.chat_id)
            })
            .collect()
    }
}

impl Session {
    /// The answer to a [`SponsoredChatReport`]; only the one the report waits
    /// for counts.
    pub(crate) fn accept_sponsored_chat_report(
        &mut self,
        pending: &PendingRequest,
        result: ReportSponsoredResult,
    ) {
        let state = &mut self.search.search.sponsored;
        let (ad, mut pages) = match std::mem::take(&mut state.report) {
            SponsoredChatReport::Asking { ad, pages, request } if request == pending.id => {
                (ad, pages)
            }
            other => {
                state.report = other;
                return;
            }
        };
        match result {
            ReportSponsoredResult::OptionRequired { title, options } => {
                pages.push(SponsoredChatReportPage { title, options });
                state.report = SponsoredChatReport::Picking { ad, pages };
            }
            ReportSponsoredResult::Ok => {
                match ad {
                    ReportedAd::Chat(ad) => {
                        state.removed.insert(ad.chat_id);
                    }
                    ReportedAd::Video { chat_id, unique_id } => {
                        self.end_video_ad(chat_id, unique_id);
                    }
                }
                self.messages.message_action_note.push(tr_with(
                    keys::REPORT_SPONSORED_REPORTED,
                    &[("link", tr(keys::REPORT_SPONSORED_REPORTED_LINK))],
                ));
            }
            ReportSponsoredResult::AdsHidden => self.accept_sponsored_chats_hidden(),
            ReportSponsoredResult::PremiumRequired => {
                let (ReportedAd::Chat(SponsoredChat { chat_id, .. })
                | ReportedAd::Video { chat_id, .. }) = ad;
                self.request_no_ads_preview(chat_id);
            }
            ReportSponsoredResult::Failed => self
                .chats_state
                .chat_action_error
                .push(tr(keys::Q_CHAT_COULD_NOT_SEND_THE_REPORT).to_string()),
        }
    }

    /// Ads are off for the account: the ones found go too.
    pub(crate) fn accept_sponsored_chats_hidden(&mut self) {
        self.hide_own_sponsored();
        self.search.search.sponsored.found = Fetch::default();
        self.messages
            .message_action_note
            .push(tr(keys::REPORT_SPONSORED_HIDDEN).to_string());
    }
}
