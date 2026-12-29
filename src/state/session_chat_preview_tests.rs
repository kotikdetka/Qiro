use super::*;
use crate::diagnostics::{DiagnosticSink, MemorySink};
use crate::state::RequestPurpose;
use crate::telegram::envelope::parse_message;
use std::sync::Arc;

const CHAT: ChatId = ChatId(5);

fn session() -> Session {
    let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
    Session::new(crate::ids::AccountKey::primary(), sink)
}

fn message(id: i64, content: serde_json::Value) -> ParsedMessage {
    parse_message(&serde_json::json!({
        "@type": "message", "id": id, "chat_id": CHAT.0, "date": id, "is_outgoing": false,
        "content": content
    }))
    .unwrap()
}

fn text(id: i64) -> ParsedMessage {
    message(
        id,
        serde_json::json!({"@type": "messageText",
            "text": {"@type": "formattedText", "text": "hi", "entities": []}}),
    )
}

fn ask(session: &mut Session) -> RequestId {
    let request = session.request(RequestPurpose::GetChatPreview, Some(CHAT));
    session
        .chat_list
        .chat_preview_fetch
        .entry(CHAT)
        .or_default()
        .begin_with(request);
    request
}

fn shown(session: &Session) -> Vec<i64> {
    session
        .chat_preview_messages(CHAT)
        .iter()
        .map(|message| message.id.0)
        .collect()
}

#[test]
fn pages_join_at_the_top_until_the_first_message() {
    let mut session = session();
    let first = ask(&mut session);
    assert_eq!(session.chat_preview_older_from(CHAT), None, "one is asked");
    session.apply_chat_preview_page(CHAT, first, vec![text(9), text(8)]);
    assert_eq!(session.chat_preview_older_from(CHAT), Some(MessageId(8)));
    let second = ask(&mut session);
    session.apply_chat_preview_page(CHAT, first, vec![text(1)]);
    assert_eq!(shown(&session), [8, 9], "a late answer is dropped");
    session.apply_chat_preview_page(CHAT, second, vec![text(8), text(7)]);
    assert_eq!(shown(&session), [7, 8, 9]);
    let last = ask(&mut session);
    session.apply_chat_preview_page(CHAT, last, vec![text(7)]);
    assert_eq!(session.chat_preview_older_from(CHAT), None, "it ended");
    assert_eq!(shown(&session), [7, 8, 9]);
}

#[test]
fn the_history_s_own_copy_and_newer_messages_win() {
    let mut session = session();
    let page = ask(&mut session);
    session.apply_chat_preview_page(CHAT, page, vec![text(9), text(8)]);
    let mut live = history_message(text(9), false);
    live.is_outgoing = true;
    let history = session.histories.entry(CHAT.0).or_default();
    history.messages.insert(9, live);
    history
        .messages
        .insert(12, history_message(text(12), false));
    let messages = session.chat_preview_messages(CHAT);
    assert_eq!(shown(&session), [8, 9, 12]);
    assert!(messages[1].is_outgoing, "the history's copy");
}

#[test]
fn a_refused_page_keeps_what_is_shown() {
    let mut session = session();
    let first = ask(&mut session);
    session.apply_chat_preview_page(CHAT, first, vec![text(9), text(8)]);
    let refused = ask(&mut session);
    let fetch = session.chat_list.chat_preview_fetch.get_mut(&CHAT).unwrap();
    fetch.failed(Some(refused), "no".to_string(), false);
    assert_eq!(shown(&session), [8, 9]);
    assert_eq!(
        session.chat_preview_older_from(CHAT),
        Some(MessageId(8)),
        "Retry asks for the same page"
    );
}
