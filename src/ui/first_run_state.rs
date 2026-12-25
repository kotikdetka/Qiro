//! The first-run welcome's state: what Qiro is, what it can do, how it
//! looks, then sign-in. The screen is drawn from this value alone
//! (`ui/first_run_ui.rs`); a change of page dissolves (`ui/layer_fade.rs`).
#![deny(clippy::indexing_slicing)]

use std::time::Instant;

/// The page on screen. Every page leads on by its button and back by the
/// arrow and Escape; none holds a task, so closing the window drops it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum FirstRun {
    /// `since`: the logo is being written since then; `None` when the page
    /// was returned to and stands in place.
    Welcome {
        since: Option<Instant>,
    },
    Features,
    /// The layout choice: Classic or Floating. The choice itself is
    /// `AppearancePrefs::layout`; the stage only says this page is up.
    Style,
    /// Finished, or never needed: the sign-in screen shows.
    #[default]
    Done,
}

impl FirstRun {
    /// The page's button.
    pub(super) fn next(self) -> Self {
        match self {
            Self::Welcome { .. } => Self::Features,
            Self::Features => Self::Style,
            Self::Style | Self::Done => Self::Done,
        }
    }

    /// The page the arrow returns to.
    pub(super) fn back(self) -> Option<Self> {
        match self {
            Self::Features => Some(Self::Welcome { since: None }),
            Self::Style => Some(Self::Features),
            Self::Welcome { .. } | Self::Done => None,
        }
    }

    /// Its place among the pages; `None` once finished.
    pub(super) fn step(self) -> Option<usize> {
        match self {
            Self::Welcome { .. } => Some(0),
            Self::Features => Some(1),
            Self::Style => Some(2),
            Self::Done => None,
        }
    }
}

/// How many pages there are.
pub(super) const STEPS: usize = 3;

#[cfg(test)]
mod tests {
    use super::{FirstRun, STEPS};
    use std::time::Instant;

    #[test]
    fn the_pages_lead_on_in_order_and_back() {
        let mut page = FirstRun::Welcome {
            since: Some(Instant::now()),
        };
        assert_eq!(page.back(), None);
        for step in 0..STEPS {
            assert_eq!(page.step(), Some(step));
            let next = page.next();
            if let Some(back) = next.back() {
                assert_eq!(back.step(), Some(step), "back undoes the button");
            }
            page = next;
        }
        assert_eq!(
            (page, page.step(), page.back()),
            (FirstRun::Done, None, None)
        );
    }
}
