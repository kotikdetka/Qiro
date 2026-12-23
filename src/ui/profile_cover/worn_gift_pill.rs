//! The name of the collectible worn as an emoji status, in a pill over the
//! status on a profile (tdesktop `TopBar::setupUniqueBadgeTooltip` and
//! `Ui::GlareTooltip`): it comes up a second after the profile opens, lets
//! three glares run over it and leaves.
#![deny(clippy::indexing_slicing)]

use gpui_kit::component::StyledExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use qiro::telegram::envelope::WornGift;
use std::time::Duration;

const HEIGHT: f32 = 18.;
const ARROW: f32 = 4.;
/// The gap to the status under it.
const MARGIN: f32 = 4.;
/// The glare is three heights wide and takes 320 ms to pass its own width.
const GLARE: f32 = 3. * HEIGHT;
const GLARE_STEP_MS: f32 = 320.;
const GLARES: f32 = 3.;
const PAUSE_MS: f32 = 1000.;
const FADE_MS: f32 = 200.;

/// What the pill looks like some time after the profile opened.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame {
    shown: f32,
    /// The glare's left edge, while it runs.
    glare: Option<f32>,
}

/// One glare over a pill `width` px wide, in ms.
fn glare_ms(width: f32) -> f32 {
    (width + GLARE) * GLARE_STEP_MS / GLARE
}

/// How long the pill stays after it began to show, in ms.
fn stay_ms(width: f32) -> f32 {
    GLARES * (glare_ms(width) + PAUSE_MS) - 1.5 * FADE_MS
}

fn frame_at(ms: f32, width: f32) -> Frame {
    let since = ms - PAUSE_MS;
    let ease = |t: f32| 1. - (1. - t.clamp(0., 1.).powi(2)).sqrt();
    let stay = stay_ms(width);
    let shown = if since < stay {
        ease(since / FADE_MS)
    } else {
        ease(1. - (since - stay) / FADE_MS)
    };
    let run = (since - FADE_MS).max(0.) % (glare_ms(width) + PAUSE_MS);
    let glare = (since > FADE_MS && run < glare_ms(width))
        .then(|| (width + GLARE) * run / glare_ms(width) - GLARE);
    Frame { shown, glare }
}

/// `status` with the pill of the worn `gift` over it.
pub(in crate::ui) fn with_worn_gift_pill(status: AnyElement, gift: &WornGift) -> AnyElement {
    // shortcut: the width is a guess from the letters (the glare only needs
    // it for its pace), and the pill is not kept inside a narrow box.
    let width = gift.title.chars().count() as f32 * 6. + 16.;
    let title = SharedString::from(gift.title.clone());
    let (edge, center, rim) = (rgb(gift.edge), rgb(gift.center), rgb(gift.text));
    let pill = move |frame: Frame| {
        let half = |left: f32, from: Rgba, to: Rgba| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(left))
                .w(px(GLARE / 2.))
                .bg(linear_gradient(
                    90.,
                    linear_color_stop(from, 0.),
                    linear_color_stop(to, 1.),
                ))
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .relative()
                    .h(px(HEIGHT))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .border_1()
                    .border_color(rim)
                    .bg(edge)
                    .clip_rounded()
                    .when_some(frame.glare, |el, left| {
                        el.child(half(left, edge, center)).child(half(
                            left + GLARE / 2.,
                            center,
                            edge,
                        ))
                    })
                    .child(
                        div()
                            .relative()
                            .text_size(px(11.))
                            .line_height(px(13.))
                            .font_semibold()
                            .whitespace_nowrap()
                            .text_color(gpui_kit::white())
                            .child(title.clone()),
                    ),
            )
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let mut path = PathBuilder::fill();
                        path.move_to(bounds.origin);
                        path.line_to(bounds.top_right());
                        path.line_to(point(bounds.center().x, bounds.bottom()));
                        path.close();
                        if let Ok(path) = path.build() {
                            window.paint_path(path, rim);
                        }
                    },
                )
                .w(px(2. * ARROW))
                .h(px(ARROW)),
            )
    };
    let anchor = div()
        .absolute()
        .left(relative(0.5))
        .bottom(relative(1.))
        .w_0()
        .flex()
        .justify_center();
    let anchor = if crate::ui::motion::interface_animations_off() {
        anchor
            .mb(px(MARGIN))
            .child(pill(Frame {
                shown: 1.,
                glare: None,
            }))
            .into_any_element()
    } else {
        let total = PAUSE_MS + stay_ms(width) + FADE_MS;
        anchor
            .with_animation(
                ("worn-gift-pill", gift.id as u64),
                Animation::new(Duration::from_millis(total as u64)),
                move |el, t| {
                    let frame = frame_at(t * total, width);
                    // It rises into place as it comes.
                    el.mb(px(MARGIN * frame.shown))
                        .opacity(frame.shown)
                        .when(frame.shown > 0., |el| el.child(pill(frame)))
                },
            )
            .into_any_element()
    };
    div()
        .relative()
        .flex_none()
        .child(status)
        .child(anchor)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{FADE_MS, PAUSE_MS, frame_at, stay_ms};

    #[test]
    fn the_pill_waits_shows_with_a_glare_and_leaves() {
        let width = 100.;
        assert_eq!(frame_at(500., width).shown, 0.);
        let up = frame_at(PAUSE_MS + FADE_MS + 100., width);
        assert_eq!(up.shown, 1.);
        assert!(up.glare.is_some_and(|left| left < 0.));
        let end = PAUSE_MS + stay_ms(width) + FADE_MS;
        assert_eq!(frame_at(end, width).shown, 0.);
    }
}
