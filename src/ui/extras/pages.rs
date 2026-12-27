//! Qiro's own screens opened from Settings → Qiro: «Плагины» (the
//! list, empty: Qiro does not run Qiro's Python plugins), «Музыка» (the
//! audio from all chats, through the global search's Music tab) and «Лента»
//! (`feed`).
#![deny(clippy::indexing_slicing)]

use super::super::QiroApp;
use super::super::settings_window::rows::card_note;
use super::feed::{FEED_WIDTH, FeedView};
use crate::ui::chrome::empty_state::empty_state;
use crate::ui::shell::{DialogKind, QiroShell};
use gpui_kit::assets::IconName;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use std::cell::Cell;
use std::rc::Rc;

/// Which Qiro screen is open over the window.
pub(in crate::ui) enum ExtrasPage {
    Plugins,
    Feed(FeedView),
}

impl QiroApp {
    pub(in crate::ui) fn open_extras_page(&mut self, page: ExtrasPage, cx: &mut Context<Self>) {
        self.message_ui.extras_page = Some(page);
        cx.notify();
    }

    pub(super) fn close_extras_page(&mut self, cx: &mut Context<Self>) {
        self.message_ui.extras_page = None;
        cx.notify();
    }

    /// «Музыка»: the full-screen player on its home page (`ui/music`).
    pub(in crate::ui) fn open_extras_music(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_music_home(window, cx);
    }

    pub(super) fn extras_plugins_body(cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .items_center()
            .child(empty_state(
                "extras-plugins-empty",
                IconName::LayoutDashboard,
                tr(keys::Q_EXTRAS_PLUGINS_EMPTY),
                cx,
            ))
            .child(
                card_note(tr(keys::Q_EXTRAS_PLUGINS_NOTE), cx)
                    .max_w(px(320.))
                    .pb(px(48.))
                    .text_center(),
            )
            .into_any_element()
    }

    fn build_extras_page_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::ExtrasPage, |this, _, cx| {
                this.close_extras_page(cx);
            });
        app.update(cx, |this, cx| {
            let (title, body, scroll) = match &this.message_ui.extras_page {
                None => return dialog.on_close(on_close),
                Some(ExtrasPage::Plugins) => (
                    tr(keys::Q_EXTRAS_PLUGINS),
                    Self::extras_plugins_body(cx),
                    None,
                ),
                Some(ExtrasPage::Feed(view)) => (
                    tr(keys::Q_EXTRAS_FEED),
                    this.extras_feed_body(view, cx),
                    Some(view.scroll.clone()),
                ),
            };
            let body = Rc::new(Cell::new(Some(body)));
            dialog
                .overlay(true)
                .when(scroll.is_some(), |dialog| dialog.w(px(FEED_WIDTH)))
                .title(crate::ui::shell::dialog_title(title))
                .content(crate::ui::shell::scrollable_dialog_content_tracked(
                    scroll,
                    move |content, _, _| {
                        content.child(body.take().unwrap_or_else(|| div().into_any_element()))
                    },
                ))
                .on_close(on_close)
        })
    }
}

crate::ui::shell::register_dialogs! {
    ExtrasPage => DialogSpec::new(
        5471,
        |app| app.message_ui.extras_page.is_some(),
        QiroApp::build_extras_page_dialog,
    )
    .per_window()
    .close(|app, _, cx| app.close_extras_page(cx)),
}

crate::ui::screenshot_demo::register_demos![
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-extras-plugins")
        .setup(|app, _, cx| app.open_extras_page(ExtrasPage::Plugins, cx)),
];
