//! Where the settings window is: closed, open on its page list, on a page,
//! or on a subpage. One value, so a subpage cannot outlive its parent page
//! and a closed window has no page. The places it came through are its
//! `SettingsTrail`: Back returns to the last of them, never to a place the
//! user has not been to.

use super::SubPage;
use gpui_kit::{Pixels, Point};
use qiro::settings_catalog::Page;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::ui) enum SettingsNav {
    #[default]
    Closed,
    /// Open with no page chosen yet: the page list.
    List,
    Page(Page),
    /// A subpage, which brings its parent page with it.
    Sub(SubPage),
}

impl SettingsNav {
    pub(in crate::ui) fn is_open(self) -> bool {
        self != Self::Closed
    }

    pub(in crate::ui) fn page(self) -> Option<Page> {
        match self {
            Self::Closed | Self::List => None,
            Self::Page(page) => Some(page),
            Self::Sub(sub) => Some(sub.parent()),
        }
    }

    pub(in crate::ui) fn sub(self) -> Option<SubPage> {
        match self {
            Self::Sub(sub) => Some(sub),
            Self::Closed | Self::List | Self::Page(_) => None,
        }
    }
}

/// The places the open settings window came through, the latest last, each
/// with how far its page was scrolled. Empty: the place it was opened on.
#[derive(Default)]
pub(in crate::ui) struct SettingsTrail(Vec<(SettingsNav, Point<Pixels>)>);

impl SettingsTrail {
    /// The window goes from `from` to `to`. A place already behind is gone
    /// back to, so walking in circles does not make Back walk them again.
    pub(super) fn step(&mut self, from: SettingsNav, to: SettingsNav, scrolled: Point<Pixels>) {
        if let Some(at) = self.0.iter().position(|(place, _)| *place == to) {
            self.0.truncate(at);
        } else if from.is_open() {
            self.0.push((from, scrolled));
        }
    }

    /// Back: the place before this one.
    pub(super) fn back(&mut self) -> Option<(SettingsNav, Point<Pixels>)> {
        self.0.pop()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    /// How many places deep the window is: which way a change slides.
    pub(super) fn depth(&self) -> usize {
        self.0.len()
    }
}

#[cfg(test)]
mod tests {
    use super::{Page, SettingsNav, SettingsTrail, SubPage};

    #[test]
    fn a_subpage_brings_its_page_and_a_closed_window_has_none() {
        let nav = SettingsNav::Sub(SubPage::Experimental);
        assert_eq!(nav.page(), Some(Page::Advanced));
        assert_eq!(nav.sub(), Some(SubPage::Experimental));
        assert_eq!(SettingsNav::Closed.page(), None);
        assert!(!SettingsNav::Closed.is_open());
    }

    fn walk(places: &[SettingsNav]) -> (SettingsTrail, SettingsNav) {
        let mut trail = SettingsTrail::default();
        let mut now = SettingsNav::Closed;
        for to in places {
            trail.step(now, *to, Default::default());
            now = *to;
        }
        (trail, now)
    }

    #[test]
    fn back_returns_through_the_places_in_the_order_they_came() {
        let hub = SettingsNav::Sub(SubPage::Qiro);
        let privacy = SettingsNav::Page(Page::Privacy);
        let (mut trail, _) = walk(&[
            SettingsNav::List,
            hub,
            privacy,
            SettingsNav::Page(Page::Devices),
        ]);
        let mut back = || trail.back().map(|(place, _)| place);
        assert_eq!(back(), Some(privacy));
        assert_eq!(back(), Some(hub));
        assert_eq!(back(), Some(SettingsNav::List));
        assert_eq!(back(), None);
    }

    #[test]
    fn a_page_opened_from_outside_has_nothing_behind() {
        let (trail, _) = walk(&[SettingsNav::Page(Page::Privacy)]);
        assert!(trail.is_empty());
    }

    #[test]
    fn going_to_a_place_behind_is_going_back_to_it() {
        let privacy = SettingsNav::Page(Page::Privacy);
        let (mut trail, _) = walk(&[
            SettingsNav::List,
            privacy,
            SettingsNav::Page(Page::Devices),
            privacy,
        ]);
        assert_eq!(
            trail.back().map(|(place, _)| place),
            Some(SettingsNav::List)
        );
        assert!(trail.is_empty());
    }
}
