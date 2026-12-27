//! Applies TDLib updates and answers for global and in-chat search, top chats and date jumps.
use crate::state::*;
use crate::telegram::envelope::{ParsedMessage, SearchPayload};

impl Session {
    /// Applies one search payload; called by
    /// [`Session::apply_payload`].
    pub(crate) fn apply_search_payload(
        &mut self,
        payload: SearchPayload,
        pending: Option<&PendingRequest>,
        extra: Option<RequestId>,
        seq: u64,
    ) {
        match payload {
            SearchPayload::FoundMessages {
                messages,
                next_offset,
                ..
            } => {
                self.apply_search_page(&messages, &next_offset, pending);
                // Phase C2i: `searchCallMessages` pages for the
                // Recent-calls tab. `searchCallMessages` returns call and
                // group-call messages newest-first; the rows render both.
                // Only the page the list waits for: one asked before a
                // reopen or a "Clear all" is dropped.
                if let Some(pending) = pending
                    && pending.purpose == RequestPurpose::SearchCallMessages
                {
                    for message in &messages {
                        self.remember_files(&message.files);
                    }
                    self.calls.recent_calls.page_answered(
                        pending.id,
                        crate::state::CallPage::new(messages, next_offset),
                    );
                }
            }
            // `searchPublicPosts` answer: posts of public channels; an
            // exhausted free quota is flagged, never paid for.
            SearchPayload::FoundPublicPosts {
                messages,
                next_offset,
                are_limits_exceeded,
            } => {
                if self.search.search.awaits(pending)
                    && pending.map(|p| p.purpose) == Some(RequestPurpose::SearchPublicPosts)
                {
                    for message in &messages {
                        self.remember_files(&message.files);
                    }
                    let hits = messages.iter().map(SearchMessageHit::from_parsed).collect();
                    self.search.search.set_first_page_offset(next_offset);
                    self.search.search.accept_messages(hits, false);
                    self.search.search.note_public_limits(are_limits_exceeded);
                } else if self.search.search.awaits(pending)
                    && pending.map(|p| p.purpose) == Some(RequestPurpose::SearchPublicPostsMore)
                {
                    for message in &messages {
                        self.remember_files(&message.files);
                    }
                    let hits = messages.iter().map(SearchMessageHit::from_parsed).collect();
                    self.search.search.append_page(hits, next_offset);
                    self.search.search.note_public_limits(are_limits_exceeded);
                }
            }
            SearchPayload::PublicPostLimits {
                daily_free,
                remaining_free,
                next_free_in,
                star_count,
                current_query_free,
            } => {
                // Only the quota of the query on screen: an answer of an
                // older query would price and label this one wrongly.
                if self.search.search.awaits(pending)
                    && pending.map(|p| p.purpose) == Some(RequestPurpose::GetPublicPostSearchLimits)
                {
                    self.search.search.tabs.limits.answered(
                        pending.map(|p| p.id),
                        PublicPostLimits {
                            daily_free,
                            remaining_free,
                            next_free_in,
                            star_count,
                            current_query_free,
                        },
                    );
                }
            }
            SearchPayload::SponsoredChats(ads) => {
                if self.search.search.awaits(pending)
                    && pending.map(|p| p.purpose) == Some(RequestPurpose::GetSponsoredChats)
                {
                    self.search
                        .search
                        .sponsored
                        .found
                        .answered(pending.map(|p| p.id), ads);
                }
            }
            SearchPayload::MessageCalendar { days, .. } => {
                self.apply_message_calendar(days, pending);
            }
            SearchPayload::FoundChatMessages {
                messages,
                next_from_message_id,
                ..
            } if matches!(
                pending.map(|p| p.purpose),
                Some(RequestPurpose::SearchMessages | RequestPurpose::SearchMessagesMore)
            ) =>
            {
                // The global search kept to one chat: 0 is the end.
                let next = match next_from_message_id.0 {
                    0 => String::new(),
                    id => id.to_string(),
                };
                self.apply_search_page(&messages, &next, pending);
            }
            SearchPayload::FoundChatMessages {
                messages,
                total_count,
                next_from_message_id,
            } => self.apply_found_chat_messages(
                messages,
                total_count,
                next_from_message_id,
                pending,
                extra,
                seq,
            ),
        }
    }

    /// A page of the global message search, if the list still waits for it.
    fn apply_search_page(
        &mut self,
        messages: &[ParsedMessage],
        next_offset: &str,
        pending: Option<&PendingRequest>,
    ) {
        if !self.search.search.awaits(pending) {
            return;
        }
        let first = match pending.map(|p| p.purpose) {
            Some(RequestPurpose::SearchMessages | RequestPurpose::SearchPublicMessagesByTag) => {
                true
            }
            Some(RequestPurpose::SearchMessagesMore) => false,
            _ => return,
        };
        for message in messages {
            self.remember_files(&message.files);
        }
        let hits = messages.iter().map(SearchMessageHit::from_parsed).collect();
        let search = &mut self.search.search;
        if first {
            search.set_first_page_offset(next_offset.to_string());
            search.accept_messages(hits, false);
        } else {
            search.append_page(hits, next_offset.to_string());
        }
    }
}
