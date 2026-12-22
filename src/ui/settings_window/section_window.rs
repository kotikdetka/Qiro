//! A section of Qiro Settings as a window over the hub, as mokaGram opens
//! them (`mokagram_settings_box.cpp`): close on the left, the title in the
//! middle, a search button on the right that swaps the title for a field;
//! the rows below scroll. A press on the empty space closes Settings whole.
#![deny(clippy::indexing_slicing)]

use super::super::layer_fade::Layer;
use super::{BOX_INSET, QiroApp, pages, rows, settings_card_size, window_place};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::lang::{keys, tr};

/// mokaGram's box: radius 28 (`BoxParts` window), 36 px round header
/// buttons. It stands `BOX_INSET` in from the hub's top and sides.
const RADIUS: f32 = 28.;
const ROUND_BUTTON: f32 = 36.;
/// The hub under it is this high; a short section still covers it to the
/// inset instead of leaving hub rows below.
const HUB_HEIGHT: f32 = 580.;

/// The section window's search: closed, or open with its field.
#[derive(Default)]
pub(in crate::ui) enum SectionSearch {
    #[default]
    Closed,
    Open(Entity<InputState>),
}

impl SectionSearch {
    fn query(&self, cx: &App) -> String {
        match self {
            Self::Closed => String::new(),
            Self::Open(input) => input.read(cx).value().to_string(),
        }
    }
}

impl QiroApp {
    fn close_extras_section(&mut self, cx: &mut Context<Self>) {
        self.settings_back(cx);
    }

    /// The lupa: opens the field in the title's place, or closes it and
    /// clears the filter.
    fn toggle_section_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let SectionSearch::Open(_) = self.settings.section_search {
            self.settings.section_search = SectionSearch::Closed;
            cx.notify();
            return;
        }
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(tr(keys::Q_EXTRAS_SECTION_SEARCH))
                .search_field()
        });
        cx.subscribe_in(&input, window, |_, _, event: &InputEvent, _, cx| {
            if let InputEvent::Change = event {
                cx.notify();
            }
        })
        .detach();
        input.update(cx, |input, cx| input.focus(window, cx));
        self.settings.section_search = SectionSearch::Open(input);
        cx.notify();
    }

    /// The window over the hub while a section is open.
    pub(super) fn extras_section_window(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let section = self.settings.sub().filter(|s| s.is_extras_section())?;
        let query = self.settings.section_search.query(cx);
        let body = {
            let _filter = rows::RowFilter::new(&query);
            self.settings_sub_body(section, cx)
        };
        let round = |id: &'static str, icon: IconName, label: &'static str, cx: &App| {
            Button::new(id)
                .icon(icon)
                .custom(crate::ui::composer_ui::still_icon_button(cx))
                .rounded_full()
                .size(px(ROUND_BUTTON))
                .bg(cx.theme().secondary)
                .accessibility_label(label)
        };
        let middle = match &self.settings.section_search {
            SectionSearch::Open(input) => crate::ui::chrome::list_parts::search_field(
                Input::new(input)
                    .id("settings-section-search")
                    .cleanable(true)
                    .aria_label(tr(keys::Q_EXTRAS_SECTION_SEARCH)),
                self.chrome_metrics(),
            )
            .into_any_element(),
            SectionSearch::Closed => div()
                .text_lg()
                .font_semibold()
                .truncate()
                .child(pages::sub_title(section))
                .into_any_element(),
        };
        let header = div()
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .px(px(10.))
            .pt(px(14.))
            .pb(px(8.))
            .child(
                round(
                    "settings-section-close",
                    IconName::Close,
                    tr(keys::CLOSE),
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| this.close_extras_section(cx))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .justify_center()
                    .child(middle),
            )
            .child(
                round(
                    "settings-section-search-button",
                    IconName::Search,
                    tr(keys::Q_EXTRAS_SECTION_SEARCH),
                    cx,
                )
                .on_click(
                    cx.listener(|this, _, window, cx| this.toggle_section_search(window, cx)),
                ),
            );
        let (w, h) = settings_card_size(window, cx);
        let (top, _) = window_place(window, cx);
        let card = div()
            .id("settings-section-card")
            .debug_selector(|| "settings-section-card".into())
            .relative()
            .top(self.layer_rise(Layer::Section, cx))
            .w(w - px(2. * BOX_INSET))
            .min_h(h.min(px(HUB_HEIGHT)) - px(2. * BOX_INSET))
            .max_h(h - px(2. * BOX_INSET))
            .flex()
            .flex_col()
            .rounded(px(RADIUS))
            .overflow_hidden()
            .clip_rounded()
            .bg(cx.theme().background)
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(header)
            .child(
                div()
                    .id("settings-section-body")
                    .track_scroll(&self.settings.section_scroll)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(10.))
                    .pt(px(6.))
                    .pb(px(14.))
                    .child(body),
            );
        Some(
            // click-through-ok: it occludes, and the card stops its own presses.
            div()
                // square: the dim behind the section box.
                .id("settings-section-window")
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_start()
                .justify_center()
                .pt(top + px(BOX_INSET))
                .bg(gpui_kit::black().opacity(0.3))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.close_layers(cx);
                    }),
                )
                .child(card)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::SubPage;
    use super::super::rows::{RowFilter, filtering};

    #[test]
    fn sections_open_over_the_hub() {
        assert!(SubPage::ExtrasPrivacy.is_extras_section());
        assert!(SubPage::ExtrasStreamer.is_extras_section());
        assert!(!SubPage::Qiro.is_extras_section());
        assert!(!SubPage::Experimental.is_extras_section());
    }

    #[test]
    fn a_blank_query_filters_nothing_and_the_filter_ends_with_its_guard() {
        assert!(RowFilter::new("   ").is_none());
        assert!(!filtering());
        {
            let _filter = RowFilter::new("Призрак");
            assert!(filtering());
        }
        assert!(!filtering());
    }
}
