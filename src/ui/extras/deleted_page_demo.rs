//! Screenshot demos of the deleted messages page and the kept versions.
#![deny(clippy::indexing_slicing)]

use super::deleted_page::now;
use super::what_changed::WhatChangedBox;
use crate::ui::QiroApp;
use gpui_kit::Context;
use qiro::kept_history::KeptCopy;

crate::ui::screenshot_demo::register_demos![
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-extras-deleted").setup(|app, _, cx| {
        app.demo_deleted_page(cx);
    }),
    // The chat menu's box of one chat, over the chats.
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-kept-history").setup(
        |app, window, cx| {
            app.demo_deleted_page(cx);
            app.close_settings();
            app.open_kept_box(qiro::ids::ChatId(11), window, cx);
        }
    ),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-what-changed").setup(|app, _, cx| {
        app.demo_what_changed(cx);
    }),
];

impl QiroApp {
    /// Kept messages of a private chat and a group; nothing touches the
    /// disk.
    fn demo_deleted_page(&mut self, cx: &mut Context<Self>) {
        let kept = |chat_id, message_id, who: &str, chat: &str, text: &str, ago: i32| KeptCopy {
            account: 0,
            chat_id,
            message_id,
            sender: None,
            sender_name: who.into(),
            chat_title: chat.into(),
            date: now() - ago - 600,
            text: text.into(),
            at: now() - ago,
        };
        qiro::kept_history::set_persistence(false);
        qiro::kept_history::clear(now());
        qiro::kept_history::keep_deleted(vec![
            kept(13, 3, "Maya Stone", "Maya Stone", "ok", 200_000),
            kept(
                12,
                2,
                "Leo",
                "Design team",
                "The export is ready, I have put both versions into the shared folder. Please check the second one first: the header is new and the numbers in the table changed since Friday.",
                7_200,
            ),
            kept(11, 1, "Alice", "Alice", "Call me when you are free", 120),
        ]);
        for (id, text) in [(4, "Room 4, Friday at noon"), (5, "Bring the report")] {
            qiro::kept_history::keep_edit(kept(11, id, "Alice", "Alice", text, 300 * id as i32));
        }
        self.show_settings_sub(crate::ui::settings_window::SubPage::ExtrasDeleted, cx);
    }

    /// Three versions of a message; nothing touches the disk.
    fn demo_what_changed(&mut self, cx: &mut Context<Self>) {
        let now = now();
        let kept = |text: &str, ago: i32| KeptCopy {
            chat_id: 11,
            message_id: 1,
            sender_name: "Maya Stone".into(),
            date: now - 9_000,
            text: text.into(),
            at: now - ago,
            ..KeptCopy::default()
        };
        self.message_ui.what_changed = Some(WhatChangedBox::new(
            vec![
                kept("АА", 7_200),
                kept("Meeting on Friday\nRoom 4\nBring the printed report", 3_600),
                kept(
                    "Meeting on Friday\nRoom 7\nBring the printed report",
                    120,
                ),
            ],
            "Meeting on Monday, because half of the team is still travelling on Friday\nRoom 7\n\nBring the printed report".into(),
        ));
        cx.notify();
    }
}
