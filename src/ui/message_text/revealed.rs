//! What the reader has opened in message text: spoilers shown and
//! collapsed quotes expanded. Two sets with their own keys, so a spoiler
//! and a quote that start at the same run never share an entry.
#![deny(clippy::indexing_slicing)]

use std::collections::{HashMap, HashSet};

/// `(chat id, message id, run index, is-caption block)`. Message ids are
/// only unique within a chat, so the chat id is part of the key.
pub(in crate::ui) type RunKey = (i64, u64, u64, bool);

#[derive(Default)]
pub(in crate::ui) struct Revealed {
    spoilers: HashSet<RunKey>,
    quotes: HashSet<RunKey>,
    /// The picture each slideshow is on; the first one has no entry.
    slides: HashMap<RunKey, usize>,
}

impl Revealed {
    /// Opened by a click, or by Qiro's "reveal spoilers at once".
    pub(in crate::ui) fn spoiler_shown(&self, key: &RunKey) -> bool {
        qiro::extras::reveals_spoilers() || self.spoilers.contains(key)
    }

    pub(in crate::ui) fn reveal_spoiler(&mut self, key: RunKey) {
        self.spoilers.insert(key);
    }

    /// The quote starting at run `key.2` is expanded.
    pub(in crate::ui) fn quote_expanded(&self, key: &RunKey) -> bool {
        self.quotes.contains(key)
    }

    pub(in crate::ui) fn slide(&self, key: &RunKey) -> usize {
        self.slides.get(key).copied().unwrap_or(0)
    }

    pub(in crate::ui) fn show_slide(&mut self, key: RunKey, index: usize) {
        self.slides.insert(key, index);
    }

    pub(in crate::ui) fn toggle_quote(&mut self, key: RunKey) {
        if !self.quotes.remove(&key) {
            self.quotes.insert(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spoiler_and_a_quote_at_the_same_run_are_separate() {
        let mut revealed = Revealed::default();
        let key = (1, 2, 0, false);
        revealed.reveal_spoiler(key);
        assert!(revealed.spoiler_shown(&key) && !revealed.quote_expanded(&key));
        revealed.toggle_quote(key);
        assert!(revealed.quote_expanded(&key));
        revealed.toggle_quote(key);
        assert!(!revealed.quote_expanded(&key) && revealed.spoiler_shown(&key));
    }
}
