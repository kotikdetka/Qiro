//! Small edits TDLib answers with an update.

use crate::ids::{ChatId, MessageId, RequestId};
use crate::paid_reaction::PaidSender;
use serde_json::json;

/// `readAllForumTopicPollVotes chat_id:int53 forum_topic_id:int32 = Ok;`
pub fn read_all_forum_topic_poll_votes(
    extra: RequestId,
    chat_id: ChatId,
    forum_topic_id: i32,
) -> String {
    json!({
        "@type": "readAllForumTopicPollVotes",
        "@extra": extra.as_extra(),
        "chat_id": chat_id.0,
        "forum_topic_id": forum_topic_id,
    })
    .to_string()
}

/// `readAllDirectMessagesChatTopicReactions chat_id:int53 topic_id:int53 = Ok;`
pub fn read_all_direct_topic_reactions(extra: RequestId, chat_id: ChatId, topic_id: i64) -> String {
    json!({
        "@type": "readAllDirectMessagesChatTopicReactions",
        "@extra": extra.as_extra(),
        "chat_id": chat_id.0,
        "topic_id": topic_id,
    })
    .to_string()
}

/// `unpinAllDirectMessagesChatTopicMessages chat_id:int53 topic_id:int53 = Ok;`
pub fn unpin_all_direct_topic_messages(extra: RequestId, chat_id: ChatId, topic_id: i64) -> String {
    json!({
        "@type": "unpinAllDirectMessagesChatTopicMessages",
        "@extra": extra.as_extra(),
        "chat_id": chat_id.0,
        "topic_id": topic_id,
    })
    .to_string()
}

/// `setPinnedSavedMessagesTopics saved_messages_topic_ids:vector<int53> = Ok;`
pub fn set_pinned_saved_messages_topics(extra: RequestId, topic_ids: &[i64]) -> String {
    json!({
        "@type": "setPinnedSavedMessagesTopics",
        "@extra": extra.as_extra(),
        "saved_messages_topic_ids": topic_ids,
    })
    .to_string()
}

/// `setPaidMessageReactionType chat_id message_id type:PaidReactionType = Ok;`
pub fn set_paid_message_reaction_type(
    extra: RequestId,
    chat_id: ChatId,
    message_id: MessageId,
    sender: PaidSender,
) -> String {
    json!({
        "@type": "setPaidMessageReactionType",
        "@extra": extra.as_extra(),
        "chat_id": chat_id.0,
        "message_id": message_id.0,
        "type": sender.to_tdlib_json(),
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peer_edit_shapes() {
        let parse = |json: String| serde_json::from_str::<serde_json::Value>(&json).unwrap();
        let v = parse(read_all_forum_topic_poll_votes(RequestId(1), ChatId(5), 6));
        assert_eq!(v["@type"], "readAllForumTopicPollVotes");
        assert_eq!(v["forum_topic_id"], 6);
        let v = parse(read_all_direct_topic_reactions(RequestId(1), ChatId(5), 6));
        assert_eq!(v["@type"], "readAllDirectMessagesChatTopicReactions");
        assert_eq!(v["topic_id"], 6);
        let v = parse(unpin_all_direct_topic_messages(RequestId(1), ChatId(5), 6));
        assert_eq!(v["@type"], "unpinAllDirectMessagesChatTopicMessages");
        assert_eq!(v["topic_id"], 6);
        let v = parse(set_pinned_saved_messages_topics(RequestId(1), &[7, 6]));
        assert_eq!(v["@type"], "setPinnedSavedMessagesTopics");
        assert_eq!(v["saved_messages_topic_ids"], json!([7, 6]));
        let v = parse(set_paid_message_reaction_type(
            RequestId(1),
            ChatId(5),
            MessageId(9),
            PaidSender::Anonymous,
        ));
        assert_eq!(v["@type"], "setPaidMessageReactionType");
        assert_eq!(v["type"]["@type"], "paidReactionTypeAnonymous");
    }
}
