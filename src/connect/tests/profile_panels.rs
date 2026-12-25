//! Connect-driver tests: B10 profile and contact panels.
use super::super::*;
use super::*;
use crate::diagnostics::{DiagnosticSink, MemorySink};
use crate::ids::ChatId;
use crate::platform::MemorySecretStore;
use crate::state::{ProfileChatsFetch, ProfileChatsKind};
use crate::telegram::client::copy_and_parse;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

fn ingest(
    driver: &mut ConnectDriver<Arc<RecordingSender>>,
    json: &str,
    seq: &AtomicU64,
    sink: &Arc<dyn DiagnosticSink>,
) {
    driver
        .ingest(copy_and_parse(json, seq, sink).unwrap())
        .unwrap();
}

#[test]
fn share_contact_sends_input_message_contact_for_a_known_phone() {
    let (dir, prepared) = prepared_tmp(&MemorySecretStore::new());
    let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
    let recorder = Arc::new(RecordingSender::new());
    let seq = AtomicU64::new(0);
    let mut driver = ready_driver(&recorder, prepared, &sink, &seq);
    ingest(
        &mut driver,
        r#"{"@type":"updateNewChat","chat":{"id":7,"title":"Target","type":{"@type":"chatTypePrivate","user_id":7}}}"#,
        &seq,
        &sink,
    );
    ingest(
        &mut driver,
        r#"{"@type":"updateUser","user":{"id":31,"first_name":"Ada","last_name":"Lovelace","phone_number":"15550131","type":{"@type":"userTypeRegular"}}}"#,
        &seq,
        &sink,
    );
    driver
        .send_contact_message(ChatId(7), 31)
        .expect("contact sent");
    let sent = recorder.snapshot();
    let send = sent
        .iter()
        .find(|j| j.contains(r#""@type":"inputMessageContact""#))
        .expect("inputMessageContact in outbox");
    assert!(send.contains(r#""phone_number":"15550131""#));
    assert!(send.contains(r#""user_id":31"#));
    // A user whose phone is hidden has nothing to share.
    ingest(
        &mut driver,
        r#"{"@type":"updateUser","user":{"id":32,"first_name":"Hidden","last_name":"","phone_number":"","type":{"@type":"userTypeRegular"}}}"#,
        &seq,
        &sink,
    );
    assert!(driver.send_contact_message(ChatId(7), 32).is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn profile_lists_are_deduped_and_failures_retry() {
    let (dir, prepared) = prepared_tmp(&MemorySecretStore::new());
    let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
    let recorder = Arc::new(RecordingSender::new());
    let seq = AtomicU64::new(0);
    let mut driver = ready_driver(&recorder, prepared, &sink, &seq);
    let extra = driver
        .fetch_groups_in_common(31)
        .unwrap()
        .expect("first fetch sends");
    // In flight: no second request.
    assert!(driver.fetch_groups_in_common(31).unwrap().is_none());
    ingest(
        &mut driver,
        &format!(
            r#"{{"@type":"error","@extra":"{}","code":500,"message":"X"}}"#,
            extra.0
        ),
        &seq,
        &sink,
    );
    assert!(matches!(
        driver
            .session
            .users_state
            .profile_chat_lists
            .get(&(ProfileChatsKind::GroupsInCommon, 31)),
        Some(ProfileChatsFetch::Failed(_))
    ));
    // Failed lists are retried.
    assert!(driver.fetch_groups_in_common(31).unwrap().is_some());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn main_profile_tab_request_goes_out() {
    let (dir, prepared) = prepared_tmp(&MemorySecretStore::new());
    let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
    let recorder = Arc::new(RecordingSender::new());
    let seq = AtomicU64::new(0);
    let mut driver = ready_driver(&recorder, prepared, &sink, &seq);
    use crate::profile_tab::ProfileTab;
    driver.session.my_user_id = Some(7);
    // Telegram lets you put only Posts or Gifts first in your own profile.
    assert!(
        driver
            .set_main_profile_tab(ChatId(7), ProfileTab::Files)
            .is_err()
    );
    driver
        .set_main_profile_tab(ChatId(7), ProfileTab::Gifts)
        .unwrap();
    let own = sent_request(&recorder, "setMainProfileTab");
    assert_eq!(own["main_profile_tab"]["@type"], "profileTabGifts");

    // Any tab of a channel, for who may change its info.
    let channel = r#"{"@type":"updateNewChat","chat":{"id":-200,"title":"News","type":{"@type":"chatTypeSupergroup","supergroup_id":200,"is_channel":true},"unread_count":0}}"#;
    ingest(&mut driver, channel, &seq, &sink);
    assert!(
        driver
            .set_main_profile_tab(ChatId(-200), ProfileTab::Files)
            .is_err()
    );
    let creator = r#"{"@type":"updateSupergroup","supergroup":{"@type":"supergroup","id":200,"is_channel":true,"status":{"@type":"chatMemberStatusCreator","is_member":true}}}"#;
    ingest(&mut driver, creator, &seq, &sink);
    driver
        .set_main_profile_tab(ChatId(-200), ProfileTab::Files)
        .unwrap();
    let theirs = sent_request(&recorder, "setSupergroupMainProfileTab");
    assert_eq!(theirs["supergroup_id"], 200);
    assert_eq!(theirs["main_profile_tab"]["@type"], "profileTabFiles");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn birthdate_is_validated_before_sending() {
    let (dir, prepared) = prepared_tmp(&MemorySecretStore::new());
    let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
    let recorder = Arc::new(RecordingSender::new());
    let seq = AtomicU64::new(0);
    let mut driver = ready_driver(&recorder, prepared, &sink, &seq);
    assert!(driver.set_birthdate(Some((32, 1, None))).is_err());
    assert!(driver.set_birthdate(Some((1, 13, None))).is_err());
    assert!(driver.set_birthdate(Some((9, 10, Some(1990)))).is_ok());
    assert!(driver.set_birthdate(None).is_ok());
    let sent = recorder.snapshot();
    assert_eq!(
        sent.iter()
            .filter(|j| j.contains(r#""@type":"setBirthdate""#))
            .count(),
        2
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn opening_a_similar_channel_tells_tdlib_which_strip_it_came_from() {
    let (dir, prepared) = prepared_tmp(&MemorySecretStore::new());
    let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
    let recorder = Arc::new(RecordingSender::new());
    let seq = AtomicU64::new(0);
    let mut driver = ready_driver(&recorder, prepared, &sink, &seq);
    driver
        .open_similar_chat(ChatId(13), ChatId(101))
        .expect("sent");
    let sent = recorder.snapshot();
    let request = sent
        .iter()
        .find(|j| j.contains(r#""@type":"openChatSimilarChat""#))
        .expect("openChatSimilarChat in outbox");
    assert!(request.contains(r#""chat_id":13"#));
    assert!(request.contains(r#""opened_chat_id":101"#));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_follow_up_page_that_fails_ends_the_groups_in_common_list() {
    let (dir, prepared) = prepared_tmp(&MemorySecretStore::new());
    let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
    let recorder = Arc::new(RecordingSender::new());
    let seq = AtomicU64::new(0);
    let mut driver = ready_driver(&recorder, prepared, &sink, &seq);
    driver.session.users_state.profile_chat_lists.insert(
        (ProfileChatsKind::GroupsInCommon, 31),
        ProfileChatsFetch::Loaded {
            ids: vec![-5, -6],
            more: crate::state::MorePage::Idle,
        },
    );
    let extra = driver
        .fetch_more_groups_in_common(31)
        .unwrap()
        .expect("the next page is asked for");
    ingest(
        &mut driver,
        &format!(
            r#"{{"@type":"error","@extra":"{}","code":400,"message":"Wrong offset_chat_id"}}"#,
            extra.0
        ),
        &seq,
        &sink,
    );
    // The listed groups stay and Load more cannot repeat the failure.
    assert!(matches!(
        driver
            .session
            .users_state
            .profile_chat_lists
            .get(&(ProfileChatsKind::GroupsInCommon, 31)),
        Some(ProfileChatsFetch::Loaded { ids, .. }) if ids.len() == 2
    ));
    assert!(driver.fetch_more_groups_in_common(31).unwrap().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

/// A list whose send is refused is failed, not absent: the strip that asks
/// for it while drawing sees it as asked and does not send again.
#[test]
fn a_refused_profile_list_send_leaves_the_list_failed() {
    let (dir, prepared) = prepared_tmp(&MemorySecretStore::new());
    let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
    let recorder = Arc::new(RecordingSender::new());
    let seq = AtomicU64::new(0);
    let mut driver = ready_driver(&recorder, prepared, &sink, &seq);
    recorder.refuse_sends(true);
    assert!(driver.fetch_similar_chats(ChatId(5)).is_err());
    assert!(matches!(
        driver
            .session
            .users_state
            .profile_chat_lists
            .get(&(ProfileChatsKind::SimilarChats, 5)),
        Some(ProfileChatsFetch::Failed(_))
    ));
    recorder.refuse_sends(false);
    assert!(driver.fetch_similar_chats(ChatId(5)).unwrap().is_some());
    let _ = std::fs::remove_dir_all(dir);
}

/// Sweep r3-11, 20-006: a personal-channel list the driver refuses to ask
/// for (chats path inactive) is a failed list, which the picker draws with
/// Retry, not a missing entry drawn as Loading.
#[test]
fn a_refused_personal_chats_ask_is_a_failed_list() {
    let (dir, prepared) = prepared_tmp(&MemorySecretStore::new());
    let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
    let recorder = Arc::new(RecordingSender::new());
    let session = crate::state::Session::new(crate::ids::AccountKey::primary(), sink);
    let mut driver = ConnectDriver::new(session, recorder, test_credentials(), prepared);
    assert!(driver.fetch_suitable_personal_chats().is_err());
    assert!(matches!(
        driver
            .session
            .users_state
            .profile_chat_lists
            .get(&(ProfileChatsKind::SuitablePersonalChats, 0)),
        Some(ProfileChatsFetch::Failed(_))
    ));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_birthday_is_suggested_only_to_who_has_none() {
    let (dir, prepared) = prepared_tmp(&MemorySecretStore::new());
    let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
    let recorder = Arc::new(RecordingSender::new());
    let seq = AtomicU64::new(0);
    let mut driver = ready_driver(&recorder, prepared, &sink, &seq);
    ingest(
        &mut driver,
        r#"{"@type":"updateUser","user":{"@type":"user","id":31,"first_name":"Ann","type":{"@type":"userTypeRegular"}}}"#,
        &seq,
        &sink,
    );
    // Their profile is not known yet.
    assert!(
        driver
            .suggest_user_birthdate(31, (9, 10, Some(1990)))
            .is_err()
    );
    ingest(
        &mut driver,
        r#"{"@type":"updateUserFullInfo","user_id":31,"user_full_info":{"@type":"userFullInfo"}}"#,
        &seq,
        &sink,
    );
    assert!(driver.suggest_user_birthdate(31, (32, 1, None)).is_err());
    driver
        .suggest_user_birthdate(31, (9, 10, Some(1990)))
        .unwrap();
    let sent = sent_request(&recorder, "suggestUserBirthdate");
    assert_eq!(sent["user_id"], 31);
    assert_eq!(sent["birthdate"]["day"], 9);
    assert_eq!(sent["birthdate"]["month"], 10);
    assert_eq!(sent["birthdate"]["year"], 1990);
    ingest(
        &mut driver,
        r#"{"@type":"updateUserFullInfo","user_id":31,"user_full_info":{"@type":"userFullInfo","birthdate":{"@type":"birthdate","day":1,"month":2,"year":0}}}"#,
        &seq,
        &sink,
    );
    assert!(driver.suggest_user_birthdate(31, (9, 10, None)).is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_transcript_is_rated_once() {
    let (dir, prepared) = prepared_tmp(&MemorySecretStore::new());
    let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
    let recorder = Arc::new(RecordingSender::new());
    let seq = AtomicU64::new(0);
    let mut driver = ready_driver(&recorder, prepared, &sink, &seq);
    for json in [
        r#"{"@type":"updateNewChat","chat":{"id":11,"title":"Ann","type":{"@type":"chatTypePrivate","user_id":11},"unread_count":0}}"#,
        r#"{"@type":"updateNewMessage","message":{"id":90,"chat_id":11,"is_outgoing":false,"content":{"@type":"messageVoiceNote","voice_note":{"@type":"voiceNote","duration":3,"waveform":"","mime_type":"audio/ogg","speech_recognition_result":{"@type":"speechRecognitionResultText","text":"hello"},"voice":{"@type":"file","id":81,"size":10,"local":{"@type":"localFile"},"remote":{"@type":"remoteFile"}}},"is_listened":false}}}"#,
    ] {
        ingest(&mut driver, json, &seq, &sink);
    }
    let message = crate::ids::MessageId(90);
    driver
        .rate_speech_recognition(ChatId(11), message, true)
        .unwrap();
    let sent = sent_request(&recorder, "rateSpeechRecognition");
    assert_eq!(sent["message_id"], 90);
    assert_eq!(sent["is_good"], true);
    assert!(
        driver
            .rate_speech_recognition(ChatId(11), message, false)
            .is_err()
    );
    let _ = std::fs::remove_dir_all(dir);
}
