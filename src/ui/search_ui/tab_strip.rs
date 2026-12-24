//! The strip of tabs under the global search field (tdesktop
//! `Suggestions::setupTabs`): Chats, Channels, Apps, Posts, the media tabs
//! and, while the download list has entries, Downloads. One row that
//! scrolls sideways (the vertical wheel too, as tdesktop's
//! `setCustomWheelProcess` does). Picking a tab moves the search filters
//! onto it ([`SearchTab::apply`]), the driver reruns the query, and the
//! accent pill slides over while the strip brings the tab to its middle.

use super::*;
use crate::ui::chat_theme::bg_subtle;
use crate::ui::motion;
use crate::ui::search_state::TabSlide;
use std::time::Duration;

/// `dialogsSearchTabs.height`.
const HEIGHT: f32 = 33.;
/// The first pill's distance from the column's edge.
const EDGE: f32 = 11.;
/// `dialogsSearchTabs.duration`.
const SLIDE: Duration = Duration::from_millis(150);

/// The strip's scroll with `tab` in its middle, inside what it can scroll.
/// The first tab always shows the strip from its start.
fn centred_scroll(first: bool, tab_middle: f32, viewport: f32, max: f32) -> f32 {
    if first {
        return 0.;
    }
    -(tab_middle - viewport / 2.).clamp(0., max.max(0.))
}

/// `from` on its way to `to`, colour by colour.
fn mixed(from: Hsla, to: Hsla, t: f32) -> Hsla {
    let (a, b) = (Rgba::from(from), Rgba::from(to));
    let mix = |a: f32, b: f32| a + (b - a) * t;
    Rgba {
        r: mix(a.r, b.r),
        g: mix(a.g, b.g),
        b: mix(a.b, b.b),
        a: mix(a.a, b.a),
    }
    .into()
}

/// A small pill (`discrete_sliders.cpp`): 21 high, 7 a side, 13 semibold.
fn pill(id: impl Into<ElementId>, label: &str, text: Hsla) -> Stateful<Div> {
    let label = SharedString::from(label.to_string());
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .h(px(21.))
        .px(px(7.))
        .rounded_full()
        .text_size(px(13.))
        .font_semibold()
        .text_color(text)
        .cursor_pointer()
        .role(gpui_kit::Role::Button)
        .aria_label(label.clone())
        .child(label)
}

impl QiroApp {
    /// A search filter chip: the strip's small pill, the picked one solid
    /// accent.
    pub(in crate::ui) fn filter_chip(
        &self,
        id: impl Into<ElementId>,
        label: &str,
        selected: bool,
        on_click: impl Fn(&mut QiroApp, &mut Window, &mut Context<QiroApp>) + 'static,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let (fill, text) = if selected {
            (theme.primary, theme.primary_foreground)
        } else {
            (bg_subtle().into(), theme.muted_foreground)
        };
        pill(id, label, text)
            .rounded_full()
            .bg(fill)
            .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)))
    }

    pub(in crate::ui) fn search_tab_strip(
        &self,
        active: SearchTab,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let handle = self.search_ui.tabs_scroll.clone();
        let tabs = SearchTab::strip(self.has_downloads());
        let sliding = self.tab_slide_frame(&tabs, active, cx);
        let theme = cx.theme();
        let (accent, on_accent, quiet) = (
            theme.primary,
            theme.primary_foreground,
            theme.muted_foreground,
        );
        let line = theme.border;
        let chips: Vec<AnyElement> = tabs
            .iter()
            .map(|&tab| {
                // While the pill slides the layer below draws every fill,
                // so it passes over them and under the names.
                let (text, fill) = match &sliding {
                    Some(slide) if tab == active => (mixed(quiet, on_accent, slide.progress), None),
                    Some(slide) if tab == slide.from => {
                        (mixed(on_accent, quiet, slide.progress), None)
                    }
                    Some(_) => (quiet, None),
                    None if tab == active => (on_accent, Some(accent)),
                    None => (quiet, Some(bg_subtle().into())),
                };
                pill(("search-tab", tab as u64), tab.label(), text)
                    .rounded_full()
                    .when_some(fill, |this, fill| this.bg(fill))
                    .on_click(cx.listener(move |this, _, _, cx| this.pick_search_tab(tab, cx)))
                    .into_any_element()
            })
            .collect();
        let plate = |x: Pixels, width: Pixels, fill: Hsla| {
            div()
                .absolute()
                .top_0()
                .left(x)
                .w(width)
                .h(px(21.))
                .rounded_full()
                .bg(fill)
        };
        // Always the first child: the tabs keep their places in the handle.
        let layer = div()
            .absolute()
            .top(px(8.))
            .left_0()
            .when_some(sliding, |this, slide| {
                this.children(
                    slide
                        .plates
                        .iter()
                        .map(|(x, width)| plate(*x, *width, bg_subtle().into())),
                )
                .child(plate(slide.pill.0, slide.pill.1, accent))
            });
        let owner = cx.entity().downgrade();
        let wheel_handle = handle.clone();
        let strip = div()
            .id("search-tabs")
            .relative()
            .w_full()
            .h(px(HEIGHT))
            .pt(px(8.))
            .px(px(EDGE))
            .flex()
            .items_start()
            .gap(px(4.))
            .overflow_x_scroll()
            .track_scroll(&handle)
            .on_scroll(move |event, window, cx| {
                // The wheel takes the strip over from a slide.
                let _ = owner.update(cx, |this, _| this.search_ui.tab_slide.set(None));
                // A vertical wheel moves the strip sideways.
                let delta = event.delta.pixel_delta(window.line_height());
                if delta.y.abs() > delta.x.abs() {
                    let offset = wheel_handle.offset();
                    let max = wheel_handle.max_offset().x;
                    let x = (offset.x + delta.y).clamp(-max, px(0.));
                    wheel_handle.set_offset(point(x, offset.y));
                    window.refresh();
                    cx.stop_propagation();
                }
            })
            .child(layer)
            .children(chips);
        div()
            .id("search-tabs-frame")
            .relative()
            .mx(-px(self.density().sidebar_inset_x))
            .h(px(HEIGHT))
            .child(strip)
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .h(px(1.))
                    .bg(line),
            )
            .into_any_element()
    }

    /// This frame of the running slide, with the strip scrolled to match;
    /// `None` at rest.
    fn tab_slide_frame(
        &self,
        tabs: &[SearchTab],
        active: SearchTab,
        cx: &mut Context<Self>,
    ) -> Option<SlideFrame> {
        let slide = self.search_ui.tab_slide.get()?;
        let handle = &self.search_ui.tabs_scroll;
        let area = handle.bounds();
        let place = |tab: SearchTab| {
            let index = tabs.iter().position(|shown| *shown == tab)?;
            let bounds = handle.bounds_for_item(index + 1)?;
            Some((bounds.left() - area.left(), bounds.size.width))
        };
        let (Some(from), Some(to)) = (place(slide.from), place(active)) else {
            self.search_ui.tab_slide.set(None);
            return None;
        };
        let elapsed = motion::elapsed_since(slide.started, cx.background_executor().now());
        let raw = if motion::interface_animations_off() {
            1.
        } else {
            motion::progress(elapsed, SLIDE)
        };
        let progress = motion::ease_out_circ(raw);
        let target = centred_scroll(
            tabs.first() == Some(&active),
            f32::from(to.0 + to.1 / 2.),
            f32::from(area.size.width),
            f32::from(handle.max_offset().x),
        );
        let x = slide.from_scroll + (px(target) - slide.from_scroll) * progress;
        handle.set_offset(point(x, handle.offset().y));
        if raw >= 1. {
            self.search_ui.tab_slide.set(None);
            return None;
        }
        self.request_animation_tick(60, cx);
        Some(SlideFrame {
            from: slide.from,
            progress,
            pill: (
                from.0 + (to.0 - from.0) * progress,
                from.1 + (to.1 - from.1) * progress,
            ),
            plates: tabs.iter().filter_map(|tab| place(*tab)).collect(),
        })
    }

    /// Move the global search onto `tab`, keeping the query, the date
    /// window and the archive toggle, and slide the strip to its chip.
    pub(in crate::ui) fn pick_search_tab(&mut self, tab: SearchTab, cx: &mut Context<Self>) {
        let current = self
            .session()
            .map(|s| s.search.search.filters)
            .unwrap_or_default();
        let from = SearchTab::of(&current);
        if from == tab {
            return;
        }
        self.search_ui.tab_slide.set(Some(TabSlide {
            from,
            from_scroll: self.search_ui.tabs_scroll.offset().x,
            started: cx.background_executor().now(),
        }));
        self.set_search_filters(tab.apply(current), cx);
    }
}

/// What the strip draws in one frame of a slide; places are `(left, width)`
/// inside the strip.
struct SlideFrame {
    from: SearchTab,
    progress: f32,
    pill: (Pixels, Pixels),
    plates: Vec<(Pixels, Pixels)>,
}

#[cfg(test)]
mod tests {
    use super::centred_scroll;

    #[test]
    fn a_picked_tab_stands_in_the_middle_inside_the_strip() {
        assert_eq!(centred_scroll(true, 400., 300., 500.), 0.);
        assert_eq!(centred_scroll(false, 400., 300., 500.), -250.);
        assert_eq!(centred_scroll(false, 100., 300., 500.), 0.);
        assert_eq!(centred_scroll(false, 790., 300., 500.), -500.);
        assert_eq!(centred_scroll(false, 790., 900., -1.), 0.);
    }
}
