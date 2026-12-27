//! SoundCloud's comments over the cover, each at its second of the track
//! (mokaGram's `TimedComments`): a row of round avatars, the newest first.
//! Pointing at one shows what it says; a click goes to its second.
//!
//! Where a comment stands and how much it shows come from the track's
//! position alone, so a seek needs no upkeep.
use super::*;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use qiro::soundcloud::{Comment, CommentPage};

/// How long a comment stays up, in the track's own time.
const STAYS_MS: f64 = 7000.;
/// How long it takes to come and to go.
const FADE_MS: f64 = 200.;
const AVATAR: f32 = 28.;
const STEP: f32 = 32.;
/// Comments asked for ahead of the music, for the marks on the bar.
const AHEAD: usize = 400;
/// Marks closer than this on the bar stand as one.
const MARK_GAP: f32 = 10.;
const MARK: f32 = 6.;
/// Comments a crowded place's card names.
const NAMED: usize = 5;

/// The comments of one track, as far as they were asked for.
#[derive(Default)]
pub(super) struct Comments {
    /// Whose they are.
    track: String,
    /// By their moment.
    list: Vec<Comment>,
    /// The page after `list`; ready with `None` when that was the last.
    more: Fetch<Option<String>>,
}

impl Comments {
    #[cfg(feature = "demo-capture")]
    pub(super) fn ready(track: &str, list: Vec<Comment>) -> Self {
        Self {
            track: track.into(),
            list,
            more: Fetch::Ready(None),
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
            Fetch::Ready(Some(next)) => (self.list.len() < AHEAD
                || self
                    .list
                    .last()
                    .is_none_or(|last| last.at_ms as f64 <= now_ms + STAYS_MS))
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

/// The comments as marks on a line `width` wide: those of one place
/// together.
fn marks(list: &[Comment], duration_ms: f64, width: f32) -> Vec<(f32, Vec<Comment>)> {
    let mut marks: Vec<(f32, Vec<Comment>)> = Vec::new();
    for comment in list {
        let at = (comment.at_ms as f64 / duration_ms) as f32;
        // Left past the end, as after the track was cut.
        if !(0. ..=1.).contains(&at) {
            continue;
        }
        match marks.last_mut() {
            Some((first, group)) if (at - *first) * width < MARK_GAP => group.push(comment.clone()),
            _ => marks.push((at, vec![comment.clone()])),
        }
    }
    marks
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

    /// A mark on the progress line for each place somebody commented; the
    /// line is `width` wide, or close to it.
    pub(super) fn comment_marks(
        &mut self,
        track: Option<&Track>,
        duration: f64,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(track) = track.filter(|_| duration > 0.) else {
            return Vec::new();
        };
        if self.follow_comments(track, cx).is_none() {
            return Vec::new();
        }
        let color = self.music_theme(cx).foreground;
        marks(&self.music.comments.list, duration * 1000., width)
            .into_iter()
            .filter_map(|(at, group)| {
                let first = group.first()?;
                let (id, secs) = (first.id.clone(), first.at_ms as f64 / 1000.);
                let label = format!("{}: {}", first.author, first.text);
                Some(
                    div()
                        .id(SharedString::from(format!("music-mark-{id}")))
                        .absolute()
                        .left(relative(at))
                        .top_0()
                        .bottom_0()
                        .ml(px(-MARK_GAP / 2.))
                        .w(px(MARK_GAP))
                        .flex()
                        .items_center()
                        .justify_center()
                        .occlude()
                        .cursor_pointer()
                        .role(Role::Button)
                        .aria_label(SharedString::from(label))
                        .tooltip(move |window, cx| {
                            let card = group.clone();
                            Tooltip::element(move |_, cx| comment_card(&card, cx)).build(window, cx)
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.seek_active_to(secs, cx);
                        }))
                        .child(div().size(px(MARK)).rounded_full().bg(color.opacity(0.55)))
                        .with_animation(
                            SharedString::from(format!("music-mark-in-{id}")),
                            Animation::new(std::time::Duration::from_millis(200)),
                            |mark, t| {
                                mark.opacity(if crate::ui::motion::interface_animations_off() {
                                    1.
                                } else {
                                    t
                                })
                            },
                        )
                        .into_any_element(),
                )
            })
            .collect()
    }

    /// The row for a place `width` wide, or nothing while nobody has said
    /// anything here.
    pub(super) fn track_comments(
        &mut self,
        track: &Track,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let now_ms = self.follow_comments(track, cx)?;
        let up: Vec<(Comment, f32)> = shown(&self.music.comments.list, now_ms)
            .into_iter()
            .map(|(comment, presence)| (comment.clone(), presence))
            .collect();
        if up.iter().any(|(_, presence)| *presence < 1.) && self.is_playing() {
            self.request_app_tick(60, cx);
        }
        let places = ((width / STEP) as usize).max(1);
        let alone = if up.len() > places {
            places - 1
        } else {
            up.len()
        };
        let mut left = 0.;
        let mut row = div().relative().w(px(width)).h(px(AVATAR + 4.));
        for (comment, presence) in up.iter().take(alone) {
            row =
                row.child(self.comment_avatar(std::slice::from_ref(comment), left, *presence, cx));
            // The ones after it give way as it grows.
            left += STEP * presence;
        }
        let rest: Vec<Comment> = up
            .into_iter()
            .skip(alone)
            .map(|(comment, _)| comment)
            .collect();
        if !rest.is_empty() {
            row = row.child(self.comment_avatar(&rest, left, 1., cx));
        }
        Some(row.into_any_element())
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

    /// The first of `group` as an avatar, with the count when it stands for
    /// more than itself.
    fn comment_avatar(
        &mut self,
        group: &[Comment],
        left: f32,
        presence: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(first) = group.first() else {
            return div().into_any_element();
        };
        let picture = self.music_cover(&first.avatar, cx);
        let theme = cx.theme();
        let face = match picture {
            Some(path) => img(crate::ui::image_budget::sized_media(
                &path,
                (px(AVATAR), px(AVATAR)),
                None,
                crate::ui::image_budget::Fit::Cover,
            ))
            .size_full()
            .rounded_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
            None => div()
                .size_full()
                .rounded_full()
                .bg(theme.primary)
                .text_color(theme.primary_foreground)
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .flex()
                .items_center()
                .justify_center()
                .children(
                    first
                        .author
                        .chars()
                        .next()
                        .map(|c| c.to_uppercase().to_string()),
                )
                .into_any_element(),
        };
        let count = match group.len() {
            0 | 1 => None,
            2..=99 => Some(group.len().to_string()),
            _ => Some("99+".to_string()),
        };
        let (at, card) = (first.at_ms as f64 / 1000., group.to_vec());
        div()
            .id(SharedString::from(format!("music-comment-{}", first.id)))
            .absolute()
            .top(px(4.))
            .left(px(left))
            .size(px(AVATAR))
            .rounded_full()
            .opacity(presence)
            .cursor_pointer()
            .role(Role::Button)
            .aria_label(SharedString::from(format!(
                "{}: {}",
                first.author, first.text
            )))
            .tooltip(move |window, cx| {
                let card = card.clone();
                Tooltip::element(move |_, cx| comment_card(&card, cx)).build(window, cx)
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.seek_active_to(at, cx);
            }))
            .child(face)
            .when_some(count, |avatar, count| {
                avatar.child(
                    div()
                        .absolute()
                        .top(px(-4.))
                        .right(px(-6.))
                        .h(px(16.))
                        .min_w(px(16.))
                        .px(px(4.))
                        .rounded_full()
                        .bg(theme.primary)
                        .text_color(theme.primary_foreground)
                        .text_size(px(10.))
                        .line_height(px(16.))
                        .text_center()
                        .child(count),
                )
            })
            .into_any_element()
    }
}

/// Who says what, and at which second.
fn comment_card(group: &[Comment], cx: &App) -> Div {
    let muted = cx.theme().muted_foreground;
    div()
        .max_w(px(320.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .children(group.iter().take(NAMED).map(|comment| {
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(crate::ui::bidi_line::one_line_plain(
                                    comment.author.clone(),
                                )),
                        )
                        .child(div().flex_none().text_color(muted).child(
                            qiro::voice::format_voice_duration((comment.at_ms / 1000) as i32),
                        )),
                )
                .child(div().line_clamp(6).child(comment.text.clone()))
        }))
        .when(group.len() > NAMED, |card| {
            card.child(
                div()
                    .text_color(muted)
                    .child(format!("+{}", group.len() - NAMED)),
            )
        })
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
        assert_eq!(comments.wanted(0.), Some(Some("more".into())));
        let many: Vec<u32> = (1..=AHEAD as u32).collect();
        comments.take(page(&many, Some("rest")));
        assert_eq!(comments.wanted(0.), None);
        assert_eq!(
            comments.wanted(AHEAD as f64 * 10_000.),
            Some(Some("rest".into()))
        );
        comments.take(page(&[2, 3], None));
        assert_eq!(comments.list.len(), AHEAD);
        assert_eq!(comments.wanted(f64::MAX), None);
    }

    #[test]
    fn close_comments_share_a_mark() {
        let list = [
            comment(1, 0),
            comment(2, 500),
            comment(3, 50_000),
            comment(4, 200_000),
        ];
        let marks = marks(&list, 100_000., 400.);
        let sizes: Vec<usize> = marks.iter().map(|(_, group)| group.len()).collect();
        assert_eq!(sizes, [2, 1]);
        assert_eq!(marks.last().map(|(at, _)| *at), Some(0.5));
    }
}
