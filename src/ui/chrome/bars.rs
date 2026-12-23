//! The bars above and below a chat's history (docs/decisions/floating-layout.md).
//! Classic stacks them, each with its own hairline. Floating gathers them
//! into two cards: the header and every bar over the history in one, the
//! composer and the strips over it in the other. Inside a card a bar
//! drops its line and its fill and takes the card's; an inset hairline
//! parts it from its neighbour.

use super::frames::pill;
use super::radius::card_in;
use crate::ui::app::QiroApp;
use gpui_kit::component::theme::{ActiveTheme, Theme};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::layout_style::{ChromeMetrics, Look};

/// Where Classic draws a bar's hairline: under it (a bar over the history)
/// or over it (a bar under the history).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum BarLine {
    Under,
    Over,
}

fn line<E: Styled>(this: E, line: BarLine, theme: &Theme) -> E {
    match line {
        BarLine::Under => this.border_b_1().border_color(theme.border),
        BarLine::Over => this.border_t_1().border_color(theme.border),
    }
}

/// Extra room under the pinned bar at the foot of Floating's header card.
const PINNED_CARD_FOOT: f32 = 4.;

/// How far a tinted bar sits in from its card's edge.
const TINT_INSET: f32 = 6.;

/// A coloured strip with no card round it: the header's own corners
/// (`EXTRAS_BAR_RADIUS`) less the inset.
const TILE_RADIUS: f32 = super::EXTRAS_BAR_RADIUS - TINT_INSET;

fn tile<E: Styled>(this: E, metrics: &ChromeMetrics, theme: &Theme) -> E {
    match metrics.look {
        Look::Lines => notice_tile(this),
        Look::Cards => this
            .m(px(TINT_INSET))
            .rounded((card_in(metrics, theme) - px(TINT_INSET)).max(px(0.))),
    }
}

/// A coloured strip across a pane (a notice, a warning): a rounded tile
/// inset from its edges, never a square band. It takes the pane's width by
/// itself; no `w_full`, the inset would push it past the edge.
pub(in crate::ui) fn notice_tile<E: Styled>(this: E) -> E {
    this.m(px(TINT_INSET)).rounded(px(TILE_RADIUS))
}

/// The hairline between two rows of a card, inset by the card's padding.
pub(in crate::ui) fn card_divider(inset: Pixels, theme: &Theme) -> Div {
    div()
        .flex_none()
        .h(px(1.))
        .mx(inset)
        .bg(theme.border.opacity(0.5))
}

impl QiroApp {
    /// The menu button's seat in the chat list header: 40 wide in Classic
    /// (mokaGram `dialogsMenuToggle`) unless the controls are small.
    pub(in crate::ui) fn menu_seat<E: Styled>(&self, this: E) -> E {
        match self.look() {
            Look::Lines if self.control_size() != gpui_kit::component::Size::Small => {
                this.w(px(40.))
            }
            Look::Lines | Look::Cards => this,
        }
    }

    /// The bar in the composer's place (Join, Mute, Start, Unblock).
    /// Classic: Qiro's `ExtrasBubbleButton`, a pill inset as the
    /// composer is (14 / 10, radius min(22, h/2)) on the reply fill;
    /// Floating: a row of its card.
    pub(in crate::ui) fn footer_bar_frame<E: Styled>(&self, this: E, cx: &App) -> E {
        match self.look() {
            Look::Lines => this
                .mx(px(14.))
                .mb(px(10.))
                .rounded(px(super::EXTRAS_BAR_RADIUS))
                .overflow_hidden()
                .bg(cx.theme().sidebar),
            Look::Cards => this.bg(transparent_black()),
        }
    }

    /// The bar's action: filled, or in Classic Qiro's flat accent label.
    pub(in crate::ui) fn footer_action(
        &self,
        button: gpui_kit::component::button::Button,
        cx: &App,
    ) -> gpui_kit::component::button::Button {
        use gpui_kit::component::button::ButtonVariants;
        match self.look() {
            Look::Lines => button.ghost().text_color(cx.theme().primary),
            Look::Cards => button.primary(),
        }
    }

    /// A bar with a plain fill: Classic's line, or a row of its card that
    /// takes the card's fill. Call it after the bar's own `bg`.
    pub(in crate::ui) fn bar_frame<E: Styled>(&self, this: E, at: BarLine, cx: &App) -> E {
        match self.look() {
            // Qiro draws no hairlines: a bar over the history is part of
            // the header's block (`top_block`).
            Look::Lines if at == BarLine::Under => this.bg(transparent_black()),
            Look::Lines => line(this, at, cx.theme()),
            Look::Cards => this.bg(transparent_black()),
        }
    }

    /// A bar that keeps its own colour (a call, a notice): a rounded tile
    /// inset in the header's block, or in its card and concentric with the
    /// card's corners, so its colour never reaches past the round ends.
    pub(in crate::ui) fn tinted_tile_frame<E: Styled>(&self, this: E, cx: &App) -> E {
        tile(this, self.chrome_metrics(), cx.theme())
    }

    /// A strip over the composer (the bottom tab strip):
    /// Classic's line, or a row of the composer's card with the hairline
    /// under it, towards the composer.
    pub(in crate::ui) fn strip_frame<E: Styled + ParentElement + FluentBuilder>(
        &self,
        this: E,
        at: BarLine,
        cx: &App,
    ) -> E {
        match self.look() {
            Look::Lines => line(this, at, cx.theme()),
            Look::Cards => {
                let inset = px(self.density().header_inset_x);
                this.relative().child(
                    card_divider(inset, cx.theme())
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .right_0(),
                )
            }
        }
    }

    /// The pinned bar, the header card's last row: in Floating its stripe
    /// starts where the card's hairline does, and it keeps clear of the
    /// card's round lower corners. As it is in Classic.
    pub(in crate::ui) fn pinned_bar_frame<E: Styled>(&self, this: E) -> E {
        let m = self.density();
        match self.look() {
            // mokaGram (`pinned_bar.cpp:74`): a strip with round lower
            // corners, radius 22, and no hairline under it.
            Look::Lines => this.rounded_b(px(22.)).border_b_0(),
            Look::Cards => this
                .pl(px(m.header_inset_x))
                .pb(px(m.pinned_inset_y + PINNED_CARD_FOOT)),
        }
    }

    /// The card the bars gather in: a pill's fill, edge and shadow, or its
    /// glass. Classic has none, so it returns `this`.
    pub(in crate::ui) fn stack_card<E: Styled + FluentBuilder>(&self, this: E, cx: &App) -> E {
        let chrome = self.chrome();
        match chrome.metrics.look {
            Look::Lines => this,
            Look::Cards => pill(this, &chrome, cx.theme(), self.card_glass(cx).as_ref()),
        }
    }
}

/// The corners of the one wide button that takes the composer's place
/// (Join Channel, Start, Unblock): the kit's, or a pill in the composer's
/// card, as Web K's Join and Unmute fill its pill-shaped input.
pub(in crate::ui) fn action_rounding(
    metrics: &ChromeMetrics,
) -> gpui_kit::component::button::ButtonRounded {
    use gpui_kit::component::button::ButtonRounded;
    match metrics.look {
        Look::Lines => ButtonRounded::Medium,
        Look::Cards => ButtonRounded::Size(px(PILL)),
    }
}

/// A radius past any button's half height: the ends are round.
const PILL: f32 = 9999.;

/// A notice strip inside the composer card ("Messages forwarded to …",
/// "2 messages selected"): the kit's corners, or Web K's `$border-radius`
/// (12) in the composer's card, concentric with its rounded ends at the
/// strip's inset.
pub(in crate::ui) fn notice_corners<E: Styled>(this: E, metrics: &ChromeMetrics) -> E {
    match metrics.look {
        Look::Lines => this.rounded(px(16.)),
        Look::Cards => this.rounded(px(NOTICE_RADIUS)),
    }
}

/// Web K's `$border-radius`.
const NOTICE_RADIUS: f32 = 12.;
