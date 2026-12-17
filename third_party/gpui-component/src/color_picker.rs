use gpui::{
    Anchor, AnyElement, App, ElementId, Entity, FocusHandle, Focusable, Hsla,
    InteractiveElement as _, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div, hsla,
    linear_color_stop, linear_gradient, prelude::FluentBuilder as _,
};
use rust_i18n::t;

use gpui_base::{ColorPicker as BaseColorPicker, ColorSwatch};
pub use gpui_base::{ColorPickerEvent, ColorPickerState};

use crate::{
    ActiveTheme as _, Colorize as _, Icon, Selectable, Sizable, Size, StyleSized, StyledExt as _,
    ThemeStyled as _, h_flex,
    input::{Input, input_style},
    popover::Popover,
    select::Caret,
    separator::Separator,
    slider::Slider,
    tooltip::{ManagedTooltipExt as _, Tooltip},
    v_flex,
};

fn color_palettes() -> Vec<Vec<Hsla>> {
    use crate::theme::DEFAULT_COLORS;
    use itertools::Itertools as _;

    macro_rules! c {
        ($color:tt) => {
            DEFAULT_COLORS
                .$color
                .keys()
                .sorted()
                .map(|k| DEFAULT_COLORS.$color.get(k).map(|c| c.hsla).unwrap())
                .collect::<Vec<_>>()
        };
    }

    vec![
        c!(stone),
        c!(red),
        c!(orange),
        c!(yellow),
        c!(green),
        c!(cyan),
        c!(blue),
        c!(purple),
        c!(pink),
    ]
}

/// A color picker element.
#[derive(IntoElement)]
pub struct ColorPicker {
    id: ElementId,
    style: StyleRefinement,
    state: Entity<ColorPickerState>,
    featured_colors: Option<Vec<Hsla>>,
    label: Option<SharedString>,
    /// The announced name, when the visible label is not it.
    accessibility_label: Option<SharedString>,
    icon: Option<Icon>,
    size: Size,
    anchor: Anchor,
    /// Draws the trigger as a framed field, see [`ColorSelect`].
    field: bool,
    placeholder: Option<SharedString>,
}

impl ColorPicker {
    /// Create a new color picker element with the given [`ColorPickerState`].
    pub fn new(state: &Entity<ColorPickerState>) -> Self {
        Self {
            id: ("color-picker", state.entity_id()).into(),
            style: StyleRefinement::default(),
            state: state.clone(),
            featured_colors: None,
            size: Size::Medium,
            label: None,
            accessibility_label: None,
            icon: None,
            anchor: Anchor::TopLeft,
            field: false,
            placeholder: None,
        }
    }

    /// Set the featured colors to be displayed in the color picker.
    ///
    /// This is used to display a set of colors that the user can quickly select from,
    /// for example provided user's last used colors.
    pub fn featured_colors(mut self, colors: Vec<Hsla>) -> Self {
        self.featured_colors = Some(colors);
        self
    }

    /// Set the icon to the color picker button.
    ///
    /// If this is set the color picker button will display the icon.
    /// Else it will display the square color of the current value.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Set the label to be displayed above the color picker.
    ///
    /// Default is `None`.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Set the name a screen reader announces, when the visible label is not
    /// it.
    ///
    /// A color picker's name comes from its [`label`](Self::label) by default.
    /// Setting this replaces the announced name without changing the visible
    /// label.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Set the anchor corner of the color picker.
    ///
    /// Default is `Anchor::TopLeft`.
    pub fn anchor(mut self, anchor: Anchor) -> Self {
        self.anchor = anchor;
        self
    }

    fn render_item(&self, id: impl Into<ElementId>, color: Hsla, cx: &mut App) -> ColorSwatch {
        let selected = self.state.read(cx).value() == Some(color);
        let hover_state = self.state.clone();
        let click_state = self.state.clone();

        ColorSwatch::new(id, color)
            .selected(selected)
            .h_5()
            .w_5()
            .bg(color)
            .border_1()
            .border_color(color.darken(0.1))
            .hover(|this| this.border_color(color.darken(0.3)).bg(color.lighten(0.1)))
            .active(|this| this.border_color(color.darken(0.5)).bg(color.darken(0.2)))
            .on_hover(move |color, entered, window, cx| {
                if entered {
                    hover_state.update(cx, |state, cx| state.preview_color(color, window, cx));
                }
            })
            .on_click(move |color, _, window, cx| {
                click_state.update(cx, |state, cx| state.select_color(color, window, cx));
            })
    }

    fn render_colors(&self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.state
            .update(cx, |state, cx| state.sync_pending_value(window, cx));

        let color = self
            .state
            .read(cx)
            .displayed_color()
            .unwrap_or_else(|| hsla(0.6, 1., 0.5, 1.));
        let featured_colors = self.featured_colors.clone().unwrap_or_default();
        let hue = self.state.read(cx).sliders().hue().clone();
        let steps = 96usize;
        let hue_colors = (0..steps)
            .map(|ix| hsla(ix as f32 / (steps - 1) as f32, 1.0, 0.5, 1.0))
            .collect::<Vec<_>>();

        // qiro: a saturation/brightness square, a hue strip under it, the
        // featured colors and the hex field (no palette grid or HSLA tabs).
        v_flex()
            .p_0p5()
            .gap_3()
            .child(self.render_sv_square(color, window, cx))
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .h_6()
                    .child(self.render_slider_track(hue_colors, cx).rounded_full())
                    .child(Slider::new(&hue).flex_1().bg(cx.theme().transparent)),
            )
            .when(!featured_colors.is_empty(), |this| {
                this.child(
                    h_flex().gap_1().flex_wrap().children(
                        featured_colors
                            .iter()
                            .enumerate()
                            .map(|(ix, color)| self.render_item(("featured-color", ix), *color, cx)),
                    ),
                )
            })
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .bg(color)
                            .flex_shrink_0()
                            .size_6()
                            .rounded_full(),
                    )
                    .child(Input::new(self.state.read(cx).hex_input()).small().px_2p5()),
            )
    }

    /// Saturation left to right, brightness top to bottom, for the hue of
    /// `color`; a click or a drag picks the point under the pointer.
    fn render_sv_square(&self, color: Hsla, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (h, s, v) = hsl_to_hsv(color);
        let bounds = window.use_keyed_state("color-picker-sv-bounds", cx, |_, _| {
            std::rc::Rc::new(std::cell::Cell::new(gpui::Bounds::<gpui::Pixels>::default()))
        });
        let bounds = bounds.read(cx).clone();
        let pick = {
            let state = self.state.clone();
            let bounds = bounds.clone();
            move |pos: gpui::Point<gpui::Pixels>, window: &mut Window, cx: &mut App| {
                let b = bounds.get();
                if b.size.width <= gpui::px(0.) || b.size.height <= gpui::px(0.) {
                    return;
                }
                let x = ((pos.x - b.origin.x) / b.size.width).clamp(0., 1.);
                let y = ((pos.y - b.origin.y) / b.size.height).clamp(0., 1.);
                let picked = hsv_to_hsl(h, x, 1. - y, color.a);
                state.update(cx, |state, cx| state.update_color(picked, window, cx));
            }
        };
        let pick_move = pick.clone();
        let white = hsla(0., 0., 1., 1.);
        let black = hsla(0., 0., 0., 1.);
        div()
            .id("sv-square")
            .relative()
            .w_full()
            .h_40()
            .rounded(cx.theme().radius_lg)
            .bg(hsla(h, 1., 0.5, 1.))
            .cursor_crosshair()
            .child(
                gpui::canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(cx.theme().radius_lg)
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(white, 0.),
                        linear_color_stop(white.opacity(0.), 1.),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(cx.theme().radius_lg)
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(black.opacity(0.), 0.),
                        linear_color_stop(black, 1.),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .left(gpui::relative(s))
                    .top(gpui::relative(1. - v))
                    .ml(gpui::px(-8.))
                    .mt(gpui::px(-8.))
                    .size_4()
                    .rounded_full()
                    .border_2()
                    .border_color(white)
                    .bg(color)
                    .shadow_sm(),
            )
            .on_mouse_down(gpui::MouseButton::Left, move |event, window, cx| {
                cx.stop_propagation();
                pick(event.position, window, cx);
            })
            .on_mouse_move(move |event, window, cx| {
                if event.dragging() {
                    pick_move(event.position, window, cx);
                }
            })
    }

    #[cfg_attr(not(test), allow(dead_code))]
    fn render_palette_panel(&self, cx: &mut App) -> impl IntoElement {
        let featured_colors = self.featured_colors.clone().unwrap_or(vec![
            cx.theme().red,
            cx.theme().red_light,
            cx.theme().blue,
            cx.theme().blue_light,
            cx.theme().green,
            cx.theme().green_light,
            cx.theme().yellow,
            cx.theme().yellow_light,
            cx.theme().cyan,
            cx.theme().cyan_light,
            cx.theme().magenta,
            cx.theme().magenta_light,
        ]);

        v_flex()
            .gap_3()
            .child(
                h_flex().gap_1().children(
                    featured_colors
                        .iter()
                        // Featured slots may contain the same color more than once.
                        .enumerate()
                        .map(|(ix, color)| self.render_item(("featured-color", ix), *color, cx)),
                ),
            )
            .child(Separator::horizontal())
            .child(
                v_flex()
                    .gap_1()
                    .children(color_palettes().iter().enumerate().map(|(ix, sub_colors)| {
                        h_flex().id(("palette-row", ix)).gap_1().children(
                            sub_colors.iter().rev().map(|color| {
                                self.render_item(
                                    SharedString::from(format!("color-{}", color.to_hex())),
                                    *color,
                                    cx,
                                )
                            }),
                        )
                    })),
            )
    }

    fn render_slider_track(&self, colors: Vec<Hsla>, _: &App) -> gpui::Div {
        h_flex()
            .absolute()
            .left_0()
            .right_0()
            .h_2_5()
            .overflow_hidden()
            .children(
                colors
                    .into_iter()
                    .map(|color| div().flex_1().h_full().bg(color)),
            )
    }
}

impl Sizable for ColorPicker {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl Focusable for ColorPicker {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.state.focus_handle(cx)
    }
}

impl Styled for ColorPicker {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ColorPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state.read(cx);
        let display_title: SharedString = if let Some(value) = state.value() {
            value.to_hex()
        } else {
            "".to_string()
        }
        .into();

        let open = state.is_open();
        let value = state.value();
        let focus_handle = self.state.focus_handle(cx);
        let focused = focus_handle.is_focused(window);
        let open_state = self.state.clone();
        let popover_state = self.state.clone();

        BaseColorPicker::new(self.id.clone())
            .when(self.field, |this| this.w_full())
            .refine_style(&self.style)
            .open(open)
            .track_focus(&focus_handle)
            .when_some(
                self.accessibility_label
                    .clone()
                    .or_else(|| self.label.clone()),
                |this, label| this.accessibility_label(label),
            )
            .on_open_change(move |open, _, cx| {
                open_state.update(cx, |state, cx| state.set_open(open, cx));
            })
            .child(
                Popover::new("popover")
                    .open(open)
                    .w_72()
                    .on_open_change(move |open: &bool, _, cx| {
                        popover_state.update(cx, |state, cx| state.set_open(*open, cx));
                    })
                    .when(self.field, |this| {
                        this.trigger_style(StyleRefinement::default().w_full())
                    })
                    .trigger(ColorPickerButton {
                        id: "trigger".into(),
                        size: self.size,
                        label: self.label.clone(),
                        value,
                        tooltip: if display_title.is_empty() || self.field {
                            None
                        } else {
                            Some(display_title)
                        },
                        icon: self.icon.clone(),
                        selected: false,
                        field: self.field,
                        focused,
                        placeholder: self.placeholder.clone(),
                    })
                    // The popover drops its content while closed, so building the
                    // palette swatches or slider tracks then is wasted work.
                    .when(open, |this| this.child(self.render_colors(window, cx))),
            )
    }
}

/// A color picker drawn as a framed field, like a [`Select`](crate::select::Select).
///
/// The field shows a swatch of the current color and its hex value; clicking
/// anywhere on it opens the same popover as [`ColorPicker`]. Use it in forms,
/// where a control is expected to share the height and frame of the inputs
/// around it; use [`ColorPicker`] for a compact swatch in a toolbar.
#[derive(IntoElement)]
pub struct ColorSelect {
    picker: ColorPicker,
}

impl ColorSelect {
    /// Create a new color select with the given [`ColorPickerState`].
    pub fn new(state: &Entity<ColorPickerState>) -> Self {
        let mut picker = ColorPicker::new(state);
        picker.id = ("color-select", state.entity_id()).into();
        picker.field = true;
        Self { picker }
    }

    /// Set the featured colors shown at the top of the palette.
    pub fn featured_colors(mut self, colors: Vec<Hsla>) -> Self {
        self.picker = self.picker.featured_colors(colors);
        self
    }

    /// Set the text shown while no color is selected.
    ///
    /// Default is the same placeholder as [`Select`](crate::select::Select).
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.picker.placeholder = Some(placeholder.into());
        self
    }

    /// Set the name a screen reader announces.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.picker = self.picker.accessibility_label(label);
        self
    }
}

impl Sizable for ColorSelect {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.picker = self.picker.with_size(size);
        self
    }
}

impl Focusable for ColorSelect {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.picker.focus_handle(cx)
    }
}

impl Styled for ColorSelect {
    fn style(&mut self) -> &mut StyleRefinement {
        self.picker.style()
    }
}

impl RenderOnce for ColorSelect {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.picker.render(window, cx)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, Context, Render, TestAppContext};

    use super::*;

    struct PaletteHarness {
        state: Entity<ColorPickerState>,
    }

    impl Render for PaletteHarness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let color = color_palettes()[0][0];
            ColorPicker::new(&self.state)
                .featured_colors(vec![color, color])
                .render_palette_panel(cx)
                .into_any_element()
        }
    }

    #[gpui::test]
    fn repeated_palette_colors_have_independent_focus_stops(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(|window, cx| PaletteHarness {
            state: cx.new(|cx| ColorPickerState::new(window, cx)),
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let swatch_count = 2 + color_palettes().iter().map(Vec::len).sum::<usize>();
            let mut focused = Vec::new();
            for _ in 0..swatch_count {
                window.focus_next(cx);
                let handle = window.focused(cx).expect("each swatch is focusable");
                assert!(
                    !focused.contains(&handle),
                    "equal colors must not share element identity or a focus stop"
                );
                focused.push(handle);
            }
            window.focus_next(cx);
            assert_eq!(window.focused(cx), focused.first().cloned());
        });
    }

    #[gpui::test]
    fn an_explicit_accessibility_label_replaces_the_visible_one(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let cx = cx.add_empty_window();
        cx.update(|window, cx| {
            let state = cx.new(|cx| ColorPickerState::new(window, cx));

            let plain = ColorPicker::new(&state).label("Color");
            assert_eq!(plain.accessibility_label, None);
            assert_eq!(plain.label.as_deref(), Some("Color"));

            let named = ColorPicker::new(&state)
                .label("Color")
                .accessibility_label("Text color");
            assert_eq!(
                named.accessibility_label.as_deref(),
                Some("Text color"),
                "an explicit name must win over the visible label"
            );
            assert_eq!(
                named.label.as_deref(),
                Some("Color"),
                "and must not change what is drawn"
            );
        });
    }

    #[gpui::test]
    fn test_color_select_builder(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let cx = cx.add_empty_window();
        cx.update(|window, cx| {
            let state = cx.new(|cx| ColorPickerState::new(window, cx));
            let select = ColorSelect::new(&state)
                .large()
                .placeholder("Pick a color")
                .accessibility_label("Theme color")
                .featured_colors(vec![hsla(0., 1., 0.5, 1.)]);

            assert!(select.picker.field);
            assert_eq!(select.picker.size, Size::Large);
            assert_eq!(select.picker.placeholder.as_deref(), Some("Pick a color"));
            assert_eq!(
                select.picker.accessibility_label.as_deref(),
                Some("Theme color")
            );
            assert_eq!(
                select.picker.featured_colors.as_ref().map(Vec::len),
                Some(1)
            );
        });
    }

    struct SelectHarness {
        state: Entity<ColorPickerState>,
    }

    impl Render for SelectHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(gpui::px(400.)).child(ColorSelect::new(&self.state))
        }
    }

    #[gpui::test]
    fn a_click_anywhere_on_the_color_select_opens_the_picker(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, cx| SelectHarness {
            state: cx.new(|cx| ColorPickerState::new(window, cx)),
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let open = cx.update(|_, cx| view.read(cx).state.read(cx).is_open());
        assert!(!open, "the picker starts closed");

        // Far from the swatch, where only the field frame can take the click.
        cx.simulate_click(
            gpui::point(gpui::px(300.), gpui::px(16.)),
            Default::default(),
        );
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let open = cx.update(|_, cx| view.read(cx).state.read(cx).is_open());
        assert!(open, "the whole field is the trigger, like a Select");
    }
}

#[derive(IntoElement)]
struct ColorPickerButton {
    id: ElementId,
    selected: bool,
    icon: Option<Icon>,
    value: Option<Hsla>,
    size: Size,
    label: Option<SharedString>,
    tooltip: Option<SharedString>,
    field: bool,
    focused: bool,
    placeholder: Option<SharedString>,
}

impl Selectable for ColorPickerButton {
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.selected
    }
}

impl Sizable for ColorPickerButton {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl ColorPickerButton {
    /// The framed trigger of a [`ColorSelect`]: the swatch, the hex value and
    /// a caret, laid out like a [`Select`](crate::select::Select) trigger.
    fn render_field(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let (bg, fg) = input_style(false, cx);
        let outline_visible = self.selected || self.focused;

        h_flex()
            .id(self.id)
            .w_full()
            .gap_2()
            .bg(bg)
            .text_color(fg)
            .border_1()
            .border_color(cx.theme().input)
            .rounded(cx.theme().radius)
            .input_size(self.size)
            .input_text_size(self.size)
            .when(outline_visible, |this| {
                this.border_color(cx.theme().ring)
                    .focus_ring_style(window, cx)
            })
            .child(
                div()
                    .id("swatch")
                    .flex_shrink_0()
                    .border_1()
                    .border_color(cx.theme().input)
                    .rounded(cx.theme().radius / 2.)
                    .map(|this| match self.size {
                        Size::XSmall => this.size_3(),
                        Size::Small => this.size_3p5(),
                        Size::Large => this.size_5(),
                        _ => this.size_4(),
                    })
                    .when_some(self.value, |this, value| {
                        this.bg(value).border_color(value.darken(0.3))
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .map(|this| match self.value {
                        Some(value) => this.child(value.to_hex()),
                        None => this.text_color(cx.theme().muted_foreground).child(
                            self.placeholder
                                .unwrap_or_else(|| t!("Select.placeholder").into()),
                        ),
                    }),
            )
            .child(Caret::new(self.size).text_color(cx.theme().muted_foreground))
            .into_any_element()
    }
}

impl RenderOnce for ColorPickerButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.field {
            return self.render_field(window, cx);
        }

        let has_icon = self.icon.is_some();
        h_flex()
            .id(self.id)
            .gap_2()
            .children(self.icon)
            .when(!has_icon, |this| {
                this.child(
                    div()
                        .id("square")
                        .bg(cx.theme().tokens.background)
                        .border_1()
                        .border_color(cx.theme().input)
                        .rounded(cx.theme().radius)
                        .overflow_hidden()
                        .size_with(self.size)
                        .when_some(self.value, |this, value| {
                            this.bg(value)
                                .border_color(value.darken(0.3))
                                .when(self.selected, |this| this.border_2())
                        })
                        .when_some(self.tooltip, |this, tooltip| {
                            this.managed_tooltip(move |window, cx| {
                                Tooltip::new(tooltip.clone()).build(window, cx)
                            })
                        }),
                )
            })
            .when_some(self.label, |this, label| this.child(label))
            .into_any_element()
    }
}

/// HSL to HSV (hue, saturation, value), all in 0..=1.
fn hsl_to_hsv(c: Hsla) -> (f32, f32, f32) {
    let v = c.l + c.s * c.l.min(1. - c.l);
    let s = if v <= 0. { 0. } else { 2. * (1. - c.l / v) };
    (c.h, s.clamp(0., 1.), v.clamp(0., 1.))
}

/// HSV back to HSL with alpha `a`.
fn hsv_to_hsl(h: f32, s: f32, v: f32, a: f32) -> Hsla {
    let l = v * (1. - s / 2.);
    let sl = if l <= 0. || l >= 1. { 0. } else { (v - l) / l.min(1. - l) };
    hsla(h, sl.clamp(0., 1.), l.clamp(0., 1.), a)
}

#[cfg(test)]
mod hsv_tests {
    use super::*;

    #[test]
    fn hsv_round_trips() {
        for (s, v) in [(0., 0.), (1., 1.), (0.5, 0.5), (0.2, 0.9), (1., 0.3)] {
            let (h2, s2, v2) = hsl_to_hsv(hsv_to_hsl(0.3, s, v, 1.));
            assert!((h2 - 0.3).abs() < 1e-5);
            assert!((v2 - v).abs() < 1e-4, "v {v} -> {v2}");
            if v > 0. {
                assert!((s2 - s).abs() < 1e-4, "s {s} -> {s2}");
            }
        }
    }
}
