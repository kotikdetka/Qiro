//! The words recognition heard in a song, and lines made of them for a
//! song nobody has the text of.
//!
//! Carried over from mokaGram (`mokagram_generated_lyrics.cpp`,
//! `LyricsFromWords`; GPL-3.0-or-later, see THIRD_PARTY.md).
#![deny(clippy::indexing_slicing)]

use super::{LyricLine, LyricWord, Lyrics};
use serde::{Deserialize, Serialize};

/// One word heard, with its punctuation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heard {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    /// Written without a space before it.
    pub join: bool,
}

/// Lines of a readable length, broken where the singer pauses or a phrase
/// ends; `None` when nothing was heard.
pub fn from_words(words: &[Heard]) -> Option<Lyrics> {
    let mut lines: Vec<LyricLine> = Vec::new();
    for word in words.iter().filter(|word| !word.text.is_empty()) {
        let goes_on = lines
            .last()
            .is_some_and(|line| word.join || fits(line, word));
        if !goes_on {
            lines.push(LyricLine {
                at_ms: Some(word.start_ms),
                ..LyricLine::default()
            });
        }
        let Some(line) = lines.last_mut() else {
            continue;
        };
        if !line.text.is_empty() && !word.join {
            line.text.push(' ');
        }
        let from = line.text.len();
        line.text.push_str(&word.text);
        line.words.push(LyricWord {
            from,
            to: line.text.len(),
            start_ms: word.start_ms,
            end_ms: word.end_ms,
        });
    }
    (!lines.is_empty()).then_some(Lyrics {
        synced: true,
        lines,
    })
}

fn fits(line: &LyricLine, word: &Heard) -> bool {
    let Some(last) = line.words.last() else {
        return true;
    };
    let gap = word.start_ms.saturating_sub(last.end_ms);
    let length = line.text.chars().count() + 1 + word.text.chars().count();
    let breath = line.words.len() >= 3 && (gap >= 280 || line.text.ends_with(','));
    gap < 550
        && !line.text.ends_with(['.', '?', '!', '…', ';', ':'])
        && line.words.len() < 9
        && length <= 48
        && !breath
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pause_or_the_end_of_a_phrase_breaks_the_line() {
        let word = |start_ms, end_ms, text: &str| Heard {
            start_ms,
            end_ms,
            text: text.into(),
            join: false,
        };
        let heard = [
            word(1000, 1300, "Город"),
            word(1350, 1700, "уснул."),
            word(1750, 1900, "И"),
            word(2600, 2900, "гаснут"),
        ];
        let lyrics = from_words(&heard).expect("lines");
        let lines: Vec<_> = lyrics
            .lines
            .iter()
            .map(|line| (line.at_ms, line.text.as_str()))
            .collect();
        assert_eq!(
            lines,
            [
                (Some(1000), "Город уснул."),
                (Some(1750), "И"),
                (Some(2600), "гаснут")
            ]
        );
        let spans: Vec<_> = lyrics
            .lines
            .iter()
            .flat_map(|line| line.words.iter().map(|w| line.text.get(w.from..w.to)))
            .collect();
        assert_eq!(
            spans,
            [Some("Город"), Some("уснул."), Some("И"), Some("гаснут")]
        );
        assert_eq!(from_words(&[]), None);
    }
}
