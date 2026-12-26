//! «Что изменилось» of the message menu: the kept texts of an edited
//! message (`qiro::kept_history`), a card for each version with who wrote
//! it, when, and its line-by-line difference to the next one, as a commit
//! shows it (mokaGram `mokagram_history_ui.cpp` `HistoryBox`).
#![deny(clippy::indexing_slicing)]

use super::super::QiroApp;
use super::super::settings_window::rows::{ROW_CAPTION_SIZE, ROW_TITLE_SIZE, card, card_note};
use crate::ui::chat_theme::success;
use crate::ui::message_text::{MONO_FONT, format_unix_date_time, kit_avatar_element};
use crate::ui::shell::{DialogKind, QiroShell, dialog_title, one_shot_dialog_content};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::*;
use gpui_kit::prelude::*;
use gpui_kit::*;
use qiro::ids::{ChatId, MessageId};
use qiro::kept_history::KeptCopy;
use qiro::lang::{keys, tr};
use qiro::telegram::envelope::MessageSender;
use qiro::text_diff::{DiffLine, diff_lines};

/// The versions listed at first and with each "Show more".
const LISTED: usize = 50;
/// A line number's column and the −/+ mark's.
const NUMBER_WIDTH: f32 = 28.;
const MARK_WIDTH: f32 = 22.;
/// How strongly a changed line and its number are tinted.
const LINE_WASH: f32 = 0.17;
const NUMBER_WASH: f32 = 0.19;
const LINES_RADIUS: f32 = 10.;

/// One version of the text and what the next edit did to it.
struct Version {
    copy: KeptCopy,
    lines: Vec<DiffLine>,
}

/// The box's versions, newest first, taken when it opens.
pub(in crate::ui) struct WhatChangedBox {
    versions: Vec<Version>,
    listed: usize,
}

impl WhatChangedBox {
    /// `copies` oldest first, `current` the text the message has now.
    pub(super) fn new(copies: Vec<KeptCopy>, current: String) -> Self {
        let mut next = current;
        let versions = copies
            .into_iter()
            .rev()
            .map(|copy| {
                let lines = diff_lines(&copy.text, &next);
                next.clone_from(&copy.text);
                Version { copy, lines }
            })
            .collect();
        Self {
            versions,
            listed: LISTED,
        }
    }
}

impl QiroApp {
    pub(in crate::ui) fn open_what_changed(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
        cx: &mut Context<Self>,
    ) {
        let copies = qiro::kept_history::edits_of(chat_id.0, message_id.0);
        let current = self
            .session()
            .and_then(|session| session.histories.get(&chat_id.0))
            .and_then(|history| history.messages.get(&message_id.0))
            .map(|message| qiro::state::kept_text(&message.content));
        let Some(current) = current.filter(|_| !copies.is_empty()) else {
            return;
        };
        self.message_ui.what_changed = Some(WhatChangedBox::new(copies, current));
        cx.notify();
    }

    fn close_what_changed(&mut self, cx: &mut Context<Self>) {
        self.message_ui.what_changed = None;
        cx.notify();
    }

    fn build_what_changed_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::WhatChanged, |this, _, cx| {
                this.close_what_changed(cx);
            });
        app.update(cx, |this, cx| {
            let Some(open) = this.message_ui.what_changed.as_ref() else {
                return dialog.on_close(on_close);
            };
            let cards: Vec<_> = open
                .versions
                .iter()
                .take(open.listed)
                .enumerate()
                .map(|(index, version)| this.version_card(index, version, cx))
                .collect();
            let more = open.versions.len() > open.listed;
            let body = div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .children(cards)
                .when(more, |this| {
                    this.child(
                        Button::new("what-changed-more")
                            .label(tr(keys::Q_CHAT_SHOW_MORE))
                            .ghost()
                            .rounded_full()
                            .self_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(open) = this.message_ui.what_changed.as_mut() {
                                    open.listed += LISTED;
                                }
                                cx.notify();
                            })),
                    )
                })
                .into_any_element();
            dialog
                .overlay(true)
                .title(dialog_title(tr(keys::Q_EXTRAS_PREVIOUS_VERSIONS)))
                .content(one_shot_dialog_content(body))
                .on_close(on_close)
        })
    }

    /// One version: its writer, when it was replaced, how many lines went
    /// and came, and the lines themselves.
    fn version_card(
        &self,
        index: usize,
        version: &Version,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let copy = &version.copy;
        let who = if copy.sender_name.is_empty() {
            copy.chat_title.clone()
        } else {
            copy.sender_name.clone()
        };
        let photo = self.session().and_then(|session| match copy.sender {
            Some(MessageSender::User { user_id }) => session.user_photo_path(user_id),
            Some(MessageSender::Chat { chat_id }) => session.chat_photo_path(ChatId(chat_id)),
            None => session.chat_photo_path(ChatId(copy.chat_id)),
        });
        let count = |of: fn(&DiffLine) -> bool| version.lines.iter().filter(|l| of(l)).count();
        let added = count(|line| matches!(line, DiffLine::Added { .. }));
        let gone = count(|line| matches!(line, DiffLine::Gone { .. }));
        let muted = cx.theme().muted_foreground;
        let tally = |sign: &str, lines: usize, color: Hsla| {
            (lines > 0).then(|| div().text_color(color).child(format!("{sign}{lines}")))
        };
        let head = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(div().flex_none().child(kit_avatar_element(
                &who,
                photo.map(std::path::Path::new),
                px(32.),
            )))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(ROW_TITLE_SIZE)
                            .font_semibold()
                            .child(who),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(ROW_CAPTION_SIZE)
                            .text_color(muted)
                            .child(format_unix_date_time(i64::from(copy.at))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap(px(6.))
                    .font_family(MONO_FONT)
                    .text_size(ROW_CAPTION_SIZE)
                    .font_semibold()
                    .children(tally("+", added, success().into()))
                    .children(tally("−", gone, cx.theme().danger)),
            )
            .child({
                let text = copy.text.clone();
                Button::new(("what-changed-copy", index))
                    .ghost()
                    .small()
                    .rounded_full()
                    .icon(IconName::Copy)
                    .tooltip(tr(keys::CONTEXT_COPY_TEXT))
                    .on_click(move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                    })
            });
        card(cx)
            .px(px(10.))
            .py(px(10.))
            .gap(px(8.))
            .child(head)
            .child(if added + gone == 0 {
                card_note(tr(keys::Q_EXTRAS_TEXT_UNCHANGED), cx).into_any_element()
            } else {
                diff_block(&version.lines, cx).into_any_element()
            })
    }
}

/// The lines, with their old and new numbers and the −/+ mark.
fn diff_block(lines: &[DiffLine], cx: &App) -> Div {
    let last = lines.len().saturating_sub(1);
    // Digits are half an em wide or a little more in the monospace face.
    let digits = lines.len().to_string().len() as f32;
    let column = px((digits * 7.5 + 10.).max(NUMBER_WIDTH));
    let theme = cx.theme();
    let (gutter, muted) = (theme.secondary, theme.muted_foreground);
    let radius = px(LINES_RADIUS);
    div()
        .flex()
        .flex_col()
        .rounded(radius)
        .bg(theme.background)
        .font_family(MONO_FONT)
        .text_size(px(13.))
        .line_height(px(18.))
        .children(lines.iter().enumerate().map(|(index, line)| {
            let (old, new, mark, text, accent) = match line {
                DiffLine::Same { old, new, text } => (Some(old), Some(new), "", text, None),
                DiffLine::Gone { old, text } => (Some(old), None, "−", text, Some(theme.danger)),
                DiffLine::Added { new, text } => {
                    (None, Some(new), "+", text, Some(success().into()))
                }
            };
            let number = |value: Option<&usize>, left: bool| {
                let changed = accent.filter(|_| value.is_some());
                div()
                    .w(column)
                    .flex_none()
                    .py(px(3.))
                    .text_center()
                    .text_color(muted)
                    .bg(gutter)
                    .when(left && index == 0, |cell| cell.rounded_tl(radius))
                    .when(left && index == last, |cell| cell.rounded_bl(radius))
                    .when_some(changed, |cell, accent: Hsla| {
                        cell.bg(gutter.blend(accent.opacity(LINE_WASH + NUMBER_WASH)))
                    })
                    .children(value.map(usize::to_string))
            };
            div()
                .flex()
                .items_stretch()
                .when(index == 0, |row| row.rounded_t(radius))
                .when(index == last, |row| row.rounded_b(radius))
                .when_some(accent, |row, accent| row.bg(accent.opacity(LINE_WASH)))
                .child(number(old, true))
                .child(number(new, false))
                .child(
                    div()
                        .w(px(MARK_WIDTH))
                        .flex_none()
                        .py(px(3.))
                        .text_center()
                        .when_some(accent, |cell, accent| cell.text_color(accent))
                        .child(mark),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .py(px(3.))
                        .pr(px(6.))
                        // An empty line keeps its height.
                        .min_h(px(24.))
                        .child(text.clone()),
                )
        }))
}

crate::ui::shell::register_dialogs! {
    WhatChanged => DialogSpec::new(
        5473,
        |app| app.message_ui.what_changed.is_some(),
        QiroApp::build_what_changed_dialog,
    )
    .per_window()
    .close(|app, _, cx| app.close_what_changed(cx)),
}

#[cfg(test)]
mod tests {
    use super::{KeptCopy, WhatChangedBox};
    use qiro::text_diff::DiffLine;
    use std::prelude::v1::test;

    #[test]
    fn each_version_is_compared_with_the_one_after_it_newest_first() {
        let copy = |text: &str| KeptCopy {
            text: text.into(),
            ..KeptCopy::default()
        };
        let open = WhatChangedBox::new(vec![copy("a"), copy("b")], "c".into());
        let pairs: Vec<_> = open
            .versions
            .iter()
            .map(|version| match version.lines.as_slice() {
                [
                    DiffLine::Gone { text: was, .. },
                    DiffLine::Added { text: is, .. },
                ] => format!("{was}>{is}"),
                other => format!("{other:?}"),
            })
            .collect();
        assert_eq!(pairs, ["b>c", "a>b"]);
    }
}
