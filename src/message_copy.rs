//! What copying a message puts on the clipboard: its text together with its
//! formatting and custom emoji, so a paste into the composer gives the same
//! message back (tdesktop `TextForMimeData`: plain text for other apps, text
//! with tags for its own fields).
#![deny(clippy::indexing_slicing)]

use crate::composer_doc::ComposerDoc;
use crate::telegram::envelope::MessageContent;
use crate::text::TextEntity;

/// The text a message copies, `None` when it has none.
pub fn message_doc(content: &MessageContent) -> Option<ComposerDoc> {
    let (text, entities) = match content {
        MessageContent::Text(text) => (&text.text, &text.entities),
        MessageContent::Photo(media) => (&media.caption, &media.caption_entities),
        MessageContent::Video(media) => (&media.caption, &media.caption_entities),
        MessageContent::Animation(media) => (&media.caption, &media.caption_entities),
        MessageContent::Document(media) => (&media.caption, &media.caption_entities),
        MessageContent::Audio(media) => (&media.caption, &media.caption_entities),
        MessageContent::VoiceNote(media) => (&media.caption, &media.caption_entities),
        // M2: rich messages copy their plain-text block form.
        MessageContent::RichMessage(rich) => {
            let text = rich.copy_text();
            let parts = rich.quote_texts.iter().map(|part| part.parts());
            let entities = placed_entities(&text, parts);
            return (!text.is_empty()).then(|| ComposerDoc::from_entities(&text, &entities));
        }
        _ => return None,
    };
    (!text.is_empty()).then(|| ComposerDoc::from_entities(text, entities))
}

/// The entities of `parts`, texts that stand in `text` one after another,
/// moved to where each stands. A part that is not found keeps no formatting.
fn placed_entities(
    text: &str,
    parts: impl Iterator<Item = (String, Vec<TextEntity>)>,
) -> Vec<TextEntity> {
    let mut from = 0;
    let mut out = Vec::new();
    for (part, entities) in parts {
        let found = text.get(from..).and_then(|rest| rest.find(&part));
        let Some(at) = found.filter(|_| !part.is_empty()).map(|at| from + at) else {
            continue;
        };
        from = at + part.len();
        out.extend(entities.into_iter().map(|mut entity| {
            entity.utf8_start += at;
            entity.utf8_end += at;
            entity
        }));
    }
    out
}

/// The `nth` occurrence (from 0) of `selected` in the first of `docs` that
/// holds it, with its formatting; plain when none does (the text of a poll,
/// a date line).
pub fn selected_doc(docs: &[ComposerDoc], selected: &str, nth: usize) -> ComposerDoc {
    docs.iter()
        .filter(|_| !selected.is_empty())
        .find_map(|doc| {
            let mut starts = doc.text.match_indices(selected).map(|(at, _)| at);
            let first = starts.next()?;
            let start = match nth {
                0 => first,
                nth => starts.take(nth).last().unwrap_or(first),
            };
            Some(doc.slice(start..start + selected.len()))
        })
        .unwrap_or_else(|| ComposerDoc::plain(selected))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::composer_doc::{ComposerTag, DocEmoji, DocSpan};

    fn doc(text: &str, emoji: &[(usize, usize, i64)]) -> ComposerDoc {
        let mut doc = ComposerDoc::plain(text);
        doc.emoji = emoji
            .iter()
            .map(|(start, end, id)| DocEmoji {
                range: *start..*end,
                custom_emoji_id: *id,
            })
            .collect();
        doc
    }

    #[test]
    fn a_selected_piece_keeps_the_emoji_of_its_own_occurrence() {
        // "ok😀 ok😀": the same text twice, each with its own custom emoji.
        let text = "ok\u{1f600} ok\u{1f600}";
        let whole = doc(text, &[(2, 6, 11), (9, 13, 22)]);
        let first = selected_doc(std::slice::from_ref(&whole), "ok\u{1f600}", 0);
        let second = selected_doc(std::slice::from_ref(&whole), "ok\u{1f600}", 1);
        assert_eq!(first, doc("ok\u{1f600}", &[(2, 6, 11)]));
        assert_eq!(second, doc("ok\u{1f600}", &[(2, 6, 22)]));
        assert_eq!(
            selected_doc(&[whole], "gone", 0),
            ComposerDoc::plain("gone")
        );
    }

    #[test]
    fn appended_text_moves_its_formatting_along() {
        let mut out = ComposerDoc::plain("Ann: ");
        let mut hi = doc("hi\u{1f600}", &[(2, 6, 7)]);
        hi.spans.push(DocSpan::new(0..2, ComposerTag::Bold));
        out.append(hi);
        assert_eq!(out.text, "Ann: hi\u{1f600}");
        assert_eq!(out.spans, [DocSpan::new(5..7, ComposerTag::Bold)]);
        assert_eq!(out.emoji.first().map(|e| e.range.clone()), Some(7..11));
    }

    #[test]
    fn parts_of_a_rich_message_find_their_place_in_order() {
        let bold = |start, end| TextEntity {
            utf8_start: start,
            utf8_end: end,
            kind: crate::text::TextEntityKind::Bold,
        };
        let parts = [
            ("one".to_string(), vec![bold(0, 3)]),
            ("lost".to_string(), vec![bold(0, 4)]),
            ("one two".to_string(), vec![bold(4, 7)]),
        ];
        let placed = placed_entities("one\n- one two", parts.into_iter());
        let ranges: Vec<_> = placed.iter().map(|e| (e.utf8_start, e.utf8_end)).collect();
        assert_eq!(ranges, [(0, 3), (10, 13)]);
    }
}
