//! Connect-driver tests: sponsored messages in live channel history.
use super::super::*;
use super::*;
use crate::diagnostics::DiagnosticSink;
use crate::diagnostics::MemorySink;
use crate::ids::{AccountKey, ChatId};
use crate::platform::MemorySecretStore;
use crate::state::{RequestPurpose, Session};
use crate::telegram::client::copy_and_parse;
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

/// getChatSponsoredMessages -> store -> view: `viewMessages` carries the ad id
/// once, `clickChatSponsoredMessage` is sent per click, and a second fetch
/// inside five minutes is skipped.
#[test]
fn sponsored_fetch_view_once_and_click() {
    let store = MemorySecretStore::new();
    let (dir, prepared) = prepared_tmp(&store);
    let sink = Arc::new(MemorySink::new());
    let dyn_sink: Arc<dyn DiagnosticSink> = sink.clone();
    let recorder = Arc::new(RecordingSender::new());
    let session = Session::new(AccountKey::primary(), dyn_sink.clone());
    let mut driver = ConnectDriver::new(session, recorder.clone(), test_credentials(), prepared);
    let seq = AtomicU64::new(0);
    for json in [
        r#"{"@type":"updateAuthorizationState","authorization_state":{"@type":"authorizationStateReady"}}"#,
        r#"{"@type":"updateNewChat","chat":{"id":13,"title":"Demo channel","type":{"@type":"chatTypeSupergroup","supergroup_id":13,"is_channel":true},"unread_count":0}}"#,
    ] {
        driver
            .ingest(copy_and_parse(json, &seq, &dyn_sink).unwrap())
            .unwrap();
    }
    let chat = ChatId(13);
    driver.session.open_chat(chat);
    let extra = driver
        .fetch_sponsored_messages(chat)
        .unwrap()
        .expect("fetch sent");
    let response = format!(
        r#"{{"@type":"sponsoredMessages","@extra":"{}","messages_between":0,"messages":[{{"@type":"sponsoredMessage","message_id":9001,"is_recommended":false,"can_be_reported":true,"content":{{"@type":"messageText","text":{{"@type":"formattedText","text":"ad","entities":[]}}}},"sponsor":{{"@type":"advertisementSponsor","url":"https://example.com","photo":{{"@type":"photo","has_stickers":false,"sizes":[]}},"info":""}},"title":"T","button_text":"Go","accent_color_id":0,"background_custom_emoji_id":"0","additional_info":""}}]}}"#,
        extra.0
    );
    driver
        .ingest(copy_and_parse(&response, &seq, &dyn_sink).unwrap())
        .unwrap();
    assert!(driver.session.sponsored_message(chat, 9001).is_some());
    assert_eq!(
        driver.session.open_sponsored_layout(),
        Some(crate::state::SponsoredLayout::AppendAtEnd)
    );
    // Fresh list: no refetch.
    assert!(driver.fetch_sponsored_messages(chat).unwrap().is_none());

    // The ad is shown on several frames: one viewMessages.
    assert!(
        driver
            .view_sponsored_messages(chat, &[9001])
            .unwrap()
            .is_some()
    );
    assert!(
        driver
            .view_sponsored_messages(chat, &[9001])
            .unwrap()
            .is_none()
    );
    let views: Vec<Value> = recorder
        .snapshot()
        .iter()
        .filter(|json| json.contains("viewMessages"))
        .map(|json| serde_json::from_str(json).unwrap())
        .collect();
    assert_eq!(views.len(), 1);
    assert_eq!(views[0]["chat_id"], 13);
    assert_eq!(views[0]["message_ids"], serde_json::json!([9001]));
    assert_eq!(views[0]["force_read"], false);

    driver
        .click_chat_sponsored_message(chat, 9001, false, false)
        .unwrap();
    let clicks = recorder
        .snapshot()
        .iter()
        .filter(|json| json.contains("clickChatSponsoredMessage"))
        .count();
    assert_eq!(clicks, 1);
    assert!(
        driver
            .session
            .requests
            .has_purpose_for_chat(RequestPurpose::ClickChatSponsoredMessage, chat)
    );

    // "Hide ads" without Premium sends nothing and asks for the No ads
    // preview (tdesktop `ShowPremiumPreviewBox(NoAds)`).
    assert!(
        driver
            .hide_sponsored_messages(chat, 9001)
            .unwrap()
            .is_none()
    );
    assert!(
        !recorder
            .snapshot()
            .iter()
            .any(|json| json.contains("toggleHasSponsoredMessagesEnabled"))
    );
    assert_eq!(
        driver
            .session
            .payments
            .hub
            .promo_request
            .map(|request| request.feature),
        Some(crate::premium_hub::PremiumFeature::DisabledAds.into())
    );
    assert!(driver.session.messages.sponsored_report.outcome().is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Sweep 05-249: an answer to a report the user cancelled does not re-arm
/// the option picker, and a late Ok hides no ad (message 0).
#[test]
fn a_cancelled_report_ignores_its_late_answer() {
    let store = MemorySecretStore::new();
    let (dir, prepared) = prepared_tmp(&store);
    let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
    let recorder = Arc::new(RecordingSender::new());
    let session = Session::new(AccountKey::primary(), sink.clone());
    let mut driver = ConnectDriver::new(session, recorder.clone(), test_credentials(), prepared);
    let seq = AtomicU64::new(0);
    for json in [
        r#"{"@type":"updateAuthorizationState","authorization_state":{"@type":"authorizationStateReady"}}"#,
        r#"{"@type":"updateNewChat","chat":{"id":13,"title":"Demo channel","type":{"@type":"chatTypeSupergroup","supergroup_id":13,"is_channel":true},"unread_count":0}}"#,
    ] {
        driver
            .ingest(copy_and_parse(json, &seq, &sink).unwrap())
            .unwrap();
    }
    let chat = ChatId(13);
    driver.session.open_chat(chat);
    let extra = driver.fetch_sponsored_messages(chat).unwrap().unwrap();
    let response = format!(
        r#"{{"@type":"sponsoredMessages","@extra":"{}","messages_between":0,"messages":[{{"@type":"sponsoredMessage","message_id":9001,"is_recommended":false,"can_be_reported":true,"content":{{"@type":"messageText","text":{{"@type":"formattedText","text":"ad","entities":[]}}}},"sponsor":{{"@type":"advertisementSponsor","url":"https://example.com","photo":{{"@type":"photo","has_stickers":false,"sizes":[]}},"info":""}},"title":"T","button_text":"Go","accent_color_id":0,"background_custom_emoji_id":"0","additional_info":""}}]}}"#,
        extra.0
    );
    driver
        .ingest(copy_and_parse(&response, &seq, &sink).unwrap())
        .unwrap();
    let report = driver
        .report_sponsored_message(chat, 9001, "")
        .unwrap()
        .expect("sent");
    driver.session.dismiss_sponsored_report();
    let answer = format!(
        r#"{{"@type":"reportSponsoredResultOptionRequired","@extra":"{}","title":"Why?","options":[{{"@type":"reportOption","id":"c3BhbQ==","text":"Spam"}}]}}"#,
        report.0
    );
    driver
        .ingest(copy_and_parse(&answer, &seq, &sink).unwrap())
        .unwrap();
    assert!(
        driver.session.messages.sponsored_report.flight().is_none(),
        "the picker stays closed"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A pick closes the option picker at once (the UI sends a pick only while
/// a picker is open), so a second click before the answer cannot send the
/// report twice.
#[test]
fn a_picked_report_option_closes_the_picker_until_the_answer() {
    let store = MemorySecretStore::new();
    let (dir, prepared) = prepared_tmp(&store);
    let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
    let recorder = Arc::new(RecordingSender::new());
    let session = Session::new(AccountKey::primary(), sink.clone());
    let mut driver = ConnectDriver::new(session, recorder.clone(), test_credentials(), prepared);
    let seq = AtomicU64::new(0);
    for json in [
        r#"{"@type":"updateAuthorizationState","authorization_state":{"@type":"authorizationStateReady"}}"#,
        r#"{"@type":"updateNewChat","chat":{"id":13,"title":"Demo channel","type":{"@type":"chatTypeSupergroup","supergroup_id":13,"is_channel":true},"unread_count":0}}"#,
    ] {
        driver
            .ingest(copy_and_parse(json, &seq, &sink).unwrap())
            .unwrap();
    }
    let chat = ChatId(13);
    driver.session.open_chat(chat);
    let extra = driver.fetch_sponsored_messages(chat).unwrap().unwrap();
    let response = format!(
        r#"{{"@type":"sponsoredMessages","@extra":"{}","messages_between":0,"messages":[{{"@type":"sponsoredMessage","message_id":9001,"is_recommended":false,"can_be_reported":true,"content":{{"@type":"messageText","text":{{"@type":"formattedText","text":"ad","entities":[]}}}},"sponsor":{{"@type":"advertisementSponsor","url":"https://example.com","photo":{{"@type":"photo","has_stickers":false,"sizes":[]}},"info":""}},"title":"T","button_text":"Go","accent_color_id":0,"background_custom_emoji_id":"0","additional_info":""}}]}}"#,
        extra.0
    );
    driver
        .ingest(copy_and_parse(&response, &seq, &sink).unwrap())
        .unwrap();
    let report = driver
        .report_sponsored_message(chat, 9001, "")
        .unwrap()
        .expect("sent");
    let answer = format!(
        r#"{{"@type":"reportSponsoredResultOptionRequired","@extra":"{}","title":"Why?","options":[{{"@type":"reportOption","id":"c3BhbQ==","text":"Spam"}}]}}"#,
        report.0
    );
    driver
        .ingest(copy_and_parse(&answer, &seq, &sink).unwrap())
        .unwrap();
    assert!(driver.session.messages.sponsored_report.flight().is_some());
    driver
        .report_sponsored_message(chat, 9001, "c3BhbQ==")
        .unwrap()
        .expect("the pick is sent");
    assert!(
        driver.session.messages.sponsored_report.flight().is_none(),
        "the picker is gone while the pick is out"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// An ad whose `viewMessages` fails is asked for again with a later frame
/// (not stuck as counted), and stops after `AD_VIEW_ATTEMPTS` failures; the
/// ok answer counts it for good.
#[test]
fn a_failed_ad_view_is_asked_again_a_bounded_number_of_times() {
    let store = MemorySecretStore::new();
    let (dir, prepared) = prepared_tmp(&store);
    let sink = Arc::new(MemorySink::new());
    let dyn_sink: Arc<dyn DiagnosticSink> = sink.clone();
    let recorder = Arc::new(RecordingSender::new());
    let session = Session::new(AccountKey::primary(), dyn_sink.clone());
    let mut driver = ConnectDriver::new(session, recorder.clone(), test_credentials(), prepared);
    let seq = AtomicU64::new(0);
    for json in [
        r#"{"@type":"updateAuthorizationState","authorization_state":{"@type":"authorizationStateReady"}}"#,
        r#"{"@type":"updateNewChat","chat":{"id":13,"title":"Demo channel","type":{"@type":"chatTypeSupergroup","supergroup_id":13,"is_channel":true},"unread_count":0}}"#,
    ] {
        driver
            .ingest(copy_and_parse(json, &seq, &dyn_sink).unwrap())
            .unwrap();
    }
    let chat = ChatId(13);
    driver.session.open_chat(chat);
    let extra = driver
        .fetch_sponsored_messages(chat)
        .unwrap()
        .expect("fetch sent");
    let response = format!(
        r#"{{"@type":"sponsoredMessages","@extra":"{}","messages_between":0,"messages":[{{"@type":"sponsoredMessage","message_id":9001,"is_recommended":false,"can_be_reported":true,"content":{{"@type":"messageText","text":{{"@type":"formattedText","text":"ad","entities":[]}}}},"sponsor":{{"@type":"advertisementSponsor","url":"https://example.com","photo":{{"@type":"photo","has_stickers":false,"sizes":[]}},"info":""}},"title":"T","button_text":"Go","accent_color_id":0,"background_custom_emoji_id":"0","additional_info":""}}]}}"#,
        extra.0
    );
    driver
        .ingest(copy_and_parse(&response, &seq, &dyn_sink).unwrap())
        .unwrap();
    for round in 0..crate::state::AD_VIEW_ATTEMPTS {
        let request = driver
            .view_sponsored_messages(chat, &[9001])
            .unwrap()
            .unwrap_or_else(|| panic!("round {round} asks"));
        assert!(
            driver
                .view_sponsored_messages(chat, &[9001])
                .unwrap()
                .is_none(),
            "one request at a time"
        );
        let error = format!(
            r#"{{"@type":"error","@extra":"{}","code":429,"message":"Too Many Requests: retry after 1"}}"#,
            request.0
        );
        driver
            .ingest(copy_and_parse(&error, &seq, &dyn_sink).unwrap())
            .unwrap();
    }
    assert!(
        driver
            .view_sponsored_messages(chat, &[9001])
            .unwrap()
            .is_none(),
        "the failures are capped"
    );
    drop(dir);
}

/// The ok answer of a view counts the ad: no later frame asks again.
#[test]
fn an_answered_ad_view_is_counted_for_good() {
    let store = MemorySecretStore::new();
    let (dir, prepared) = prepared_tmp(&store);
    let sink = Arc::new(MemorySink::new());
    let dyn_sink: Arc<dyn DiagnosticSink> = sink.clone();
    let recorder = Arc::new(RecordingSender::new());
    let session = Session::new(AccountKey::primary(), dyn_sink.clone());
    let mut driver = ConnectDriver::new(session, recorder.clone(), test_credentials(), prepared);
    let seq = AtomicU64::new(0);
    for json in [
        r#"{"@type":"updateAuthorizationState","authorization_state":{"@type":"authorizationStateReady"}}"#,
        r#"{"@type":"updateNewChat","chat":{"id":13,"title":"Demo channel","type":{"@type":"chatTypeSupergroup","supergroup_id":13,"is_channel":true},"unread_count":0}}"#,
    ] {
        driver
            .ingest(copy_and_parse(json, &seq, &dyn_sink).unwrap())
            .unwrap();
    }
    let chat = ChatId(13);
    driver.session.open_chat(chat);
    let extra = driver
        .fetch_sponsored_messages(chat)
        .unwrap()
        .expect("fetch sent");
    let response = format!(
        r#"{{"@type":"sponsoredMessages","@extra":"{}","messages_between":0,"messages":[{{"@type":"sponsoredMessage","message_id":9001,"is_recommended":false,"can_be_reported":true,"content":{{"@type":"messageText","text":{{"@type":"formattedText","text":"ad","entities":[]}}}},"sponsor":{{"@type":"advertisementSponsor","url":"https://example.com","photo":{{"@type":"photo","has_stickers":false,"sizes":[]}},"info":""}},"title":"T","button_text":"Go","accent_color_id":0,"background_custom_emoji_id":"0","additional_info":""}}]}}"#,
        extra.0
    );
    driver
        .ingest(copy_and_parse(&response, &seq, &dyn_sink).unwrap())
        .unwrap();
    let request = driver
        .view_sponsored_messages(chat, &[9001])
        .unwrap()
        .expect("asked");
    let ok = format!(r#"{{"@type":"ok","@extra":"{}"}}"#, request.0);
    driver
        .ingest(copy_and_parse(&ok, &seq, &dyn_sink).unwrap())
        .unwrap();
    assert!(
        driver
            .view_sponsored_messages(chat, &[9001])
            .unwrap()
            .is_none()
    );
    drop(dir);
}

/// Ads over a channel's video: asked once in five minutes, told as seen and
/// opened, and a reported one goes away.
#[test]
fn video_ads_are_fetched_viewed_and_reported() {
    use crate::state::{ReportedAd, SponsoredChatReport};
    let store = MemorySecretStore::new();
    let (dir, prepared) = prepared_tmp(&store);
    let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
    let recorder = Arc::new(RecordingSender::new());
    let session = Session::new(AccountKey::primary(), sink.clone());
    let mut driver = ConnectDriver::new(session, recorder.clone(), test_credentials(), prepared);
    let seq = AtomicU64::new(0);
    let ingest = |driver: &mut ConnectDriver<_>, json: &str| {
        driver
            .ingest(copy_and_parse(json, &seq, &sink).unwrap())
            .unwrap();
    };
    for json in [
        r#"{"@type":"updateAuthorizationState","authorization_state":{"@type":"authorizationStateReady"}}"#,
        r#"{"@type":"updateNewChat","chat":{"id":13,"title":"Demo channel","type":{"@type":"chatTypeSupergroup","supergroup_id":13,"is_channel":true},"unread_count":0}}"#,
        r#"{"@type":"updateNewChat","chat":{"id":14,"title":"Demo group","type":{"@type":"chatTypeSupergroup","supergroup_id":14,"is_channel":false},"unread_count":0}}"#,
    ] {
        ingest(&mut driver, json);
    }
    let (chat, message) = (ChatId(13), crate::ids::MessageId(5));
    assert_eq!(driver.video_ads_start(ChatId(14), message).unwrap(), None);
    let extra = driver
        .video_ads_start(chat, message)
        .unwrap()
        .expect("sent");
    assert_eq!(driver.video_ads_start(chat, message).unwrap(), None);
    ingest(
        &mut driver,
        &format!(
            r#"{{"@type":"videoMessageAdvertisements","@extra":"{}","start_delay":2,"between_delay":3,"advertisements":[{{"@type":"videoMessageAdvertisement","unique_id":71,"text":"Fly","min_display_duration":5,"max_display_duration":20,"can_be_reported":true,"sponsor":{{"@type":"advertisementSponsor","url":"https://example.com","photo":null,"info":"Ltd"}},"title":"Air","additional_info":""}}]}}"#,
            extra.as_extra()
        ),
    );
    assert_eq!(driver.video_ads_start(chat, message).unwrap(), None);
    assert!(driver.session.video_ad(chat).is_none());
    driver.session.video_ads_played(chat, 2000);
    let shown = driver.session.video_ad(chat).expect("due").ad.clone();
    assert_eq!((shown.unique_id, shown.title.as_str()), (71, "Air"));

    driver.view_video_ad(71).unwrap();
    driver.click_video_ad(71).unwrap();
    let report = driver
        .report_ad(ReportedAd::Video {
            chat_id: chat,
            unique_id: 71,
        })
        .unwrap();
    for ty in [
        "viewVideoMessageAdvertisement",
        "clickVideoMessageAdvertisement",
        "reportVideoMessageAdvertisement",
    ] {
        let sent: Vec<Value> = recorder
            .snapshot()
            .iter()
            .map(|json| serde_json::from_str::<Value>(json).unwrap())
            .filter(|json| json["@type"] == ty)
            .collect();
        assert_eq!(sent.len(), 1, "{ty}");
        assert_eq!(sent[0]["advertisement_unique_id"], 71);
    }
    ingest(
        &mut driver,
        &format!(
            r#"{{"@type":"reportSponsoredResultOk","@extra":"{}"}}"#,
            report.as_extra()
        ),
    );
    assert!(driver.session.video_ad(chat).is_none());
    assert_eq!(
        driver.session.search.search.sponsored.report,
        SponsoredChatReport::Idle
    );
    let _ = std::fs::remove_dir_all(dir);
}
