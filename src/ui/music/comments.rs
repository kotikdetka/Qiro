//! SoundCloud's comments beside the words, each at its second of the track:
//! a row of round avatars at the right edge, at
//! the line being sung, the newest first. Pointing at one shows what it says;
//! a click goes to its second.
//!
//! Where a comment stands and how much it shows come from the track's
//! position alone, so a seek needs no upkeep.
use super::*;
use crate::ui::surface_reveal;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use qiro::soundcloud::{Comment, CommentPage};

/// How long a comment stays up, in the track's own time.
const STAYS_MS: f64 = 7000.;
/// How long it takes to come and to go.
const FADE_MS: f64 = 200.;
const AVATAR: f32 = 28.;
const STEP: f32 = 32.;
/// Avatars side by side; the last stands for all the rest.
const PLACES: usize = 3;
pub(super) const ROW_W: f32 = STEP * PLACES as f32;
pub(super) const ROW_H: f32 = 32.;
const CARD_W: f32 = 360.;

/// The place of the row under the pointer, and which of the comments it
/// stands for is being read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pointed {
    place: usize,
    nth: usize,
}

/// What a comment's card says.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CommentCard {
    comment: Comment,
    /// Which one it is, of how many in its place.
    turn: Option<(usize, usize)>,
}

/// The comments of one track, as far as they were asked for.
#[derive(Default)]
pub(super) struct Comments {
    /// Whose they are.
    track: String,
    /// By their moment.
    list: Vec<Comment>,
    /// The page after `list`; ready with `None` when that was the last.
    more: Fetch<Option<String>>,
    pointed: Option<Pointed>,
}

impl Comments {
    #[cfg(feature = "demo-capture")]
    pub(super) fn ready(track: &str, list: Vec<Comment>) -> Self {
        Self {
            track: track.into(),
            list,
            more: Fetch::Ready(None),
            pointed: None,
        }
    }

    /// Take a page; one that repeats a comment adds it once.
    fn take(&mut self, page: CommentPage) {
        for comment in page.comments {
            if self.list.iter().all(|known| known.id != comment.id) {
                self.list.push(comment);
            }
        }
        self.list.sort_by_key(|comment| comment.at_ms);
        self.more = Fetch::Ready(page.next);
    }

    /// What to ask for at `now_ms`: `Some(None)` is the first page.
    fn wanted(&self, now_ms: f64) -> Option<Option<String>> {
        match &self.more {
            Fetch::Idle => Some(None),
            Fetch::Ready(Some(next)) => self
                .list
                .last()
                .is_none_or(|last| last.at_ms as f64 <= now_ms + STAYS_MS)
                .then(|| Some(next.clone())),
            Fetch::Ready(None) | Fetch::Loading { .. } | Fetch::Failed(_) => None,
        }
    }
}

/// How much of a comment left at `at_ms` shows at `now_ms`, 0 to 1.
fn presence(at_ms: u64, now_ms: f64) -> f32 {
    let age = now_ms - at_ms as f64;
    (age / FADE_MS)
        .min((STAYS_MS - age) / FADE_MS)
        .clamp(0., 1.) as f32
}

/// The comments up at `now_ms`, the newest first, with their presence.
fn shown(list: &[Comment], now_ms: f64) -> Vec<(&Comment, f32)> {
    list.iter()
        .rev()
        .map(|comment| (comment, presence(comment.at_ms, now_ms)))
        .filter(|(_, presence)| *presence > 0.)
        .collect()
}

/// Who stands where in the row: each by itself while there is room.
fn places(mut up: Vec<Comment>) -> Vec<Vec<Comment>> {
    let rest = up.split_off(up.len().min(PLACES - 1));
    let mut places: Vec<Vec<Comment>> = up.into_iter().map(|comment| vec![comment]).collect();
    if !rest.is_empty() {
        places.push(rest);
    }
    places
}

impl QiroApp {
    /// Keep to `track`'s comments and ask for more of them; the music's
    /// place in ms, or `None` with the comments off.
    fn follow_comments(&mut self, track: &Track, cx: &mut Context<Self>) -> Option<f64> {
        if !self.chat_prefs.track_comments {
            return None;
        }
        if self.music.comments.track != track.id {
            self.music.comments = Comments {
                track: track.id.clone(),
                ..Comments::default()
            };
        }
        let now_ms = self.active_position_secs().unwrap_or(0.) * 1000.;
        if let Some(next) = self.music.comments.wanted(now_ms) {
            self.ask_comments(next, cx);
        }
        Some(now_ms)
    }

    /// The row, `ROW_W` by `ROW_H`, or nothing while nobody has said anything
    /// here. A card is at most `wide` and goes over the row, or under it with
    /// less than it needs of the `above`.
    pub(super) fn track_comments(
        &mut self,
        track: &Track,
        wide: f32,
        above: f32,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let now_ms = self.follow_comments(track, cx)?;
        let (mut strength, mut up) = (Vec::new(), Vec::new());
        for (comment, presence) in shown(&self.music.comments.list, now_ms) {
            strength.push(presence);
            up.push(comment.clone());
        }
        if strength.iter().any(|presence| *presence < 1.) && self.is_playing() {
            self.request_app_tick(60, cx);
        }
        let places = places(up);
        let card = self.music.comments.pointed.and_then(|pointed| {
            let group = places.get(pointed.place)?;
            let nth = pointed.nth.min(group.len().saturating_sub(1));
            Some(CommentCard {
                comment: group.get(nth)?.clone(),
                turn: (group.len() > 1).then_some((nth + 1, group.len())),
            })
        });
        if card.is_none() {
            self.music.comments.pointed = None;
        }
        let now = surface_reveal::now();
        let animate = surface_reveal::animate(cx);
        let presence = &mut self.frame.surfaces.music_comment;
        let card = presence.follow(card, 0, animate, now);
        if presence.moving(now) {
            self.request_app_tick(60, cx);
        }
        if places.is_empty() && card.is_none() {
            return None;
        }
        let mut row = div().relative().w(px(ROW_W)).h(px(ROW_H));
        let mut left = 2.;
        for (place, group) in places.iter().enumerate() {
            let presence = if group.len() > 1 {
                1.
            } else {
                strength.get(place).copied().unwrap_or(1.)
            };
            row = row.child(self.comment_avatar(place, group, left, presence, cx));
            // The ones after it give way as it grows.
            left += STEP * presence;
        }
        let card = card.map(|drawn| {
            let width = CARD_W.min(wide);
            let card = self.comment_card(&drawn.value, cx);
            // As tall as the text could make it.
            let letters = drawn.value.comment.text.chars().count() as f32;
            let tall = 72. + 18. * (letters * 7. / (width - 32.).max(1.)).ceil().min(12.);
            div()
                .absolute()
                .right_0()
                .w(px(width))
                .opacity(drawn.shown)
                .map(|place| {
                    if above >= tall + 8. {
                        place.bottom(px(ROW_H + 8.))
                    } else {
                        place.top(px(ROW_H + 8.))
                    }
                })
                .child(card)
        });
        Some(row.children(card).into_any_element())
    }

    fn ask_comments(&mut self, next: Option<String>, cx: &mut Context<Self>) {
        let id = self.music.comments.track.clone();
        let asked = id.clone();
        let task = self.ask_cloud(
            cx,
            move |client| client.comments(&id, next.as_deref()),
            move |this, answer, _| {
                let comments = &mut this.music.comments;
                if comments.track != asked {
                    return;
                }
                match answer {
                    Ok(page) => comments.take(page),
                    Err(error) => comments.more = Fetch::Failed(error_text(&error)),
                }
            },
        );
        self.music.comments.more = Fetch::Loading { _task: task };
    }

    /// The picture of who wrote `comment`, or the first letter of the name.
    fn comment_face(&mut self, comment: &Comment, cx: &mut Context<Self>) -> AnyElement {
        let picture = self.music_cover(&comment.avatar, cx);
        let theme = cx.theme();
        match picture {
            Some(path) => img(crate::ui::image_budget::sized_media(
                &path,
                (px(AVATAR), px(AVATAR)),
                None,
                crate::ui::image_budget::Fit::Cover,
            ))
            .size(px(AVATAR))
            .flex_none()
            .rounded_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
            None => div()
                .size(px(AVATAR))
                .flex_none()
                .rounded_full()
                .bg(theme.primary)
                .text_color(theme.primary_foreground)
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .flex()
                .items_center()
                .justify_center()
                .children(
                    comment
                        .author
                        .chars()
                        .next()
                        .map(|c| c.to_uppercase().to_string()),
                )
                .into_any_element(),
        }
    }

    /// The first of `group` as an avatar, with the count when it stands for
    /// more than itself: the wheel goes through them.
    fn comment_avatar(
        &mut self,
        place: usize,
        group: &[Comment],
        left: f32,
        presence: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let nth = match self.music.comments.pointed {
            Some(pointed) if pointed.place == place => {
                pointed.nth.min(group.len().saturating_sub(1))
            }
            _ => 0,
        };
        let Some(first) = group.get(nth) else {
            return div().into_any_element();
        };
        let face = self.comment_face(first, cx);
        let theme = cx.theme();
        let count = match group.len() {
            0 | 1 => None,
            2..=99 => Some(group.len().to_string()),
            _ => Some("99+".to_string()),
        };
        let (at, many) = (first.at_ms as f64 / 1000., group.len());
        div()
            .id(("music-comment", place))
            .absolute()
            .top(px((ROW_H - AVATAR) / 2.))
            .left(px(left))
            .size(px(AVATAR))
            .rounded_full()
            .opacity(presence)
            .occlude()
            .cursor_pointer()
            .role(Role::Button)
            .aria_label(SharedString::from(format!(
                "{}: {}",
                first.author, first.text
            )))
            .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                let pointed = &mut this.music.comments.pointed;
                if *over {
                    *pointed = Some(Pointed { place, nth: 0 });
                } else if pointed.is_some_and(|pointed| pointed.place == place) {
                    *pointed = None;
                }
                cx.notify();
            }))
            .on_scroll(cx.listener(move |this, event: &ScrollEvent, _, cx| {
                cx.stop_propagation();
                let down = event.delta.pixel_delta(px(18.)).y;
                if many < 2 || down == px(0.) {
                    return;
                }
                let step = if down < px(0.) { 1 } else { many - 1 };
                this.music.comments.pointed = Some(Pointed {
                    place,
                    nth: (nth + step) % many,
                });
                cx.notify();
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.seek_active_to(at, cx);
            }))
            .child(face)
            .when_some(count, |avatar, count| {
                avatar.child(
                    div()
                        .absolute()
                        .bottom(px(-2.))
                        .right(px(-2.))
                        .h(px(16.))
                        .min_w(px(16.))
                        .px(px(3.))
                        .rounded_full()
                        .bg(theme.background)
                        .text_color(theme.foreground)
                        .text_size(px(10.))
                        .line_height(px(16.))
                        .text_center()
                        .child(count),
                )
            })
            .into_any_element()
    }

    /// Who says what, and at which second.
    fn comment_card(&mut self, card: &CommentCard, cx: &mut Context<Self>) -> Div {
        let comment = &card.comment;
        let face = self.comment_face(comment, cx);
        let theme = cx.theme();
        let author = match card.turn {
            Some((nth, of)) => format!("{} · {nth}/{of}", comment.author),
            None => comment.author.clone(),
        };
        div()
            .p(px(16.))
            .rounded(px(22.))
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .shadow(crate::ui::chrome::frames::card_shadow(theme))
            .text_size(px(13.))
            .line_height(px(18.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .h(px(AVATAR))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(face)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(crate::ui::bidi_line::one_line_plain(author)),
                    )
                    .child(div().flex_none().text_color(theme.muted_foreground).child(
                        qiro::voice::format_voice_duration((comment.at_ms / 1000) as i32),
                    )),
            )
            .child(div().line_clamp(12).child(comment.text.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    fn comment(id: u32, at_ms: u64) -> Comment {
        Comment {
            id: id.to_string(),
            at_ms,
            ..Comment::default()
        }
    }

    #[test]
    fn a_comment_is_up_for_seven_seconds_and_the_newest_stands_first() {
        let list = [comment(1, 1000), comment(2, 4000), comment(3, 60_000)];
        let at = |now| {
            shown(&list, now)
                .into_iter()
                .map(|(c, _)| c.id.as_str())
                .collect::<Vec<_>>()
        };
        assert!(at(900.).is_empty());
        assert_eq!(at(5000.), ["2", "1"]);
        assert_eq!(at(8500.), ["2"]);
        assert_eq!(presence(1000, 1100.), 0.5);
        assert_eq!(presence(1000, 4000.), 1.);
    }

    #[test]
    fn the_next_page_is_asked_for_as_the_loaded_ones_run_out() {
        let mut comments = Comments::default();
        assert_eq!(comments.wanted(0.), Some(None));
        let page = |ids: &[u32], next: Option<&str>| CommentPage {
            comments: ids
                .iter()
                .map(|id| comment(*id, u64::from(*id) * 10_000))
                .collect(),
            next: next.map(str::to_string),
        };
        comments.take(page(&[1, 2], Some("more")));
        assert_eq!(comments.wanted(0.), None);
        assert_eq!(comments.wanted(12_000.), None);
        assert_eq!(comments.wanted(13_000.), Some(Some("more".into())));
        comments.take(page(&[2, 3], None));
        assert_eq!(comments.list.len(), 3);
        assert_eq!(comments.wanted(f64::MAX), None);
    }

    #[test]
    fn the_third_place_stands_for_all_the_rest() {
        let sizes = |count: u32| {
            let up = (0..count).map(|id| comment(id, 0)).collect();
            places(up).iter().map(Vec::len).collect::<Vec<_>>()
        };
        assert!(sizes(0).is_empty());
        assert_eq!(sizes(2), [1, 1]);
        assert_eq!(sizes(3), [1, 1, 1]);
        assert_eq!(sizes(7), [1, 1, 5]);
    }
}
