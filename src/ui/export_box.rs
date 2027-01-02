//! The "Export chat history" box (tdesktop `export/view/export_view_settings`
//! for one chat): media kinds, size limit, format, folder and a date range,
//! then Export. Once the export runs, the same dialog shows its progress
//! (`export_progress.rs`).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::export_state::ExportBox;
use super::folder_share::finish_dialog;
use super::month_calendar::MonthCalendar;
use super::shell::{DialogKind, QiroShell};
use gpui_kit::component::button::*;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::switch_row::SwitchRowExt as _;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::export::settings::{
    SIZE_STEPS, date_label, end_range, size_index_for, size_limit_by_index, size_limit_label,
    start_range,
};
use qiro::export::{ExportFormat, ExportSettings, MediaKind};
use qiro::ids::ChatId;
use qiro::lang::{keys, tr, tr_with};
use qiro::local_time::now_unix;
use qiro::search_filters::{YearMonth, local_day_number};
use std::path::PathBuf;
use std::rc::Rc;

/// Which end of the date range the calendar is picking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DateField {
    From,
    Till,
}

/// Which page of the options box is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ExportPage {
    Options,
    /// The calendar is open for this end of the range, on this month.
    Calendar {
        field: DateField,
        month: YearMonth,
    },
}

/// The folder picker of the draft. It lives in the draft, so closing the
/// box drops the pick, and the next draft never gets a folder chosen for
/// the last one. (`Rc` only because the box copies the draft to draw it;
/// the copy never outlives the frame.)
#[derive(Clone, Default)]
pub(super) enum FolderPick {
    #[default]
    Idle,
    Choosing {
        _task: std::rc::Rc<Task<()>>,
    },
}

/// The box's choices while it is open.
#[derive(Clone)]
pub(super) struct ChatExportDraft {
    pub settings: ExportSettings,
    size_slider: Entity<SliderState>,
    pub(super) page: ExportPage,
    error: Option<String>,
    folder: FolderPick,
}

impl ChatExportDraft {
    /// The page and the date range of the draft on screen.
    fn range(app: &mut QiroApp) -> Option<(&mut ExportPage, &mut i64, &mut i64)> {
        let draft = app.dialogs.chat_export.draft_mut()?;
        Some((
            &mut draft.page,
            &mut draft.settings.from,
            &mut draft.settings.till,
        ))
    }
}

pub(super) fn default_folder() -> PathBuf {
    qiro::file_prefs::configured_download_dir()
        .or_else(|| directories::UserDirs::new().and_then(|d| d.download_dir().map(PathBuf::from)))
        .unwrap_or_else(std::env::temp_dir)
}

/// Where a box keeps its page and the two ends of its range; `None` once
/// the box is gone.
type RangeOf = fn(&mut QiroApp) -> Option<(&mut ExportPage, &mut i64, &mut i64)>;

/// The day a row or the calendar shows for one end (`till` is exclusive).
fn shown_day(field: DateField, (from, till): (i64, i64)) -> Option<i64> {
    let at = match field {
        DateField::From => from,
        DateField::Till => till - 1,
    };
    (at > 0).then_some(at)
}

/// One end of the export's date range: its day, and a way to drop it.
pub(super) fn date_row(
    id: &'static str,
    field: DateField,
    range: (i64, i64),
    of: RangeOf,
    cx: &Context<QiroApp>,
) -> Div {
    let (label, empty) = match field {
        DateField::From => (tr(keys::Q_OPS_FROM), tr(keys::Q_OPS_BEGINNING)),
        DateField::Till => (tr(keys::Q_OPS_TO), tr(keys::Q_OPS_NOW)),
    };
    let shown = shown_day(field, range);
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .w(px(48.))
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(
            Button::new((SharedString::from(format!("{id}-date")), field as usize))
                .label(shown.map_or_else(|| empty.to_string(), date_label))
                .outline()
                .small()
                .accessibility_label(tr_with(
                    keys::Q_OPS_CHOOSE_THE_DATE,
                    &[("to_lowercase", &label.to_lowercase())],
                ))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some((page, from, till)) = of(this) {
                        let shown = shown_day(field, (*from, *till));
                        *page = ExportPage::Calendar {
                            field,
                            month: YearMonth::of(shown.unwrap_or_else(now_unix)),
                        };
                    }
                    cx.notify();
                })),
        )
        .when(shown.is_some(), |row| {
            row.child(
                Button::new((
                    SharedString::from(format!("{id}-date-clear")),
                    field as usize,
                ))
                .label(tr(keys::Q_OPS_CLEAR))
                .ghost()
                .small()
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some((_, from, till)) = of(this) {
                        match field {
                            DateField::From => *from = 0,
                            DateField::Till => *till = 0,
                        }
                    }
                    cx.notify();
                })),
            )
        })
}

/// The month grid for choosing one end of the date range: the box's title,
/// body and footer while it is open.
pub(super) fn export_calendar(
    id: &'static str,
    field: DateField,
    month: YearMonth,
    range: (i64, i64),
    of: RangeOf,
    cx: &Context<QiroApp>,
) -> (String, AnyElement, AnyElement) {
    let app = cx.entity().downgrade();
    let by_day = app.clone();
    let body = MonthCalendar {
        id: "export-calendar",
        month,
        chosen: shown_day(field, range).map(local_day_number),
        marked: Default::default(),
        days: super::month_calendar::past_days(),
        on_month: Rc::new(move |month, _, cx| {
            let _ = app.update(cx, |this, cx| {
                if let Some((page, ..)) = of(this) {
                    *page = ExportPage::Calendar { field, month };
                }
                cx.notify();
            });
        }),
        on_day: Rc::new(move |day, _, cx| {
            let _ = by_day.update(cx, |this, cx| {
                if let Some((page, from, till)) = of(this) {
                    match field {
                        DateField::From => start_range(from, till, day),
                        DateField::Till => end_range(from, till, day),
                    }
                    *page = ExportPage::Options;
                }
                cx.notify();
            });
        }),
        on_title: None,
        selecting: None,
    };
    // The calendar has its own side margins.
    let body = div().mx_auto().child(body);
    let footer = div().flex().justify_end().child(
        Button::new(SharedString::from(format!("{id}-calendar-back")))
            .label(tr(keys::Q_OPS_BACK))
            .ghost()
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some((page, ..)) = of(this) {
                    *page = ExportPage::Options;
                }
                cx.notify();
            })),
    );
    let title = match field {
        DateField::From => tr(keys::Q_OPS_EXPORT_FROM),
        DateField::Till => tr(keys::Q_OPS_EXPORT_UNTIL),
    };
    (
        title.into(),
        body.into_any_element(),
        footer.into_any_element(),
    )
}

impl QiroApp {
    /// Open the options box for `chat_id`; the export starts from its button.
    /// While an export is running the box shows that export instead.
    pub(super) fn start_chat_export(&mut self, chat_id: ChatId, cx: &mut Context<Self>) {
        // No bulk export for an agent driving the window.
        if self
            .session()
            .is_some_and(|s| s.settings.chat_export.is_some())
        {
            // A draft left open by another window gives way to the run.
            self.dialogs.chat_export.show_progress();
            self.open_box(DialogKind::ChatExport);
            cx.notify();
            return;
        }
        let title = self
            .session()
            .and_then(|s| s.chats.get(&chat_id.0))
            .map(|c| c.title.clone())
            .unwrap_or_else(|| "chat".to_string());
        let settings = ExportSettings::new(chat_id.0, title, default_folder());
        let slider = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max((SIZE_STEPS - 1) as f32)
                .step(1.)
                .default_value(size_index_for(settings.size_limit) as f32)
        });
        cx.subscribe(&slider, |this, _, event: &SliderEvent, cx| {
            let (SliderEvent::Change(value) | SliderEvent::Release(value)) = event;
            if let Some(draft) = this.dialogs.chat_export.draft_mut() {
                draft.settings.size_limit = size_limit_by_index(value.end().round() as usize);
            }
            cx.notify();
        })
        .detach();
        self.open_box(DialogKind::ChatExport);
        self.dialogs.chat_export = ExportBox::Options(ChatExportDraft {
            settings,
            size_slider: slider,
            page: ExportPage::Options,
            error: None,
            folder: FolderPick::Idle,
        });
        cx.notify();
    }

    /// The box closed (its close button, Escape, or the dialog going
    /// away). A running export keeps going and is hidden.
    pub(super) fn close_chat_export_box(&mut self) {
        self.dialogs.chat_export.close();
    }

    /// Start the export with the box's choices. The worker thread pages
    /// history and copies media; progress shows in this same dialog.
    fn run_chat_export(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.screen.dialogs.chat_export.draft_mut() else {
            return;
        };
        let settings = draft.settings.clone();
        let started = match self.live.as_mut() {
            Some(live) => live.driver.start_chat_export(settings),
            None => Err(std::io::Error::other(tr(
                keys::Q_OPS_CONNECT_TO_EXPORT_A_CHAT,
            ))),
        };
        match started {
            Ok(()) => self.dialogs.chat_export.show_progress(),
            Err(error) => draft.error = Some(error.to_string()),
        }
        cx.notify();
    }

    fn choose_chat_export_folder(&mut self, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(tr(keys::Q_OPS_EXPORT_HERE).into()),
        });
        let task = self.spawn_screen(cx, async move |this, cx| {
            let result = picker.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(draft) = this.dialogs.chat_export.draft_mut() {
                    // The pick is the draft's own: it ends here.
                    draft.folder = FolderPick::Idle;
                    if let Ok(Ok(Some(paths))) = result
                        && let Some(folder) = paths.first()
                    {
                        draft.settings.dir = folder.clone();
                    }
                }
                cx.notify();
            });
        });
        if let Some(draft) = self.dialogs.chat_export.draft_mut() {
            draft.folder = FolderPick::Choosing {
                _task: std::rc::Rc::new(task),
            };
        }
    }

    pub(super) fn build_chat_export_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::ChatExport, |this, _, cx| {
                // A running export keeps going; its result shows as a note.
                this.close_chat_export_box();
                cx.notify();
            });
        app.update(cx, |this, cx| {
            let Some(draft) = this.dialogs.chat_export.draft().cloned() else {
                let (body, footer) = this.chat_export_progress(cx);
                return finish_dialog(
                    dialog,
                    tr(keys::PROFILE_EXPORT_CHAT).into(),
                    body,
                    Some(footer),
                    on_close,
                );
            };
            let (title, body, footer) = match draft.page {
                ExportPage::Calendar { field, month } => {
                    let range = (draft.settings.from, draft.settings.till);
                    export_calendar(
                        "chat-export",
                        field,
                        month,
                        range,
                        ChatExportDraft::range,
                        cx,
                    )
                }
                ExportPage::Options => this.chat_export_options(&draft, cx),
            };
            finish_dialog(dialog, title, body, Some(footer), on_close)
        })
    }

    fn chat_export_options(
        &self,
        draft: &ChatExportDraft,
        cx: &mut Context<Self>,
    ) -> (String, AnyElement, AnyElement) {
        let settings = &draft.settings;
        let muted = cx.theme().muted_foreground;
        let heading = |text: &'static str| {
            div()
                .id(format!("chat-export-heading-{text}"))
                .role(Role::Heading)
                .aria_label(text)
                .text_sm()
                .font_semibold()
                .child(text)
        };
        let mut media = div().flex().flex_wrap().gap_x_4().gap_y_1();
        for (i, kind) in MediaKind::ALL.into_iter().enumerate() {
            media = media.child(
                Checkbox::new(("chat-export-media", i))
                    .label(kind.label())
                    .checked(settings.media.contains(kind))
                    .on_click(cx.listener(move |this, &on, _, cx| {
                        if let Some(draft) = this.dialogs.chat_export.draft_mut() {
                            draft.settings.media = draft.settings.media.with(kind, on);
                        }
                        cx.notify();
                    })),
            );
        }
        let size = div()
            .id("chat-export-size")
            .role(Role::Group)
            .aria_label(tr(keys::Q_OPS_MEDIA_SIZE_LIMIT))
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .child(Slider::new(&draft.size_slider).bg(cx.theme().primary)),
            )
            .child(
                div()
                    .w(px(64.))
                    .text_sm()
                    .text_right()
                    .child(size_limit_label(settings.size_limit)),
            );
        let format = RadioGroup::horizontal("chat-export-format")
            .selected_index(ExportFormat::ALL.iter().position(|f| *f == settings.format))
            .children(
                ExportFormat::ALL
                    .iter()
                    .enumerate()
                    .map(|(i, f)| Radio::new(("chat-export-format-item", i)).label(f.label())),
            )
            .on_click(cx.listener(|this, &ix, _, cx| {
                if let Some(draft) = this.dialogs.chat_export.draft_mut()
                    && let Some(&format) = ExportFormat::ALL.get(ix)
                {
                    draft.settings.format = format;
                }
                cx.notify();
            }));
        let only_mine = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_sm().child(tr(keys::EXPORT_OPTION_ONLY_MY))),
            )
            .child(
                Switch::new("chat-export-only-mine")
                    .checked(settings.only_mine)
                    .accessibility_label(tr(keys::EXPORT_OPTION_ONLY_MY))
                    .on_click(cx.listener(|this, &on, _, cx| {
                        if let Some(draft) = this.dialogs.chat_export.draft_mut() {
                            draft.settings.only_mine = on;
                        }
                        cx.notify();
                    })),
            )
            .switch_row();
        let folder = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .child(settings.dir.display().to_string()),
            )
            .child(
                Button::new("chat-export-folder")
                    .label(tr(keys::Q_OPS_CHANGE))
                    .outline()
                    .small()
                    .on_click(cx.listener(|this, _, _, cx| this.choose_chat_export_folder(cx))),
            );
        let mut body = div()
            .id("chat-export")
            .flex()
            .flex_col()
            .gap_3()
            .child(div().text_sm().text_color(muted).child(tr_with(
                keys::Q_OPS_SAVE_THE_HISTORY_OF_AS,
                &[("title", &settings.title.to_string())],
            )))
            .child(heading(tr(keys::Q_OPS_MEDIA)))
            .child(media)
            .child(size)
            .child(heading(tr(keys::Q_OPS_FORMAT)))
            .child(format)
            .child(heading(tr(keys::Q_OPS_FOLDER)))
            .child(folder)
            .child(heading(tr(keys::Q_OPS_PERIOD)))
            .children([DateField::From, DateField::Till].map(|field| {
                date_row(
                    "chat-export",
                    field,
                    (settings.from, settings.till),
                    ChatExportDraft::range,
                    cx,
                )
            }))
            .child(only_mine);
        if let Some(error) = &draft.error {
            body = body.child(
                div()
                    .id("chat-export-error")
                    .role(Role::Alert)
                    .aria_label(error.clone())
                    .text_size(px(13.))
                    .text_color(cx.theme().danger)
                    .child(error.clone()),
            );
        }
        let footer = div()
            .flex()
            .justify_end()
            .gap_2()
            .flex_wrap_reverse()
            .child(
                Button::new("chat-export-cancel")
                    .label(tr(keys::CANCEL))
                    .ghost()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.dialogs.chat_export.close();
                        cx.notify();
                        this.close_kit_dialog_if_done(DialogKind::ChatExport, window, cx);
                    })),
            )
            .child(
                Button::new("chat-export-start")
                    .label(tr(keys::EXPORT_START))
                    .on_click(cx.listener(|this, _, _, cx| this.run_chat_export(cx))),
            );
        (
            tr(keys::PROFILE_EXPORT_CHAT).into(),
            body.into_any_element(),
            footer.into_any_element(),
        )
    }
}

crate::ui::shell::register_dialogs! {
    /// The "Export chat history" options box, and the running export's
    /// progress.
    ChatExport => DialogSpec::new(
        1500,
        |app| {
            app.dialogs.chat_export.is_options()
                || (app.dialogs.chat_export.is_progress()
                    && app
                        .session()
                        .is_some_and(|s| s.settings.chat_export.is_some()))
        },
        QiroApp::build_chat_export_dialog,
    )
    .close(|app, _, cx| {
        app.close_chat_export_box();
        cx.notify();
    }),
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "export_box_tests.rs"]
mod tests;
