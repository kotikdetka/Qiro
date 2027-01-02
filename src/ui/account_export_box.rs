//! The "Export Telegram data" box (tdesktop `export/view/export_view_settings`
//! for a full export): account information, contacts, stories, profile
//! music, the chat types with "Only my messages", media kinds and a size
//! limit, active sessions, then the folder and format. Once the export runs
//! the same dialog shows its progress (`account_export_progress.rs`).
//! Opened from Settings › Data & Storage.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::export_box::{DateField, ExportPage, date_row, default_folder, export_calendar};
use super::export_state::ExportBox;
use super::folder_share::finish_dialog;
use super::settings_window::rows;
use super::shell::{DialogKind, QiroShell};
use crate::ui::settings_window::rows::ROW_TITLE_SIZE;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::export::account::{AccountSettings, Section};
use qiro::export::settings::{SIZE_STEPS, size_index_for, size_limit_by_index, size_limit_label};
use qiro::export::{ExportFormat, MediaKind};
use qiro::lang::{keys, tr, tr_with};

/// The box's choices while it is open.
#[derive(Clone)]
pub(super) struct AccountExportDraft {
    pub settings: AccountSettings,
    size_slider: Entity<SliderState>,
    page: ExportPage,
    error: Option<String>,
}

impl AccountExportDraft {
    /// The page and the chats' date range of the draft on screen.
    fn range(app: &mut QiroApp) -> Option<(&mut ExportPage, &mut i64, &mut i64)> {
        let draft = app.dialogs.account_export.draft_mut()?;
        Some((
            &mut draft.page,
            &mut draft.settings.from,
            &mut draft.settings.till,
        ))
    }

    /// Names this draft among the ones the box has held: the slider entity
    /// is created with the draft and dies with it.
    pub(super) fn key(&self) -> EntityId {
        self.size_slider.entity_id()
    }
}

/// The sections above the chat types, each with its line of explanation.
const ACCOUNT_SECTIONS: [Section; 4] = [
    Section::PersonalInfo,
    Section::Contacts,
    Section::Stories,
    Section::ProfileMusic,
];

/// tdesktop's format names in this box.
fn format_label(format: ExportFormat) -> &'static str {
    match format {
        ExportFormat::Html => tr(keys::EXPORT_OPTION_HTML),
        ExportFormat::Json => tr(keys::EXPORT_OPTION_JSON),
        ExportFormat::HtmlAndJson => tr(keys::EXPORT_OPTION_HTML_AND_JSON),
    }
}

impl QiroApp {
    /// Open the box. While an export is running it shows that export.
    pub(super) fn open_account_export(&mut self, cx: &mut Context<Self>) {
        // No bulk export for an agent driving the window.
        if self
            .session()
            .is_some_and(|s| s.settings.account_export.is_some())
        {
            self.dialogs.account_export.show_progress();
            self.open_box(DialogKind::AccountExport);
            cx.notify();
            return;
        }
        let settings = AccountSettings::new(default_folder());
        let slider = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max((SIZE_STEPS - 1) as f32)
                .step(1.)
                .default_value(size_index_for(settings.size_limit) as f32)
        });
        cx.subscribe(&slider, |this, _, event: &SliderEvent, cx| {
            let (SliderEvent::Change(value) | SliderEvent::Release(value)) = event;
            if let Some(draft) = this.dialogs.account_export.draft_mut() {
                draft.settings.size_limit = size_limit_by_index(value.end().round() as usize);
            }
            cx.notify();
        })
        .detach();
        self.dialogs.account_export = ExportBox::Options(AccountExportDraft {
            settings,
            size_slider: slider,
            page: ExportPage::Options,
            error: None,
        });
        self.open_box(DialogKind::AccountExport);
        cx.notify();
    }

    fn edit_account_export(
        &mut self,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut AccountSettings),
    ) {
        if let Some(draft) = self.dialogs.account_export.draft_mut() {
            edit(&mut draft.settings);
            draft.error = None;
        }
        cx.notify();
    }

    /// Start the export with the box's choices; progress shows in this
    /// same dialog.
    fn run_account_export(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.screen.dialogs.account_export.draft_mut() else {
            return;
        };
        let started = match self.live.as_mut() {
            Some(live) => live.driver.start_account_export(draft.settings.clone()),
            None => Err(std::io::Error::other(tr(
                keys::Q_OPS_CONNECT_TO_EXPORT_YOUR_DATA,
            ))),
        };
        match started {
            Ok(()) => self.dialogs.account_export.show_progress(),
            Err(error) => draft.error = Some(error.to_string()),
        }
        cx.notify();
    }

    /// The folder the picker returned, for the draft that asked.
    fn apply_account_export_folder(&mut self, asked: Option<EntityId>, folder: std::path::PathBuf) {
        if let Some(draft) = self.dialogs.account_export.draft_mut()
            && Some(draft.key()) == asked
        {
            draft.settings.dir = folder;
        }
    }

    fn choose_account_export_folder(&mut self, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(tr(keys::Q_OPS_EXPORT_HERE).into()),
        });
        // The answer belongs to the draft that asked: a box closed and reopened
        // meanwhile holds a different draft (its own slider entity).
        let asked = self
            .dialogs
            .account_export
            .draft()
            .map(AccountExportDraft::key);
        self.spawn_screen(cx, async move |this, cx| {
            let result = picker.await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(Ok(Some(paths))) = result
                    && let Some(folder) = paths.first()
                {
                    this.apply_account_export_folder(asked, folder.clone());
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn build_account_export_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::AccountExport, |this, _, cx| {
                // A running export keeps going; its result shows as a note.
                this.dialogs.account_export.close();
                cx.notify();
            });
        app.update(cx, |this, cx| {
            match this.dialogs.account_export.draft().cloned() {
                None => {
                    let (body, footer) = this.account_export_progress(cx);
                    finish_dialog(
                        dialog,
                        tr(keys::EXPORT_PROGRESS_TITLE).into(),
                        body,
                        Some(footer),
                        on_close,
                    )
                }
                Some(draft) => {
                    let (title, body, footer) = match draft.page {
                        ExportPage::Calendar { field, month } => export_calendar(
                            "account-export",
                            field,
                            month,
                            (draft.settings.from, draft.settings.till),
                            AccountExportDraft::range,
                            cx,
                        ),
                        ExportPage::Options => {
                            let (body, footer) = this.account_export_options(&draft, cx);
                            (tr(keys::EXPORT_TITLE).into(), body, footer)
                        }
                    };
                    finish_dialog(dialog, title, body, Some(footer), on_close)
                }
            }
        })
    }

    fn account_export_options(
        &self,
        draft: &AccountExportDraft,
        cx: &mut Context<Self>,
    ) -> (AnyElement, AnyElement) {
        let settings = &draft.settings;
        let owner = cx.entity().downgrade();
        // DESIGN.md: export options are settings rows: a switch on the
        // right in a titled card, the explanation as the row's caption.
        let option = |section: Section| {
            let owner = owner.clone();
            rows::switch_row(
                SharedString::from(format!("account-export-{section:?}")),
                section.label(),
                section.about(),
                settings.is_on(section),
                move |&on, _, cx| {
                    let _ = owner.update(cx, |this, cx| {
                        this.edit_account_export(cx, |s| s.set(section, on))
                    });
                },
                cx,
            )
        };
        let mut body = div().id("account-export").flex().flex_col().gap_3();
        body = body.child(rows::group(None, ACCOUNT_SECTIONS.into_iter().map(option)));
        let mut chats: Vec<AnyElement> = Vec::new();
        for section in Section::CHATS {
            chats.push(option(section));
            if AccountSettings::offers_only_my(section) && settings.is_on(section) {
                let locked = AccountSettings::only_my_locked(section);
                let owner = owner.clone();
                chats.push(
                    div()
                        .pl_6()
                        .when(locked, |this| this.opacity(0.5))
                        .child(rows::switch_row(
                            SharedString::from(format!("account-export-only-my-{section:?}")),
                            tr(keys::EXPORT_OPTION_ONLY_MY),
                            None,
                            settings.only_my(section),
                            move |&on, _, cx| {
                                if locked {
                                    return;
                                }
                                let _ = owner.update(cx, |this, cx| {
                                    this.edit_account_export(cx, |s| s.set_only_my(section, on))
                                });
                            },
                            cx,
                        ))
                        .into_any_element(),
                );
            }
        }
        body = body.child(rows::group(Some(tr(keys::EXPORT_HEADER_CHATS)), chats));
        // The range narrows the chats only, as in Telegram Desktop.
        if settings.sections.any_chats() {
            let dates = [DateField::From, DateField::Till].map(|field| {
                date_row(
                    "account-export",
                    field,
                    (settings.from, settings.till),
                    AccountExportDraft::range,
                    cx,
                )
                .px(px(22.))
                .py_2()
                .into_any_element()
            });
            body = body.child(rows::group(Some(tr(keys::Q_OPS_PERIOD)), dates));
        }
        if settings.shows_media() {
            // Media kinds are pills: the picked ones filled with the accent.
            let mut media = div().flex().flex_wrap().gap_2().px(px(18.)).py_3();
            for (i, kind) in MediaKind::ALL.into_iter().enumerate() {
                let on = settings.media.contains(kind);
                media = media.child(
                    Button::new(("account-export-media", i))
                        .label(kind.label())
                        .rounded_full()
                        .when(on, |this| this.primary())
                        .when(on, |this| this.icon(IconName::Check))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.edit_account_export(cx, |s| s.media = s.media.with(kind, !on));
                        })),
                );
            }
            let size_label = tr_with(
                keys::EXPORT_OPTION_SIZE_LIMIT,
                &[("size", &size_limit_label(settings.size_limit))],
            );
            let size = div()
                .id("account-export-size")
                .role(Role::Group)
                .aria_label(size_label.clone())
                .flex()
                .items_center()
                .gap_3()
                .px(px(22.))
                .pb_3()
                .child(
                    div()
                        .flex_1()
                        .child(Slider::new(&draft.size_slider).bg(cx.theme().primary)),
                )
                .child(div().text_size(ROW_TITLE_SIZE).child(size_label));
            body = body.child(rows::group(
                Some(tr(keys::EXPORT_HEADER_MEDIA)),
                [media.into_any_element(), size.into_any_element()],
            ));
        }
        body = body.child(rows::group(
            Some(tr(keys::EXPORT_HEADER_OTHER)),
            [option(Section::Sessions)],
        ));
        let format = RadioGroup::vertical("account-export-format")
            .selected_index(ExportFormat::ALL.iter().position(|f| *f == settings.format))
            .children(ExportFormat::ALL.iter().enumerate().map(|(i, f)| {
                Radio::new(("account-export-format-item", i)).label(format_label(*f))
            }))
            .on_click(cx.listener(|this, &ix, _, cx| {
                if let Some(&format) = ExportFormat::ALL.get(ix) {
                    this.edit_account_export(cx, |s| s.format = format);
                }
            }));
        let folder = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(ROW_TITLE_SIZE)
                    .child(settings.dir.display().to_string()),
            )
            .child(
                Button::new("account-export-folder")
                    .label(tr(keys::Q_OPS_CHANGE))
                    .secondary()
                    .small()
                    .accessibility_label(tr(keys::Q_OPS_CHOOSE_THE_EXPORT_FOLDER))
                    .on_click(cx.listener(|this, _, _, cx| this.choose_account_export_folder(cx))),
            );
        body = body.child(rows::group(
            Some(tr(keys::EXPORT_HEADER_FORMAT)),
            [
                folder.px(px(22.)).py_2().into_any_element(),
                div().px(px(22.)).pb_2().child(format).into_any_element(),
            ],
        ));
        if let Some(error) = &draft.error {
            body = body.child(
                div()
                    .id("account-export-error")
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
                Button::new("account-export-cancel")
                    .label(tr(keys::CANCEL))
                    .ghost()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.dialogs.account_export.close();
                        cx.notify();
                        this.close_kit_dialog_if_done(DialogKind::AccountExport, window, cx);
                    })),
            )
            .child(
                Button::new("account-export-start")
                    .label(tr(keys::EXPORT_START))
                    .primary()
                    .disabled(!settings.can_start())
                    .on_click(cx.listener(|this, _, _, cx| this.run_account_export(cx))),
            );
        (body.into_any_element(), footer.into_any_element())
    }
}

crate::ui::shell::register_dialogs! {
    /// The "Export Telegram data" box, and the running export's progress.
    AccountExport => DialogSpec::new(
        1510,
        |app| {
            app.dialogs.account_export.is_options()
                || (app.dialogs.account_export.is_progress()
                    && app
                        .session()
                        .is_some_and(|s| s.settings.account_export.is_some()))
        },
        QiroApp::build_account_export_dialog,
    )
    .close(|app, _, cx| {
        app.dialogs.account_export.close();
        cx.notify();
    }),
}

crate::ui::screenshot_demo::register_demos![
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-account-export")
        .setup(|app, _, cx| app.open_account_export(cx)),
];

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "account_export_box_tests.rs"]
mod tests;
