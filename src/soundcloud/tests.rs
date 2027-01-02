use super::library::{Library, Origin, Recent};
use super::*;
use core::prelude::v1::test;
use serde_json::json;

fn track(id: &str) -> Track {
    Track {
        id: id.into(),
        title: format!("t{id}"),
        ..Default::default()
    }
}

#[test]
fn a_track_reads_its_streams_best_first() {
    let transcoding = |protocol: &str, mime: &str, preset: &str, snipped: bool| {
        json!({
            "url": format!("https://api-v2.soundcloud.com/media/{preset}/{protocol}"),
            "preset": preset, "snipped": snipped, "quality": "sq",
            "format": { "protocol": protocol, "mime_type": mime },
        })
    };
    let value = json!({
        "urn": "soundcloud:tracks:42", "title": " Song ", "duration": 61_000,
        "user": { "id": 7, "username": "Label" },
        "publisher_metadata": { "artist": "One, Two feat. Three" },
        "media": { "transcodings": [
            transcoding("progressive", "audio/mpeg", "mp3_1_0", false),
            transcoding("hls", "audio/mp4; codecs=\"mp4a.40.2\"", "aac_160k", false),
            transcoding("hls", "audio/ogg", "opus_0_0", false),
            transcoding("hls", "audio/mpeg", "mp3_0_0", true),
        ]},
    });
    let track = parse::track(&value).expect("a track");
    assert_eq!((track.id.as_str(), track.title.as_str()), ("42", "Song"));
    assert_eq!(track.artist_names(), ["One", "Two", "Three"]);
    let streams: Vec<(u32, bool)> = track.streams.iter().map(|s| (s.bitrate, s.aac)).collect();
    assert_eq!(streams, [(160, true), (128, false)]);
}

#[test]
fn a_mixed_case_credit_splits_without_a_panic() {
    let track = Track {
        artist: "İx Feat. Ş, ş".into(),
        uploader: "u".into(),
        ..Default::default()
    };
    assert_eq!(track.artist_names(), ["İx", "Ş"]);
}

#[test]
fn only_soundclouds_hosts_are_asked() {
    assert!(http::safe_url("https://cf-hls-media.sndcdn.com/a?b=1"));
    for bad in [
        "http://api-v2.soundcloud.com/x",
        "https://api-v2.soundcloud.com@evil.example/x",
        "https://evilsndcdn.com/x",
        "https://soundcloud.com:8080/",
        "https://evil.example/?.sndcdn.com",
    ] {
        assert!(!http::safe_url(bad), "{bad}");
    }
}

#[test]
fn the_client_id_is_found_in_a_script() {
    let id = "a1".repeat(16);
    for code in [
        format!("x={{client_id:\"{id}\",y:1}}"),
        format!("\"client_id\" = '{id}'"),
    ] {
        assert_eq!(http::find_client_id(&code), Some(id.clone()));
    }
    assert_eq!(http::find_client_id("client_id:\"short\""), None);
    assert_eq!(
        http::script_urls("<script src=\"https://a-v2.sndcdn.com/assets/0-1.js\"></script>"),
        ["https://a-v2.sndcdn.com/assets/0-1.js"]
    );
}

#[test]
fn a_segment_list_is_joined_to_its_page() {
    let list = "#EXTM3U\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:9,\nseg1.m4s\n/abs/seg2.m4s\n";
    assert_eq!(
        stream::segments(list, "https://x.sndcdn.com/p/list.m3u8?k=1"),
        Some(vec![
            "https://x.sndcdn.com/p/init.mp4".into(),
            "https://x.sndcdn.com/p/seg1.m4s".into(),
            "https://x.sndcdn.com/abs/seg2.m4s".into(),
        ])
    );
    assert_eq!(
        stream::segments("https://evil.example/a", "https://x.sndcdn.com/l"),
        None
    );
}

#[test]
fn a_token_is_told_from_other_text() {
    let jwt = format!("{0}.{0}.{0}", "abcDEF123-_");
    assert!(looks_like_token(&jwt));
    assert!(looks_like_token("2-290559-123456-aBcDeF123"));
    for bad in ["", "a.b.c", "2-290559-x-aBcDeF", "2-1-1-a b c d e"] {
        assert!(!looks_like_token(bad), "{bad}");
    }
}

#[test]
fn account_likes_replace_themselves_and_keep_local_ones() {
    let mut library = Library::default();
    library.set_liked(&track("1"), true);
    library.set_liked(&track("2"), true);
    assert_eq!(library.merge_likes(vec![track("2"), track("3")]), ["1"]);
    // 3 lost its like in the account; 1 was made here.
    assert_eq!(library.merge_likes(vec![track("2")]), ["1"]);
    assert!(!library.is_liked("3") && library.is_liked("2"));
    library.forget_account();
    let left: Vec<_> = library.liked.iter().map(|l| l.track.id.as_str()).collect();
    assert_eq!(left, ["1"]);
}

#[test]
fn only_playlists_made_here_change() {
    let mut library = Library::default();
    assert_eq!(library.create_playlist("  "), None);
    let id = library.create_playlist("Mix").expect("an id");
    library.add_to_playlist(&id, &track("1"));
    library.add_to_playlist(&id, &track("1"));
    assert_eq!(library.playlist(&id).map(|p| p.tracks.len()), Some(1));
    library.playlists[0].origin = Origin::Account;
    library.delete_playlist(&id);
    library.remove_from_playlist(&id, "1");
    assert_eq!(library.playlist(&id).map(|p| p.tracks.len()), Some(1));
    library.note_recent(Recent::Track(track("5")));
    library.note_recent(Recent::Track(track("5")));
    assert_eq!(library.recent.len(), 1);
}

#[test]
fn a_song_nobody_played_for_a_month_leaves_the_cache() {
    let dir = crate::scratch::unique_dir("qiro-soundcloud-trim");
    let day = std::time::Duration::from_secs(86_400);
    for (name, days) in [("new.m4a", 1), ("old.m4a", 40), ("playing.m4a", 40)] {
        let file = std::fs::File::create(dir.join(name)).unwrap();
        file.set_modified(std::time::SystemTime::now() - day * days)
            .unwrap();
    }
    super::stream::trim(&dir, Some(&dir.join("playing.m4a")));
    let left = |name: &str| dir.join(name).exists();
    assert!(left("new.m4a") && left("playing.m4a") && !left("old.m4a"));
}

/// Asks the real site; run by hand: `--ignored soundcloud_answers`.
#[test]
#[ignore = "network"]
fn soundcloud_answers() {
    let dir = std::env::temp_dir().join("qiro-soundcloud-live");
    let client = Client::new(dir);
    let page = client
        .search("daft punk", Category::All, 0)
        .expect("search");
    println!("found {}", page.found.len());
    println!("trending {:?}", client.trending().map(|t| t.len()));
    println!("discovery {:?}", client.discovery().map(|t| t.len()));
    let track = page
        .found
        .iter()
        .find_map(|f| match f {
            Found::Track(t) => Some(t.clone()),
            _ => None,
        })
        .expect("a track");
    println!(
        "streams {:?}",
        track
            .streams
            .iter()
            .map(|s| (s.bitrate, s.aac, s.hls))
            .collect::<Vec<_>>()
    );
    println!("audio {:?}", client.audio(&track));
}

#[test]
fn comments_keep_their_moment_and_a_foreign_next_page_is_refused() {
    let url = "https://api-v2.soundcloud.com/tracks/1/comments";
    let mut page = json!({
        "collection": [
            { "id": 5, "body": " drop! ", "timestamp": 61_000,
              "user": { "username": "Ann", "avatar_url": "https://i1.sndcdn.com/a-large.jpg" } },
            { "id": 6, "body": "the whole track", "timestamp": null },
            { "id": 7, "body": "", "timestamp": 10 },
        ],
        "next_href": format!("{url}?offset=200"),
    });
    let read = api::comment_page(&page, url);
    assert_eq!(read.comments.len(), 1);
    let first = read.comments.first().expect("a comment");
    assert_eq!((first.text.as_str(), first.at_ms), ("drop!", 61_000));
    assert_eq!(read.next, Some(format!("{url}?offset=200")));
    page["next_href"] = json!("https://api-v2.soundcloud.com/me");
    assert_eq!(api::comment_page(&page, url).next, None);
}
