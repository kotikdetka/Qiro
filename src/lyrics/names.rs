//! A song's names as the lyrics services know them. A track from a chat or
//! from SoundCloud is often called by its file («01. Artist - Song
//! (Official Audio).mp3») with the uploader for the artist.

/// What a song may be called.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Name {
    pub title: String,
    pub artist: String,
}

/// Words that speak of the recording, not of the song.
const NOISE: [&str; 37] = [
    "official",
    "video",
    "audio",
    "lyric",
    "lyrics",
    "hd",
    "hq",
    "4k",
    "slowed",
    "reverb",
    "sped",
    "speed",
    "nightcore",
    "bass",
    "boosted",
    "bassboosted",
    "remaster",
    "remastered",
    "prod",
    "visualizer",
    "mv",
    "explicit",
    "feat",
    "ft",
    "featuring",
    "music",
    "clip",
    "клип",
    "премьера",
    "текст",
    "трек",
    "музыка",
    "видео",
    "аудио",
    "песня",
    "новинка",
    "ремастер",
];
/// The same after a dash, where a song's own name may stand: «Madonna - Music».
const TAILS: [&str; 8] = [
    "official",
    "remaster",
    "remastered",
    "slowed",
    "reverb",
    "sped",
    "nightcore",
    "ремастер",
];
/// Another recording of the song, with other words or times.
#[cfg(feature = "ui")]
const VERSIONS: [&str; 8] = [
    "remix",
    "ремикс",
    "live",
    "cover",
    "кавер",
    "mix",
    "edit",
    "translation",
];
const SITES: [&str; 7] = [".ru", ".net", ".com", ".org", ".me", ".fm", "www."];
const FILES: [&str; 8] = [
    ".mp3", ".flac", ".m4a", ".ogg", ".wav", ".opus", ".aac", ".wma",
];
const DASHES: [&str; 3] = [" - ", " – ", " — "];
const FEATURING: [&str; 4] = [" feat. ", " feat ", " ft. ", " ft "];

/// The names to ask for, the likeliest first: `Artist - Song` in the title
/// taken apart, then the track's own names.
pub(super) fn candidates(title: &str, artist: &str) -> Vec<Name> {
    let own = Name {
        title: clean(title),
        artist: clean_artist(artist),
    };
    let split = DASHES
        .iter()
        .find_map(|dash| own.title.split_once(dash))
        .map(|(artist, title)| Name {
            title: clean(title),
            artist: clean_artist(artist),
        })
        .filter(|name| !name.title.is_empty() && !name.artist.is_empty());
    match split {
        // The title only repeats the artist.
        Some(split) if alike(&split.artist, &own.artist) => vec![split],
        Some(split) => vec![split, own],
        None => vec![own],
    }
}

/// Whether the service's answer is one of `ours`, whichever way round the
/// title had them.
pub(super) fn known(ours: &[Name], title: &str, artist: &str) -> bool {
    let (title, artist) = (clean(title), clean_artist(artist));
    ours.iter().any(|name| {
        (plain(&name.title) == plain(&title) && alike(&name.artist, &artist))
            || (plain(&name.artist) == plain(&title) && alike(&name.title, &artist))
    })
}

/// Whether the answer is `ours`, with a translation after its names:
/// «Вокруг шум (Noise Around)» by «Каста (Kasta)».
#[cfg(feature = "ui")]
pub(super) fn same_song(ours: &Name, title: &str, artist: &str) -> bool {
    same_title(ours, title) && alike(&ours.artist, artist)
}

/// Whether the title is ours, but for what is in brackets after it.
#[cfg(feature = "ui")]
pub(super) fn same_title(ours: &Name, title: &str) -> bool {
    let title = clean(title);
    let bare = title.split(" (").next().unwrap_or(&title);
    let version = says(&title, &VERSIONS);
    plain(&title) == plain(&ours.title) || (!version && plain(bare) == plain(&ours.title))
}

/// LRCLIB's `answer` without the other songs its search brings along: the
/// text of one would be sung over ours.
pub(super) fn only_ours(name: &Name, mut answer: serde_json::Value) -> serde_json::Value {
    if let Some(songs) = answer.as_array_mut() {
        songs.retain(|song| {
            let text = |key| song.get(key).and_then(|v| v.as_str()).unwrap_or("");
            let title = text("trackName");
            if name.artist.is_empty() {
                plain(&clean(title)) == plain(&name.title)
            } else {
                known(std::slice::from_ref(name), title, text("artistName"))
            }
        });
    }
    answer
}

/// The first of several artists; the services search by one name.
pub(super) fn lead(artist: &str) -> &str {
    let end = [", ", "; ", " / "]
        .iter()
        .filter_map(|mark| artist.find(mark))
        .min()
        .unwrap_or(artist.len());
    artist.get(..end).unwrap_or(artist).trim()
}

/// Letters and digits only, in one case: «Night  Drive!» is «nightdrive».
fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .map(|c| if c == 'ё' { 'е' } else { c })
        .collect()
}

/// One of the names is within the other: «Miyagi» and «Miyagi, Эндшпиль».
fn alike(one: &str, other: &str) -> bool {
    let words = |text: &str| -> Vec<String> {
        text.split_whitespace()
            .map(plain)
            .filter(|word| !word.is_empty())
            .collect()
    };
    let (one, other) = (words(one), words(other));
    let (short, long) = if one.len() <= other.len() {
        (&one, &other)
    } else {
        (&other, &one)
    };
    !short.is_empty()
        && long
            .windows(short.len())
            .any(|part| part == short.as_slice())
}

fn clean_artist(artist: &str) -> String {
    let artist = clean(artist);
    for tail in [" - Topic", "VEVO"] {
        if let Some(name) = artist.strip_suffix(tail) {
            return name.trim().to_string();
        }
    }
    artist
}

/// The name without the file's ending, its number, notes in brackets and
/// guests; as it was when nothing else is in it.
fn clean(name: &str) -> String {
    let mut text = name.replace('_', " ");
    if let Some(ending) = FILES
        .iter()
        .find(|ending| text.to_ascii_lowercase().ends_with(*ending))
    {
        text.truncate(text.len() - ending.len());
    }
    let mut text = without_notes(&text);
    if let Some(rest) = without_number(&text) {
        text = rest.to_string();
    }
    for dash in DASHES {
        if let Some((head, tail)) = text.rsplit_once(dash)
            && says(tail, &TAILS)
        {
            text = head.to_string();
        }
    }
    let lower = text.to_ascii_lowercase();
    if let Some(at) = FEATURING.iter().filter_map(|mark| lower.find(mark)).min() {
        text.truncate(at);
    }
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        name.trim().to_string()
    } else {
        text
    }
}

/// Without the brackets that speak of the recording; «(Intro)» stays.
fn without_notes(text: &str) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(open) = rest.find(['(', '[']) {
        let (before, group) = rest.split_at(open);
        let Some(close) = group.find([')', ']']) else {
            break;
        };
        let (group, after) = group.split_at(close + 1);
        out.push_str(before);
        if !says(group, &NOISE) {
            out.push_str(group);
        }
        rest = after;
    }
    out + rest
}

/// One of `noise`, or a site's address, is in `text`.
fn says(text: &str, noise: &[&str]) -> bool {
    let text = text.to_lowercase();
    SITES.iter().any(|site| text.contains(site))
        || text
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| noise.contains(&word))
}

/// «01. Song», «01 - Song»; «7 rings» keeps its number.
fn without_number(text: &str) -> Option<&str> {
    let text = text.trim_start();
    let rest = text.trim_start_matches(|c: char| c.is_ascii_digit());
    if !(1..=3).contains(&(text.len() - rest.len())) {
        return None;
    }
    [". ", " - ", ") "]
        .iter()
        .find_map(|mark| rest.strip_prefix(mark))
        .filter(|rest| !rest.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(title: &str, artist: &str) -> Vec<(String, String)> {
        candidates(title, artist)
            .into_iter()
            .map(|name| (name.title, name.artist))
            .collect()
    }

    fn pair(title: &str, artist: &str) -> (String, String) {
        (title.into(), artist.into())
    }

    #[test]
    fn a_messy_title_gives_the_songs_own_names() {
        assert_eq!(
            names("Кино - Группа крови (Official Audio)", "MusicLover"),
            [
                pair("Группа крови", "Кино"),
                pair("Кино - Группа крови", "MusicLover")
            ]
        );
        assert_eq!(
            names("01. Someone_-_Night_Drive [slowed + reverb].mp3", ""),
            [
                pair("Night Drive", "Someone"),
                pair("Someone - Night Drive", "")
            ]
        );
        assert_eq!(
            names("Someone - Night Drive ft. Other", "Someone"),
            [pair("Night Drive", "Someone")]
        );
        assert_eq!(
            names("Night Drive - Remastered 2011", "Someone - Topic"),
            [pair("Night Drive", "Someone")]
        );
    }

    #[test]
    fn a_song_called_music_keeps_its_name() {
        assert_eq!(
            names("Madonna - Music", "Madonna"),
            [pair("Music", "Madonna")]
        );
    }

    #[test]
    fn a_clean_name_stays_itself() {
        for title in [
            "7 rings",
            "(Intro)",
            "Мы (часть 2)",
            "Video",
            "1999",
            "(audio)",
        ] {
            assert_eq!(names(title, "A, B"), [pair(title, "A, B")]);
        }
        assert_eq!(lead("A, B"), "A");
        assert_eq!(lead("Кино"), "Кино");
    }

    #[test]
    fn a_search_leaves_the_other_songs_out() {
        let answer = serde_json::json!([
            { "trackName": "Captain Hook", "artistName": "Miyagi" },
            { "trackName": "CAPTAIN (Lyrics)", "artistName": "Miyagi, Someone" },
            { "trackName": "Captain", "artistName": "Other" },
        ]);
        let left = |title: &str, artist: &str| {
            let name = candidates(title, artist).remove(0);
            only_ours(&name, answer.clone())
                .as_array()
                .map_or(0, Vec::len)
        };
        assert_eq!(left("Captain", "Miyagi"), 1);
        assert_eq!(left("Captain", ""), 2, "no artist to tell them apart");
        assert_eq!(left("Another", "Miyagi"), 0);
    }

    #[test]
    fn an_answer_is_ours_by_title_and_artist() {
        let ours = candidates("Miyagi & Эндшпиль - Captain (prod. X)", "uploads");
        assert!(known(&ours, "Captain", "Miyagi"));
        assert!(!known(&ours, "Captain", "Someone"));
        assert!(!known(&ours, "Another", "Miyagi"));
        assert!(!known(&candidates("Captain", ""), "Captain", "Miyagi"));
        assert!(known(
            &candidates("Captain - Miyagi", "x"),
            "Captain",
            "Miyagi"
        ));
    }
}
