//! The round buttons above the record button: the lock a held recording is
//! dragged up to, which comes down as the pause button, "Play once" and
//! the voice turned into text. Drawn after Telegram Desktop's `RecordLock`
//! (GPL-3.0, see THIRD_PARTY.md).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::glass::{GlassRole, glass_button, lens, media_glass_button};
use super::record_button::Motion;
use super::recording_state::CaptureFor;
use super::story_viewer::chrome;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::send_rights::SendKind;

/// Every button here, and the lock's width.
const SIZE: f32 = 36.;
const GLYPH: f32 = 24.;
/// The bar's height: places below are measured from its bottom edge.
const BAR: f32 = 36.;
/// The buttons' centre is the record button's.
const RIGHT: f32 = -2.;
/// The lock at rest: its bottom and top above the bar's top edge, and how
/// far each of them goes until it is locked.
const LOCK_BOTTOM: f32 = 33.;
const LOCK_TOP: f32 = 121.;
const BOTTOM_WAY: f32 = 85.;
const TOP_WAY: f32 = 33.;
/// The bottoms of the other buttons above the bar's top edge.
const FIRST: f32 = 81.;
const SECOND: f32 = 129.;

/// The padlock, 14 × 17: open at 0, closed and tilted at 1.
fn padlock(progress: f32, color: Hsla) -> impl IntoElement {
    const TILT: f32 = 15. * std::f32::consts::PI / 180.;
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let centre = bounds.center();
            let (sin, cos) = (TILT * progress).sin_cos();
            // Turned about the middle of the body.
            let at = |x: f32, y: f32| {
                let (x, y) = (x - 7., y - 12.5);
                point(
                    centre.x + px(x * cos - y * sin),
                    centre.y + px(4. + x * sin + y * cos),
                )
            };
            let mut body = PathBuilder::fill();
            body.move_to(at(2., 8.));
            body.line_to(at(12., 8.));
            body.curve_to(at(14., 10.), at(14., 8.));
            body.line_to(at(14., 15.));
            body.curve_to(at(12., 17.), at(14., 17.));
            body.line_to(at(2., 17.));
            body.curve_to(at(0., 15.), at(0., 17.));
            body.line_to(at(0., 10.));
            body.curve_to(at(2., 8.), at(0., 8.));
            body.close();
            let mut shackle = PathBuilder::stroke(px(2.));
            shackle.move_to(at(3., 8.5));
            shackle.line_to(at(3., 5.));
            shackle.cubic_bezier_to(at(11., 5.), at(3., -0.3), at(11., -0.3));
            // The right leg comes down as it closes.
            shackle.line_to(at(11., 5. + 3.5 * progress));
            for path in [body.build(), shackle.build()].into_iter().flatten() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(SIZE))
}

/// Two bars, 4 × 12.
fn pause_glyph(color: Hsla) -> impl IntoElement {
    let bar = || div().w(px(4.)).h(px(12.)).rounded(px(1.5)).bg(color);
    div().flex().gap(px(4.)).child(bar()).child(bar())
}

impl QiroApp {
    /// The story viewer is dark in every theme, and so is its recording.
    pub(super) fn record_over_story(&self) -> bool {
        self.recording.purpose() == Some(CaptureFor::StoryReply)
    }

    /// The hint and the glyphs above the button.
    pub(super) fn record_muted(&self, cx: &App) -> Hsla {
        if self.record_over_story() {
            chrome::gray_icon()
        } else {
            cx.theme().muted_foreground
        }
    }

    /// A round button of the column, its bottom `above` the bar's top.
    fn record_side_button(
        &self,
        id: &'static str,
        label: &'static str,
        above: f32,
        glyph: impl IntoElement,
        cx: &App,
    ) -> (Div, Button) {
        let button = Button::new(id)
            .rounded_full()
            .size(px(SIZE))
            .p_0()
            .tooltip(label)
            .accessibility_label(label)
            .child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(glyph),
            );
        (
            div()
                .absolute()
                .right(px(RIGHT))
                .bottom(px(BAR + above))
                .occlude(),
            if self.record_over_story() {
                media_glass_button(button.custom(chrome::compose(cx)), cx)
            } else {
                glass_button(button.secondary().border_1(), lens(GlassRole::Control, cx))
            },
        )
    }

    /// Everything above the record button.
    pub(super) fn record_side(
        &self,
        motion: Motion,
        paused: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let voice = self.recording.voice().is_some();
        let muted = self.record_muted(cx);
        let theme = cx.theme();
        let (role, plate, border) = if self.record_over_story() {
            let plate = chrome::compose_bg();
            (GlassRole::MediaIcon, plate, plate)
        } else {
            (GlassRole::Control, theme.secondary, theme.border)
        };
        let mut column = Vec::new();
        if self.recording.held().is_some() || (!voice && motion.settled < 1.) {
            let top = LOCK_TOP + TOP_WAY * motion.lock;
            let bottom = LOCK_BOTTOM + BOTTOM_WAY * motion.lock;
            column.push(
                super::glass::GlassFill::new(
                    div()
                        .id("lock-record")
                        .debug_selector(|| "lock-record".into())
                        .absolute()
                        .right(px(RIGHT))
                        .bottom(px(BAR + bottom))
                        .w(px(SIZE))
                        .h(px(top - bottom))
                        .rounded_full()
                        .border_1()
                        .border_color(border)
                        .opacity(1. - motion.settled)
                        .role(gpui_kit::Role::Image)
                        .aria_label(tr(keys::RECORD_LOCK))
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .left(px(-1.))
                                .child(padlock(motion.lock, muted)),
                        )
                        .child(
                            div()
                                .absolute()
                                .bottom(px(5.))
                                .left(px((SIZE - GLYPH) / 2. - 1.))
                                .opacity(1. - motion.lock)
                                .child(
                                    Icon::empty()
                                        .path("icons/record-arrow.svg")
                                        .size(px(GLYPH))
                                        .text_color(muted),
                                ),
                        ),
                    role,
                    plate,
                )
                .into_any_element(),
            );
            return column;
        }
        // A round video message has none of these.
        if !voice {
            return column;
        }
        let (label, glyph) = if paused {
            (
                tr(keys::Q_CORE_RESUME_RECORDING),
                Icon::empty()
                    .path("icons/record-mic.svg")
                    .size(px(GLYPH))
                    .text_color(muted)
                    .into_any_element(),
            )
        } else {
            (
                tr(keys::Q_CORE_PAUSE_RECORDING),
                pause_glyph(muted).into_any_element(),
            )
        };
        let above = LOCK_BOTTOM + BOTTOM_WAY * (1. - motion.settled);
        let (place, button) = self.record_side_button("pause-record", label, above, glyph, cx);
        column.push(
            place
                .child(button.on_click(cx.listener(|this, _, _, cx| this.toggle_record_pause(cx))))
                .into_any_element(),
        );
        // They come in from the right edge.
        let slid = |place: Div| {
            place
                .right(px(RIGHT - SIZE * (1. - motion.side)))
                .opacity(motion.side)
        };
        let mut above = FIRST;
        if self.once_allowed() {
            let once = self.recording.play_once();
            let label = if once {
                tr(keys::RECORD_ONCE_ACTIVE_TOOLTIP)
            } else {
                tr(keys::Q_CORE_CLICK_TO_SET_THIS_MESSAGE_TO_PLAY)
            };
            let theme = cx.theme();
            let (accent, on_accent) = (theme.primary, theme.primary_foreground);
            let layer = |path: &'static str, color: Hsla| {
                Icon::empty().path(path).size(px(GLYPH)).text_color(color)
            };
            let glyph = div()
                .relative()
                .size(px(GLYPH))
                .when(!once, |glyph| {
                    glyph.child(layer("icons/record-once.svg", muted))
                })
                .when(once, |glyph| {
                    glyph
                        .child(layer("icons/record-once-fill.svg", accent))
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .child(layer("icons/record-once-number.svg", on_accent)),
                        )
                });
            let (place, button) = self.record_side_button("once-record", label, above, glyph, cx);
            column.push(
                slid(place)
                    .child(
                        button.on_click(cx.listener(|this, _, _, cx| this.toggle_record_once(cx))),
                    )
                    .into_any_element(),
            );
            above = SECOND;
        }
        if self.send_denial(SendKind::Message).is_none() {
            let glyph = if self.record_listening() {
                Spinner::new().small().color(muted).into_any_element()
            } else {
                Icon::new(IconName::Captions)
                    .size(px(20.))
                    .text_color(muted)
                    .into_any_element()
            };
            let label = tr(keys::Q_MISC_RECORD_TO_TEXT);
            let (place, button) =
                self.record_side_button("record-to-text", label, above, glyph, cx);
            column.push(
                slid(place)
                    .child(button.on_click(
                        cx.listener(|this, _, window, cx| this.record_to_text(window, cx)),
                    ))
                    .into_any_element(),
            );
        }
        column
    }
}
