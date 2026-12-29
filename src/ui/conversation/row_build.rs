//! Building history rows from messages: the whole list, or a run of rows
//! between kept neighbours (`row_splice`). A row's place among its
//! neighbours (sender run, day separator, unread divider) comes from the
//! rows above it, handed down as a `RowSeed`, and from the edge of the
//! row below it.
#![deny(clippy::indexing_slicing)]

use super::*;
use crate::ui::history_row::{ChromeSpot, HistoryRow, HistoryRowInputs};

/// Messages further apart than this stand apart, one sender or not
/// (Telegram Desktop `kAttachMessageToPreviousSecondsDelta`).
const ATTACH_SECONDS: i64 = 900;

/// What decides whether a row stands close to its neighbour: the facts of
/// its first message (Telegram Desktop `Element::computeIsAttachToPrevious`).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct RowEdge {
    outgoing: bool,
    sender: Option<MessageSender>,
    id: MessageId,
    date: i32,
    /// Never close to a neighbour: a service row or a channel's post.
    alone: bool,
    /// Its buttons stand between it and the row below.
    keyboard: bool,
    topic: Option<i32>,
    /// Who wrote it first, in Saved Messages.
    saved_from: Option<qiro::telegram::envelope::MessageOrigin>,
    ephemeral: bool,
}

impl RowEdge {
    /// `self`, just above `next`, starts or continues one run with it.
    fn joins(&self, next: &Self, unread_anchor: Option<MessageId>) -> bool {
        let unread_between = !next.outgoing
            && unread_anchor.is_some_and(|anchor| self.id.0 <= anchor.0 && anchor.0 < next.id.0);
        !self.alone
            && !next.alone
            && !self.keyboard
            && !unread_between
            && self.outgoing == next.outgoing
            && self.sender == next.sender
            && self.topic == next.topic
            && self.saved_from == next.saved_from
            && self.ephemeral == next.ephemeral
            && (i64::from(next.date) - i64::from(self.date)).abs() < ATTACH_SECONDS
            && (self.date <= 0 || next.date <= 0 || day_of(self.date) == day_of(next.date))
    }
}

fn day_of(date: i32) -> i64 {
    qiro::local_time::civil_local(i64::from(date)).day_number()
}

/// What the rows above hand down to the next one.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct RowSeed {
    /// The row just above.
    pub(super) previous: Option<RowEdge>,
    /// The local day of the nearest row above that has a date.
    pub(super) previous_day: Option<i64>,
    /// The "Unread messages" divider sits above.
    pub(super) divider_placed: bool,
    /// Rows above.
    pub(super) index: usize,
}

impl RowSeed {
    /// What `rows` above `ix` hand down.
    pub(super) fn before(rows: &[HistoryRow], ix: usize, build: &RowBuild) -> Self {
        let above = rows.get(..ix).unwrap_or(rows);
        RowSeed {
            previous: above.last().and_then(|row| build.row_edge(row)),
            previous_day: above
                .iter()
                .rev()
                .filter_map(HistoryRow::first_message)
                .find(|message| message.date > 0)
                .map(|message| day_of(message.date)),
            divider_placed: above.iter().any(HistoryRow::unread_divider),
            index: above.len(),
        }
    }

    /// Hands the rows below the same as `other` (the row count aside).
    pub(super) fn carries_like(&self, other: &Self) -> bool {
        self.previous == other.previous
            && self.previous_day == other.previous_day
            && self.divider_placed == other.divider_placed
    }
}

/// The parts of a render every built row reads.
pub(super) struct RowBuild<'a> {
    pub(super) chrome: &'a super::row_chrome::ChromeInputs<'a>,
    /// Chrome generation the new rows are stamped with.
    pub(super) epoch: u64,
    pub(super) highlight: Option<MessageId>,
    pub(super) unread_anchor: Option<MessageId>,
    pub(super) is_secret: bool,
}

impl RowBuild<'_> {
    pub(super) fn row_edge(&self, row: &HistoryRow) -> Option<RowEdge> {
        row.first_message().map(|message| self.edge(message))
    }

    fn edge(&self, message: &HistoryMessage) -> RowEdge {
        let post = self.chrome.chat.is_some_and(|chat| {
            matches!(
                chat.kind,
                ChatKind::Supergroup {
                    is_channel: true,
                    ..
                }
            )
        });
        let saved = self
            .chrome
            .session
            .is_some_and(|session| session.is_saved_messages(message.chat_id));
        // Posts that show their authors run together like a group's.
        let authors = self
            .chrome
            .session
            .is_some_and(|session| session.channel_shows_authors(message.chat_id));
        RowEdge {
            outgoing: message.is_outgoing,
            sender: message.sender,
            id: message.id,
            date: message.date,
            alone: (post && !authors) || crate::ui::service_row::is_service_row(&message.content),
            keyboard: has_buttons(message),
            topic: message.extras.forum_topic_id(),
            saved_from: message
                .forward_info
                .as_ref()
                .filter(|_| saved)
                .map(|forward| forward.origin.clone()),
            ephemeral: message.ephemeral.is_some(),
        }
    }
}

/// Buttons under the bubble push the next message away.
pub(super) fn has_buttons(message: &HistoryMessage) -> bool {
    matches!(
        message.reply_markup,
        Some(qiro::telegram::envelope::ReplyMarkup::InlineKeyboard(_))
    )
}

impl QiroApp {
    /// Rows for `messages` (oldest first) under rows that hand down `seed`
    /// and above a row from `below` (`None`: the end of the list). Returns
    /// the rows and what they hand down.
    pub(super) fn build_rows(
        &self,
        messages: Vec<HistoryMessage>,
        seed: RowSeed,
        below: Option<RowEdge>,
        build: &RowBuild,
    ) -> (Vec<HistoryRow>, RowSeed) {
        let RowSeed {
            mut previous,
            mut previous_day,
            mut divider_placed,
            index: rows_above,
        } = seed;
        let mut first_unread = |message: &HistoryMessage| {
            let first = !divider_placed
                && !message.is_outgoing
                && build
                    .unread_anchor
                    .is_some_and(|anchor| message.id.0 > anchor.0);
            divider_placed |= first;
            first
        };
        let groups = qiro::album::group_media_albums(
            &messages,
            |message| message.media_album_id,
            |message| message.is_outgoing,
            |message| qiro::album::album_kind(&message.content),
        );
        let mut rows: Vec<HistoryRow> = Vec::with_capacity(groups.len());
        // Edge of each row (first item for albums): a run is consecutive
        // rows that join. The name heads a run; the avatar sits beside its
        // last row, with a spacer keeping earlier rows aligned. The row
        // below the built ones ends the list.
        let edges: Vec<Option<RowEdge>> = groups
            .iter()
            .map(|group| match group {
                qiro::album::HistoryGroup::Album { messages, .. } => {
                    messages.first().map(|message| build.edge(message))
                }
                qiro::album::HistoryGroup::Single(message) => Some(build.edge(message)),
            })
            .chain(std::iter::once(below))
            .collect();
        // Each group's span over `messages` (album id, item count): the
        // rows below take the messages by value instead of cloning them.
        let spans: Vec<(Option<i64>, usize)> = groups
            .iter()
            .map(|group| match group {
                qiro::album::HistoryGroup::Album { album_id, messages } => {
                    (Some(*album_id), messages.len())
                }
                qiro::album::HistoryGroup::Single(_) => (None, 1),
            })
            .collect();
        drop(groups);
        let mut owned = messages.into_iter();
        let mut spot_of = |message: &HistoryMessage, next_same_sender: bool, with_headers: bool| {
            let edge = build.edge(message);
            let sender_changed = !previous
                .as_ref()
                .is_some_and(|above| above.joins(&edge, build.unread_anchor));
            previous = Some(edge);
            ChromeSpot {
                sender_changed,
                next_same_sender,
                with_headers,
            }
        };
        let now = qiro::local_time::civil_local(qiro::local_time::now_unix());
        let mut day_label = |date: i32| {
            if date <= 0 {
                return None;
            }
            let civil = qiro::local_time::civil_local(i64::from(date));
            let day = civil.day_number();
            (previous_day.replace(day) != Some(day))
                .then(|| qiro::local_time::day_label(&civil, &now))
        };
        for (index, (album, len)) in spans.into_iter().enumerate() {
            let next_same_sender = match (edges.get(index), edges.get(index + 1)) {
                (Some(Some(edge)), Some(Some(next))) => edge.joins(next, build.unread_anchor),
                _ => false,
            };
            match album {
                Some(album_id) => {
                    let album_messages: Vec<HistoryMessage> = owned.by_ref().take(len).collect();
                    let Some(first) = album_messages.first() else {
                        continue;
                    };
                    // Same chrome rule as single rows, from the first item:
                    // its headers open the album.
                    let spot = spot_of(first, next_same_sender, true);
                    let chrome = Box::new(build.chrome.chrome(first, spot));
                    let day_label = day_label(first.date);
                    let unread_divider = first_unread(first);
                    rows.push(HistoryRow::Album {
                        album_id,
                        run_start: spot.sender_changed && rows_above + index > 0,
                        messages: album_messages,
                        chrome,
                        chrome_stamp: build.epoch,
                        spot,
                        day_label,
                        unread_divider,
                    })
                }
                None => {
                    let Some(message) = owned.next() else {
                        break;
                    };
                    let spot = spot_of(&message, next_same_sender, true);
                    let chrome = build.chrome.chrome(&message, spot);
                    let row_day_label = day_label(message.date);
                    let row_unread_divider = first_unread(&message);
                    rows.push(HistoryRow::Single(Box::new(HistoryRowInputs {
                        chrome,
                        chrome_stamp: build.epoch,
                        spot,
                        highlighted: build.highlight == Some(message.id),
                        run_start: spot.sender_changed && rows_above + index > 0,
                        joined_above: !spot.sender_changed
                            && row_day_label.is_none()
                            && !row_unread_divider,
                        day_label: row_day_label,
                        unread_divider: row_unread_divider,
                        fact_check_expanded: self
                            .chat_ui
                            .fact_check_expanded
                            .contains(&message.id.0),
                        is_secret: build.is_secret,
                        vanishing: self.vanish_progress(message.chat_id, message.id).is_some(),
                        message,
                    })));
                }
            }
        }
        let seed = RowSeed {
            previous,
            previous_day,
            divider_placed,
            index: rows_above + rows.len(),
        };
        (rows, seed)
    }

    /// A bot's streaming reply (`updatePendingMessage`) is its next
    /// incoming message, growing as it arrives (Telegram Desktop): the
    /// row after the rows that hand down `seed`.
    pub(super) fn streaming_bot_row(&self, seed: &RowSeed, build: &RowBuild) -> Option<HistoryRow> {
        let message = self.streaming_bot_message()?;
        let spot = ChromeSpot {
            sender_changed: !seed
                .previous
                .as_ref()
                .is_some_and(|above| above.joins(&build.edge(&message), None)),
            next_same_sender: true,
            with_headers: false,
        };
        let chrome = build.chrome.chrome(&message, spot);
        Some(HistoryRow::Single(Box::new(HistoryRowInputs {
            chrome,
            chrome_stamp: build.epoch,
            spot,
            highlighted: false,
            run_start: spot.sender_changed,
            joined_above: !spot.sender_changed,
            day_label: None,
            unread_divider: false,
            fact_check_expanded: false,
            is_secret: false,
            vanishing: false,
            message,
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn a_sender_run_breaks_after_a_quarter_of_an_hour() {
        // Noon UTC: one local day around it in most time zones.
        let first = RowEdge {
            outgoing: true,
            sender: None,
            id: MessageId(1),
            date: 1_790_683_200,
            alone: false,
            keyboard: false,
            topic: None,
            saved_from: None,
            ephemeral: false,
        };
        let after = |seconds: i32| RowEdge {
            id: MessageId(2),
            date: first.date + seconds,
            ..first.clone()
        };
        assert!(first.joins(&after(60), None));
        assert!(!first.joins(&after(900), None));
        let other = RowEdge {
            outgoing: false,
            ..after(60)
        };
        assert!(!first.joins(&other, None), "someone else");
        let pressed = RowEdge {
            keyboard: true,
            ..first.clone()
        };
        assert!(!pressed.joins(&after(60), None), "buttons between");
        // The "Unread messages" bar stands between two of theirs.
        let theirs = |edge: RowEdge| RowEdge {
            outgoing: false,
            ..edge
        };
        let (above, below) = (theirs(first.clone()), theirs(after(60)));
        assert!(!above.joins(&below, Some(MessageId(1))));
        assert!(above.joins(&below, Some(MessageId(2))));
    }
}
