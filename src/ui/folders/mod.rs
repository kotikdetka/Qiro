//! folders.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::shell::{DialogKind, QiroShell};
use super::*;
use crate::ui::chrome::person_row::{PERSON_AVATAR, tick_row};
use crate::ui::settings_window::rows::{
    CARD_GAP, ROW_CAPTION_SIZE, ROW_ICON_X, ROW_RADIUS, ROW_TITLE_SIZE, ROW_TITLE_X, card,
    card_note, group, link_row_icon, section_heading, switch_row,
};
use crate::ui::status_note::StatusNote;
use crate::ui::user_error::user_error_for;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::input::Textarea;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::folder_picker::PickerMode;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr, tr_with, trn};
use qiro::telegram::envelope::ChatList;

/// From a row's icon to its title.
const ICON_GAP: f32 = ROW_TITLE_X - ROW_ICON_X - 24.;
/// The editor's body: one height for the form and the chat picker, so
/// the box stays put when one page takes the other's place.
const EDITOR_HEIGHT: f32 = 600.;
const PAGE_TURN: std::time::Duration = std::time::Duration::from_millis(200);

/// One page of the editor sliding in: the picker from the right, the form
/// back from the left.
fn editor_page(page: AnyElement, picker: Option<PickerMode>, cx: &App) -> AnyElement {
    let (key, from) = match picker {
        None => (0u64, -24.),
        Some(PickerMode::Include) => (1, 24.),
        Some(PickerMode::Exclude) => (2, 24.),
    };
    let shell = div().relative().size_full().child(page);
    if cx.reduce_motion() {
        return shell.into_any_element();
    }
    shell
        .with_animation(
            ("folder-editor-page", key),
            Animation::new(PAGE_TURN).with_easing(ease_out_quint()),
            move |shell, t| shell.opacity(t).left(px(from * (1. - t))),
        )
        .into_any_element()
}

/// A folder form group: a small heading over its card.
fn titled(title: &'static str, card: Div, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(section_heading(title, cx))
        .child(card)
}

impl QiroApp {
    /// kit Phase 2 (redo): folder editor hosted in a kit `Dialog` via
    /// `window.open_dialog`. Esc / backdrop / ✕ clear state via `on_close`.
    /// The existing `folder_editor_panel` builds the form (stripped of its
    /// old modal chrome/title, which the kit `Dialog` now provides);
    /// Cancel/Save live in the dialog footer.
    pub(super) fn build_folder_editor_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::FolderEditor, |this, _, cx| {
                this.close_folder_editor(cx);
            });
        app.update(cx, |this, cx| {
            let title = match this.folders.editor.as_ref().and_then(|d| d.folder_id) {
                Some(_) => tr(keys::FILTERS_EDIT),
                None => tr(keys::FILTERS_NEW),
            };
            let picker = this.folder_editor_picker();
            let body = this.folder_editor_panel(cx);
            let body = editor_page(
                match picker {
                    Some(_) => body,
                    None => div()
                        .id("folder-editor-form")
                        .size_full()
                        .overflow_y_scroll()
                        .child(body)
                        .into_any_element(),
                },
                picker,
                cx,
            );
            let slot = std::rc::Rc::new(std::cell::Cell::new(Some(body)));
            let loading = this.folders.editor.as_ref().is_some_and(|d| {
                !matches!(
                    d.load,
                    FolderLoad::Ready { .. } | FolderLoad::Merging(_) | FolderLoad::Saving(_)
                )
            });
            let saving =
                this.folders.editor.as_ref().is_some_and(|d| {
                    matches!(d.load, FolderLoad::Merging(_) | FolderLoad::Saving(_))
                });
            let footer = div()
                .flex()
                .justify_end()
                .gap_2()
                .flex_wrap_reverse()
                .child(
                    Button::new("folder-editor-cancel")
                        .label(tr(keys::CANCEL))
                        .ghost()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.close_folder_editor(cx);
                            this.close_kit_dialog_if_done(DialogKind::FolderEditor, window, cx);
                        })),
                )
                .child(
                    Button::new("folder-editor-save")
                        .label(tr(keys::SETTINGS_SAVE))
                        .loading(saving)
                        .disabled(loading || saving)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.save_folder_editor(cx);
                            this.close_kit_dialog_if_done(DialogKind::FolderEditor, window, cx);
                        })),
                );
            let dialog = dialog
                .overlay(true)
                .content(crate::ui::shell::scrollable_dialog_content(
                    move |content, window, _| {
                        let room = f32::from(window.viewport_size().height) - 188.;
                        content.child(
                            div()
                                .h(px(room.clamp(80., EDITOR_HEIGHT)))
                                .overflow_hidden()
                                .children(slot.take()),
                        )
                    },
                ))
                .on_close(on_close);
            match picker {
                // The picker is the editor's next page: the arrow and Done
                // go back to the form, which alone saves or cancels.
                Some(mode) => dialog
                    .title(crate::ui::shell::dialog_title_with_action(
                        this.folder_picker_title(mode, cx),
                        None,
                        true,
                    ))
                    .on_back(cx.listener(|this, _, _, cx| this.close_folder_picker(cx)))
                    .footer(
                        div().flex().justify_end().child(
                            Button::new("folder-picker-done")
                                .label(tr(keys::BOX_DONE))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_folder_picker(cx);
                                })),
                        ),
                    ),
                None => dialog
                    .title(crate::ui::shell::dialog_title(title))
                    .footer(footer),
            }
        })
    }

    /// kit Phase 2 (redo): folder delete confirm hosted in a kit `Dialog`
    /// via `window.open_dialog`. Esc / backdrop / ✕ clear state via
    /// `on_close`.
    pub(super) fn build_folder_delete_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::FolderDelete, |this, _, cx| {
                this.folders.delete_confirm = None;
                cx.notify();
            });
        app.update(cx, |this, cx| {
            let Some(confirm) = this.folders.delete_confirm.as_ref() else {
                return dialog
                    .overlay(true)
                    .title(crate::ui::shell::dialog_title(tr(
                        keys::Q_CHATLIST_DELETE_FOLDER,
                    )))
                    .on_close(on_close.clone());
            };
            let muted = cx.theme().muted_foreground;
            let folder_id = confirm.folder_id;
            // A shared folder's list of chats to leave is asked when the box
            // opens: until it answers the box says so and cannot confirm,
            // and a failed ask ends in a line with a Retry.
            let to_leave = if confirm.shared {
                this.session()
                    .and_then(|s| s.chat_list.folder_chats_to_leave.get(&folder_id))
                    .cloned()
            } else {
                None
            };
            let waiting = confirm.shared
                && to_leave
                    .as_ref()
                    .is_none_or(|f| f.is_loading() || f.is_idle());
            let leave_error = to_leave
                .as_ref()
                .and_then(|f| f.error())
                .map(str::to_string);
            let suggested: Vec<i64> = to_leave
                .as_ref()
                .and_then(|f| f.data().cloned())
                .unwrap_or_default();
            let leaving = suggested
                .iter()
                .filter(|id| !confirm.keep.contains(id))
                .count();
            // tdesktop `lng_filters_delete_sure` / `lng_filters_remove_sure`.
            let intro = if confirm.has_links {
                tr(keys::FILTERS_DELETE_SURE)
            } else {
                tr(keys::FILTERS_REMOVE_SURE)
            };
            let title = if confirm.shared && !suggested.is_empty() {
                tr(keys::FILTERS_BY_LINK_REMOVE).to_string()
            } else {
                tr_with(
                    keys::Q_CHATLIST_DELETE,
                    &[("name", &confirm.name.to_string())],
                )
            };
            let mut body = div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .text_size(px(14.))
                .child(crate::ui::confirm_boxes::confirm_head(None, title))
                .child(div().id("folder-delete-text").child(intro));
            if !suggested.is_empty() {
                let all_ticked = leaving == suggested.len();
                let select_ids = suggested.clone();
                body = body
                    .child(div().child(tr_with(
                        keys::FILTERS_BY_LINK_REMOVE_SURE,
                        &[("folder", &confirm.name.to_string())],
                    )))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(ROW_CAPTION_SIZE)
                                    .font_semibold()
                                    .text_color(muted)
                                    .child(trn(keys::FILTERS_BY_LINK_QUIT, leaving)),
                            )
                            .child(
                                Button::new("folder-delete-select-all")
                                    .label(if all_ticked {
                                        tr(keys::FILTERS_BY_LINK_DESELECT)
                                    } else {
                                        tr(keys::FILTERS_BY_LINK_SELECT)
                                    })
                                    .ghost()
                                    .small()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(confirm) = this.folders.delete_confirm.as_mut()
                                        {
                                            if all_ticked {
                                                confirm.keep = select_ids.iter().copied().collect();
                                            } else {
                                                confirm.keep.clear();
                                            }
                                        }
                                        cx.notify();
                                    })),
                            ),
                    );
                let mut list = div()
                    .id("folder-delete-chats")
                    .flex()
                    .flex_col()
                    .max_h(px(220.))
                    .overflow_y_scroll();
                for chat_id in suggested.iter().copied() {
                    let ticked = !confirm.keep.contains(&chat_id);
                    let title = super::folder_share::chat_title(this.session(), chat_id);
                    list = list.child(tick_row(
                        ("folder-delete-chat", chat_id as u64),
                        this.folder_avatar(chat_id, &title, PERSON_AVATAR),
                        title,
                        ticked,
                        cx.listener(move |this, &on, _, cx| {
                            if let Some(confirm) = this.folders.delete_confirm.as_mut() {
                                if on {
                                    confirm.keep.remove(&chat_id);
                                } else {
                                    confirm.keep.insert(chat_id);
                                }
                            }
                            cx.notify();
                        }),
                        cx,
                    ));
                }
                body = body.child(list).child(
                    div()
                        .text_size(ROW_CAPTION_SIZE)
                        .text_color(muted)
                        .child(tr(keys::FILTERS_BY_LINK_ABOUT_QUIT)),
                );
            }
            if waiting {
                body = body.child(crate::ui::scroll_load::waiting_block(
                    "folder-delete-chats-loading",
                ));
            }
            if let Some(error) = leave_error {
                body = body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .id("folder-delete-chats-error")
                                .text_size(ROW_CAPTION_SIZE)
                                .text_color(danger_dark())
                                .child(error),
                        )
                        .child(
                            div().flex().child(
                                Button::new("folder-delete-chats-retry")
                                    .label(tr(keys::Q_MONEY_RETRY))
                                    .small()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.retry_folder_chats_to_leave(folder_id, cx);
                                    })),
                            ),
                        ),
                );
            }
            let body = body.into_any_element();
            // tdesktop: "Remove Folder and Keep Chats" until a chat is ticked.
            let confirm_label = if !suggested.is_empty() {
                match leaving {
                    0 => tr(keys::FILTERS_BY_LINK_REMOVE_BUTTON).to_string(),
                    n => trn(keys::FILTERS_BY_LINK_AND_QUIT_BUTTON, n),
                }
            } else if confirm.has_links {
                tr(keys::BOX_DELETE).to_string()
            } else {
                tr(keys::FILTERS_REMOVE_YES).to_string()
            };
            let footer = div()
                .flex()
                .justify_end()
                .gap_2()
                .flex_wrap_reverse()
                .child(
                    crate::ui::confirm_boxes::box_button(
                        "folder-delete-cancel",
                        tr(keys::CANCEL),
                        false,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.folders.delete_confirm = None;
                        cx.notify();
                        this.close_kit_dialog_if_done(DialogKind::FolderDelete, window, cx);
                    })),
                )
                .child(
                    crate::ui::confirm_boxes::box_button(
                        "folder-delete-confirm",
                        confirm_label,
                        true,
                    )
                    .disabled(waiting)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.confirm_folder_delete(cx);
                        this.close_kit_dialog_if_done(DialogKind::FolderDelete, window, cx);
                    })),
                );
            crate::ui::confirm_boxes::confirm_look(dialog, body, footer).on_close(on_close)
        })
    }

    /// The Folders settings page: the folders in order with their actions,
    /// Telegram's recommendations, tags, a new-folder button and the tab
    /// settings.
    pub(crate) fn folders_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let this = self;
        {
            let session = this.session();
            let tags_enabled = session
                .as_ref()
                .is_some_and(|s| s.chat_list.are_folder_tags_enabled);
            let folders: Vec<(i32, String, usize, String)> = session
                .as_ref()
                .map(|s| {
                    s.chat_list
                        .chat_folders
                        .iter()
                        .map(|f| {
                            let count = s
                                .chats
                                .values()
                                .filter(|c| c.folder_positions.contains_key(&f.id))
                                .count();
                            (f.id, f.name.clone(), count, f.icon_name.clone())
                        })
                        .collect()
                })
                .unwrap_or_default();
            // Telegram's suggestions, minus the folders already made
            // (tdesktop hides a recommendation once it is added).
            let adding_names: std::collections::HashSet<String> =
                this.folders.recommended_adds.keys().cloned().collect();
            let recommended: Vec<(String, String, String, bool)> = session
                .as_ref()
                .and_then(|s| s.chat_list.recommended_folders.data())
                .map(|list| {
                    list.iter()
                        .filter(|r| !folders.iter().any(|(_, name, _, _)| *name == r.spec.name))
                        .map(|r| {
                            (
                                r.spec.name.clone(),
                                r.description.clone(),
                                r.spec.icon_name.clone().unwrap_or_else(|| {
                                    qiro::folder_icons::default_icon_name(&r.spec).to_string()
                                }),
                                adding_names.contains(&r.spec.name),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default();
            let muted = cx.theme().muted_foreground;
            // tdesktop `FilterRowButton`: icon, name and chat count; the
            // row opens the editor, the buttons on the right reorder,
            // share and delete.
            let mut rows: Vec<AnyElement> = vec![link_row_icon(
                "folder-create",
                Some(IconName::Plus),
                tr(keys::FILTERS_NEW),
                None,
                cx.listener(|this, _, window, cx| this.open_folder_create(window, cx)),
                cx,
            )];
            if folders.is_empty() {
                rows.push(
                    div()
                        .px(px(ROW_ICON_X))
                        .py_2()
                        .text_size(ROW_CAPTION_SIZE)
                        .text_color(muted)
                        .child(tr(keys::Q_CHATLIST_NO_FOLDERS_YET_CREATE_ONE))
                        .into_any_element(),
                );
            }
            let icon_button = |id: String, icon: IconName, label: &'static str| {
                Button::new(id)
                    .icon(icon)
                    .ghost()
                    .small()
                    .tooltip(label)
                    .accessibility_label(label)
            };
            for (index, (folder_id, name, count, icon)) in folders.iter().enumerate() {
                let folder_id = *folder_id;
                let is_first = index == 0;
                let is_last = index + 1 == folders.len();
                let glyph = super::folder_glyphs::folder_glyph(icon);
                let chats = trn(keys::FILTERS_CHATS_COUNT, *count);
                let open = Button::new(format!("folder-edit-{folder_id}"))
                    .ghost()
                    .rounded(px(ROW_RADIUS))
                    .w_full()
                    .h_auto()
                    .pl(px(ROW_ICON_X))
                    .tooltip(tr(keys::FILTERS_EDIT))
                    .accessibility_label(name.clone())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(ICON_GAP))
                            .w_full()
                            .py(px(6.))
                            .child(crate::ui::pressable::row_icon(glyph).text_color(muted))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(ROW_TITLE_SIZE)
                                            .truncate()
                                            .child(name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(ROW_CAPTION_SIZE)
                                            .text_color(muted)
                                            .child(chats),
                                    ),
                            ),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_folder_edit(folder_id, window, cx);
                    }));
                rows.push(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .w_full()
                        .pr_1()
                        .child(div().flex_1().min_w_0().child(open))
                        .child(
                            icon_button(
                                format!("folder-up-{folder_id}"),
                                IconName::ArrowUp,
                                tr(keys::Q_MISC_MOVE_UP),
                            )
                            .disabled(is_first)
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.move_folder(folder_id, true, cx);
                                },
                            )),
                        )
                        .child(
                            icon_button(
                                format!("folder-down-{folder_id}"),
                                IconName::ArrowDown,
                                tr(keys::Q_MISC_MOVE_DOWN),
                            )
                            .disabled(is_last)
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.move_folder(folder_id, false, cx);
                                },
                            )),
                        )
                        .child(
                            icon_button(
                                format!("folder-share-{folder_id}"),
                                IconName::Link,
                                tr(keys::FILTERS_LINK),
                            )
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.open_folder_share(folder_id, window, cx);
                                },
                            )),
                        )
                        .child(
                            icon_button(
                                format!("folder-delete-{folder_id}"),
                                IconName::Trash,
                                tr(keys::BOX_DELETE),
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.open_folder_delete(folder_id, cx);
                                },
                            )),
                        )
                        .into_any_element(),
                );
            }
            let list = div()
                .id("folder-manage-list")
                .child(group(Some(tr(keys::FILTERS_SUBTITLE)), rows));
            let tabs_settings = this.folder_tabs_settings(cx);
            let recommended_shown = !recommended.is_empty();
            let recommended_rows: Vec<AnyElement> = recommended
                .into_iter()
                .map(|(name, description, icon, adding)| {
                    let add_name = name.clone();
                    div()
                        .flex()
                        .items_center()
                        .gap(px(ICON_GAP))
                        .pl(px(ROW_ICON_X))
                        .pr_3()
                        .py(px(6.))
                        .child(
                            crate::ui::pressable::row_icon(super::folder_glyphs::folder_glyph(
                                &icon,
                            ))
                            .text_color(muted),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .child(div().text_size(ROW_TITLE_SIZE).truncate().child(name))
                                .child(
                                    div()
                                        .text_size(ROW_CAPTION_SIZE)
                                        .text_color(muted)
                                        .truncate()
                                        .child(description),
                                ),
                        )
                        .child(
                            Button::new(("folder-recommended-add", {
                                let mut hasher = std::hash::DefaultHasher::new();
                                std::hash::Hash::hash(&add_name, &mut hasher);
                                std::hash::Hasher::finish(&hasher)
                            }))
                            .label(tr(keys::FILTERS_RECOMMENDED_ADD))
                            .small()
                            .loading(adding)
                            .disabled(adding)
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.add_recommended_folder(&add_name, cx);
                                },
                            )),
                        )
                        .into_any_element()
                })
                .collect();
            let list = this.setting_spot(&["folders.manage", "folders.new_folder"], list, cx);
            let list =
                this.setting_stand_in(!recommended_shown, &["folders.recommended"], list, cx);
            let recommended_section = this.setting_spot(
                &["folders.recommended"],
                group(Some(tr(keys::FILTERS_RECOMMENDED)), recommended_rows),
                cx,
            );
            let owner = cx.entity().downgrade();
            let tags = switch_row(
                "folder-tags-toggle",
                tr(keys::FILTERS_ENABLE_TAGS),
                None,
                tags_enabled,
                move |&on, _, cx| {
                    if on != tags_enabled {
                        let _ = owner.update(cx, |this, cx| this.toggle_folder_tags_ui(cx));
                    }
                },
                cx,
            );
            div()
                .flex()
                .flex_col()
                .gap(px(CARD_GAP))
                .child(list)
                .children(recommended_shown.then_some(recommended_section))
                .child(this.setting_spot(&["folders.folder_tags"], group(None, [tags]), cx))
                .child(tabs_settings)
                .into_any_element()
        }
    }

    /// Parity slice: create/edit folder form — name, include-type filters,
    /// per-chat include/exclude multi-select, exclude flags.
    pub(super) fn folder_editor_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(dialog) = self.folders.editor.as_ref() else {
            return div().into_any_element();
        };
        if let Some(mode) = self.folder_editor_picker() {
            return self.folder_chat_picker(mode, cx);
        }
        // kit Phase 2 (redo): plain form content — the kit `Dialog`
        // provides the title, padding, and chrome via `.title()`.
        let mut panel = div().flex().flex_col().gap_4();
        panel = panel.child(
            Textarea::new(&dialog.name_input).aria_label(tr(keys::Q_CHATLIST_CHAT_FOLDER_NAME)),
        );
        if let Some(error) = dialog.load.error().map(str::to_string) {
            panel = panel.child(
                div()
                    .id("folder-editor-error")
                    .text_size(ROW_CAPTION_SIZE)
                    .text_color(danger_dark())
                    .child(error),
            );
        }
        match &dialog.load {
            FolderLoad::Ready { .. } | FolderLoad::Merging(_) | FolderLoad::Saving(_) => {}
            FolderLoad::Loading(_) => {
                return panel
                    .child(crate::ui::scroll_load::waiting_block(
                        "folder-editor-loading",
                    ))
                    .into_any_element();
            }
            FolderLoad::Failed(message) => {
                return panel
                    .child(
                        div()
                            .id("folder-editor-load-error")
                            .text_size(ROW_CAPTION_SIZE)
                            .text_color(danger_dark())
                            .child(message.clone()),
                    )
                    .child(
                        div().flex().child(
                            Button::new("folder-editor-load-retry")
                                .label(tr(keys::Q_MONEY_RETRY))
                                .small()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.retry_folder_editor_load(cx);
                                })),
                        ),
                    )
                    .into_any_element();
            }
        }
        // Icon picker (tdesktop `FilterIconPanel`): six per row. Until one
        // is chosen the folder shows the icon its rules produce.
        let chosen = dialog.editor.icon_name.clone();
        let default_icon = qiro::folder_icons::default_icon_name(&dialog.editor.to_spec());
        let default_note = chosen.is_none().then(|| {
            card_note(
                &tr_with(keys::Q_CHATLIST_DEFAULT, &[("default_icon", default_icon)]),
                cx,
            )
        });
        let mut icon_grid = card(cx).id("folder-editor-icons").gap_1().px_3().py_2();
        for (row_ix, names) in qiro::folder_icons::ICON_NAMES
            .chunks(qiro::folder_icons::ICONS_PER_ROW)
            .enumerate()
        {
            let mut row = div().flex().flex_row().justify_between();
            for (col_ix, name) in names.iter().copied().enumerate() {
                let ix = row_ix * qiro::folder_icons::ICONS_PER_ROW + col_ix;
                let selected = chosen.as_deref() == Some(name);
                row = row.child(
                    Button::new(("folder-icon", ix))
                        .icon(super::folder_glyphs::folder_glyph(name))
                        .ghost()
                        .selected(selected)
                        .tooltip(name)
                        .accessibility_label(tr_with(keys::Q_CORE_ICON, &[("name", name)]))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(dialog) = this.folders.editor.as_mut() {
                                // A second click returns to the default icon.
                                dialog.editor.icon_name = if selected {
                                    None
                                } else {
                                    Some(name.to_string())
                                };
                            }
                            cx.notify();
                        })),
                );
            }
            icon_grid = icon_grid.child(row);
        }
        panel = panel.child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(section_heading(tr(keys::FILTERS_ICON_HEADER), cx))
                .child(icon_grid)
                .children(default_note),
        );
        // Folder tag colour (Premium, with folder tags on).
        if let Some(picker) = self.folder_tag_picker(cx) {
            panel = panel.child(picker);
        }
        // Include-type filters.
        let include_filters = [
            (
                tr(keys::FILTERS_TYPE_CONTACTS),
                dialog.editor.include_contacts,
                "include-contacts",
            ),
            (
                tr(keys::FILTERS_TYPE_NON_CONTACTS),
                dialog.editor.include_non_contacts,
                "include-non-contacts",
            ),
            (
                tr(keys::FILTERS_TYPE_GROUPS),
                dialog.editor.include_groups,
                "include-groups",
            ),
            (
                tr(keys::FILTERS_TYPE_CHANNELS),
                dialog.editor.include_channels,
                "include-channels",
            ),
            (
                tr(keys::FILTERS_TYPE_BOTS),
                dialog.editor.include_bots,
                "include-bots",
            ),
        ];
        let mut filters_row = card(cx);
        for (label, checked, key) in include_filters {
            filters_row = filters_row.child(switch_row(
                format!("folder-filter-{key}"),
                label,
                None,
                checked,
                cx.listener(move |this, &on, _, cx| {
                    if let Some(dialog) = this.folders.editor.as_mut() {
                        match key {
                            "include-contacts" => {
                                dialog.editor.include_contacts = on;
                            }
                            "include-non-contacts" => {
                                dialog.editor.include_non_contacts = on;
                            }
                            "include-groups" => {
                                dialog.editor.include_groups = on;
                            }
                            "include-channels" => {
                                dialog.editor.include_channels = on;
                            }
                            _ => {
                                dialog.editor.include_bots = on;
                            }
                        }
                    }
                    cx.notify();
                }),
                cx,
            ));
        }
        panel = panel.child(titled(tr(keys::Q_CHATLIST_INCLUDE_TYPES), filters_row, cx));
        // Included / excluded chats: a counter, the chosen chats and the
        // button that opens the picker (tdesktop `edit_filter_box.cpp`).
        panel = panel
            .child(self.folder_chat_section(PickerMode::Include, cx))
            .child(self.folder_chat_section(PickerMode::Exclude, cx));
        // Exclude flags.
        let exclude_flags = [
            (
                tr(keys::FILTERS_TYPE_NO_MUTED),
                dialog.editor.exclude_muted,
                "exclude-muted",
            ),
            (
                tr(keys::FILTERS_TYPE_NO_READ),
                dialog.editor.exclude_read,
                "exclude-read",
            ),
            (
                tr(keys::FILTERS_TYPE_NO_ARCHIVED),
                dialog.editor.exclude_archived,
                "exclude-archived",
            ),
        ];
        let mut exclude_row = card(cx);
        for (label, checked, key) in exclude_flags {
            exclude_row = exclude_row.child(switch_row(
                format!("folder-exclude-flag-{key}"),
                label,
                None,
                checked,
                cx.listener(move |this, &on, _, cx| {
                    if let Some(dialog) = this.folders.editor.as_mut() {
                        match key {
                            "exclude-muted" => {
                                dialog.editor.exclude_muted = on;
                            }
                            "exclude-read" => {
                                dialog.editor.exclude_read = on;
                            }
                            _ => {
                                dialog.editor.exclude_archived = on;
                            }
                        }
                    }
                    cx.notify();
                }),
                cx,
            ));
        }
        panel = panel.child(titled(tr(keys::Q_CHATLIST_EXCLUDE), exclude_row, cx));
        panel.into_any_element()
    }

    /// The chat picker that covers the form, once the folder is loaded.
    fn folder_editor_picker(&self) -> Option<PickerMode> {
        let dialog = self.folders.editor.as_ref()?;
        match dialog.load {
            FolderLoad::Loading(_) | FolderLoad::Failed(_) => None,
            FolderLoad::Ready { .. } | FolderLoad::Merging(_) | FolderLoad::Saving(_) => {
                dialog.picker
            }
        }
    }

    /// Making one more folder would pass the account's limit.
    fn folders_full(&self) -> bool {
        self.session().is_some_and(|s| {
            s.chat_list
                .folder_limits
                .folders_full(s.chat_list.chat_folders.len(), s.my_is_premium())
        })
    }

    pub(super) fn open_folder_manage(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut()
            && let Err(err) = live.driver.fetch_recommended_chat_folders()
        {
            self.set_note(StatusNote::error(user_error_for(
                keys::Q_NOTES_FAILED_RECOMMENDED_FOLDERS,
                &err,
            )));
        }
        self.close_folder_editor(cx);
        self.folders.delete_confirm = None;
        self.open_settings(Some(qiro::settings_catalog::Page::Folders), cx);
        cx.notify();
    }

    pub(super) fn open_folder_create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.folders_full() {
            self.show_folder_limit(qiro::folder_limits::FolderLimitKind::Folders, cx);
            return;
        }
        self.folders.editor = Some(FolderEditorDialog::new(
            window,
            cx,
            None,
            FolderLoad::ready(),
        ));
        self.open_box(DialogKind::FolderEditor);
        cx.notify();
    }
}

crate::ui::shell::register_dialogs! {
    FolderEditor => DialogSpec::new(
        1700,
        |app| app.folders.editor.is_some(),
        QiroApp::build_folder_editor_dialog,
    )
    .close(|app, _, cx| app.close_folder_editor(cx)),

    FolderDelete => DialogSpec::new(
        1800,
        |app| app.folders.delete_confirm.is_some(),
        QiroApp::build_folder_delete_dialog,
    )
    .close(|app, _, cx| {
            app.folders.delete_confirm = None;
            cx.notify();
        }),
}

mod editor_stages;
mod save_folder_editor;

#[cfg(test)]
#[cfg(feature = "demo-capture")]
mod box_stage_tests;
#[cfg(test)]
#[cfg(feature = "demo-capture")]
mod menu_tests;
