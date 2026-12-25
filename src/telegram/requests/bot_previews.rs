//! Media previews of a bot: the pictures and clips its profile shows.

use crate::ids::{FileId, RequestId};
use crate::story_composer::StoryMediaKind;
use crate::telegram::requests::input_story_content;
use serde_json::{Value, json};

/// Whose previews and for which language ("" for everyone).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewsOf {
    pub bot_user_id: i64,
    pub language: String,
}

impl PreviewsOf {
    fn request<const N: usize>(
        &self,
        kind: &str,
        extra: RequestId,
        fields: [(&str, Value); N],
    ) -> String {
        let mut json = json!({
            "@type": kind,
            "@extra": extra.as_extra(),
            "bot_user_id": self.bot_user_id,
            "language_code": self.language,
        });
        if let Some(object) = json.as_object_mut() {
            object.extend(fields.map(|(name, value)| (name.to_string(), value)));
        }
        json.to_string()
    }

    fn with_files(&self, kind: &str, extra: RequestId, files: &[FileId]) -> String {
        let ids = files.iter().map(|file| file.0).collect();
        self.request(kind, extra, [("file_ids", ids)])
    }
}

/// `getBotMediaPreviews bot_user_id:int53 = BotMediaPreviews;`
pub fn get_bot_media_previews(extra: RequestId, bot_user_id: i64) -> String {
    json!({
        "@type": "getBotMediaPreviews",
        "@extra": extra.as_extra(),
        "bot_user_id": bot_user_id,
    })
    .to_string()
}

/// `getBotMediaPreviewInfo bot_user_id language_code = BotMediaPreviewInfo;`
/// (owned bots only)
pub fn get_bot_media_preview_info(extra: RequestId, of: &PreviewsOf) -> String {
    of.request("getBotMediaPreviewInfo", extra, [])
}

/// `addBotMediaPreview bot_user_id language_code content = BotMediaPreview;`
pub fn add_bot_media_preview(
    extra: RequestId,
    of: &PreviewsOf,
    kind: StoryMediaKind,
    path: &str,
) -> String {
    let content = input_story_content(kind, path);
    of.request("addBotMediaPreview", extra, [("content", content)])
}

/// `editBotMediaPreview bot_user_id language_code file_id content = BotMediaPreview;`
pub fn edit_bot_media_preview(
    extra: RequestId,
    of: &PreviewsOf,
    file_id: FileId,
    kind: StoryMediaKind,
    path: &str,
) -> String {
    let content = input_story_content(kind, path);
    of.request(
        "editBotMediaPreview",
        extra,
        [("file_id", json!(file_id.0)), ("content", content)],
    )
}

/// `reorderBotMediaPreviews bot_user_id language_code file_ids:vector<int32> = Ok;`
pub fn reorder_bot_media_previews(extra: RequestId, of: &PreviewsOf, files: &[FileId]) -> String {
    of.with_files("reorderBotMediaPreviews", extra, files)
}

/// `deleteBotMediaPreviews bot_user_id language_code file_ids:vector<int32> = Ok;`
pub fn delete_bot_media_previews(extra: RequestId, of: &PreviewsOf, files: &[FileId]) -> String {
    of.with_files("deleteBotMediaPreviews", extra, files)
}
