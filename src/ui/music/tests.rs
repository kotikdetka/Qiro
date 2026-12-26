use super::play::{Queue, cloud_message, file_title, is_cloud_message};
use super::*;
use core::prelude::v1::test;
use std::collections::HashSet;

fn track(id: &str, artist: &str) -> Track {
    Track {
        id: id.into(),
        title: format!("song {id}"),
        artist: artist.into(),
        ..Track::default()
    }
}

fn order(queue: &Queue) -> Vec<&str> {
    queue.tracks.iter().map(|track| track.id.as_str()).collect()
}

#[test]
fn the_queue_holds_a_track_once_and_moves_it() {
    let mut queue = Queue::default();
    queue.set(["1", "2", "1", "x", "3"].map(|id| track(id, "a")));
    assert_eq!(order(&queue), ["1", "2", "3"]);
    queue.insert(track("3", "a"), Some("1"));
    assert_eq!(order(&queue), ["1", "3", "2"]);
    queue.insert(track("1", "a"), Some("1"));
    assert_eq!(order(&queue), ["1", "3", "2"]);
    queue.insert(track("4", "a"), None);
    queue.shift("4", false);
    queue.shift("1", false);
    queue.shift("2", true);
    assert_eq!(order(&queue), ["1", "3", "4", "2"]);
    queue.remove("3");
    assert_eq!(order(&queue), ["1", "4", "2"]);
}

/// What sounds alike goes where Next leads: after the last track, or
/// before the first when the queue plays backwards.
#[test]
fn the_queue_grows_where_the_music_goes_on() {
    let found = || ["2", "3", "4"].map(|id| track(id, "a")).to_vec();
    let mut queue = Queue::default();
    queue.set(["1", "2"].map(|id| track(id, "a")));
    assert!(queue.extend(found(), false));
    assert_eq!(order(&queue), ["1", "2", "3", "4"]);
    assert!(!queue.extend(found(), false), "all are known");
    queue.set(["1", "2"].map(|id| track(id, "a")));
    assert!(queue.extend(found(), true));
    assert_eq!(order(&queue), ["4", "3", "1", "2"]);
}

#[test]
fn a_cloud_track_is_no_message_and_no_saved_track() {
    let id = cloud_message("2147483647123").unwrap();
    assert!(is_cloud_message(id));
    assert!(!is_cloud_message(qiro::ids::MessageId(1)));
    // A saved track is a negated file id.
    assert!(!is_cloud_message(qiro::ids::MessageId(-i64::from(
        i32::MAX
    ))));
    assert_eq!(cloud_message("0"), None);
    assert_eq!(cloud_message("abc"), None);
}

#[test]
fn for_you_takes_turns_and_leaves_out_what_is_liked() {
    let first = vec![track("1", "a"), track("2", "a"), track("9", "b")];
    let second = vec![track("3", "c"), track("1", "a")];
    let known = HashSet::from(["9".to_string()]);
    let picked = pages::pick_for_you(vec![first, second], &known);
    let ids: Vec<&str> = picked.iter().map(|track| track.id.as_str()).collect();
    assert_eq!(ids, ["1", "3", "2"]);
    let many = (1..9).map(|id| track(&id.to_string(), "a")).collect();
    assert_eq!(pages::pick_for_you(vec![many], &HashSet::new()).len(), 4);
}

#[test]
fn similar_artists_come_once_and_without_the_artist() {
    let tracks = [
        track("1", "A"),
        track("2", "B"),
        track("3", "b"),
        track("4", ""),
    ];
    assert_eq!(pages::similar_makers(&tracks, "a").len(), 1);
}

#[test]
fn a_picture_address_makes_a_plain_file_name() {
    let name = covers::file_name("https://i1.sndcdn.com/artworks-a_1-t200x200.jpg?x=/../y");
    assert_eq!(name.as_deref(), Some("artworks-a_1-t200x200.jpg"));
    assert_eq!(covers::file_name("https://host/.."), None);
}

#[test]
fn a_saved_file_is_named_after_the_song() {
    let mut song = track("1", "A/B");
    song.title = "C: D".into();
    let name = file_title(&song, std::path::Path::new("x/1.m4a"));
    assert!(name.ends_with(".m4a"), "{name}");
    assert!(!name.contains(['/', ':']), "{name}");
}

#[test]
fn the_page_gives_way_to_the_queue() {
    let wide = shell::layout(1280., 1.);
    assert_eq!(wide.queue, 320.);
    assert_eq!(wide.content, 1280. - 32. - 332.);
    let narrow = shell::layout(500., 0.);
    assert!(narrow.two_rows);
    assert_eq!(narrow.content, 484.);
}

/// The cover, alone or beside the words, never leaves the page.
#[test]
fn the_cover_fits_every_page() {
    use super::now::{CoverPlace, cover_places};
    for width in [280., 520., 799., 800., 1200., 2400.] {
        for height in [80., 240., 500., 1400.] {
            let (alone, beside) = cover_places(width, height);
            for CoverPlace { left, top, side } in [alone, beside] {
                assert!(side >= 0. && left >= 0. && top >= 0., "{width}x{height}");
                assert!(left + side <= width && top + side * 1.25 <= height);
            }
        }
    }
}
