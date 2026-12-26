//! The line-by-line difference of two texts, as a commit shows it: which
//! lines stayed, which went, which came («Прежние версии» of an edited
//! message, `ui/extras/what_changed.rs`).
#![deny(clippy::indexing_slicing)]

/// The most cells the comparison fills; longer texts show every old line
/// as gone and every new one as added.
const MOST_CELLS: usize = 100_000;

/// One line of the difference, with its 1-based number on each side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffLine {
    Same {
        old: usize,
        new: usize,
        text: String,
    },
    Gone {
        old: usize,
        text: String,
    },
    Added {
        new: usize,
        text: String,
    },
}

/// The lines that turn `before` into `after`, in reading order.
pub fn diff_lines(before: &str, after: &str) -> Vec<DiffLine> {
    let split = |text: &str| -> Vec<String> {
        if text.is_empty() {
            Vec::new()
        } else {
            text.split('\n').map(str::to_owned).collect()
        }
    };
    let (before, after) = (split(before), split(after));
    let width = after.len() + 1;
    let cells = (before.len() + 1).saturating_mul(width);
    // `common[at]` is the longest common run of lines from (old, new) on.
    let mut common = vec![0usize; if cells <= MOST_CELLS { cells } else { 0 }];
    let bounded = !common.is_empty();
    let at = |old: usize, new: usize| old * width + new;
    if bounded {
        for (old, was) in before.iter().enumerate().rev() {
            for (new, is) in after.iter().enumerate().rev() {
                let get = |cell: usize| common.get(cell).copied().unwrap_or(0);
                let value = if was == is {
                    1 + get(at(old + 1, new + 1))
                } else {
                    get(at(old + 1, new)).max(get(at(old, new + 1)))
                };
                if let Some(cell) = common.get_mut(at(old, new)) {
                    *cell = value;
                }
            }
        }
    }
    let get = |cell: usize| common.get(cell).copied().unwrap_or(0);
    let (mut old, mut new) = (0, 0);
    let mut lines = Vec::new();
    loop {
        match (before.get(old), after.get(new)) {
            (None, None) => return lines,
            (Some(was), Some(is)) if bounded && was == is => {
                (old, new) = (old + 1, new + 1);
                lines.push(DiffLine::Same {
                    old,
                    new,
                    text: was.clone(),
                });
            }
            (Some(was), is)
                if is.is_none() || !bounded || get(at(old + 1, new)) >= get(at(old, new + 1)) =>
            {
                old += 1;
                lines.push(DiffLine::Gone {
                    old,
                    text: was.clone(),
                });
            }
            (_, Some(is)) => {
                new += 1;
                lines.push(DiffLine::Added {
                    new,
                    text: is.clone(),
                });
            }
            // Covered above: an old line with nothing new left is gone.
            (Some(_), None) => old += 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DiffLine, diff_lines};

    fn shown(before: &str, after: &str) -> Vec<String> {
        diff_lines(before, after)
            .into_iter()
            .map(|line| match line {
                DiffLine::Same { old, new, text } => format!("{old} {new}  {text}"),
                DiffLine::Gone { old, text } => format!("{old} . -{text}"),
                DiffLine::Added { new, text } => format!(". {new} +{text}"),
            })
            .collect()
    }

    #[test]
    fn a_changed_line_shows_the_old_one_above_the_new_one() {
        assert_eq!(shown("АА", "ЫВА"), ["1 . -АА", ". 1 +ЫВА"]);
        assert_eq!(
            shown("a\nb\nc", "a\nx\nc\nd"),
            ["1 1  a", "2 . -b", ". 2 +x", "3 3  c", ". 4 +d"]
        );
    }

    #[test]
    fn an_empty_side_only_adds_or_only_removes() {
        assert!(shown("", "").is_empty());
        assert_eq!(shown("", "a"), [". 1 +a"]);
        assert_eq!(shown("a\n\nb", ""), ["1 . -a", "2 . -", "3 . -b"]);
    }

    #[test]
    fn very_long_texts_show_all_old_lines_then_all_new_ones() {
        let long = vec!["a"; 400].join("\n");
        let lines = diff_lines(&long, &long);
        assert_eq!(lines.len(), 800);
        assert!(matches!(lines.first(), Some(DiffLine::Gone { old: 1, .. })));
        assert!(matches!(
            lines.last(),
            Some(DiffLine::Added { new: 400, .. })
        ));
    }
}
