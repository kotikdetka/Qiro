//! Connect-driver tests: the media previews of an own bot (recorded JSON,
//! nothing live).
use super::super::*;
use super::*;
use crate::diagnostics::{DiagnosticSink, MemorySink};
use crate::ids::FileId;
use crate::platform::MemorySecretStore;
use crate::state::PreviewsStage;
use crate::telegram::client::copy_and_parse;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

type Recorder = Arc<RecordingSender>;

struct Fixture {
    driver: ConnectDriver<Recorder>,
    recorder: Recorder,
    sink: Arc<dyn DiagnosticSink>,
    seq: AtomicU64,
}

impl Fixture {
    fn new() -> Self {
        let (_dir, prepared) = prepared_tmp(&MemorySecretStore::new());
        let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
        let recorder = Arc::new(RecordingSender::new());
        let seq = AtomicU64::new(0);
        let driver = ready_driver(&recorder, prepared, &sink, &seq);
        let mut f = Self {
            driver,
            recorder,
            sink,
            seq,
        };
        f.feed(
            json!({"@type": "updateUser", "user": {"@type": "user", "id": 502,
            "first_name": "Bot", "type": {"@type": "userTypeBot", "can_be_edited": true,
            "has_main_web_app": true}}}),
        );
        f
    }

    fn feed(&mut self, json: Value) {
        self.driver
            .ingest(copy_and_parse(&json.to_string(), &self.seq, &self.sink).unwrap())
            .unwrap();
    }

    fn answer(&mut self, request: &str, mut body: Value) {
        body["@extra"] = sent_request(&self.recorder, request)["@extra"].clone();
        self.feed(body);
    }

    fn files(&self) -> Vec<FileId> {
        self.driver
            .session
            .bots
            .previews
            .open
            .as_ref()
            .unwrap()
            .files()
    }
}

fn photo(id: i32) -> Value {
    json!({"@type": "botMediaPreview", "date": 1, "content": {"@type": "storyContentPhoto",
        "photo": {"@type": "photo", "sizes": [{"@type": "photoSize", "type": "x", "width": 720,
        "height": 1280, "photo": {"@type": "file", "id": id, "size": 1,
        "local": {"@type": "localFile"}, "remote": {"@type": "remoteFile"}}}]}}})
}

#[test]
fn previews_are_published_ordered_and_deleted() {
    let mut f = Fixture::new();
    f.driver.open_bot_previews(502).unwrap();
    // Asked once.
    f.driver.open_bot_previews(502).unwrap();
    let ask = sent_request(&f.recorder, "getBotMediaPreviewInfo");
    assert_eq!(ask["bot_user_id"], 502);
    assert_eq!(ask["language_code"], "");
    assert!(f.driver.delete_bot_previews(&[FileId(1)]).is_err());
    f.answer(
        "getBotMediaPreviewInfo",
        json!({"@type": "botMediaPreviewInfo", "previews": [photo(1), photo(2)],
            "language_codes": ["ru"]}),
    );
    assert_eq!(f.files(), [FileId(1), FileId(2)]);

    assert!(f.driver.publish_bot_preview("C:/a.txt", None).is_err());
    f.driver.publish_bot_preview("C:/a.jpg", None).unwrap();
    assert!(
        f.driver.publish_bot_preview("C:/b.jpg", None).is_err(),
        "one at a time"
    );
    f.answer("addBotMediaPreview", photo(3));
    assert_eq!(f.files(), [FileId(3), FileId(1), FileId(2)]);

    let open = f.driver.session.bots.previews.open.as_mut().unwrap();
    open.mode = crate::state::PreviewsMode::Reordering;
    open.set_order(&[FileId(2), FileId(3), FileId(1)]);
    f.driver.save_bot_previews_order().unwrap();
    let order = sent_request(&f.recorder, "reorderBotMediaPreviews");
    assert_eq!(order["file_ids"], json!([2, 3, 1]));
    f.answer("reorderBotMediaPreviews", json!({"@type": "ok"}));

    f.driver.session.bots.previews.open.as_mut().unwrap().mode = crate::state::PreviewsMode::Opens;
    f.driver.delete_bot_previews(&[FileId(2)]).unwrap();
    let gone = sent_request(&f.recorder, "deleteBotMediaPreviews");
    assert_eq!(gone["file_ids"], json!([2]));
}

#[test]
fn a_refused_list_waits_for_retry() {
    let mut f = Fixture::new();
    f.driver.open_bot_previews(502).unwrap();
    f.answer(
        "getBotMediaPreviewInfo",
        json!({"@type": "error", "code": 400, "message": "X"}),
    );
    let stage = |f: &Fixture| {
        f.driver
            .session
            .bots
            .previews
            .open
            .as_ref()
            .unwrap()
            .stage
            .clone()
    };
    assert_eq!(stage(&f), PreviewsStage::Failed);
    f.driver.reload_bot_previews().unwrap();
    assert!(matches!(stage(&f), PreviewsStage::Loading { .. }));
}
