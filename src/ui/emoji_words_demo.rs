//! Composer suggestion demos: a draft with lit words, and an emoji with its
//! sticker row. The keyword and sticker answers are put in the session by hand.

use super::QiroApp;
use crate::ui::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::{Context, Window};
use qiro::ids::{FileId, RequestId};
use qiro::telegram::envelope::{
    LocalFileState, OutlineStep, ParsedFile, StickerFormat, StickerItem, StickerOutline,
};
use qiro::telegram::envelope_emoji::EmojiKeyword;

const PUMPKIN: &str = "\u{1f383}";

fn draft(app: &mut QiroApp, text: &str, window: &mut Window, cx: &mut Context<QiroApp>) {
    app.composer.update(cx, |input, cx| {
        input.set_value(text, window, cx);
        input.focus(window, cx);
    });
}

fn answer_keywords(app: &mut QiroApp) {
    let Some(session) = app.demo_session.as_mut() else {
        return;
    };
    let lookups = &mut session.stickers.emoji.keyword_lookups;
    for (word, emoji) in [
        ("pizza", ["🍕", "🧀", "😋"]),
        ("cake", ["🍰", "🎂", "🧁"]),
        ("party", ["🎉", "🥳", "🎊"]),
    ] {
        let id = RequestId(800_000 + lookups.generation);
        lookups.sent(id, word.to_string());
        lookups.answered(
            id,
            emoji
                .iter()
                .map(|e| EmojiKeyword {
                    emoji: e.to_string(),
                    keyword: word.to_string(),
                })
                .collect(),
        );
    }
}

/// A round head with a stalk, in curves and lines.
fn pumpkin_outline() -> StickerOutline {
    let curve = |from, to, end| OutlineStep::Curve { from, to, end };
    StickerOutline {
        paths: vec![vec![
            OutlineStep::Line((230, 110)),
            OutlineStep::Line((240, 40)),
            OutlineStep::Line((290, 40)),
            OutlineStep::Line((285, 110)),
            curve((520, 80), (520, 470), (256, 470)),
            curve((-8, 470), (-8, 80), (230, 110)),
        ]],
    }
}

fn sticker(id: i64) -> StickerItem {
    StickerItem {
        custom_emoji_id: None,
        id,
        set_id: 1,
        emoji: PUMPKIN.into(),
        width: 512,
        height: 512,
        format: StickerFormat::Webp,
        file_id: FileId(0),
        thumb_file_id: None,
        thumb_width: 0,
        thumb_height: 0,
        needs_repainting: false,
        premium: None,
    }
}

register_demos![
    DemoSpec::chat_list("ready-emoji-word-bar").setup(|app, window, cx| {
        app.chat_prefs.highlight_emoji_words = true;
        answer_keywords(app);
        draft(
            app,
            "we got pizza and cake for the party tonight with all of our friends \
             and then we keep on writing so the draft wraps onto a second line \
             with cake again near the end of it ",
            window,
            cx,
        );
    }),
    DemoSpec::chat_list("ready-sticker-suggest").setup(|app, window, cx| {
        if let Some(session) = app.demo_session.as_mut() {
            let stickers = &mut session.stickers.stickers;
            stickers.suggest_for = qiro::state::SuggestFor::Asked {
                emoji: PUMPKIN.into(),
                request: qiro::ids::RequestId(0),
            };
            stickers.suggestions = (1..=6).map(sticker).collect();
            // Two with a picture, two on their silhouette, two with neither.
            for item in &mut stickers.suggestions {
                item.file_id = FileId(9_000 + item.id as i32);
            }
            let path = crate::ui::demo::demo_media_allowlist()
                .join("demo-thumb.png")
                .to_string_lossy()
                .into_owned();
            for id in [9_001, 9_002] {
                session.media.files.insert(ParsedFile {
                    id: FileId(id),
                    size: 1,
                    expected_size: 1,
                    remote_unique_id: String::new(),
                    local: LocalFileState::from_parts(path.clone(), false, false, true, 1),
                });
            }
            for id in [9_003, 9_004] {
                session.stickers.outlines.set(FileId(id), pumpkin_outline());
            }
        }
        draft(app, PUMPKIN, window, cx);
    }),
];
