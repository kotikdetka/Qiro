//! Screenshot demo of the deleted messages page.
#![deny(clippy::indexing_slicing)]

use super::deleted_page::now;
use crate::ui::QiroApp;
use gpui_kit::Context;
use qiro::kept_history::KeptCopy;

crate::ui::screenshot_demo::register_demos![
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-extras-deleted").setup(|app, _, cx| {
        app.demo_deleted_page(cx);
    }),
];

impl QiroApp {
    /// Kept messages of a private chat and a group; nothing touches the
    /// disk.
    fn demo_deleted_page(&mut self, cx: &mut Context<Self>) {
        let kept = |chat_id, message_id, who: &str, chat: &str, text: &str, ago: i32| KeptCopy {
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
        self.show_settings_sub(crate::ui::settings_window::SubPage::ExtrasDeleted, cx);
    }
}
