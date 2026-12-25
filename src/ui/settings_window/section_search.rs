//! The search of a Qiro Settings section: the magnifier in the page's
//! header swaps the title for a field that filters the page's rows.
#![deny(clippy::indexing_slicing)]

use super::QiroApp;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::*;
use qiro::lang::{keys, tr};

/// A section page's search: closed, or open with its field.
#[derive(Default)]
pub(in crate::ui) enum SectionSearch {
    #[default]
    Closed,
    Open(Entity<InputState>),
}

impl SectionSearch {
    pub(in crate::ui) fn query(&self, cx: &App) -> String {
        match self {
            Self::Closed => String::new(),
            Self::Open(input) => input.read(cx).value().to_string(),
        }
    }
}

impl QiroApp {
    /// The lupa: opens the field in the title's place, or closes it and
    /// clears the filter.
    pub(super) fn toggle_section_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    /// The open field, drawn in the title's place.
    pub(super) fn section_search_field(&self) -> Option<AnyElement> {
        let SectionSearch::Open(input) = &self.settings.section_search else {
            return None;
        };
        Some(
            crate::ui::chrome::list_parts::search_field(
                Input::new(input)
                    .id("settings-section-search")
                    .cleanable(true)
                    .aria_label(tr(keys::Q_EXTRAS_SECTION_SEARCH)),
                self.chrome_metrics(),
            )
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::SubPage;
    use super::super::rows::{RowFilter, filtering};

    #[test]
    fn only_sections_have_their_own_search() {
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
