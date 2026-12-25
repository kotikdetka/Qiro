//! Search filters and the jump-to-date calendar math (pure, no UI).
//!
//! Global search narrows by its tab alone: channels, or a media kind
//! (`chat_type_filter` and `filter` of `searchMessages`). The calendar behind "Jump to
//! date" is a Monday-first month grid computed from civil dates.
#![deny(clippy::indexing_slicing)]

use crate::lang::{keys, tr, tr_with};
use crate::local_time::{CivilTime, civil_local, utc_offset_at};
use crate::search_tabs::SearchTab;

/// `searchMessagesChatTypeFilter*` (schema 1.8.67, lines 6335-6341) — the
/// chat-type filter of global message search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchChatType {
    #[default]
    All,
    Channels,
}

impl SearchChatType {
    /// The `SearchMessagesChatTypeFilter` constructor; `None` = all chats.
    pub fn constructor(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::Channels => Some("searchMessagesChatTypeFilterChannel"),
        }
    }
}

/// The media tabs of a search (`SearchMessagesFilter`): Media (photos and
/// videos), Links, Files, Music, Voice (voice and video notes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchMediaKind {
    #[default]
    All,
    Media,
    /// Photos only and videos only: the global search tabs split what the
    /// in-chat tr(keys::MEDIA_TYPE_MEDIA) chip joins (tdesktop `MediaType::Photo` / `Video`).
    Photos,
    Videos,
    Links,
    Files,
    Music,
    Voice,
}

impl SearchMediaKind {
    pub const ALL: [Self; 6] = [
        Self::All,
        Self::Media,
        Self::Links,
        Self::Files,
        Self::Music,
        Self::Voice,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => tr(keys::FILTERS_ALL_SHORT),
            Self::Media => tr(keys::Q_OPS_MEDIA),
            Self::Photos => tr(keys::MEDIA_TYPE_PHOTOS),
            Self::Videos => tr(keys::MEDIA_TYPE_VIDEOS),
            Self::Links => tr(keys::ALL_LINKS),
            Self::Files => tr(keys::MEDIA_TYPE_FILES),
            Self::Music => tr(keys::Q_MEDIA_SHARED_TAB_MUSIC),
            Self::Voice => tr(keys::Q_SEARCH_VOICE),
        }
    }

    /// `searchMessagesFilter*` constructor (schema lines 6299-6311); `None`
    /// for "All" (the request carries `filter: null`).
    pub fn constructor(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::Media => Some("searchMessagesFilterPhotoAndVideo"),
            Self::Photos => Some("searchMessagesFilterPhoto"),
            Self::Videos => Some("searchMessagesFilterVideo"),
            Self::Links => Some("searchMessagesFilterUrl"),
            Self::Files => Some("searchMessagesFilterDocument"),
            Self::Music => Some("searchMessagesFilterAudio"),
            Self::Voice => Some("searchMessagesFilterVoiceAndVideoNote"),
        }
    }
}

/// What the global search narrows by. The tab is the one
/// value for what is searched: the scope (my messages, public posts, apps,
/// downloads) and the media kind are read off it, never stored beside it, so
/// a scope of public posts with a media kind of photos cannot exist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GlobalSearchFilters {
    tab: SearchTab,
}

/// The tabs of tdesktop's search (`lng_search_tab_my_messages`,
/// `lng_search_tab_public_posts`): the user's own chats, or public channel
/// posts (`searchPublicPosts`, or `searchPublicMessagesByTag` for a tag).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchScope {
    #[default]
    MyMessages,
    PublicPosts,
    /// Mini apps (tdesktop's Apps tab): the apps in use and the grossing
    /// ones; no message search runs.
    Apps,
    /// The downloads list (tdesktop's Downloads tab); no message search
    /// runs. Not in [`Self::ALL`], which feeds the hashtag scope chips.
    Downloads,
}

impl SearchScope {
    pub const ALL: [Self; 3] = [Self::MyMessages, Self::PublicPosts, Self::Apps];

    pub fn label(self) -> &'static str {
        match self {
            Self::MyMessages => tr(keys::SEARCH_TAB_MY_MESSAGES),
            Self::PublicPosts => tr(keys::SEARCH_TAB_PUBLIC_POSTS),
            Self::Apps => tr(keys::RECENT_APPS),
            Self::Downloads => tr(keys::DOWNLOADS_SECTION),
        }
    }

    /// Whether the scope searches messages at all.
    pub fn searches_messages(self) -> bool {
        !matches!(self, Self::Apps | Self::Downloads)
    }
}

/// A single hashtag or cashtag query (`#tag` / `$TAG`), the case where the
/// tag-specific scopes apply; the full query including the sigil.
pub fn tag_query(query: &str) -> Option<&str> {
    let query = query.trim();
    let rest = query.strip_prefix(['#', '$'])?;
    (!rest.is_empty() && !rest.chars().any(char::is_whitespace)).then_some(query)
}

impl GlobalSearchFilters {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The tab the filters are on.
    pub fn tab(&self) -> SearchTab {
        self.tab
    }

    /// Where the query is looked up.
    pub fn scope(&self) -> SearchScope {
        match self.tab {
            SearchTab::Posts => SearchScope::PublicPosts,
            SearchTab::Apps => SearchScope::Apps,
            SearchTab::Downloads => SearchScope::Downloads,
            _ => SearchScope::MyMessages,
        }
    }

    /// The media kind of the tab (`All` for the tabs that list chats).
    pub fn media(&self) -> SearchMediaKind {
        match self.tab {
            SearchTab::Photos => SearchMediaKind::Photos,
            SearchTab::Videos => SearchMediaKind::Videos,
            SearchTab::Links => SearchMediaKind::Links,
            SearchTab::Files => SearchMediaKind::Files,
            SearchTab::Music => SearchMediaKind::Music,
            SearchTab::Voice => SearchMediaKind::Voice,
            _ => SearchMediaKind::All,
        }
    }

    /// The chat-type filter of the tab.
    pub fn chat_type(&self) -> SearchChatType {
        if self.tab == SearchTab::Channels {
            SearchChatType::Channels
        } else {
            SearchChatType::All
        }
    }

    /// The filters moved onto `tab`.
    pub fn on_tab(self, tab: SearchTab) -> Self {
        Self { tab }
    }

    /// The scope's own tab: where a hashtag search with that scope lands.
    /// Filters already in that scope stay on their tab (a hashtag searched
    /// from the Photos tab keeps the media kind).
    pub fn in_scope(self, scope: SearchScope) -> Self {
        if self.scope() == scope {
            return self;
        }
        self.on_tab(match scope {
            SearchScope::MyMessages => SearchTab::Chats,
            SearchScope::PublicPosts => SearchTab::Posts,
            SearchScope::Apps => SearchTab::Apps,
            SearchScope::Downloads => SearchTab::Downloads,
        })
    }
}

pub fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub fn days_in_month(year: i64, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if is_leap_year(year) => 29,
        _ => 28,
    }
}

/// A displayed month of the calendar box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct YearMonth {
    pub year: i64,
    /// 1-12.
    pub month: u8,
}

impl YearMonth {
    pub fn of(unix: i64) -> Self {
        let civil = civil_local(unix);
        Self {
            year: civil.year,
            month: civil.month,
        }
    }

    pub fn prev(self) -> Self {
        if self.month == 1 {
            Self {
                year: self.year.saturating_sub(1),
                month: 12,
            }
        } else {
            Self {
                month: self.month - 1,
                ..self
            }
        }
    }

    pub fn next(self) -> Self {
        if self.month == 12 {
            Self {
                year: self.year.saturating_add(1),
                month: 1,
            }
        } else {
            Self {
                month: self.month + 1,
                ..self
            }
        }
    }

    /// "October 2026" (tdesktop's calendar caption).
    pub fn title(self) -> String {
        let year = self.year.to_string();
        tr_with(
            keys::MONTH_YEAR,
            &[
                (
                    "month",
                    crate::local_time::month_name_nominative(self.month),
                ),
                ("year", &year),
            ],
        )
    }

    /// The heading over a month of media: "December", with the year only
    /// when it could be mistaken (tdesktop `langMonthFull`).
    pub fn heading(self, now: i64) -> String {
        let now = crate::local_time::civil_local(now);
        let first = crate::local_time::CivilTime {
            year: self.year,
            month: self.month,
            ..now
        };
        if crate::local_time::needs_year(&first, &now) {
            self.title()
        } else {
            crate::local_time::month_name_nominative(self.month).to_string()
        }
    }

    /// Days since 1970-01-01 of the first of this month.
    pub fn first_day_number(self) -> i64 {
        day_number(self.year, self.month, 1)
    }
}

/// Days since 1970-01-01 of a civil date.
pub fn day_number(year: i64, month: u8, day: u8) -> i64 {
    CivilTime {
        year,
        month,
        day,
        hour: 0,
        minute: 0,
        weekday: 0,
    }
    .day_number()
}

/// Unix time of local midnight starting `day_number` (DST-aware: the offset
/// is looked up at the resulting instant).
pub fn local_midnight(day_number: i64) -> i64 {
    let utc_guess = day_number * 86_400;
    let first = utc_guess - i64::from(utc_offset_at(utc_guess));
    utc_guess - i64::from(utc_offset_at(first))
}

/// The local day number of a unix timestamp.
pub fn local_day_number(unix: i64) -> i64 {
    civil_local(unix).day_number()
}

/// The first and the last second of the local days `first..=last`.
pub fn days_dates(first: i64, last: i64) -> (i32, i32) {
    let start = local_midnight(first).clamp(0, i64::from(i32::MAX)) as i32;
    (start, before_day_date(last.saturating_add(1)))
}

/// The `getChatMessageByDate` argument that makes "the last message no
/// later than `date`" the one just before `day_number` begins; the message
/// after it is the first of the day.
pub fn before_day_date(day_number: i64) -> i32 {
    local_midnight(day_number)
        .saturating_sub(1)
        .clamp(0, i64::from(i32::MAX)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn february_leap_years() {
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2100, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
    }

    #[test]
    fn days_run_from_midnight_to_midnight() {
        let (from, to) = days_dates(20_000, 20_001);
        assert_eq!(local_day_number(i64::from(from)), 20_000);
        assert_eq!(local_day_number(i64::from(from) - 1), 19_999);
        assert_eq!(local_day_number(i64::from(to)), 20_001);
        assert_eq!(local_day_number(i64::from(to) + 1), 20_002);
    }

    #[test]
    fn month_navigation_wraps_the_year() {
        let jan = YearMonth {
            year: 2026,
            month: 1,
        };
        assert_eq!(
            jan.prev(),
            YearMonth {
                year: 2025,
                month: 12
            }
        );
        assert_eq!(jan.prev().next(), jan);
        assert_eq!(jan.title(), "January 2026");
    }

    #[test]
    fn a_month_heading_drops_the_year_while_it_is_clear() {
        // 15 January 2026, noon UTC.
        let now = 1_768_478_400;
        let month = |year, month| YearMonth { year, month }.heading(now);
        assert_eq!(month(2026, 1), "January");
        assert_eq!(month(2025, 12), "December");
        assert_eq!(month(2025, 6), "June 2025");
    }

    #[test]
    fn media_kinds_map_to_td_filters() {
        assert_eq!(SearchMediaKind::All.constructor(), None);
        assert_eq!(
            SearchMediaKind::Voice.constructor(),
            Some("searchMessagesFilterVoiceAndVideoNote")
        );
        assert_eq!(
            SearchChatType::Channels.constructor(),
            Some("searchMessagesChatTypeFilterChannel")
        );
    }

    #[test]
    fn midnight_is_a_day_boundary() {
        let dn = day_number(2026, 3, 14);
        let midnight = local_midnight(dn);
        assert_eq!(local_day_number(midnight), dn);
        assert_eq!(local_day_number(midnight - 1), dn - 1);
        assert_eq!(local_day_number(before_day_date(dn).into()), dn - 1);
    }

    #[test]
    fn tag_query_needs_a_single_tag() {
        assert_eq!(tag_query(" #dune "), Some("#dune"));
        assert_eq!(tag_query("$TON"), Some("$TON"));
        assert_eq!(tag_query("#"), None);
        assert_eq!(tag_query("#two words"), None);
        assert_eq!(tag_query("dune"), None);
    }
}
