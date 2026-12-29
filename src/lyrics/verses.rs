//! Verses: the blank lines between them. The timed answers rarely have any;
//! the plain text of the same song nearly always does, so they are carried
//! over from it, and guessed from long pauses when nobody wrote them down.

use super::{LETTER_MS, LyricLine};

/// Timed lines looked over for the next line of the plain text.
const LOOK_AHEAD: usize = 8;
/// A silence this long stands between verses.
const PAUSE_MS: u64 = 3_500;
/// Shorter beginnings of a line fit too many others.
const LEAST_PREFIX: usize = 8;

/// `text` has a blank line between two others.
pub(super) fn has_verses<'a>(text: impl Iterator<Item = &'a str>) -> bool {
    let mut lines = text.map(|line| !line.trim().is_empty());
    lines.any(|full| full) && lines.any(|full| !full) && lines.any(|full| full)
}

/// `lines` with the blank lines of `plain` between them.
pub(super) fn divided<'a>(
    lines: Vec<LyricLine>,
    plain: impl Iterator<Item = &'a str>,
) -> Vec<LyricLine> {
    let sung: Vec<String> = lines.iter().map(|line| letters(&line.text)).collect();
    let mut starts = vec![false; lines.len()];
    let (mut at, mut missed, mut first) = (0, 0, false);
    for line in plain {
        let line = letters(line);
        if line.is_empty() {
            first = true;
            continue;
        }
        let found = sung
            .iter()
            .enumerate()
            .skip(at)
            // A text that went apart is looked for further on.
            .take(LOOK_AHEAD + missed * 2)
            .find(|(_, sung)| same(sung, &line))
            .map(|(ix, _)| ix);
        let Some(ix) = found else {
            missed += 1;
            continue;
        };
        if first && let Some(start) = starts.get_mut(ix) {
            *start = true;
        }
        (at, missed, first) = (ix + 1, 0, false);
    }
    with_blanks(lines, &starts)
}

/// `lines` with a blank one in each long pause.
pub(super) fn by_pauses(lines: Vec<LyricLine>) -> Vec<LyricLine> {
    let mut over: Option<u64> = None;
    let starts: Vec<bool> = lines
        .iter()
        .map(|line| {
            let pause = over
                .zip(line.at_ms)
                .is_some_and(|(over, at)| at >= over + PAUSE_MS);
            over = match (line.words.last(), line.at_ms) {
                (Some(last), _) => Some(last.end_ms),
                (None, Some(at)) => Some(at + line.text.chars().count() as u64 * LETTER_MS),
                (None, None) => None,
            };
            pause
        })
        .collect();
    with_blanks(lines, &starts)
}

/// A blank line before each of `starts`, unless one is there already.
fn with_blanks(lines: Vec<LyricLine>, starts: &[bool]) -> Vec<LyricLine> {
    let mut all: Vec<LyricLine> = Vec::with_capacity(lines.len());
    for (line, start) in lines.into_iter().zip(starts) {
        if *start && all.last().is_some_and(|last| !last.text.trim().is_empty()) {
            all.push(LyricLine::default());
        }
        all.push(line);
    }
    all
}

/// The same line, or one of the two cut short.
fn same(a: &str, b: &str) -> bool {
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    a == b || (short.chars().count() >= LEAST_PREFIX && long.starts_with(short))
}

/// What two spellings of a line share.
fn letters(line: &str) -> String {
    line.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .map(|c| if c == 'ё' { 'е' } else { c })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timed(lines: &[(u64, &str)]) -> Vec<LyricLine> {
        lines
            .iter()
            .map(|(at, text)| LyricLine {
                at_ms: Some(*at),
                text: (*text).into(),
                ..LyricLine::default()
            })
            .collect()
    }

    fn texts(lines: &[LyricLine]) -> Vec<&str> {
        lines.iter().map(|line| line.text.as_str()).collect()
    }

    #[test]
    fn verses_come_over_from_the_plain_text() {
        let lines = timed(&[
            (0, "Раз, два"),
            (1, "Всё идёт"),
            (2, "Припев"),
            (3, "Припев"),
            (4, "Ещё куплет (да)"),
        ]);
        let plain = "Раз два\nВсе идет!\n\nПрипев\nчужая строка\n\n\nЕще куплет";
        let got = divided(lines, plain.lines());
        assert_eq!(
            texts(&got),
            [
                "Раз, два",
                "Всё идёт",
                "",
                "Припев",
                "Припев",
                "",
                "Ещё куплет (да)"
            ]
        );
        // Asked again, nothing more is added.
        assert_eq!(divided(got.clone(), plain.lines()), got);
    }

    #[test]
    fn a_long_pause_parts_verses() {
        let got = by_pauses(timed(&[(0, "one"), (1_000, "two"), (9_000, "three")]));
        assert_eq!(texts(&got), ["one", "two", "", "three"]);
    }

    #[test]
    fn only_a_blank_line_between_others_parts_a_text() {
        assert!(has_verses("a\n\nb".lines()));
        assert!(!has_verses("\na\nb\n\n".lines()));
    }
}
