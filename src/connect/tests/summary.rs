//! Connect-driver tests: AI summaries of posts (`summarizeMessage`) against
//! recorded TDLib JSON.
use super::super::*;
use super::*;
use crate::diagnostics::DiagnosticSink;
use crate::diagnostics::MemorySink;
use crate::ids::RequestId;
use crate::ids::{AccountKey, ChatId, MessageId};
use crate::platform::MemorySecretStore;
use crate::state::{MessageSummary, Session, SummaryPress};
use crate::telegram::client::copy_and_parse;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

type Driver = ConnectDriver<Arc<RecordingSender>>;

struct Harness {
    dir: std::path::PathBuf,
    driver: Driver,
    recorder: Arc<RecordingSender>,
    sink: Arc<dyn DiagnosticSink>,
    seq: AtomicU64,
}

impl Harness {
    fn new() -> Self {
        let store = MemorySecretStore::new();
        let (dir, prepared) = prepared_tmp(&store);
        let sink = Arc::new(MemorySink::new());
        let dyn_sink: Arc<dyn DiagnosticSink> = sink.clone();
        let recorder = Arc::new(RecordingSender::new());
        let session = Session::new(AccountKey::primary(), dyn_sink.clone());
        let mut driver =
            ConnectDriver::new(session, recorder.clone(), test_credentials(), prepared);
        let seq = AtomicU64::new(0);
        seed_ready_alice(&mut driver, &seq, &dyn_sink);
        Self {
            dir,
            driver,
            recorder,
            sink: dyn_sink,
            seq,
        }
    }

    fn ingest(&mut self, json: &str) {
        let owned = copy_and_parse(json, &self.seq, &self.sink).expect("parse");
        self.driver.ingest(owned).expect("ingest");
    }

    fn press(&mut self) -> SummaryPress {
        self.driver
            .press_message_summary(CHAT, POST)
            .expect("summary press")
    }

    fn summary(&self) -> Option<&MessageSummary> {
        self.driver.session.message_summary(CHAT, POST)
    }

    fn answer(&mut self, request: RequestId, text: &str) {
        self.ingest(&format!(
            r#"{{"@type":"formattedText","text":"{text}","entities":[],"@extra":"{}"}}"#,
            request.as_extra()
        ));
    }

    fn refuse(&mut self, request: RequestId, message: &str) {
        self.ingest(&format!(
            r#"{{"@type":"error","code":400,"message":"{message}","@extra":"{}"}}"#,
            request.as_extra()
        ));
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const CHAT: ChatId = ChatId(-1007);
const POST: MessageId = MessageId(42 << 20);

fn asked(press: SummaryPress) -> RequestId {
    match press {
        SummaryPress::Asked(request) => request,
        other => panic!("expected a request, got {other:?}"),
    }
}

#[test]
fn the_first_press_asks_and_the_answer_shows_the_summary() {
    let mut h = Harness::new();
    let request = asked(h.press());
    let sent = sent_request(&h.recorder, "summarizeMessage");
    assert_eq!(sent["chat_id"], CHAT.0);
    assert_eq!(sent["message_id"], POST.0);
    assert_eq!(sent["translate_to_language_code"], "");
    assert_eq!(sent["tone"], "");
    assert!(matches!(h.summary(), Some(MessageSummary::Asking { .. })));

    // A second press while it is out sends nothing.
    let before = h.recorder.snapshot().len();
    assert_eq!(h.press(), SummaryPress::StillAsking);
    assert_eq!(h.recorder.snapshot().len(), before);

    h.answer(request, "Three points in short.");
    let shown = h.driver.session.shown_summary(CHAT, POST).expect("shown");
    assert_eq!(shown.text, "Three points in short.");
}

#[test]
fn later_presses_flip_between_the_summary_and_the_original() {
    let mut h = Harness::new();
    let request = asked(h.press());
    h.answer(request, "Short.");
    let before = h.recorder.snapshot().len();
    assert_eq!(h.press(), SummaryPress::Flipped);
    assert!(matches!(h.summary(), Some(MessageSummary::Hidden(_))));
    assert!(h.driver.session.shown_summary(CHAT, POST).is_none());
    assert_eq!(h.press(), SummaryPress::Flipped);
    assert!(h.driver.session.shown_summary(CHAT, POST).is_some());
    assert_eq!(h.recorder.snapshot().len(), before, "flips ask nothing");
}

#[test]
fn a_failure_asks_again_and_the_premium_limit_opens_premium() {
    let mut h = Harness::new();
    let request = asked(h.press());
    h.refuse(request, "MESSAGE_ID_INVALID");
    assert_eq!(h.summary(), Some(&MessageSummary::Failed));

    let again = asked(h.press());
    assert_ne!(again, request);
    h.refuse(again, "SUMMARY_FLOOD_PREMIUM");
    assert_eq!(h.summary(), Some(&MessageSummary::PremiumRequired));
    assert_eq!(h.press(), SummaryPress::NeedsPremium);
}

#[test]
fn an_answer_to_a_replaced_request_lands_nowhere() {
    let mut h = Harness::new();
    let first = asked(h.press());
    // The post was edited: the summary of the old text goes.
    h.driver.session.forget_message_summary(CHAT, POST);
    let second = asked(h.press());
    h.answer(first, "Old text.");
    assert!(matches!(
        h.summary(),
        Some(MessageSummary::Asking { request, .. }) if *request == second
    ));
    h.answer(second, "New text.");
    assert_eq!(
        h.driver
            .session
            .shown_summary(CHAT, POST)
            .map(|s| s.text.as_str()),
        Some("New text.")
    );
}

#[test]
fn a_translated_chat_asks_in_its_language_and_follows_a_change() {
    let mut h = Harness::new();
    h.driver.session.set_chat_translated_to(CHAT, Some("de"));
    let request = asked(h.press());
    let sent = sent_request(&h.recorder, "summarizeMessage");
    assert_eq!(sent["translate_to_language_code"], "de");
    h.answer(request, "Kurz.");

    // Same language: nothing to ask.
    let before = h.recorder.snapshot().len();
    h.driver.follow_summary_language(CHAT);
    assert_eq!(h.recorder.snapshot().len(), before);

    h.driver.session.set_chat_translated_to(CHAT, Some("fr"));
    h.driver.follow_summary_language(CHAT);
    let sent = sent_request(&h.recorder, "summarizeMessage");
    assert_eq!(sent["translate_to_language_code"], "fr");
    assert!(matches!(h.summary(), Some(MessageSummary::Asking { .. })));
}

#[test]
fn a_summary_whose_request_is_gone_fails() {
    let mut h = Harness::new();
    let request = asked(h.press());
    h.driver.session.requests.take(request);
    h.driver.session.fail_orphaned_summaries();
    assert_eq!(h.summary(), Some(&MessageSummary::Failed));
}
