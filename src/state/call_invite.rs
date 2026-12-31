//! The invite box of a group call (tdesktop `PrepareInviteBox`): in a
//! group's video chat the group's members come first, then your contacts
//! who aren't in the group, who join it before they are invited; a
//! conference call lists the contacts alone.
#![deny(clippy::indexing_slicing)]

use super::*;

/// The people picked in the box. Whether someone is a member is settled
/// when they are picked: the member list changes with each search.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CallInvitePicks {
    pub members: Vec<i64>,
    pub others: Vec<i64>,
}

impl CallInvitePicks {
    pub fn is_empty(&self) -> bool {
        self.members.is_empty() && self.others.is_empty()
    }

    /// Checks or unchecks `user_id`, a member of the group or not.
    pub fn toggle(&mut self, user_id: i64, member: bool) {
        let count = self.members.len() + self.others.len();
        self.members.retain(|id| *id != user_id);
        self.others.retain(|id| *id != user_id);
        if self.members.len() + self.others.len() < count {
            return;
        }
        if member {
            self.members.push(user_id);
        } else {
            self.others.push(user_id);
        }
    }

    /// Everyone picked.
    pub fn all(&self) -> Vec<i64> {
        self.members.iter().chain(&self.others).copied().collect()
    }
}

/// What the invite box lists for one query.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CallInviteView {
    /// The group's members, those in the call checked and disabled.
    pub members: Vec<AddPeopleRow>,
    /// Your contacts, and the people the server found; its `empty` speaks
    /// for the members too.
    pub people: AddPeopleView,
}

impl CallInviteView {
    /// The row Enter toggles, and whether it is a member.
    pub fn first_pickable(&self) -> Option<(i64, bool)> {
        self.members
            .iter()
            .find(|row| !row.already_in)
            .map(|row| (row.user_id, true))
            .or_else(|| self.people.first_pickable().map(|id| (id, false)))
    }
}

impl Session {
    /// The invite box of the call in `chat` (`None`: a conference call,
    /// which has no group), where the people `in_call` already are.
    pub fn call_invite_view(
        &self,
        chat: Option<ChatId>,
        in_call: &[i64],
        picks: &CallInvitePicks,
        query: &str,
    ) -> CallInviteView {
        let query = query.trim();
        let lists = &self.groups;
        let fetched = chat.and_then(|chat| {
            lists
                .member_fetch((chat.0, MemberListFilter::Recent))
                .or_else(|| lists.basic_group_members.get(&chat.0))
        });
        // The server's members for this very query, past the first page.
        let found = chat
            .map(|chat| (chat.0, MemberListFilter::Search))
            .filter(|key| !query.is_empty() && lists.member_query(*key) == query)
            .and_then(|key| lists.member_fetch(key));
        let mut known: Vec<i64> = Vec::new();
        let listed = [fetched, found]
            .into_iter()
            .flatten()
            .flat_map(|fetch| fetch.members())
            .filter_map(|member| match member.member_id {
                MessageSender::User { user_id } => Some(user_id),
                MessageSender::Chat { .. } => None,
            });
        let mut seen = std::collections::HashSet::new();
        for user_id in listed.chain(picks.members.iter().copied()) {
            if seen.insert(user_id) {
                known.push(user_id);
            }
        }
        let members: Vec<AddPeopleRow> = known
            .iter()
            .filter(|user_id| self.can_add_to_call(**user_id))
            .filter_map(|user_id| self.users.get(user_id))
            .map(|user| (user, user.display_name()))
            .filter(|(user, name)| self.person_matches(user.id, name, query))
            .map(|(user, name)| {
                let already_in = in_call.contains(&user.id);
                AddPeopleRow {
                    user_id: user.id,
                    name,
                    status: user.status.display(),
                    already_in,
                    checked: already_in || picks.members.contains(&user.id),
                }
            })
            .collect();
        // Someone outside the group has to join it first.
        let people = if chat.is_none_or(|chat| self.chat_can_add_members(chat)) {
            self.people_view(&picks.others, in_call, &known, &picks.others, query)
        } else {
            AddPeopleView {
                searching: !query.is_empty(),
                empty: (!query.is_empty()).then_some(AddPeopleEmpty::NoResults),
                ..AddPeopleView::default()
            }
        };
        let asked = [fetched, found]
            .into_iter()
            .flatten()
            .any(|f| f.in_flight());
        let empty = match people.empty {
            _ if !members.is_empty() => None,
            _ if asked => Some(AddPeopleEmpty::SearchLoading),
            empty => empty,
        };
        CallInviteView {
            members,
            people: AddPeopleView { empty, ..people },
        }
    }
}

#[cfg(test)]
#[path = "call_invite_tests.rs"]
mod tests;
