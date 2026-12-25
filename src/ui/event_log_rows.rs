//! Recent actions: how one entry looks. A day label when the day changes,
//! then the acting admin's avatar beside the service line and, where
//! Telegram shows the affected message or text, a bubble with it (what it
//! was before is a quote above, like in a reply).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::history::service_pill;
use super::message_text::{kit_avatar_element, rich_text_line};
use super::status_note::StatusNote;
use gpui_kit::assets::IconName;
use gpui_kit::component::bubble::{Bubble, BubbleVariant};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::event_log_lines::{LogBody, LogLine, RichText};
use qiro::ids::{ChatId, MessageId};
use qiro::lang::{keys, tr, tr_with};
use std::path::PathBuf;

/// Side of the acting admin's avatar.
const AVATAR: f32 = 32.;
/// The service line's text, and the quote's inside a bubble.
const LINE_TEXT: Pixels = px(14.);
const QUOTE_TEXT: Pixels = px(12.);

/// The three texts of a row, each with spoilers of its own.
#[derive(Clone, Copy)]
enum Part {
    Line = 1,
    Quote,
    Text,
}

/// One row of the log, ready to draw.
#[derive(Debug, Clone)]
pub(super) struct LogEntry {
    pub id: i64,
    /// Set on the first row of a day.
    pub day: Option<String>,
    pub time: String,
    pub shown: LogLine,
    pub actor: String,
    pub photo: Option<PathBuf>,
}

impl QiroApp {
    pub(super) fn event_log_row(
        &mut self,
        chat_id: ChatId,
        entry: &LogEntry,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let line = self.event_log_rich(entry.id, Part::Line, &entry.shown.line, LINE_TEXT, cx);
        let bubble = entry
            .shown
            .body
            .as_ref()
            .filter(|body| body.quote.is_some() || !body.text.text.is_empty())
            .map(|body| self.event_log_bubble(entry.id, body, cx));
        let theme = cx.theme();
        let head = div()
            .flex()
            .items_start()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(theme.foreground)
                    .child(line),
            )
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(entry.time.clone()),
            );
        let column = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap_1()
            .child(head)
            .children(bubble);
        let mut row = div()
            .id(("event-log-row", entry.id as u64))
            .flex()
            .flex_col()
            .w_full()
            .px_1()
            .py_1p5();
        if let Some(day) = &entry.day {
            row = row.child(service_pill(
                ("event-log-day", entry.id as u64),
                day.clone(),
                cx,
            ));
        }
        let row = row.child(
            div()
                .flex()
                .items_start()
                .gap_2()
                .child(div().flex_none().child(kit_avatar_element(
                    &entry.actor,
                    entry.photo.as_deref(),
                    px(AVATAR),
                )))
                .child(column),
        );
        let Some(message) = entry.shown.false_positive.map(MessageId) else {
            return row.into_any_element();
        };
        let app = cx.weak_entity();
        row.context_menu(move |menu, _, _| {
            let app = app.clone();
            menu.item(
                PopupMenuItem::new(tr(keys::ADMIN_LOG_ANTISPAM_MENU_REPORT))
                    .icon(IconName::Flag)
                    .on_click(move |_, _, cx| {
                        let _ = app.update(cx, |this, cx| {
                            this.report_event_log_false_positive(chat_id, message, cx)
                        });
                    }),
            )
        })
        .into_any_element()
    }

    fn report_event_log_false_positive(
        &mut self,
        chat_id: ChatId,
        message: MessageId,
        cx: &mut Context<Self>,
    ) {
        let sent = self.live.as_mut().map(|live| {
            live.driver
                .report_anti_spam_false_positive(chat_id, message)
        });
        if let Some(Err(err)) = sent {
            self.set_note(StatusNote::error(tr_with(
                keys::Q_CORE_COULD_NOT_REPORT_THE_SPAM,
                &[("err", &err.stage_line())],
            )));
        }
        cx.notify();
    }

    fn event_log_rich(
        &mut self,
        event: i64,
        part: Part,
        text: &RichText,
        size: Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ink = cx.theme().foreground;
        let images = self.custom_emoji_images(
            &text.entities,
            ink,
            super::chatlist_style::PREVIEW_EMOJI,
            super::sticker_player::Part::Chrome,
            cx,
        );
        rich_text_line(
            &text.text,
            &text.entities,
            (event, part as u64),
            false,
            &self.message_ui.revealed,
            size,
            &images,
            cx,
        )
    }

    fn event_log_bubble(
        &mut self,
        event: i64,
        body: &LogBody,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut inner = div().flex().flex_col().gap_1();
        if let Some(author) = &body.author {
            inner = inner.child(
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(cx.theme().primary)
                    .child(author.clone()),
            );
        }
        if let Some((title, former)) = &body.quote {
            let former = self.event_log_rich(event, Part::Quote, former, QUOTE_TEXT, cx);
            let theme = cx.theme();
            inner = inner.child(
                div()
                    .flex()
                    .flex_col()
                    .pl_2()
                    .border_l_2()
                    .border_color(theme.primary)
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(theme.primary)
                            .child(title.clone()),
                    )
                    .child(div().text_color(theme.muted_foreground).child(former)),
            );
        }
        if !body.text.text.is_empty() {
            inner = inner.child(self.event_log_rich(event, Part::Text, &body.text, LINE_TEXT, cx));
        }
        Bubble::new()
            .with_variant(BubbleVariant::Muted)
            .child(inner)
            .into_any_element()
    }
}
