//! Telegram's delete animation (tdesktop `Ui::ThanosEffect`, from
//! Telegram iOS): a deleted message crumbles into dust from left to right.
//! The dust drifts up and away and fades, while the rows around close the
//! gap with a half-sine ease.
//!
//! The dust is the message itself: the first frame after the message is
//! gone still paints its whole row, reads it back and cuts it into specks
//! (`dust`). From the next frame on the row is an empty, closing gap.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use gpui_kit::*;
use qiro::ids::{ChatId, ChatMessage, MessageId, RequestId};
use qiro::state::HistoryMessage;
use qiro::telegram::envelope::MessageContent;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// tdesktop `kBaseDuration` / `kPerPixelDuration` / `kMaxDuration`: the gap
/// closes in 400 ms plus 0.15 ms per pixel of height, at most 600 ms.
const COLLAPSE_BASE: f32 = 0.4;
const COLLAPSE_PER_PX: f32 = 0.000_15;
const COLLAPSE_MAX: f32 = 0.6;
/// The last speck is gone by then.
const DUST_LIFE: f32 = 2.35;

/// Rows key part when the dissolves cannot be read (their cell is borrowed).
const VANISH_BUSY: u64 = u64::MAX;
/// The bubble's corner radius, in points.
const BUBBLE_RADIUS: f32 = super::bubble_theme::BUBBLE_RADIUS;
/// A delete that never lands (failed, offline) stops waiting after this.
const VANISH_WAIT: Duration = Duration::from_secs(10);

mod black_hole;
mod dust;
mod painted;
mod settle;
use black_hole::Leaving;
use dust::{Dust, Flying, Palette, Recorded};
use settle::held_request;

#[cfg(test)]
#[cfg(feature = "demo-capture")]
pub(super) use painted::painted;
use painted::painted_now;
pub(super) use painted::{beside_bubble, bubble_tracker, row_tracker, window_closed};

/// A small, deterministic generator per message.
struct Random(u64);

impl Random {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// Consecutive frames a borrow conflict may keep the tick going: about two
/// seconds at 60 fps. A borrow that never lets go then goes idle instead of
/// ticking forever.
const MAX_CONFLICT_FRAMES: u16 = 120;

/// Count one more conflicted frame; true while the run is within the bound.
/// The count is reset by the caller on the first clean borrow.
fn conflict_keeps_running(conflicts: &std::cell::Cell<u16>) -> bool {
    let frames = conflicts.get().saturating_add(1);
    conflicts.set(frames);
    if frames == MAX_CONFLICT_FRAMES + 1 {
        // Once per conflict streak: the count is only reset by a clean borrow.
        eprintln!("qiro: vanish: dissolve list stayed borrowed; the tick is stopped");
    }
    frames <= MAX_CONFLICT_FRAMES
}

/// Where the dissolves read the time. Every instant they judge comes from
/// here: when a delete was asked for, the frame's pin, and a read before
/// any pin.
#[derive(Clone, Copy, Debug)]
pub(super) enum VanishClock {
    // Only `initial` builds it, and that is compiled out in a test with the
    // `demo-capture` feature, so `Wall` is unused there.
    #[cfg_attr(test, cfg_attr(feature = "demo-capture", allow(dead_code)))]
    Wall,
    /// Tests: time stands at this instant until the test moves it, so no
    /// phase depends on how fast the runner is.
    #[cfg(test)]
    #[cfg(feature = "demo-capture")]
    Manual(Instant),
}

/// Wall time in production. In a demo-capture test every app starts on a
/// stopped clock, whichever constructor built it, so no test dissolves on
/// the wall clock.
impl Default for VanishClock {
    fn default() -> Self {
        Self::initial()
    }
}

impl VanishClock {
    #[cfg(test)]
    #[cfg(feature = "demo-capture")]
    fn initial() -> Self {
        Self::Manual(Instant::now())
    }

    #[cfg(test)]
    #[cfg(not(feature = "demo-capture"))]
    fn initial() -> Self {
        Self::Wall
    }

    #[cfg(not(test))]
    fn initial() -> Self {
        Self::Wall
    }

    fn now(self) -> Instant {
        match self {
            Self::Wall => Instant::now(),
            #[cfg(test)]
            #[cfg(feature = "demo-capture")]
            Self::Manual(at) => at,
        }
    }
}

/// The delete a ghost waits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Deletion {
    /// A `deleteMessages` Qiro sent: its answer (refused: the message
    /// stays and the ghost goes) and the message leaving the history
    /// (`message_deleted`) both end the wait.
    Sent(RequestId),
    /// A delete applied here, with no answer to wait for (the demo): only
    /// the message leaving ends the wait.
    Local,
}

/// Where a ghost is: waiting for the deletion to land, or crumbling.
enum GhostStage {
    /// Deletion requested at this instant, not landed yet.
    Waiting {
        deletion: Deletion,
        requested: Instant,
    },
    /// The message left the history at `started`: the animation's clock.
    /// `deletion` is still the `Sent` request until its answer is taken
    /// (the update that removed the message can come first), so the ack
    /// of a delete that landed first is not left behind.
    Crumbling {
        started: Instant,
        dust: Rc<Dust>,
        deletion: Deletion,
    },
}

pub(super) struct Vanishing {
    message: HistoryMessage,
    stage: GhostStage,
    leaving: Leaving,
    /// The row (window points) when deleted.
    row: Option<Bounds<Pixels>>,
    palette: Rc<Palette>,
}

/// Whether any ghost is on screen and moving: a waiting one shows nothing
/// and one that is over is only waiting to be pruned.
fn animating(ghosts: &[Vanishing], now: Instant) -> bool {
    ghosts
        .iter()
        .any(|ghost| !ghost.is_waiting() && ghost.phase(now) != Phase::Done)
}

/// How far a crumbling message has got, as far as the history rows care:
/// the rows change when this does, never while the animation runs on.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Phase {
    /// Deletion requested, not landed yet: the message is still whole.
    Intact,
    /// The message's closing gap is among the rows.
    InRows,
    /// Only dust is left, painted over the history.
    Dust,
    /// Nothing left to show: due to be dropped.
    Done,
}

impl Vanishing {
    fn is(&self, chat_id: ChatId, id: MessageId) -> bool {
        self.message.chat_id == chat_id && self.message.id == id
    }

    /// The message left the history, or is out of sight until its delete is
    /// sent (`state::Withheld`).
    fn is_gone(&self, session: Option<&qiro::state::Session>) -> bool {
        let message = &self.message;
        session.is_some_and(|session| {
            session.message_deleted(message.chat_id, message.id)
                || session
                    .withheld
                    .hides_message(message.chat_id, message.id, message.date)
        })
    }

    fn is_waiting(&self) -> bool {
        matches!(self.stage, GhostStage::Waiting { .. })
    }

    fn phase(&self, now: Instant) -> Phase {
        if let GhostStage::Waiting { requested, .. } = self.stage {
            // A clock behind the request counts as no time passed.
            let waited = now
                .checked_duration_since(requested)
                .unwrap_or(Duration::ZERO);
            return if waited < VANISH_WAIT {
                Phase::Intact
            } else {
                Phase::Done
            };
        }
        let t = self.elapsed(now).unwrap_or(0.);
        if t >= DUST_LIFE {
            Phase::Done
        } else if self.row.is_some() && t < self.collapse() {
            Phase::InRows
        } else {
            Phase::Dust
        }
    }

    /// Seconds into the animation at `now`, the instant the rest of the
    /// vanish logic judges (`vanish_now`), so paint, the rows hash and the
    /// remeasure all agree.
    fn elapsed(&self, now: Instant) -> Option<f32> {
        let GhostStage::Crumbling { started, .. } = self.stage else {
            return None;
        };
        Some(
            now.checked_duration_since(started)
                .unwrap_or(Duration::ZERO)
                .as_secs_f32(),
        )
    }

    fn collapse(&self) -> f32 {
        let height = self.row.map_or(0., |row| row.size.height / px(1.));
        (COLLAPSE_BASE + height * COLLAPSE_PER_PX).min(COLLAPSE_MAX)
    }
}

/// A photo's preview, for coloring its dust.
fn picture_of(message: &HistoryMessage) -> Option<image::RgbaImage> {
    let MessageContent::Photo(photo) = &message.content else {
        return None;
    };
    let mini = photo.minithumbnail.as_ref()?;
    Some(image::load_from_memory(&mini.data).ok()?.to_rgba8())
}

impl QiroApp {
    /// Remember the messages about to be deleted — where they are on
    /// screen and what they look like — so they can crumble once the
    /// deletion lands. `true` when a ghost now holds the request of a
    /// [`Deletion::Sent`]: only then does the caller register it with
    /// `RequestAcks::expect` (`settle_ghosts` takes the answer, or forgets
    /// the request when the wait runs out), so a request no ghost holds
    /// leaves nothing in the acks.
    pub(super) fn begin_vanish(
        &self,
        chat_id: ChatId,
        ids: &[MessageId],
        deletion: Deletion,
    ) -> bool {
        self.begin_leaving(chat_id, ids, deletion, Leaving::Drift)
    }

    fn begin_leaving(
        &self,
        chat_id: ChatId,
        ids: &[MessageId],
        deletion: Deletion,
        leaving: Leaving,
    ) -> bool {
        // `ThanosEffect::Supported`: not with "Effects in messages" or
        // interface animations saving power.
        if qiro::power_saving::on(qiro::power_saving::Flag::ChatEffects)
            || qiro::power_saving::reduce_motion_now()
        {
            return false;
        }
        let Some(history) = self.session().and_then(|s| s.histories.get(&chat_id.0)) else {
            return false;
        };
        let now = self.vanish_clock_now();
        // A borrow conflict drops the request: the message just vanishes
        // without the effect.
        let Ok(mut vanishing) = self.history.vanishing.try_borrow_mut() else {
            return false;
        };
        let mut held = false;
        for id in ids {
            let Some(message) = history.messages.get(&id.0) else {
                continue;
            };
            if self.withholds(message) {
                continue;
            }
            // A second request for a message already waiting or crumbling
            // would draw a second ghost over the first.
            if vanishing.iter().any(|ghost| {
                ghost.message.chat_id == message.chat_id && ghost.message.id == message.id
            }) {
                continue;
            }
            let (row, bubble) = painted_now(ChatMessage::new(chat_id, *id))
                .map_or((None, None), |(row, bubble)| {
                    ((row.size.height > px(0.)).then_some(row), bubble)
                });
            let palette = Rc::new(Palette {
                fill: Hsla::from(if message.is_outgoing {
                    super::chat_theme::accent_strong()
                } else {
                    super::chat_theme::bg_bubble_incoming()
                }),
                text: Hsla::from(if message.is_outgoing {
                    super::chat_theme::text_on_fill()
                } else {
                    super::chat_theme::text_bright()
                }),
                photo: picture_of(message),
                bubble: row
                    .zip(bubble)
                    .map(|(row, bubble)| Bounds::new(bubble.origin - row.origin, bubble.size)),
            });
            held = true;
            vanishing.push(Vanishing {
                message: message.clone(),
                stage: GhostStage::Waiting {
                    deletion,
                    requested: now,
                },
                leaving,
                row,
                palette,
            });
        }
        held
    }

    /// `message` is deleted and waits for its undo or its send.
    fn withholds(&self, message: &HistoryMessage) -> bool {
        self.session().is_some_and(|session| {
            session
                .withheld
                .hides_message(message.chat_id, message.id, message.date)
        })
    }

    /// The dissolves of the messages an undo brings back end at once.
    /// Called while they are still withheld.
    pub(super) fn end_withheld_vanish(&self) {
        if let Ok(mut vanishing) = self.history.vanishing.try_borrow_mut() {
            vanishing.retain(|ghost| !self.withholds(&ghost.message));
        }
    }

    /// Put the crumbling messages back among `messages` (oldest first)
    /// while their gap closes; drop the finished ones and the messages a
    /// delete that can still be undone hides.
    pub(super) fn merge_vanishing(&self, messages: &mut Vec<HistoryMessage>) {
        // An emptied chat has no first message: it is the chat shown.
        let chat = messages
            .first()
            .map(|m| m.chat_id)
            .or_else(|| self.vanish_chat_shown());
        if self.session().is_some_and(|s| !s.withheld.is_empty()) {
            messages.retain(|message| !self.withholds(message));
        }
        let now = self.vanish_now();
        self.prune_vanishing(now);
        // A borrow conflict leaves the rows as they are for this frame.
        let Ok(mut vanishing) = self.history.vanishing.try_borrow_mut() else {
            return;
        };
        let mut added = false;
        for ghost in vanishing.iter_mut() {
            if Some(ghost.message.chat_id) != chat
                || messages.iter().any(|m| m.id == ghost.message.id)
            {
                continue;
            }
            // Missing from the rows is not deleted: a switch of topic, a
            // search or a jump leaves the message out of them too.
            if ghost.is_waiting() && !ghost.is_gone(self.session()) {
                continue;
            }
            if ghost.is_waiting() {
                let GhostStage::Waiting { deletion, .. } = ghost.stage else {
                    continue;
                };
                ghost.stage = GhostStage::Crumbling {
                    deletion,
                    started: now,
                    dust: Rc::default(),
                };
            }
            // The row stays, closing, until its gap is gone.
            if ghost.phase(now) == Phase::InRows {
                messages.push(ghost.message.clone());
                added = true;
            }
        }
        if added {
            messages.sort_by_key(|m| m.id.0);
        }
    }

    /// A chat with no messages left still shows its rows while a deleted
    /// message crumbles: the last message's dust and closing gap are drawn
    /// among them, not over the empty pane.
    pub(super) fn vanishing_in_emptied(&self, chat: ChatId) -> bool {
        let now = self.vanish_now();
        let Ok(vanishing) = self.history.vanishing.try_borrow() else {
            return false;
        };
        vanishing.iter().any(|ghost| {
            ghost.message.chat_id == chat
                && ghost.phase(now) != Phase::Done
                && (!ghost.is_waiting() || ghost.is_gone(self.session()))
        })
    }

    /// Drop the dissolves that are over. A ghost that holds a sent
    /// delete's request is left to `settle_ghosts`, which forgets the
    /// request as it drops the ghost (while an account is live to settle).
    fn prune_vanishing(&self, now: Instant) {
        let settled_elsewhere = self.live.is_some();
        if let Ok(mut vanishing) = self.history.vanishing.try_borrow_mut() {
            vanishing.retain(|ghost| {
                ghost.phase(now) != Phase::Done
                    || (settled_elsewhere && held_request(ghost).is_some())
            });
        }
    }

    /// Judge the dissolves at one instant for this frame: taken once at the
    /// top of `conversation`, read by the rows work and the dust alike.
    pub(super) fn pin_vanish_now(&self) {
        self.history.vanish_now.set(Some(self.vanish_clock_now()));
    }

    fn vanish_now(&self) -> Instant {
        self.history
            .vanish_now
            .get()
            .unwrap_or_else(|| self.vanish_clock_now())
    }

    /// The chat the history in place shows.
    fn vanish_chat_shown(&self) -> Option<ChatId> {
        self.session().and_then(|session| session.open_chat_id())
    }

    fn vanish_clock_now(&self) -> Instant {
        self.history.vanish_clock.get().now()
    }

    /// Seconds since a crumbling message left the history. `None` on a
    /// borrow conflict too: the row is drawn unchanged for that one frame.
    /// Matched by chat and message: message ids repeat across channels and
    /// supergroups, and the dissolve outlives a switch to another chat.
    pub(super) fn vanish_progress(&self, chat_id: ChatId, id: MessageId) -> Option<f32> {
        let now = self.vanish_now();
        let vanishing = self.history.vanishing.try_borrow().ok()?;
        vanishing
            .iter()
            .find(|ghost| ghost.is(chat_id, id))?
            .elapsed(now)
    }

    /// For the history rows key: what is withheld, which messages crumble and how far each
    /// has got (`Phase`), not the animation's progress. The rows read that
    /// at render (`vanish_progress`), so the key only changes when a
    /// dissolve starts, moves on to dust or ends.
    ///
    /// A borrow conflict hashes a sentinel, never `None`: the rows are then
    /// built whole and the splice stands down, rather than assuming no
    /// dissolve runs.
    pub(super) fn vanish_rows_hash(&self) -> Option<u64> {
        use std::hash::{Hash, Hasher};
        let Ok(vanishing) = self.history.vanishing.try_borrow() else {
            return Some(VANISH_BUSY);
        };
        let withheld = self.session().and_then(|s| s.withheld.rows_hash());
        if vanishing.is_empty() && withheld.is_none() {
            return None;
        }
        let now = self.vanish_now();
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        withheld.hash(&mut hasher);
        for ghost in vanishing.iter() {
            (ghost.message.id.0, ghost.phase(now)).hash(&mut hasher);
        }
        Some(hasher.finish())
    }

    /// A crumbling message's row, `t` seconds in: whole in the frame its
    /// dust is made from, then an empty gap closing with a half-sine ease.
    pub(super) fn ghost_row(
        &self,
        chat_id: ChatId,
        id: MessageId,
        t: f32,
        row: AnyElement,
    ) -> AnyElement {
        let Ok(vanishing) = self.history.vanishing.try_borrow() else {
            return row;
        };
        let Some(ghost) = vanishing.iter().find(|ghost| ghost.is(chat_id, id)) else {
            return row;
        };
        let Some(bounds) = ghost.row else {
            return div().into_any_element();
        };
        // A date or a service line leaves no dust.
        if let GhostStage::Crumbling { dust, .. } = &ghost.stage
            && !dust.is_made()
            && !super::service_row::is_service_row(&ghost.message.content)
        {
            return Recorded {
                child: row,
                dust: dust.clone(),
            }
            .into_any_element();
        }
        let closing = (t / ghost.collapse()).clamp(0., 1.);
        // `anim::halfSine`.
        let eased = (closing * std::f32::consts::FRAC_PI_2).sin();
        div()
            .h(bounds.size.height * (1. - eased))
            .into_any_element()
    }

    /// List indices (into the built rows, not the message history) of the
    /// rows whose gap is closing: only those are measured again each frame.
    ///
    /// This reads the same instant as paint and the rows hash
    /// (`vanish_now`: the frame's pin, else the clock's time), so the
    /// remeasure and the drawn gap agree however long a frame takes.
    pub(super) fn closing_rows(&self) -> Vec<usize> {
        let now = self.vanish_now();
        let shown = self.vanish_chat_shown();
        let Ok(vanishing) = self.history.vanishing.try_borrow() else {
            return Vec::new();
        };
        vanishing
            .iter()
            .filter(|ghost| Some(ghost.message.chat_id) == shown)
            .filter(|ghost| ghost.row.is_some())
            .filter(|ghost| ghost.elapsed(now).is_some_and(|t| t < ghost.collapse()))
            .filter_map(|ghost| {
                let id = ghost.message.id;
                self.history
                    .rows
                    .iter()
                    .position(|row| row.first_id() == Some(id))
            })
            .collect()
    }

    /// The dust of every crumbling message, over the history.
    pub(super) fn vanish_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.prune_vanishing(self.vanish_now());
        // The list keeps each row's measured height, so a gap that is
        // closing is measured again every frame to pull the rows below up.
        // The borrow is dropped before the list is updated.
        let closing = self.closing_rows();
        if !closing.is_empty() {
            self.history.scroller.update(cx, |state, cx| {
                for row in closing {
                    let _ = state.remeasure_items(row..row + 1, cx);
                }
            });
        }
        // The rows are kept while it runs: the frame clock drives it. The
        // tick is requested with no borrow held.
        // A conflict keeps the tick going for a bounded run of frames: the
        // next frame normally sorts it out.
        let now = self.vanish_now();
        let running = match self.history.vanishing.try_borrow() {
            Ok(vanishing) => {
                self.history.vanish_conflicts.set(0);
                // A delete still waiting for its answer shows nothing, so it
                // asks for no frames: the answer renders and starts it.
                // One that is over is only waiting to be pruned.
                animating(&vanishing, now)
            }
            Err(_) => conflict_keeps_running(&self.history.vanish_conflicts),
        };
        if running {
            self.request_animation_tick(60, cx);
        } else if self.history.vanish_conflicts.get() == MAX_CONFLICT_FRAMES + 1 {
            // The bound just stopped the tick: paint once more so the next
            // render prunes the finished ghosts.
            cx.notify();
        }
        let now = self.vanish_now();
        let shown = self.vanish_chat_shown();
        let Ok(vanishing) = self.history.vanishing.try_borrow() else {
            return None;
        };
        // Only the shown chat's dust: another chat's would paint over rows
        // that are not its own.
        let flying: Vec<Flying> = vanishing
            .iter()
            .filter(|ghost| Some(ghost.message.chat_id) == shown)
            .filter_map(|ghost| match &ghost.stage {
                GhostStage::Crumbling { dust, .. } => Some(Flying {
                    t: ghost.elapsed(now)?,
                    seed: ghost.message.id.0 as u64,
                    leaving: ghost.leaving,
                    palette: ghost.palette.clone(),
                    dust: dust.clone(),
                }),
                GhostStage::Waiting { .. } => None,
            })
            .collect();
        if flying.is_empty() {
            return None;
        }
        Some(
            canvas(
                |_, _, _| {},
                // Painted after the rows, in the same frame.
                move |area, _, window, _| {
                    dust::make(&flying, window);
                    let pulled: Vec<_> = flying
                        .iter()
                        .filter_map(|ghost| Some((ghost.t, ghost.dust.grains()?)))
                        .collect();
                    black_hole::paint(area, &pulled, window);
                    let clouds: Vec<_> = flying
                        .iter()
                        .filter_map(|ghost| Some((ghost.t, ghost.dust.cloud()?)))
                        .collect();
                    dust::paint(area, &clouds, window);
                },
            )
            .absolute()
            .inset_0()
            .size_full()
            .into_any_element(),
        )
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
impl QiroApp {
    /// Give every dissolve a painted row (nothing is painted in a test) so
    /// its row phase lasts as long as one can.
    pub(super) fn paint_vanishing_for_test(&self) {
        let area = Bounds::new(point(px(0.), px(0.)), size(px(300.), px(2000.)));
        for ghost in self.history.vanishing.borrow_mut().iter_mut() {
            ghost.row = Some(area);
        }
    }

    /// Settle the dissolves with `acks`, as the poll does with the session's.
    pub(super) fn settle_ghosts_for_test(&self, acks: &mut qiro::state::RequestAcks) {
        settle::settle_ghosts(&self.history.vanishing, self.vanish_clock_now(), acks);
    }

    /// How many dissolves still hold a sent delete's request.
    pub(super) fn vanishing_held_for_test(&self) -> usize {
        let ghosts = self.history.vanishing.borrow();
        ghosts
            .iter()
            .filter(|ghost| settle::held_request(ghost).is_some())
            .count()
    }

    /// Whether the dissolves ask for animation frames now.
    pub(super) fn vanishing_animating_for_test(&self) -> bool {
        animating(&self.history.vanishing.borrow(), self.vanish_now())
    }

    /// Whether each dissolve held a painted row to start its dust from.
    pub(super) fn vanishing_painted_for_test(&self) -> Vec<bool> {
        self.history
            .vanishing
            .borrow()
            .iter()
            .map(|ghost| ghost.row.is_some())
            .collect()
    }

    /// Stop the dissolves' clock: from now on it moves only by
    /// `advance_vanish_clock` (and `set_vanishing_clock` pins its instant).
    pub(super) fn freeze_vanish_clock(&self) {
        let now = self.vanish_clock_now();
        self.history.vanish_clock.set(VanishClock::Manual(now));
    }

    /// Move the stopped clock `secs` on. The frame pin is left alone: the
    /// next frame (or `pin_vanish_now`) takes the new instant.
    pub(super) fn advance_vanish_clock(&self, secs: f32) {
        let now = self.vanish_clock_now();
        let later = now
            .checked_add(Duration::from_secs_f32(secs))
            .unwrap_or(now);
        self.history.vanish_clock.set(VanishClock::Manual(later));
    }

    /// The dissolves still held, and the clock the frame last pinned.
    pub(super) fn vanishing_state_for_test(&self) -> (usize, Option<Instant>) {
        (
            self.history.vanishing.borrow().len(),
            self.history.vanish_now.get(),
        )
    }

    /// Stop the clock and put every started dissolve `secs` into its
    /// animation at the pinned instant.
    pub(super) fn set_vanishing_clock(&self, secs: f32) {
        self.freeze_vanish_clock();
        self.pin_vanish_now();
        let back = Duration::from_secs_f32(secs);
        let now = self.vanish_now();
        for ghost in self.history.vanishing.borrow_mut().iter_mut() {
            if let GhostStage::Crumbling { started, .. } = &mut ghost.stage
                && let Some(moved) = now.checked_sub(back)
            {
                *started = moved;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_CONFLICT_FRAMES, conflict_keeps_running};

    #[test]
    fn a_leaked_borrow_stops_the_tick_after_the_bound() {
        let conflicts = std::cell::Cell::new(0);
        for _ in 0..MAX_CONFLICT_FRAMES {
            assert!(conflict_keeps_running(&conflicts));
        }
        assert!(!conflict_keeps_running(&conflicts));
        assert!(!conflict_keeps_running(&conflicts));
    }
}
