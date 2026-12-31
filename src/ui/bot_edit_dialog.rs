//! Edit screen of a bot the viewer owns (Telegram Desktop's group-style
//! edit box, `boxes/peers/edit_peer_info_box.cpp`, bot branch): photo, name
//! and about text, then rows that open @BotFather for the intro, the
//! commands and the settings. Rules and requests: `qiro::owned_bots`.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::group_edit_box::{management_row, photo::PHOTO_PX};
use super::pressable::profile_row;
use super::profile_photo_sources::{ChosenPhoto, PhotoSources, PhotoTarget};
use super::shell::{DialogKind, QiroShell};
use crate::ui::status_note::StatusNote;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::form::{field, v_form};
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::lang::{keys, tr, tr_with};
use qiro::owned_bots::{self, ABOUT_MAX, ManagerScreen, NAME_MAX};
use qiro::state::{BotSave, DeepLinkAction};

pub(super) struct BotEditDialog {
    pub(super) bot_id: i64,
    name: Entity<InputState>,
    about: Entity<TextareaState>,
    /// The photo a source made, sent on Save.
    pub(super) photo: Option<ChosenPhoto>,
    /// Why the last picked photo can't be used.
    pub(super) photo_note: Option<String>,
    /// The camera and emoji panels.
    pub(super) sources: PhotoSources,
    stage: EditStage,
}

/// The box waits for the server's texts, then edits them.
enum EditStage {
    /// The fields are empty until the texts arrive; Save is off. `asked`
    /// is the two requests that load them: only that load fills the fields.
    Loading {
        asked: (qiro::ids::RequestId, qiro::ids::RequestId),
    },
    /// The fields hold the server's texts. `check` is what the last Save
    /// press came to.
    Editing(SaveCheck),
}

/// The outcome of the last Save press. A rejection holds the texts it was
/// found for and stands only while the fields still hold them: the next
/// edit puts the box back to editing.
enum SaveCheck {
    Accepted,
    /// The changes went out as these requests. All confirmed closes the
    /// box, a refusal goes back to `Accepted`.
    Sent(Vec<qiro::ids::RequestId>),
    Rejected {
        problem: &'static str,
        name: String,
        about: String,
    },
}

impl SaveCheck {
    /// The problem to show for the texts in the fields now.
    fn problem_for(&self, name: &str, about: &str) -> Option<&'static str> {
        match self {
            Self::Rejected {
                problem,
                name: rejected_name,
                about: rejected_about,
            } if rejected_name == name && rejected_about == about => Some(problem),
            _ => None,
        }
    }
}

impl QiroApp {
    /// The profile row for a bot the viewer owns (`userTypeBot.can_be_edited`).
    pub(super) fn bot_edit_row(&self, bot_id: i64, cx: &mut Context<Self>) -> Option<AnyElement> {
        let user = self.session()?.user(bot_id)?;
        if !user.is_bot || !user.can_be_edited {
            return None;
        }
        Some(
            profile_row(
                "info-panel-edit-bot",
                IconName::Pencil,
                tr(keys::EDIT_BOT_TITLE),
                false,
                cx,
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_bot_edit(bot_id, window, cx);
            }))
            .into_any_element(),
        )
    }

    pub(super) fn open_bot_edit(
        &mut self,
        bot_id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(live) = self.live.as_mut() else {
            self.set_note(StatusNote::info(tr(keys::Q_MEDIA_DEMO_MODE_EDITING_A_BOT)));
            cx.notify();
            return;
        };
        let Ok(asked) = live.driver.begin_bot_edit(bot_id) else {
            self.set_note(StatusNote::error(tr(keys::Q_MEDIA_COULD_NOT_LOAD_THE_BOT)));
            cx.notify();
            return;
        };
        // The Toncoin, Stars and Affiliate Program rows.
        let _ = live.driver.ensure_earn_app_config();
        let _ = live
            .driver
            .fetch_earn_balances(qiro::earn::EarnPeer::User(bot_id), true, true);
        self.show_bot_edit(bot_id, asked, window, cx);
    }

    /// The box over the bot whose texts are asked for as `asked`.
    fn show_bot_edit(
        &mut self,
        bot_id: i64,
        asked: (qiro::ids::RequestId, qiro::ids::RequestId),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(tr(keys::DLG_NEW_BOT_NAME))
                .submit_on_enter(false)
        });
        let about = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(tr(keys::CREATE_GROUP_DESCRIPTION))
                .auto_grow(2, 5)
                .submit_on_enter(false)
        });
        self.dialogs.bot_edit_dialog = Some(BotEditDialog {
            bot_id,
            name,
            about,
            photo: None,
            photo_note: None,
            sources: PhotoSources::default(),
            stage: EditStage::Loading { asked },
        });
        self.open_box(DialogKind::BotEdit);
        cx.notify();
    }

    /// Frame upkeep of the window hosting the box: once the session holds
    /// both texts, they go in the fields and the box is editing. Save stays
    /// off until then. A failed load leaves the box as it is (it says so
    /// and offers Cancel). A box whose changes went out closes once all of
    /// them are confirmed.
    pub(in crate::ui) fn fill_bot_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settle_bot_edit(window, cx);
        let Some(dialog) = self.dialogs.bot_edit_dialog.as_ref() else {
            return;
        };
        let EditStage::Loading { asked } = dialog.stage else {
            return;
        };
        let Some(edit) = self.session().and_then(|s| s.bots.owned.edit.clone()) else {
            return;
        };
        if edit.asked() != Some(asked) || edit.load_failed() {
            return;
        }
        let (Some(name), Some(about)) = (edit.name.text(), edit.about.text()) else {
            return;
        };
        let (name, about) = (name.to_string(), about.to_string());
        let (name_input, about_input) = (dialog.name.clone(), dialog.about.clone());
        name_input.update(cx, |input, cx| input.set_value(name, window, cx));
        about_input.update(cx, |input, cx| input.set_value(about, window, cx));
        if let Some(dialog) = self.dialogs.bot_edit_dialog.as_mut() {
            dialog.stage = EditStage::Editing(SaveCheck::Accepted);
        }
        cx.notify();
    }

    fn settle_bot_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(EditStage::Editing(SaveCheck::Sent(asked))) =
            self.dialogs.bot_edit_dialog.as_ref().map(|d| &d.stage)
        else {
            return;
        };
        let Some(edit) = self.session().and_then(|s| s.bots.owned.edit.as_ref()) else {
            return;
        };
        if edit.saving().iter().any(|out| asked.contains(out)) {
            return;
        }
        if edit.error().is_none() {
            self.close_bot_edit(cx);
            self.close_kit_dialog_if_done(DialogKind::BotEdit, window, cx);
            return;
        }
        // The photo went through and only a text was refused: the next Save
        // does not send it again.
        let photo_refused = matches!(edit.photo_save, BotSave::Failed(_));
        if let Some(dialog) = self.dialogs.bot_edit_dialog.as_mut() {
            dialog.stage = EditStage::Editing(SaveCheck::Accepted);
            if !photo_refused {
                dialog.photo = None;
            }
        }
        cx.notify();
    }

    pub(super) fn close_bot_edit(&mut self, cx: &mut Context<Self>) {
        if self.dialogs.bot_edit_dialog.take().is_some()
            && let Some(live) = self.live.as_mut()
        {
            live.driver.end_bot_edit();
        }
        cx.notify();
    }

    fn save_bot_edit(&mut self, cx: &mut Context<Self>) {
        let Some(dialog) = self.dialogs.bot_edit_dialog.as_ref().filter(|dialog| {
            matches!(
                dialog.stage,
                EditStage::Editing(SaveCheck::Accepted | SaveCheck::Rejected { .. })
            )
        }) else {
            return;
        };
        let bot_id = dialog.bot_id;
        let photo = dialog.photo.as_ref().map(|photo| photo.input.clone());
        let name = dialog.name.read(cx).value().to_string();
        let about = dialog.about.read(cx).value().to_string();
        let Some(edit) = self.session().and_then(|s| s.bots.owned.edit.clone()) else {
            return;
        };
        let (Some(current_name), Some(current_about)) = (edit.name.text(), edit.about.text())
        else {
            return;
        };
        let changes = match owned_bots::edit_changes(current_name, current_about, &name, &about) {
            Ok(changes) => changes,
            Err(problem) => {
                if let Some(dialog) = self.dialogs.bot_edit_dialog.as_mut() {
                    dialog.stage = EditStage::Editing(SaveCheck::Rejected {
                        problem,
                        name,
                        about,
                    });
                }
                cx.notify();
                return;
            }
        };
        if changes.is_empty() && photo.is_none() {
            self.close_bot_edit(cx);
            return;
        }
        let Some(live) = self.live.as_mut() else {
            self.set_note(StatusNote::info(tr(keys::Q_MEDIA_DEMO_MODE_EDITING_A_BOT)));
            self.close_bot_edit(cx);
            return;
        };
        let sent = live
            .driver
            .save_bot_edit(bot_id, &changes)
            .and_then(|()| match &photo {
                Some(photo) => live.driver.set_bot_photo(bot_id, photo),
                None => Ok(()),
            });
        let asked = self
            .session()
            .and_then(|s| s.bots.owned.edit.as_ref())
            .map(|edit| edit.saving())
            .unwrap_or_default();
        if sent.is_err() {
            self.set_note(StatusNote::error(tr(
                keys::Q_MEDIA_COULD_NOT_SEND_THE_CHANGES,
            )));
        }
        if let Some(dialog) = self.dialogs.bot_edit_dialog.as_mut() {
            dialog.stage = EditStage::Editing(if sent.is_ok() {
                SaveCheck::Sent(asked)
            } else {
                SaveCheck::Accepted
            });
        }
        cx.notify();
    }

    /// Open @BotFather, at the screen for this bot when a row asked for one
    /// (tdesktop `toggleBotManager`).
    fn open_bot_manager(
        &mut self,
        bot_id: i64,
        screen: Option<ManagerScreen>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let start_param = screen.map(|screen| screen.start_parameter(&self.bot_username(bot_id)));
        self.close_bot_edit(cx);
        self.close_kit_dialog_if_done(DialogKind::BotEdit, window, cx);
        let _ = self.resolve_deep_link_here(DeepLinkAction::OpenUsername {
            domain: owned_bots::BOT_MANAGER_USERNAME.to_string(),
            start_param,
            post: None,
            story_id: None,
        });
    }

    fn bot_username(&self, bot_id: i64) -> String {
        self.session()
            .and_then(|s| s.user(bot_id))
            .map(|u| u.username.clone())
            .unwrap_or_default()
    }

    /// The photo with its change badge and sources menu.
    fn bot_edit_photo(&self, dialog: &BotEditDialog, cx: &mut Context<Self>) -> AnyElement {
        let name = self
            .session()
            .and_then(|s| s.user(dialog.bot_id))
            .map(|user| user.display_name())
            .unwrap_or_default();
        let fallback = self.user_avatar(dialog.bot_id, &name, PHOTO_PX);
        self.chat_photo_button(
            "bot-edit-photo",
            dialog.photo.as_ref(),
            fallback,
            PhotoTarget::Bot(dialog.bot_id),
            dialog.photo_note.clone(),
            true,
            cx,
        )
    }

    /// The rows that open @BotFather and the note under them; none for a
    /// bot without a username.
    fn bot_manager_rows(&self, bot_id: i64, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if self.bot_username(bot_id).is_empty() {
            return Vec::new();
        }
        let mut rows: Vec<AnyElement> = ManagerScreen::ALL
            .into_iter()
            .map(|screen| {
                let (id, icon) = match screen {
                    ManagerScreen::Intro => ("bot-edit-intro", IconName::Pencil),
                    ManagerScreen::Commands => ("bot-edit-commands", IconName::SquareTerminal),
                    ManagerScreen::Settings => ("bot-edit-settings", IconName::Settings),
                };
                management_row(
                    id,
                    icon,
                    screen.label(),
                    false,
                    cx.listener(move |this, _, window, cx| {
                        this.open_bot_manager(bot_id, Some(screen), window, cx);
                    }),
                    cx,
                )
            })
            .collect();
        let manager = format!("@{}", owned_bots::BOT_MANAGER_USERNAME);
        let text = tr_with(keys::MANAGE_PEER_BOT_ABOUT, &[("bot", &manager)]);
        let link = text.find(&manager).map(|at| at..at + manager.len());
        let highlight = HighlightStyle {
            color: Some(cx.theme().primary),
            ..Default::default()
        };
        let app = cx.entity().downgrade();
        let note = InteractiveText::new(
            "bot-edit-manager-note",
            StyledText::new(text).with_highlights(link.clone().map(|link| (link, highlight))),
        )
        .on_click(link.into_iter().collect(), move |_, window, cx| {
            let _ = app.update(cx, |this, cx| {
                this.open_bot_manager(bot_id, None, window, cx);
            });
        });
        rows.push(
            div()
                .px_2()
                .pb_2()
                .text_size(px(13.))
                .text_color(cx.theme().muted_foreground)
                .child(note)
                .into_any_element(),
        );
        rows
    }

    /// The box's body: the photo, the two texts with their errors, then the
    /// rows on one line (tdesktop `Controller::createContent`, bot branch).
    fn bot_edit_body(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(panel) = self.photo_sources_panel(cx) {
            return Some(panel);
        }
        let state = self.dialogs.bot_edit_dialog.as_ref()?;
        let bot_id = state.bot_id;
        let edit = self.session().and_then(|s| s.bots.owned.edit.as_ref());
        let muted = cx.theme().muted_foreground;
        let danger = cx.theme().danger;
        let error_line = |text: String| {
            div()
                .text_size(px(13.))
                .text_color(danger)
                .child(text)
                .into_any_element()
        };
        let refused = |save: Option<&BotSave>| match save {
            Some(BotSave::Failed(reason)) => Some(error_line(reason.clone())),
            _ => None,
        };
        let typed_name = state.name.read(cx).value().to_string();
        let typed_about = state.about.read(cx).value().to_string();
        let problem = match &state.stage {
            EditStage::Editing(check) => check.problem_for(&typed_name, &typed_about),
            EditStage::Loading { .. } => None,
        };
        let counter = |id: &'static str, max: usize, typed: &str| {
            let left = max as i64 - typed.chars().count() as i64;
            div()
                .id(id)
                .flex()
                .justify_end()
                .text_size(px(13.))
                .text_color(if left < 0 { danger } else { muted })
                .child(left.to_string())
        };
        let column = || div().flex().flex_col().gap_1();
        let form = v_form()
            .child(
                field().label(tr(keys::DLG_NEW_BOT_NAME)).child(
                    column()
                        .child(Input::new(&state.name).aria_label(tr(keys::DLG_NEW_BOT_NAME)))
                        .child(counter("bot-edit-name-counter", NAME_MAX, &typed_name))
                        .children(problem.map(|text| error_line(text.to_string())))
                        .children(refused(edit.map(|e| &e.name_save))),
                ),
            )
            .child(
                field().label(tr(keys::CREATE_GROUP_DESCRIPTION)).child(
                    column()
                        .child(
                            Textarea::new(&state.about)
                                .aria_label(tr(keys::CREATE_GROUP_DESCRIPTION)),
                        )
                        .child(counter("bot-edit-about-counter", ABOUT_MAX, &typed_about))
                        .children(refused(edit.map(|e| &e.about_save))),
                ),
            );
        let load_failed = edit
            .is_some_and(|e| e.load_failed())
            .then(|| error_line(tr(keys::Q_MEDIA_COULD_NOT_LOAD_THE_BOTS).to_string()));
        let photo_refused = refused(edit.map(|e| &e.photo_save));
        Some(
            div()
                .id("bot-edit-box")
                .flex()
                .flex_col()
                .gap_4()
                .child(self.bot_edit_photo(state, cx))
                .children(photo_refused)
                .child(form)
                .children(load_failed)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(self.bot_edit_earn_rows(bot_id, cx))
                        .children(self.bot_manager_rows(bot_id, cx))
                        .children(self.community_manage_section(bot_id, cx)),
                )
                .into_any_element(),
        )
    }

    pub(super) fn build_bot_edit_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close = QiroShell::on_close_kind(app, shell, DialogKind::BotEdit, |this, _, cx| {
            this.close_bot_edit(cx);
        });
        let save_app = app.clone();
        let on_ok = move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
            save_app.update(cx, |this, cx| {
                this.save_bot_edit(cx);
                this.close_kit_dialog_if_done(DialogKind::BotEdit, window, cx);
            });
            false
        };
        app.update(cx, |this, cx| {
            this.photo_sources_prepare_render(cx);
            let Some(state) = this.dialogs.bot_edit_dialog.as_ref() else {
                return dialog.on_close(on_close);
            };
            let too_long = state.name.read(cx).value().chars().count() > NAME_MAX
                || state.about.read(cx).value().chars().count() > ABOUT_MAX;
            // Save diffs the fields against the bot's texts: until the
            // fields hold them (the one stage change `fill_bot_edit` makes
            // when both texts are Ready), an empty field would clear them.
            let ready = matches!(
                state.stage,
                EditStage::Editing(SaveCheck::Accepted | SaveCheck::Rejected { .. })
            );
            let load_failed = this
                .session()
                .and_then(|s| s.bots.owned.edit.as_ref())
                .is_some_and(|e| e.load_failed());
            let footer = div()
                .flex()
                .justify_end()
                .gap_2()
                .flex_wrap_reverse()
                .child(
                    Button::new("bot-edit-cancel")
                        .label(tr(keys::CANCEL))
                        .ghost()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.close_bot_edit(cx);
                            this.close_kit_dialog_if_done(DialogKind::BotEdit, window, cx);
                        })),
                )
                .child(
                    Button::new("bot-edit-save")
                        .label(tr(keys::SETTINGS_SAVE))
                        .primary()
                        .loading(!ready && !load_failed)
                        .disabled(!ready || too_long || state.sources.is_open())
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.save_bot_edit(cx);
                            this.close_kit_dialog_if_done(DialogKind::BotEdit, window, cx);
                        })),
                );
            let body_app = cx.entity();
            dialog
                .overlay(true)
                .title(crate::ui::shell::dialog_title(tr(keys::EDIT_BOT_TITLE)))
                .content(crate::ui::shell::scrollable_dialog_content(
                    move |content, _, cx| {
                        let body = body_app
                            .update(cx, |this, cx| this.bot_edit_body(cx))
                            .unwrap_or_else(|| div().into_any_element());
                        content.child(body)
                    },
                ))
                .footer(footer)
                .on_ok(on_ok)
                .on_close(on_close)
        })
    }
}

crate::ui::shell::register_dialogs! {
    BotEdit => DialogSpec::new(
        5420,
        |app| app.dialogs.bot_edit_dialog.is_some(),
        QiroApp::build_bot_edit_dialog,
    )
    .close(|app, _, cx| app.close_bot_edit(cx)),
}

mod demo;

#[cfg(test)]
#[cfg(feature = "demo-capture")]
mod ui_tests;
