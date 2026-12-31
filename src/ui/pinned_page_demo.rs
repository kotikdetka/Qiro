//! `ready-pinned-page` and `ready-pinned-page-reader`: a chat with several
//! pinned messages; the pinned bar's list button opens their page. The
//! reader may not pin, so the page's button hides the bar instead. And
//! `ready-new-login`: the unreviewed login's card over the chat list.
#![deny(clippy::indexing_slicing)]

use super::demo::seed_ready_chats_session;
use super::screenshot_demo::{DemoSpec, register_demos};
use qiro::diagnostics::{DiagnosticSink, MemorySink};
use qiro::ids::ChatId;
use qiro::state::{Session, UnconfirmedAlert, UnconfirmedEntry};
use qiro::telegram::client::copy_and_parse;
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

register_demos![
    DemoSpec::ready(
        "ready-pinned-page",
        seed_admin,
        "screenshot demo — several pinned messages in a chat that may pin (injected, no live Telegram)"
    ),
    DemoSpec::ready(
        "ready-pinned-page-reader",
        seed_reader,
        "screenshot demo — several pinned messages in a channel the reader may not pin in (injected, no live Telegram)"
    ),
    DemoSpec::ready(
        "ready-new-login",
        seed_new_login,
        "screenshot demo — a new login waits for review (injected, no live Telegram)"
    ),
];

/// Pinned, oldest first.
#[cfg(test)]
#[cfg(feature = "demo-capture")]
pub(super) const PINNED: [i64; 4] = [201, 203, 206, 210];

fn seed_admin(sink: Arc<MemorySink>) -> Session {
    seed_pins(sink, 11)
}

fn seed_reader(sink: Arc<MemorySink>) -> Session {
    seed_pins(sink, 13)
}

fn seed_pins(sink: Arc<MemorySink>, chat: i64) -> Session {
    let dyn_sink: Arc<dyn DiagnosticSink> = sink.clone();
    let mut session = seed_ready_chats_session(sink);
    let seq = AtomicU64::new(session.last_seq);
    let messages = [
        (
            201,
            false,
            true,
            "Meeting notes live in the shared folder. Please read them before Monday.",
        ),
        (202, false, false, "Thanks, will do."),
        (
            203,
            true,
            true,
            "Release checklist:\n1. Tests\n2. Notes\n3. Tag",
        ),
        (204, false, false, "Looks good to me."),
        (205, true, false, "Then we go on Friday."),
        (206, false, true, "Office hours: 10:00 to 18:00"),
        (207, true, false, "Noted."),
        (208, false, false, "See you there."),
        (209, true, false, "One more thing below."),
        (
            210,
            false,
            true,
            "The new address is 12 Example Street, second floor.",
        ),
        (211, true, false, "Got it."),
    ];
    let mut updates = Vec::new();
    for (id, outgoing, pinned, text) in messages {
        updates.push(json!({"@type": "updateNewMessage", "message": {
            "id": id, "chat_id": chat, "is_outgoing": outgoing && chat == 11,
            "date": 1_790_632_000 + (id - 200) * 600,
            "content": {"@type": "messageText", "text": {
                "@type": "formattedText", "text": text, "entities": []}}}}));
        if pinned {
            updates.push(json!({"@type": "updateMessageIsPinned",
                "chat_id": chat, "message_id": id, "is_pinned": true}));
        }
    }
    for update in updates {
        if let Some(owned) = copy_and_parse(&update.to_string(), &seq, &dyn_sink) {
            session.apply(owned);
        }
    }
    session.open_chat(ChatId(chat));
    session
}

fn seed_new_login(sink: Arc<MemorySink>) -> Session {
    let mut session = seed_ready_chats_session(sink);
    session.settings.notices.unconfirmed = Some(UnconfirmedAlert {
        first: None,
        count: 1,
        entries: vec![UnconfirmedEntry {
            id: 1,
            bot: false,
            device: "Example Desktop".into(),
            location: "Springfield".into(),
        }],
    });
    session
}
