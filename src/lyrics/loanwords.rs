//! English words of a Russian song that recognition writes down by ear in
//! Russian letters, back in English: «бэтрип» is «bad trip».
#![deny(clippy::indexing_slicing)]

/// What is heard and what is sung. Only sounds no Russian word has:
/// «бич», «ступит» or «лав» stay as they are.
// shortcut: whole words only, add more as songs show them.
const WORDS: [(&str, &str); 58] = [
    ("бейби", "baby"),
    ("бэйби", "baby"),
    ("батрип", "bad trip"),
    ("бэтрип", "bad trip"),
    ("бэдтрип", "bad trip"),
    ("бэквуд", "backwood"),
    ("бэквуда", "backwood"),
    ("бэквудс", "backwoods"),
    ("бэнгер", "banger"),
    ("битч", "bitch"),
    ("битчес", "bitches"),
    ("вотсап", "WhatsApp"),
    ("ватсап", "WhatsApp"),
    ("гёрл", "girl"),
    ("гёрлз", "girls"),
    ("глок", "Glock"),
    ("гэнг", "gang"),
    ("дэнс", "dance"),
    ("дрип", "drip"),
    ("камон", "come on"),
    ("лайф", "life"),
    ("литл", "little"),
    ("лэтс", "let's"),
    ("лэтсгоу", "let's go"),
    ("мазафака", "motherfucker"),
    ("мэйби", "maybe"),
    ("найт", "night"),
    ("найтмар", "nightmare"),
    ("найтмэр", "nightmare"),
    ("плиз", "please"),
    ("рили", "really"),
    ("свэг", "swag"),
    ("скрр", "skrr"),
    ("смоук", "smoke"),
    ("стайл", "style"),
    ("стрит", "street"),
    ("стьюпид", "stupid"),
    ("тудэй", "today"),
    ("факинг", "fucking"),
    ("фак", "fuck"),
    ("фёрст", "first"),
    ("форевер", "forever"),
    ("френд", "friend"),
    ("френдс", "friends"),
    ("хастл", "hustle"),
    ("хаслер", "hustler"),
    ("хастлер", "hustler"),
    ("хоуми", "homie"),
    ("хоумис", "homies"),
    ("шит", "shit"),
    ("шорти", "shorty"),
    ("шоти", "shawty"),
    ("шоути", "shawty"),
    ("эври", "every"),
    ("эвридэй", "everyday"),
    ("эверидей", "everyday"),
    ("экстази", "ecstasy"),
    ("янг", "young"),
];

/// `word` in English when it is one of [`WORDS`], with its punctuation and
/// its capital letter.
pub(crate) fn in_english(word: &str) -> String {
    let letter = |c: char| c.is_alphabetic();
    let (Some(from), Some(last)) = (word.find(letter), word.rfind(letter)) else {
        return word.to_string();
    };
    let to = last
        + word
            .get(last..)
            .and_then(|rest| rest.chars().next())
            .map_or(0, char::len_utf8);
    let (Some(before), Some(core), Some(after)) =
        (word.get(..from), word.get(from..to), word.get(to..))
    else {
        return word.to_string();
    };
    let low = core.to_lowercase();
    let Some((_, english)) = WORDS.iter().find(|(heard, _)| *heard == low) else {
        return word.to_string();
    };
    let mut letters = english.chars();
    let first = letters
        .next()
        .filter(|_| core.starts_with(char::is_uppercase));
    match first {
        Some(first) => format!(
            "{before}{}{}{after}",
            first.to_uppercase(),
            letters.as_str()
        ),
        None => format!("{before}{english}{after}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_word_no_russian_one_sounds_like_is_changed() {
        assert_eq!(in_english("Шорти,"), "Shorty,");
        assert_eq!(in_english("«бэтрип»"), "«bad trip»");
        assert_eq!(in_english("ватсап"), "WhatsApp");
        for word in ["ступит", "шортик", "Ночь", "...", "", "party"] {
            assert_eq!(in_english(word), word);
        }
        assert!(
            WORDS
                .iter()
                .all(|(heard, _)| *heard == heard.to_lowercase())
        );
    }
}
