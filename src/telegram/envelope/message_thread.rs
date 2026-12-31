use super::*;
use crate::ids::ChatId;
use serde_json::Value;

/// `messageThreadInfo` (TDLib 1.8.67, schema line 3897): the answer to
/// `getMessageThread`. For a channel post `chat_id` is the linked
/// discussion group and `messages` starts with the thread root there.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedMessageThreadInfo {
    pub chat_id: ChatId,
    pub message_thread_id: i64,
    pub reply_info: Option<MessageReplyInfo>,
    pub unread_message_count: i32,
    pub messages: Vec<ParsedMessage>,
    /// `messageThreadInfo.draft_message` (schema 1.8.68, line 4207): the
    /// thread's text draft, present only when the user can write there.
    pub draft: Option<ChatDraft>,
}

impl ParsedMessageThreadInfo {
    /// The message the replies hang on. TDLib names the oldest message of
    /// an album as the thread, but the replies may hang on another of its
    /// messages: only the one with `reply_info` is a thread TDLib can read.
    pub(crate) fn root_id(&self) -> i64 {
        let has_replies = |message: &&ParsedMessage| {
            message
                .interaction_info
                .as_ref()
                .is_some_and(|info| info.reply_info.is_some())
        };
        let mut roots = self.messages.iter().filter(has_replies).map(|m| m.id.0);
        let first = roots.next().unwrap_or(self.message_thread_id);
        if first == self.message_thread_id || roots.any(|id| id == self.message_thread_id) {
            self.message_thread_id
        } else {
            first
        }
    }
}

/// `message.topic_id` as a comment / reply thread (`messageTopicThread`).
pub(crate) fn parse_message_thread_topic(value: Option<&Value>) -> Option<i64> {
    let value = value?;
    match value.get("@type").and_then(Value::as_str) {
        Some("messageTopicThread") => int53(value.get("message_thread_id")).ok(),
        _ => None,
    }
}

pub(crate) fn parse_message_thread_info(
    value: &Value,
) -> Result<ParsedMessageThreadInfo, ParseError> {
    Ok(ParsedMessageThreadInfo {
        chat_id: ChatId(int53(value.get("chat_id"))?),
        message_thread_id: int53(value.get("message_thread_id"))?,
        reply_info: parse_reply_info(value.get("reply_info")),
        unread_message_count: value
            .get("unread_message_count")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .sat_i32(),
        messages: value
            .get("messages")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|message| parse_message(message).ok())
            .collect(),
        draft: parse_chat_draft(value.get("draft_message")),
    })
}
