//! Connect-driver tests: the music disc on a story (`story.music`).
use super::super::*;
use super::*;
use crate::diagnostics::DiagnosticSink;
use crate::diagnostics::MemorySink;
use crate::ids::{AccountKey, ChatId, FileId};
use crate::platform::MemorySecretStore;
use crate::state::Session;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

const TRACK: &str = r#""music":{"@type":"audio","duration":42,"title":"Night Drive","performer":"The Owls","file_name":"night.mp3","mime_type":"audio/mpeg","album_cover_minithumbnail":null,"album_cover_thumbnail":null,"external_album_covers":[],"audio":{"@type":"file","id":91,"size":1000,"expected_size":1000,"local":{"@type":"localFile","path":"","can_be_downloaded":true,"can_be_deleted":false,"is_downloading_active":false,"is_downloading_completed":false,"download_offset":0,"downloaded_prefix_size":0,"downloaded_size":0},"remote":{"@type":"remoteFile","id":"r","unique_id":"u","is_uploading_active":false,"is_uploading_completed":true,"uploaded_size":1000}}},"#;

#[test]
fn the_story_track_goes_to_saved_messages_and_the_profile() {
    let store = MemorySecretStore::new();
    let (dir, prepared) = prepared_tmp(&store);
    let sink = Arc::new(MemorySink::new());
    let dyn_sink: Arc<dyn DiagnosticSink> = sink.clone();
    let recorder = Arc::new(RecordingSender::new());
    let session = Session::new(AccountKey::primary(), dyn_sink.clone());
    let mut driver = ConnectDriver::new(session, recorder.clone(), test_credentials(), prepared);
    let seq = AtomicU64::new(0);
    seed_ready_alice(&mut driver, &seq, &dyn_sink);
    driver.session.my_user_id = Some(1);

    // A story without music offers nothing.
    seed_story(&mut driver, &seq, &dyn_sink, 7, 5, "storyContentPhoto", "");
    assert_invalid(driver.send_story_music_to_saved(ChatId(7), 5));
    assert_invalid(driver.save_story_music_to_profile(ChatId(7), 5));

    seed_story(
        &mut driver,
        &seq,
        &dyn_sink,
        7,
        6,
        "storyContentPhoto",
        TRACK,
    );
    let music = driver
        .session
        .stories
        .stories
        .get(&(7, 6))
        .and_then(|story| story.music.clone())
        .expect("parsed music");
    assert_eq!(music.title, "Night Drive");
    assert_eq!(music.file_id, FileId(91));

    // Opening the disc's menu asks whether the track is in the profile.
    driver.check_story_music(ChatId(7), 6);
    assert_eq!(sent_request(&recorder, "isProfileAudio")["file_id"], 91);

    driver
        .send_story_music_to_saved(ChatId(7), 6)
        .expect("sent to saved");
    let sent = sent_request(&recorder, "sendMessage");
    assert_eq!(sent["chat_id"], 1);
    assert_eq!(sent["reply_to"]["@type"], "inputMessageReplyToStory");
    assert_eq!(sent["reply_to"]["story_id"], 6);
    assert_eq!(sent["input_message_content"]["audio"]["audio"]["id"], 91);
    assert_eq!(
        sent["input_message_content"]["audio"]["title"],
        "Night Drive"
    );

    driver
        .save_story_music_to_profile(ChatId(7), 6)
        .expect("added to profile");
    assert_eq!(
        sent_request(&recorder, "addProfileAudio")["audio"]["audio"]["id"],
        91
    );
    // Saved now: a second add sends nothing.
    assert_invalid(driver.save_story_music_to_profile(ChatId(7), 6));
    let _ = std::fs::remove_dir_all(&dir);
}
