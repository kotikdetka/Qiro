//! Times for a text that came without them: the words heard in the song are
//! matched with the words written, and each line starts where its words were
//! heard.
//!
//! Carried over from mokaGram (`mokagram_lyrics_alignment.cpp`;
//! GPL-3.0-or-later, see THIRD_PARTY.md).
#![deny(clippy::indexing_slicing)]

use super::{Heard, LyricWord, Lyrics};
use std::collections::HashMap;
use std::ops::Range;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

/// More words than any song has; also bounds the matching table to 16 MB.
const MAX_TOKENS: usize = 4096;
/// Lines nobody placed get even times between two placed ones, up to this
/// many over this long.
const MAX_GAP_LINES: u64 = 2;
const MAX_GAP_MS: u64 = 12_000;

/// A written word.
struct Token {
    id: usize,
    from: usize,
    to: usize,
    weight: i64,
    /// The heard word it is.
    heard: Option<usize>,
}

/// A line with words in it.
struct Row {
    line: usize,
    tokens: Vec<Token>,
    start: Option<u64>,
    end: u64,
}

/// `source` with times from `heard`; `None` when too little of it was
/// recognized to trust the match.
pub fn align(source: &Lyrics, heard: &[Heard]) -> Option<Lyrics> {
    if source.synced || heard.len() > MAX_TOKENS {
        return None;
    }
    let mut lines = source.lines.clone();
    // The blank ones come back once the rest have their times.
    lines.retain(|line| !line.text.trim().is_empty());

    let mut vocabulary: HashMap<String, usize> = HashMap::new();
    let mut rows = Vec::new();
    for (line, text) in lines.iter().map(|line| line.text.as_str()).enumerate() {
        let label = text.trim();
        if label.starts_with('[') && label.ends_with(']') {
            continue;
        }
        let tokens: Vec<Token> = words(text)
            .into_iter()
            .filter_map(|span| {
                let word = text.get(span.clone())?;
                let next = vocabulary.len();
                Some(Token {
                    id: *vocabulary.entry(normalize(word)).or_insert(next),
                    from: span.start,
                    to: span.end,
                    weight: if word.chars().count() >= 4 { 3 } else { 1 },
                    heard: None,
                })
            })
            .collect();
        if !tokens.is_empty() {
            rows.push(Row {
                line,
                tokens,
                start: None,
                end: 0,
            });
        }
    }
    // Each heard word as (the written word it reads as, its place).
    let sounds: Vec<(Option<usize>, usize)> = heard
        .iter()
        .enumerate()
        .flat_map(|(at, word)| {
            words(&word.text)
                .into_iter()
                .filter_map(|span| word.text.get(span))
                .map(|word| (vocabulary.get(&normalize(word)).copied(), at))
                .collect::<Vec<_>>()
        })
        .collect();
    let written: usize = rows.iter().map(|row| row.tokens.len()).sum();
    if written == 0 || written > MAX_TOKENS || sounds.is_empty() || sounds.len() > MAX_TOKENS {
        return None;
    }

    match_words(&mut rows, written, &sounds);
    let matched = rows
        .iter()
        .flat_map(|row| &row.tokens)
        .filter(|token| token.heard.is_some())
        .count();
    if (matched < 4 && matched != written) || matched * 3 < written || matched * 4 < sounds.len() {
        return None;
    }
    if place_rows(&mut rows, heard) < rows.len().min(2) {
        return None;
    }
    fill_gaps(&mut rows);

    // Labels take the time of the line they stand over.
    let mut next: Option<u64> = rows
        .last()
        .and_then(|row| Some((row.start? + 1).max(row.end)));
    let mut below = rows.iter().rev().peekable();
    let mut placed_below = true;
    for (at, line) in lines.iter_mut().enumerate().rev() {
        let Some(row) = below.next_if(|row| row.line == at) else {
            line.at_ms = next;
            continue;
        };
        line.at_ms = row.start;
        next = row.start;
        let Some(start) = row.start else {
            placed_below = false;
            continue;
        };
        if !placed_below {
            line.until_ms = Some(row.end.max(start + 1));
        }
        placed_below = true;
        // Only a line heard whole fills word by word.
        line.words = timed_words(&row.tokens, heard).unwrap_or_default();
    }
    let texts = source.lines.iter().map(|line| line.text.as_str());
    Some(Lyrics {
        synced: true,
        lines: super::verses::divided(lines, texts),
    })
}

/// The words of `text`: a letter or a digit, then those and their marks.
fn words(text: &str) -> Vec<Range<usize>> {
    let mut words: Vec<Range<usize>> = Vec::new();
    for (at, ch) in text.char_indices() {
        let end = at + ch.len_utf8();
        let open = words.last_mut().filter(|word| word.end == at);
        match open {
            Some(word)
                if ch.is_alphanumeric()
                    || ch.general_category_group() == GeneralCategoryGroup::Mark =>
            {
                word.end = end;
            }
            _ if ch.is_alphanumeric() => words.push(at..end),
            _ => {}
        }
    }
    words
}

fn normalize(word: &str) -> String {
    word.to_lowercase().replace('ё', "е")
}

/// The weighted longest common subsequence of the written and the heard.
/// Among equally good ones the one at similar places wins, so a repeated
/// chorus does not all fall on one verse.
fn match_words(rows: &mut [Row], written: usize, sounds: &[(Option<usize>, usize)]) {
    #[derive(Clone, Copy)]
    enum Step {
        Up,
        Left,
        Match,
    }
    const UNIT: i64 = (MAX_TOKENS * MAX_TOKENS * MAX_TOKENS) as i64 + 1;

    let heard = sounds.len();
    let mut path: Vec<Step> = Vec::with_capacity(written * heard);
    let mut scores = vec![0i64; heard];
    for (i, token) in rows.iter().flat_map(|row| &row.tokens).enumerate() {
        let (mut diagonal, mut left) = (0i64, 0i64);
        for (j, ((id, _), score)) in sounds.iter().zip(scores.iter_mut()).enumerate() {
            let above = *score;
            let mut step = if above >= left { Step::Up } else { Step::Left };
            let mut best = above.max(left);
            if *id == Some(token.id) {
                let apart = (i * heard).abs_diff(j * written) as i64;
                let matched = diagonal + token.weight * UNIT - apart;
                if matched >= best {
                    (best, step) = (matched, Step::Match);
                }
            }
            *score = best;
            path.push(step);
            (diagonal, left) = (above, best);
        }
    }
    let mut j = heard;
    let tokens = rows.iter_mut().flat_map(|row| &mut row.tokens);
    let mut back: Vec<&mut Token> = tokens.collect();
    let mut i = back.len();
    while let (Some(token), true) = (back.last_mut(), j > 0) {
        match path.get((i - 1) * heard + j - 1) {
            Some(Step::Left) => {
                j -= 1;
                continue;
            }
            Some(Step::Match) => {
                j -= 1;
                token.heard = sounds.get(j).map(|(_, word)| *word);
            }
            Some(Step::Up) | None => {}
        }
        back.pop();
        i -= 1;
    }
}

/// Start each line where its words were heard; how many got a place.
fn place_rows(rows: &mut [Row], heard: &[Heard]) -> usize {
    let mut placed = 0;
    let mut least = 0;
    for row in rows {
        let found = |token: &Token| token.heard.and_then(|word| heard.get(word));
        let weight: i64 = row
            .tokens
            .iter()
            .filter(|token| token.heard.is_some())
            .map(|token| token.weight)
            .sum();
        let first = row
            .tokens
            .iter()
            .enumerate()
            .find_map(|(at, token)| Some((at, found(token)?)));
        let last = row.tokens.iter().rev().find_map(found);
        let (Some((at, first)), Some(last)) = (first, last) else {
            continue;
        };
        if weight < 2 && row.tokens.len() != 1 {
            continue;
        }
        // Words missed before the first one heard were sung before it.
        let lead = (at as u64 * 200).min(600);
        let start = first.start_ms.saturating_sub(lead).max(least);
        if start > first.start_ms {
            continue;
        }
        row.start = Some(start);
        row.end = last.end_ms;
        least = start + 1;
        placed += 1;
    }
    placed
}

fn fill_gaps(rows: &mut [Row]) {
    let mut from: Option<u64> = None;
    let mut missing: Vec<&mut Row> = Vec::new();
    for row in rows {
        let Some(start) = row.start else {
            missing.push(row);
            continue;
        };
        let count = missing.len() as u64;
        if let Some((from, gap)) = from.and_then(|from| Some((from, start.checked_sub(from)?)))
            && count <= MAX_GAP_LINES
            && gap >= 450 * count
            && gap <= MAX_GAP_MS
        {
            for (n, row) in (1..).zip(missing.iter_mut()) {
                let at = from + gap * n / (count + 1);
                row.start = Some(at);
                row.end = at;
            }
        }
        missing.clear();
        from = Some(row.end);
    }
}

/// The time of every word, or `None` when one was not heard. Written words
/// heard as one share its time.
fn timed_words(tokens: &[Token], heard: &[Heard]) -> Option<Vec<LyricWord>> {
    let mut timed: Vec<LyricWord> = Vec::new();
    let mut before = None;
    for token in tokens {
        let at = token.heard?;
        match timed.last_mut() {
            Some(word) if before == Some(at) => word.to = token.to,
            _ => {
                let sound = heard.get(at)?;
                timed.push(LyricWord {
                    from: token.from,
                    to: token.to,
                    start_ms: sound.start_ms,
                    end_ms: sound.end_ms,
                });
            }
        }
        before = Some(at);
    }
    Some(timed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::LyricLine;

    fn plain(text: &str) -> Lyrics {
        Lyrics {
            synced: false,
            lines: text
                .lines()
                .map(|line| LyricLine {
                    text: line.into(),
                    ..LyricLine::default()
                })
                .collect(),
        }
    }

    /// Words sung one a half second from `start_ms`.
    fn sung(start_ms: u64, text: &str) -> Vec<Heard> {
        (0..)
            .zip(text.split(' '))
            .map(|(n, word)| Heard {
                start_ms: start_ms + n * 500,
                end_ms: start_ms + n * 500 + 400,
                text: word.into(),
                join: false,
            })
            .collect()
    }

    fn starts(lyrics: &Lyrics) -> Vec<Option<u64>> {
        lyrics.lines.iter().map(|line| line.at_ms).collect()
    }

    #[test]
    fn lines_start_where_their_words_are_heard() {
        let text = plain("[Куплет]\nГород ещё уснул\n\nГаснут жёлтые окна\nТихо");
        let mut heard = sung(1000, "Город еще уснул,");
        heard.extend(sung(5000, "гаснут желтые окна"));
        heard.extend(sung(8000, "тихо"));
        let timed = align(&text, &heard).expect("aligned");
        assert_eq!(
            starts(&timed),
            [Some(1000), Some(1000), None, Some(5000), Some(8000)]
        );
        // The label is never the line being sung.
        assert_eq!(timed.current(1200), Some(1));
        let words: Vec<_> = timed
            .lines
            .get(3)
            .map(|line| line.words.iter().map(|w| w.start_ms).collect())
            .unwrap_or_default();
        assert_eq!(words, [5000, 5500, 6000]);
    }

    #[test]
    fn a_repeated_chorus_keeps_its_places() {
        let chorus = "останься до рассвета со мной";
        let text = plain(&format!("{chorus}\nя иду вдоль набережной\n{chorus}"));
        let mut heard = sung(1000, chorus);
        heard.extend(sung(10_000, "я иду вдоль набережной"));
        heard.extend(sung(20_000, chorus));
        let timed = align(&text, &heard).expect("aligned");
        assert_eq!(starts(&timed), [Some(1000), Some(10_000), Some(20_000)]);
    }

    #[test]
    fn a_line_not_heard_goes_between_its_neighbours() {
        let text = plain("первая строка песни\nнеразборчиво совсем\nпоследняя строка песни");
        let mut heard = sung(1000, "первая строка песни");
        heard.extend(sung(6400, "последняя строка песни"));
        let timed = align(&text, &heard).expect("aligned");
        assert_eq!(starts(&timed), [Some(1000), Some(4400), Some(6400)]);

        // Over a long gap nobody guesses: nothing is sung there.
        let mut heard = sung(1000, "первая строка песни");
        heard.extend(sung(60_000, "последняя строка песни"));
        let timed = align(&text, &heard).expect("aligned");
        assert_eq!(starts(&timed), [Some(1000), None, Some(60_000)]);
        assert_eq!(timed.current(2000), Some(0));
        assert_eq!(timed.current(30_000), None);
        assert_eq!(timed.started(30_000), Some(0));
    }

    #[test]
    fn another_song_is_not_forced_on_the_text() {
        let text = plain("город уснул и гаснут окна\nтолько фонари не спят");
        assert_eq!(
            align(&text, &sung(0, "hello from the other side of town")),
            None
        );
        assert_eq!(align(&text, &[]), None);
    }
}
