//! PressableDiv helper: the states a hand-rolled clickable surface shows.
#![deny(clippy::indexing_slicing)]

use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

/// The keyboard focus ring's width (the kit's buttons draw a 2 px ring).
const RING_WIDTH: f32 = 2.;

/// kit Phase 9: hover/pressed feedback for hand-rolled clickable surfaces.
/// Kit buttons carry state styles by default; this gives the remaining
/// custom `cursor_pointer` divs the same affordance — a theme-driven hover
/// tint plus a slightly stronger pressed state — and, once the element is
/// a tab stop (`tab_index`), the shared focus ring while the keyboard
/// focuses it.
pub(super) trait PressableDiv {
    fn pressable(self, theme: &Theme) -> Self;
    /// [`Self::pressable`] whose hover is `glass` (a glass highlight) when
    /// given, in place of the hover fill.
    fn pressable_lit(self, theme: &Theme, glass: Option<LensStyle>) -> Self;
    /// The focus ring alone, for a surface with hover feedback of its own.
    fn focus_ring_visible(self, theme: &Theme) -> Self;
}

impl PressableDiv for gpui_kit::Stateful<Div> {
    /// tdesktop's neutral over/pressed fills (`windowBgOver` /
    /// `windowBgRipple`): a light gray over the background in the day
    /// theme and a light lift in the night theme, not an accent tint.
    fn pressable(self, theme: &Theme) -> Self {
        self.pressable_lit(theme, None)
    }

    fn pressable_lit(self, theme: &Theme, glass: Option<LensStyle>) -> Self {
        let fg = theme.foreground;
        let over = hover_fill(theme);
        match glass {
            Some(lens) => self.hover(move |s| s.backdrop_glass(Some(lens))),
            None => self.hover(move |s| s.bg(over)),
        }
        .active(move |s| s.bg(fg.opacity(0.11)))
        .focus_ring_visible(theme)
    }

    fn focus_ring_visible(self, theme: &Theme) -> Self {
        let ring = focus_ring(theme);
        self.focus_visible(move |s| s.shadow(vec![ring]))
    }
}

/// The keyboard focus ring: inside the element's edge in the theme's
/// focus colour, so it takes no room and reads apart from hover (a fill).
pub(super) fn focus_ring(theme: &Theme) -> BoxShadow {
    BoxShadow {
        color: theme.ring,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(RING_WIDTH),
        inset: true,
    }
}

/// The hover fill of a pressable surface; the chat list also paints its
/// keyboard selection with it (tdesktop's selected row is the hovered one).
pub(super) fn hover_fill(theme: &Theme) -> Hsla {
    theme.foreground.opacity(0.06)
}

/// Full-width, left-aligned action row for panels and sheets (kit buttons
/// always center their label). Focusable and keyboard-activatable; the
/// caller attaches `on_click`. `destructive` paints label and icon in the
/// danger color.
pub(super) fn action_row(
    id: impl Into<ElementId>,
    icon: Option<gpui_kit::assets::IconName>,
    label: impl Into<SharedString>,
    destructive: bool,
    cx: &App,
) -> gpui_kit::Stateful<Div> {
    action_row_with(id, icon.map(Icon::new), label, destructive, cx)
}

/// [`action_row`] led by any icon, such as one of Telegram's own.
pub(super) fn action_row_with(
    id: impl Into<ElementId>,
    icon: Option<Icon>,
    label: impl Into<SharedString>,
    destructive: bool,
    cx: &App,
) -> gpui_kit::Stateful<Div> {
    let label = label.into();
    let id = id.into();
    let selector = id.clone();
    let color = if destructive {
        cx.theme().danger
    } else {
        cx.theme().foreground
    };
    div()
        .id(id)
        .debug_selector(move || selector.to_string())
        .flex()
        .items_center()
        .gap_3()
        .w_full()
        .px_2()
        .py_2()
        // mokaGram menu item hover: radius min(h/2, 16).
        .rounded(px(16.))
        .cursor_pointer()
        .text_sm()
        .text_color(color)
        .role(Role::Button)
        .aria_label(label.clone())
        .tab_index(0)
        // A tint of the text, so the row reads on a filled card too.
        .hover(|s| s.bg(hover_fill(cx.theme())))
        .active(|s| s.bg(cx.theme().foreground.opacity(0.10)))
        .focus_ring_visible(cx.theme())
        .when_some(icon, |this, icon| {
            this.child(crate::ui::pressable::row_icon(icon).text_color(color))
        })
        .child(super::earn::star_text(label))
}

/// The icon that leads a row, in a menu, a card or a list: one size for
/// all, drawn 20 in a 24 box (mokaGram's 24 px mask less its margin, which
/// `scripts/gen-moka-icons.py` cuts). It takes the text colour around it.
pub(in crate::ui) fn row_icon(icon: impl Into<Icon>) -> Div {
    div()
        .flex()
        .flex_none()
        .size(px(24.))
        .items_center()
        .justify_center()
        .child(icon.into().size(px(20.)))
}

/// A profile card row (Qiro `infoProfileButton`): 48 high, the 24px
/// icon 20 from the left edge, the 13px label at 62. The settings keep
/// [`action_row`].
pub(super) fn profile_row(
    id: impl Into<ElementId>,
    icon: impl Into<Icon>,
    label: impl Into<SharedString>,
    destructive: bool,
    cx: &App,
) -> gpui_kit::Stateful<Div> {
    let label = label.into();
    let theme = cx.theme();
    let color = if destructive {
        theme.danger
    } else {
        theme.foreground
    };
    let (over, pressed) = (hover_fill(theme), theme.foreground.opacity(0.10));
    div()
        .id(id)
        .flex()
        .items_center()
        // mokaGram `infoSharedMediaButton`: the icon 28 from the card's
        // edge, the text 66 (the card pads 4).
        .gap(px(14.))
        .w_full()
        .h(px(48.))
        .flex_none()
        .pl(px(24.))
        .pr(px(10.))
        // The card's 22 radius less its 4 padding.
        .rounded(px(18.))
        .cursor_pointer()
        .text_size(px(13.))
        .text_color(color)
        .role(Role::Button)
        .aria_label(label.clone())
        .tab_index(0)
        .hover(move |s| s.bg(over))
        .active(move |s| s.bg(pressed))
        .focus_ring_visible(theme)
        .child(
            crate::ui::pressable::row_icon(icon)
                .flex_none()
                .text_color(color),
        )
        .child(div().min_w_0().truncate().child(label))
}

/// A profile card row of a value over its label (mokaGram
/// `infoProfileLabeledPadding`): 58 high with one line of each, so the
/// rows of a card stand apart. The caller rounds it (18).
pub(in crate::ui) fn labeled_row(id: impl Into<ElementId>) -> gpui_kit::Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .gap(px(2.))
        .pl(px(24.))
        .pr(px(16.))
        .pt(px(10.))
        .pb(px(8.))
        .text_size(px(13.))
        .line_height(px(19.))
}

/// A filled, rounded card that groups panel rows (DESIGN.md: layers by
/// tone, card radius 22 as Qiro's), the same surface as a settings group.
pub(super) fn panel_card(cx: &App) -> Div {
    let fill: Hsla = cx.theme().tokens.group_box.into();
    div()
        .flex()
        .flex_col()
        .w_full()
        .p_1()
        // Qiro `kCardRadius`.
        .rounded(px(22.))
        .bg(fill)
}
