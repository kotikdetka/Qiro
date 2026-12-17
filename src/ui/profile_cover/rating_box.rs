//! The Stars rating box a click on the rating pill opens (tdesktop
//! `AboutRatingBox`, `ui/controls/stars_rating.cpp`): the level bar, what
//! the rating says about the person and what changes it.
#![deny(clippy::indexing_slicing)]

use super::super::app::QiroApp;
use super::super::shell::{DialogKind, QiroShell};
use super::{RatingMode, bold_marked};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::white;
use gpui_kit::*;
use qiro::lang::{Key, keys, tr, tr_with, trn, trn_decimal, trn_with};
use qiro::stars_rating::{PendingRating, StarsRating, bubble_count};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// One row of "What affects it": the icon, the title, and the text with an
/// Added or Deducted tag in place of tdesktop's `{emoji}` badge.
struct Effect {
    icon: IconName,
    title: Key,
    about: Key,
    added: bool,
}

const EFFECTS: [Effect; 3] = [
    Effect {
        icon: IconName::Gift,
        title: keys::STARS_TITLE_GIFTS_TELEGRAM,
        about: keys::STARS_ABOUT_GIFTS_TELEGRAM,
        added: true,
    },
    Effect {
        icon: IconName::Users,
        title: keys::STARS_TITLE_GIFTS_USERS,
        about: keys::STARS_ABOUT_GIFTS_USERS,
        added: true,
    },
    Effect {
        icon: IconName::CircleDollarSign,
        title: keys::STARS_TITLE_REFUNDS,
        about: keys::STARS_ABOUT_REFUNDS,
        added: false,
    },
];

/// What the open box shows.
struct RatingView {
    /// The person's first name; `None` on your own profile ("your").
    name: Option<String>,
    rating: StarsRating,
    /// Your own rating's pending change (TDLib sends it for you only).
    pending: Option<PendingRating>,
    /// The pending rating is on the bar ("Future Rating").
    preview: bool,
}

impl RatingView {
    fn shown(&self) -> StarsRating {
        match self.pending {
            Some(pending) if self.preview => pending.value,
            _ => self.rating,
        }
    }
}

impl QiroApp {
    /// The person and rating of the open box; `None` closes it.
    fn rating_box_target(&self) -> Option<RatingView> {
        let user_id = self.profile_cover.rating_box?.user_id;
        let session = self.session()?;
        let ratings = session.user_full_info(user_id)?.ratings;
        let is_self = session.my_user_id == Some(user_id);
        let name = (!is_self).then(|| {
            session
                .user(user_id)
                .map(|user| user.first_name.clone())
                .unwrap_or_default()
        });
        Some(RatingView {
            name,
            rating: ratings.rating?,
            pending: ratings.pending.filter(|_| is_self),
            preview: self
                .profile_cover
                .rating_box
                .is_some_and(|open| open.mode == RatingMode::Future),
        })
    }

    pub(super) fn close_rating_box(&mut self, cx: &mut Context<Self>) {
        self.profile_cover.rating_box = None;
        cx.notify();
    }

    pub(in crate::ui) fn build_rating_box(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::StarsRating, |this, _, cx| {
                this.close_rating_box(cx)
            });
        let target = app.read(cx).rating_box_target();
        app.update(cx, |this, cx| {
            // The person's rating is gone (the info was dropped or has no
            // rating): the box has nothing to say, so it ends here instead
            // of standing open and empty.
            if target.is_none() {
                this.close_rating_box(cx);
            }
            let body = target
                .map(|view| rating_body(&view, cx))
                .unwrap_or_else(|| div().into_any_element());
            let footer = div().flex().w_full().child(
                div()
                    .flex_1()
                    .debug_selector(|| "rating-box-understood".to_string())
                    .child(
                        Button::new("rating-box-understood")
                            .label(tr(keys::STARS_RATING_UNDERSTOOD))
                            .primary()
                            .rounded_full()
                            .w_full()
                            .h(px(44.))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.close_rating_box(cx);
                                this.close_kit_dialog_if_done(DialogKind::StarsRating, window, cx);
                            })),
                    ),
            );
            let body = Rc::new(Cell::new(Some(body)));
            dialog
                .width(px(370.))
                .overlay(true)
                .content(crate::ui::shell::scrollable_dialog_content(
                    move |content, _, _| {
                        let body = body.take().unwrap_or_else(|| div().into_any_element());
                        content.child(body)
                    },
                ))
                .footer(footer)
                .on_close(on_close)
        })
    }
}

fn rating_body(view: &RatingView, cx: &mut Context<QiroApp>) -> AnyElement {
    let theme = cx.theme();
    let (danger, accent) = (theme.danger, theme.primary);
    let shown = view.shown();
    let bar = shown.bar();
    let negative = shown.is_negative();
    let name = view.name.as_deref().map(qiro::lang::format::unmarked);
    let negative_text = match &name {
        None if shown.rating < 0 => trn_decimal(keys::STARS_RATING_NEGATIVE_YOUR, -shown.rating),
        _ => tr_with(
            keys::STARS_RATING_NEGATIVE,
            &[("name", name.as_deref().unwrap_or_default())],
        ),
    };
    let about = match &name {
        Some(name) => tr_with(keys::STARS_RATING_ABOUT, &[("name", name)]),
        None => tr(keys::STARS_RATING_ABOUT_YOUR).to_string(),
    };
    let title = if view.preview && view.pending.is_some() {
        keys::STARS_RATING_FUTURE
    } else {
        keys::STARS_RATING_TITLE
    };
    let level = |level: Option<i32>| level.map(|level| trn(keys::BOOST_LEVEL, level));
    let scale = bar.stars.max(bar.next_stars);
    let count = (!(negative && bar.stars == 0)).then(|| {
        let mut text = bubble_count(bar.stars, scale);
        if bar.next_stars > 0 {
            text.push('/');
            text.push_str(&bubble_count(bar.next_stars, scale));
        }
        text
    });
    let tint = if negative { danger } else { accent };
    let card: Hsla = cx.theme().tokens.group_box.into();
    let still = qiro::power_saving::reduce_motion_now();
    let ratio = bar.ratio.clamp(0., 1.);
    let fill = div()
        .absolute()
        .top_0()
        .left_0()
        .h_full()
        .rounded_full()
        .bg(tint);
    // The fill runs up to the level on open (Qiro's bar animates in).
    let fill = if still {
        fill.w(relative(ratio)).into_any_element()
    } else {
        fill.with_animation(
            "rating-box-fill",
            Animation::new(Duration::from_millis(600)).with_easing(ease_out_quint()),
            move |fill, t| fill.w(relative(ratio * t)),
        )
        .into_any_element()
    };
    let body = div()
        .id("rating-box")
        .flex()
        .flex_col()
        .gap_3()
        // Qiro: the count in a tinted pill with a crown and a tail,
        // over a thick bar that carries both level names.
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .pt_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .h(px(30.))
                        .px(px(10.))
                        .rounded_full()
                        .bg(tint)
                        .text_color(white())
                        .child(
                            Icon::new(if negative {
                                IconName::TriangleAlert
                            } else {
                                IconName::Crown
                            })
                            .size(px(15.)),
                        )
                        .children(count.map(|count| {
                            let (have, next) = match count.split_once('/') {
                                Some((have, next)) => (have.to_string(), Some(format!("/{next}"))),
                                None => (count, None),
                            };
                            div()
                                .flex()
                                .items_baseline()
                                .child(div().text_size(px(16.)).font_bold().child(have))
                                .children(next.map(|next| {
                                    div()
                                        .text_size(px(12.))
                                        .font_semibold()
                                        .opacity(0.7)
                                        .child(next)
                                }))
                        })),
                )
                .child(
                    div()
                        .mt(px(-4.))
                        .text_size(px(10.))
                        .line_height(px(10.))
                        .text_color(tint)
                        .child("▼"),
                ),
        )
        .child(
            div()
                .id("rating-box-bar")
                .relative()
                .h(px(26.))
                .w_full()
                .rounded_full()
                .overflow_hidden()
                .bg(card)
                .child(fill)
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(10.))
                        .text_size(px(12.5))
                        .font_bold()
                        .child(div().text_color(white()).children(level(bar.left_level)))
                        .child(div().child(
                            level(bar.right_level).unwrap_or_else(|| {
                                tr(keys::STARS_RATING_NEGATIVE_LABEL).to_string()
                            }),
                        )),
                ),
        )
        .when(negative, |this| {
            this.child(
                div()
                    .rounded(px(16.))
                    .p_3()
                    .bg(danger.opacity(0.12))
                    .text_sm()
                    .text_color(danger)
                    .text_center()
                    .child(bold_marked(&negative_text)),
            )
        })
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .child(div().text_size(px(17.)).font_semibold().child(tr(title)))
                .children(
                    view.pending
                        .map(|pending| pending_row(pending, view.rating, view.preview, cx)),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_center()
                        .child(bold_marked(&about)),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .px_1()
                .children(EFFECTS.iter().map(|effect| effect_row(effect, cx))),
        );
    if still {
        return body.into_any_element();
    }
    // A short rise and fade as the box opens.
    body.with_animation(
        "rating-box-enter",
        Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint()),
        |body, t| body.opacity(t).mt(px(8. * (1. - t))),
    )
    .into_any_element()
}

/// "The rating will update in N days. M points are pending." and the
/// Preview / Back toggle (tdesktop `aboutPending`).
fn pending_row(
    pending: PendingRating,
    current: StarsRating,
    preview: bool,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let points = pending.points_over(current);
    let when = trn(
        keys::STARS_RATING_UPDATES,
        pending.days_left(qiro::local_time::now_unix()),
    );
    let grouped = qiro::premium_hub::group_digits(points);
    let text = trn_with(
        keys::STARS_RATING_PENDING,
        points,
        &[("count", &grouped), ("when", &when), ("link", "")],
    );
    let toggle = if preview {
        keys::STARS_RATING_PENDING_BACK
    } else {
        keys::STARS_RATING_PENDING_PREVIEW
    };
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .text_sm()
        .text_center()
        .text_color(cx.theme().muted_foreground)
        .children(
            text.lines()
                .map(|line| div().child(line.trim().to_string())),
        )
        .child(
            div()
                .debug_selector(|| "rating-box-preview".to_string())
                .child(
                    Button::new("rating-box-preview")
                        .label(tr_with(toggle, &[("arrow", "›")]))
                        .ghost()
                        .xsmall()
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(open) = this.profile_cover.rating_box.as_mut() {
                                open.mode = match open.mode {
                                    RatingMode::Current => RatingMode::Future,
                                    RatingMode::Future => RatingMode::Current,
                                };
                            }
                            cx.notify();
                        })),
                ),
        )
        .into_any_element()
}

fn effect_row(effect: &Effect, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    // Qiro: the Added / Deducted tag is a small tinted pill.
    let (tag, label) = if effect.added {
        (theme.success, keys::STARS_RATING_ADDED)
    } else {
        (theme.danger, keys::STARS_RATING_DEDUCTED)
    };
    let about = tr(effect.about).replace("{emoji}", "");
    div()
        .flex()
        .items_start()
        .gap_3()
        .child(
            div()
                .flex_none()
                .size(px(36.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(theme.primary.opacity(0.12))
                .text_color(theme.primary)
                .child(Icon::new(effect.icon).size(px(20.))),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_semibold()
                                .child(tr(effect.title)),
                        )
                        .child(
                            div()
                                .flex_none()
                                .h(px(16.))
                                .px(px(6.))
                                .flex()
                                .items_center()
                                .rounded_full()
                                .bg(tag.opacity(0.15))
                                .text_color(tag)
                                .text_size(px(10.))
                                .font_bold()
                                .child(tr(label).to_uppercase()),
                        ),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(muted)
                        .child(about.trim().to_string()),
                ),
        )
        .into_any_element()
}
