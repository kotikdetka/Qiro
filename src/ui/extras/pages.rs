//! Qiro's own screens opened from Settings → Qiro: «Плагины» (the
//! list, empty: Qiro does not run Qiro's Python plugins), «Музыка» (the
//! audio from all chats, through the global search's Music tab) and «Лента»
//! (the newest post of each channel the user is in).
#![deny(clippy::indexing_slicing)]

use super::super::QiroApp;
use super::super::settings_window::rows::{card, card_note};
use crate::ui::chrome::empty_state::empty_state;
use crate::ui::settings_window::rows::{ROW_CAPTION_SIZE, ROW_TITLE_SIZE};
use crate::ui::shell::{DialogKind, QiroShell};
use gpui_kit::assets::IconName;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::ids::{ChatId, MessageId};
use qiro::lang::{keys, tr};
use std::cell::Cell;
use std::rc::Rc;

/// Which Qiro screen is open over the window.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) enum ExtrasPage {
    Plugins,
    Feed,
}

/// The feed keeps this many posts: one per channel, newest first.
const FEED_LIMIT: usize = 100;
/// Qiro feed: card radius, channel userpic, and the feed's width.
const FEED_RADIUS: f32 = 22.;
const FEED_USERPIC: f32 = 40.;
const FEED_WIDTH: f32 = 720.;

struct FeedPost {
    chat_id: ChatId,
    message_id: MessageId,
    channel: String,
    date: i32,
    text: String,
}

impl QiroApp {
    pub(in crate::ui) fn open_extras_page(&mut self, page: ExtrasPage, cx: &mut Context<Self>) {
        self.message_ui.extras_page = Some(page);
        cx.notify();
    }

    fn close_extras_page(&mut self, cx: &mut Context<Self>) {
        self.message_ui.extras_page = None;
        cx.notify();
    }

    /// «Музыка»: the global search on its Music tab, which lists the audio
    /// of every chat (`searchMessages` with `searchMessagesFilterAudio`).
    pub(in crate::ui) fn open_extras_music(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_settings();
        self.open_search_ui(window, cx);
        self.pick_search_tab(qiro::search_tabs::SearchTab::Music, cx);
    }

    fn feed_posts(&self) -> Vec<FeedPost> {
        let Some(session) = self.session() else {
            return Vec::new();
        };
        let mut posts: Vec<FeedPost> = session
            .chats
            .values()
            .filter(|chat| chat.is_channel() && chat.main.is_some())
            .filter_map(|chat| {
                let last = chat.last.as_ref()?;
                Some(FeedPost {
                    chat_id: chat.id,
                    message_id: last.message.id,
                    channel: chat.title.clone(),
                    date: last.message.date,
                    text: last.text.clone(),
                })
            })
            .collect();
        posts.sort_by_key(|p| std::cmp::Reverse(p.date));
        posts.truncate(FEED_LIMIT);
        posts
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

    fn extras_feed_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let posts = self.feed_posts();
        let muted = cx.theme().muted_foreground;
        if posts.is_empty() {
            return empty_state(
                "extras-feed-empty",
                IconName::List,
                tr(keys::Q_EXTRAS_FEED_EMPTY),
                cx,
            )
            .pb(px(72.))
            .into_any_element();
        }
        // Qiro feed card: radius 22, 20 inside, the channel's 40 px
        // userpic with its name, the date on the right, the post, then the
        // accent «Показать в чате» link.
        let link = cx.theme().link;
        let cards = posts.into_iter().map(|post| {
            let (chat_id, message_id) = (post.chat_id, post.message_id);
            let avatar = self.community_chat_avatar(chat_id.0, &post.channel, FEED_USERPIC);
            card(cx)
                .rounded(px(FEED_RADIUS))
                .p(px(20.))
                .gap(px(12.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(avatar)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(ROW_TITLE_SIZE)
                                .font_semibold()
                                .truncate()
                                .child(post.channel),
                        )
                        .child(
                            div()
                                .text_size(ROW_CAPTION_SIZE)
                                .text_color(muted)
                                .flex_none()
                                .child(qiro::extras::feed_date(post.date)),
                        ),
                )
                .child(
                    div()
                        .text_size(ROW_TITLE_SIZE)
                        .line_clamp(8)
                        .child(post.text),
                )
                .child(
                    div()
                        .id(SharedString::from(format!(
                            "extras-feed-{}-{}",
                            chat_id.0, message_id.0
                        )))
                        .role(gpui_kit::Role::Link)
                        .aria_label(tr(keys::REPLY_SHOW_IN_CHAT))
                        .tab_index(0)
                        .cursor_pointer()
                        .text_size(ROW_TITLE_SIZE)
                        .text_color(link)
                        .hover(|style| style.underline())
                        .child(tr(keys::REPLY_SHOW_IN_CHAT))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.close_extras_page(cx);
                            this.close_kit_dialog_if_done(DialogKind::ExtrasPage, window, cx);
                            this.go_to_message_in(chat_id, message_id, window, cx);
                        })),
                )
        });
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .children(cards)
            .child(card_note(tr(keys::Q_EXTRAS_FEED_NOTE), cx))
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
            let Some(page) = this.message_ui.extras_page else {
                return dialog.on_close(on_close);
            };
            let (title, body) = match page {
                ExtrasPage::Plugins => (tr(keys::Q_EXTRAS_PLUGINS), Self::extras_plugins_body(cx)),
                ExtrasPage::Feed => (tr(keys::Q_EXTRAS_FEED), this.extras_feed_body(cx)),
            };
            let body = Rc::new(Cell::new(Some(body)));
            dialog
                .overlay(true)
                .when(page == ExtrasPage::Feed, |dialog| dialog.w(px(FEED_WIDTH)))
                .title(crate::ui::shell::dialog_title(title))
                .content(crate::ui::shell::scrollable_dialog_content(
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
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-extras-feed")
        .setup(|app, _, cx| app.open_extras_page(ExtrasPage::Feed, cx)),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-extras-music")
        .setup(|app, window, cx| app.open_extras_music(window, cx)),
];
