use super::*;
use serde_json::json;

const ME: ChatId = ChatId(777);

fn stage(uploads: &StoryUploads, id: UploadId) -> Option<UploadStage> {
    uploads.get(id).map(|upload| upload.stage.clone())
}

#[test]
fn a_post_uploads_and_finishes_as_its_own_story() {
    let mut uploads = StoryUploads::default();
    let id = uploads.begin(
        ME,
        json!({"@type": "postStory", "@extra": "5"}),
        RequestId(5),
    );
    assert_eq!(
        uploads.get(id).map(|upload| upload.post.clone()),
        Some(json!({"@type": "postStory"})),
        "a resend gets its own @extra"
    );
    assert!(uploads.posting());
    assert!(!uploads.get(id).is_some_and(StoryUpload::can_stop));

    uploads.set_draft(RequestId(4), 9);
    uploads.set_draft(RequestId(5), 8);
    assert_eq!(uploads.get(id).and_then(|upload| upload.draft), Some(8));

    uploads.made(RequestId(5), -3);
    assert_eq!(
        stage(&uploads, id),
        Some(UploadStage::Uploading {
            request: RequestId(5),
            story_id: -3
        })
    );
    assert!(uploads.get(id).is_some_and(StoryUpload::can_stop));

    // Another poster's story with the same temporary id moves nothing.
    uploads.succeeded(ChatId(1), -3, 40);
    assert!(uploads.posting());

    uploads.succeeded(ME, -3, 40);
    assert_eq!(
        stage(&uploads, id),
        Some(UploadStage::Posted { story_id: 40 })
    );
    assert!(!uploads.posting());
    uploads.remove(id);
    assert!(uploads.list().is_empty());
}

#[test]
fn only_the_answer_that_was_asked_moves_a_post() {
    let mut uploads = StoryUploads::default();
    let first = uploads.begin(ME, json!({}), RequestId(1));
    let second = uploads.begin(ME, json!({}), RequestId(2));
    uploads.refused(RequestId(2), "limit".into());
    assert!(matches!(
        stage(&uploads, first),
        Some(UploadStage::Sending { .. })
    ));
    assert_eq!(
        stage(&uploads, second),
        Some(UploadStage::Failed {
            message: "limit".into()
        })
    );
    // The avatar shows the newest post; the active one is the first.
    assert_eq!(uploads.latest_for(ME).map(|upload| upload.id), Some(second));
    assert_eq!(uploads.active_for(ME).map(|upload| upload.id), Some(first));

    // Try Again sends it once more.
    uploads.resent(second, RequestId(9));
    uploads.made(RequestId(9), -1);
    assert_eq!(
        stage(&uploads, second),
        Some(UploadStage::Uploading {
            request: RequestId(9),
            story_id: -1
        })
    );
}

#[test]
fn a_stopped_upload_goes_and_a_refused_stop_keeps_it() {
    let mut uploads = StoryUploads::default();
    let id = uploads.begin(ME, json!({}), RequestId(1));
    uploads.made(RequestId(1), -1);
    uploads.stopping(id, RequestId(2));
    assert!(matches!(
        stage(&uploads, id),
        Some(UploadStage::Stopping { .. })
    ));
    assert!(!uploads.get(id).is_some_and(StoryUpload::can_stop));

    // The upload finished first: deleteStory fails and it goes on.
    uploads.stop_answered(RequestId(2), false);
    assert_eq!(
        stage(&uploads, id),
        Some(UploadStage::Uploading {
            request: RequestId(1),
            story_id: -1
        })
    );

    uploads.stopping(id, RequestId(3));
    // An unrelated deleteStory answer does nothing.
    uploads.stop_answered(RequestId(99), true);
    assert!(uploads.get(id).is_some());
    uploads.stop_answered(RequestId(3), true);
    assert!(uploads.get(id).is_none());
}

#[test]
fn a_post_failure_while_stopping_is_the_stop() {
    let mut uploads = StoryUploads::default();
    let id = uploads.begin(ME, json!({}), RequestId(1));
    uploads.made(RequestId(1), -1);
    uploads.stopping(id, RequestId(2));
    uploads.post_failed(ME, -1, "Canceled".into());
    assert!(uploads.get(id).is_none());

    let id = uploads.begin(ME, json!({}), RequestId(4));
    uploads.made(RequestId(4), -2);
    uploads.post_failed(ME, -2, "too big".into());
    assert_eq!(
        stage(&uploads, id),
        Some(UploadStage::Failed {
            message: "too big".into()
        })
    );
}

#[test]
fn a_deleted_upload_is_gone_and_a_lost_one_fails() {
    let mut uploads = StoryUploads::default();
    let id = uploads.begin(ME, json!({}), RequestId(1));
    uploads.made(RequestId(1), -1);
    uploads.deleted(ME, -1);
    assert!(uploads.get(id).is_none());

    let id = uploads.begin(ME, json!({}), RequestId(2));
    uploads.lost(id, "lost".into());
    assert_eq!(
        stage(&uploads, id),
        Some(UploadStage::Failed {
            message: "lost".into()
        })
    );

    let id = uploads.begin(ME, json!({}), RequestId(3));
    uploads.made(RequestId(3), -3);
    uploads.stopping(id, RequestId(4));
    uploads.lost(id, "lost".into());
    assert_eq!(
        stage(&uploads, id),
        Some(UploadStage::Uploading {
            request: RequestId(3),
            story_id: -3
        }),
        "a lost stop leaves the upload going"
    );
}
