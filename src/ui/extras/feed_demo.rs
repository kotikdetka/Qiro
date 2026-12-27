//! Offline screenshots of «Лента» and its category box.
#![deny(clippy::indexing_slicing)]

use crate::ui::QiroApp;
use crate::ui::showcase_demo::{photo_content, text_content};
use gpui_kit::*;
use qiro::channel_feed::FeedCategory;
use qiro::ids::ChatId;

crate::ui::screenshot_demo::register_demos![
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-extras-feed")
        .setup(|app, _, cx| app.demo_feed(cx)),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-extras-feed-category").setup(
        |app, window, cx| {
            app.demo_feed(cx);
            app.open_feed_edit(Some(0), window, cx);
        }
    ),
];

impl QiroApp {
    /// Four loaded posts for each demo channel, one with a picture and one
    /// with a voice message, and one category.
    fn demo_feed(&mut self, cx: &mut Context<Self>) {
        use qiro::state::RequestPurpose;
        use qiro::telegram::envelope::{EnvelopePayload, MessagesPayload, parse_envelope};
        self.open_feed(cx);
        let sources = self
            .session()
            .map(|session| session.feed_channels())
            .unwrap_or_default();
        let post = |chat: ChatId, id: i64, ago: i32, content: String| {
            let date = super::deleted_page::now() - ago;
            let json = format!(
                r#"{{"@type":"updateNewMessage","message":{{"id":{id},"chat_id":{},"date":{date},"is_outgoing":false,"content":{content}}}}}"#,
                chat.0
            );
            match parse_envelope(&json).ok()?.payload {
                EnvelopePayload::Messages(MessagesPayload::UpdateNewMessage(message)) => {
                    Some(message)
                }
                _ => None,
            }
        };
        if let Some(session) = self.session_mut() {
            for chat in &sources {
                let voice = concat!(
                    r#"{"@type":"messageVoiceNote","voice_note":{"@type":"voiceNote","#,
                    r#""duration":24,"waveform":"MZ0p8YdKzTnGMZ0p8YdKzTnGMZ0p8YdKzTnG","#,
                    r#""mime_type":"audio/ogg","voice":{"@type":"file","id":4011,"#,
                    r#""size":10,"expected_size":10}},"caption":{"@type":"formattedText","#,
                    r#""text":"","entities":[]},"is_listened":false}"#,
                );
                let posts = [
                    post(*chat, 900_004, 300, voice.into()),
                    post(
                        *chat,
                        900_003,
                        600,
                        photo_content(900_100, "p2.jpg", "The ridge this morning."),
                    ),
                    post(
                        *chat,
                        900_002,
                        1_800,
                        text_content("The weekly digest is out: five releases, two talks.", ""),
                    ),
                    post(
                        *chat,
                        900_001,
                        90_000,
                        text_content("We are moving the call to Thursday.", ""),
                    ),
                ];
                let page: Vec<_> = posts.into_iter().flatten().collect();
                // The same page twice: nothing older, the history ended.
                for page in [page.clone(), page] {
                    let request = session.request(RequestPurpose::GetFeedPage, Some(*chat));
                    let source = session.chat_list.feed.entry(*chat).or_default();
                    source.begin_with(request);
                    session.apply_feed_page(*chat, request, page);
                }
            }
        }
        if let Some(view) = self.feed_view_mut() {
            view.prefs.categories = vec![FeedCategory {
                name: "News".into(),
                sources: sources.iter().map(|chat| chat.0).collect(),
            }];
        }
        cx.notify();
    }
}
