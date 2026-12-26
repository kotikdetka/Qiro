//! The Quick Replies dialog: the list, the name field and one shortcut's
//! messages.

use super::{QuickRepliesDialog, View};
use crate::ui::app::QiroApp;
use crate::ui::pressable::action_row;
use crate::ui::shell::{DialogKind, QiroShell};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr, tr_with};
use qiro::quick_replies::{self as qr, NAME_MAX};
use std::cell::Cell;
use std::rc::Rc;

impl QiroApp {
    fn quick_replies_list_body(&mut self, premium: bool, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let rows: Vec<(String, String, i32)> = self
            .session()
            .map(|s| {
                s.settings
                    .quick_replies
                    .list()
                    .into_iter()
                    .filter(|sc| sc.message_count > 0)
                    .map(|sc| (sc.name.clone(), qr::count_label(sc.message_count), sc.id))
                    .collect()
            })
            .unwrap_or_default();
        let limit = self.session().map_or(qr::SHORTCUTS_MAX, |s| {
            s.settings.quick_replies.shortcut_limit()
        });
        let full = rows.len() >= limit;
        let mut body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(crate::ui::business::section_header(
                "📝",
                tr(keys::BUSINESS_ABOUT_QUICK_REPLIES),
                muted,
            ));
        if !premium {
            body = body.child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(tr(keys::Q_OPS_QUICK_REPLIES_ARE_A_TELEGRAM)),
            );
        }
        body = body.child(
            action_row(
                "quick-replies-add",
                Some(IconName::Plus),
                tr(keys::REPLIES_ADD),
                false,
                cx,
            )
            .when(!premium || full, |row| row.opacity(0.5))
            .on_click(cx.listener(move |this, _, window, cx| {
                if !premium {
                    this.open_premium_to_buy(qiro::premium_hub::BusinessFeature::QuickReplies, cx);
                } else if full {
                    this.quick_replies_error_line(tr(keys::Q_OPS_YOU_HAVE_REACHED_THE_LIMIT), cx);
                } else {
                    this.quick_replies_go(View::Name { rename_of: None }, window, cx);
                }
            })),
        );
        if rows.is_empty() {
            return body;
        }
        let mut list = div().flex().flex_col();
        for (index, (name, count, id)) in rows.into_iter().enumerate() {
            let open_name = name.clone();
            list = list.child(
                div()
                    .id(("quick-reply-shortcut", index as u64))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .w_full()
                    .px_2()
                    .py_1p5()
                    .rounded(px(16.))
                    .cursor_pointer()
                    .text_sm()
                    .role(gpui_kit::Role::Button)
                    .aria_label(format!("/{name}, {count}"))
                    .tab_index(0)
                    .hover(|s| s.bg(cx.theme().secondary))
                    .active(|s| s.bg(cx.theme().secondary_active))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.quick_replies_go(
                            View::Shortcut {
                                name: open_name.clone(),
                                id: Some(id),
                            },
                            window,
                            cx,
                        );
                    }))
                    .child(div().truncate().child(format!("/{name}")))
                    .child(div().flex_none().text_color(muted).child(count)),
            );
        }
        body.child(list)
    }

    fn quick_replies_error_line(&mut self, line: &str, cx: &mut Context<Self>) {
        if let Some(dialog) = self.dialogs.quick_replies_dialog.as_mut() {
            dialog.pane.error = Some(line.to_string());
        }
        cx.notify();
    }

    fn quick_replies_name_body(
        &mut self,
        rename_of: Option<i32>,
        state: &QuickRepliesDialog,
        cx: &mut Context<Self>,
    ) -> Div {
        let muted = cx.theme().muted_foreground;
        let len = state.name_input.read(cx).value().trim().chars().count();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_sm().child(if rename_of.is_some() {
                tr(keys::REPLIES_EDIT_ABOUT)
            } else {
                tr(keys::REPLIES_ADD_SHORTCUT)
            }))
            .child(Input::new(&state.name_input).aria_label(tr(keys::REPLIES_ADD_PLACEHOLDER)))
            .child(
                div()
                    .text_xs()
                    .text_color(if len > NAME_MAX {
                        cx.theme().danger
                    } else {
                        muted
                    })
                    .child(format!("{len}/{NAME_MAX}")),
            )
            .child(crate::ui::shell::box_buttons(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("quick-replies-name-cancel")
                            .label(tr(keys::CANCEL))
                            .ghost()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let back = match rename_of {
                                    Some(_) => this.quick_replies_shortcut_view(),
                                    None => View::List,
                                };
                                this.quick_replies_go(back, window, cx);
                            })),
                    )
                    .child(
                        Button::new("quick-replies-name-save")
                            .label(tr(keys::SETTINGS_SAVE))
                            .primary()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.submit_quick_reply_name(window, cx);
                            })),
                    ),
            ))
    }

    /// The shortcut screen a rename started from (the list when unknown).
    fn quick_replies_shortcut_view(&self) -> View {
        let Some(View::Name {
            rename_of: Some(id),
        }) = self
            .dialogs
            .quick_replies_dialog
            .as_ref()
            .map(|d| d.view.clone())
        else {
            return View::List;
        };
        match self
            .session()
            .and_then(|s| s.settings.quick_replies.shortcuts.get(&id))
        {
            Some(shortcut) => View::Shortcut {
                name: shortcut.name.clone(),
                id: Some(id),
            },
            None => View::List,
        }
    }

    /// One shortcut as mokaGram draws it: a small chat. Its messages are
    /// outgoing bubbles on the chat background (an empty card when there
    /// are none), and a round composer sits below.
    fn quick_replies_shortcut_body(
        &mut self,
        name: String,
        id: Option<i32>,
        premium: bool,
        state: &QuickRepliesDialog,
        cx: &mut Context<Self>,
    ) -> Div {
        use crate::ui::chat_theme;
        let muted = cx.theme().muted_foreground;
        let messages = id
            .and_then(|id| {
                self.session()
                    .map(|s| s.settings.quick_replies.messages_of(id).to_vec())
            })
            .unwrap_or_default();
        let editing = state.pane.stage.editing();
        let message_limit = self.session().map_or(qr::MESSAGES_MAX, |s| {
            s.settings.quick_replies.message_limit()
        });
        let full = messages.len() >= message_limit && editing.is_none();
        let chat_bg: Hsla = match self.theme_wallpaper() {
            Some(crate::ui::wallpaper::Wallpaper::Solid(color)) => rgb(color).into(),
            _ => chat_theme::bg_deep().into(),
        };
        let mut area = div()
            .flex()
            .flex_col()
            .gap_1()
            .min_h(px(300.))
            .p_3()
            .rounded(px(16.))
            .bg(chat_bg);
        if messages.is_empty() {
            area = area.justify_center().items_center().child(
                div()
                    .w(px(264.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .p_4()
                    .rounded(px(16.))
                    .bg(chat_theme::bg_bubble_incoming())
                    .text_center()
                    .child(div().text_size(px(44.)).line_height(px(52.)).child("💬"))
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .child(tr(keys::REPLIES_ADD_TITLE)),
                    )
                    .child(div().text_size(px(13.)).child(tr_with(
                        keys::Q_OPS_QUICK_REPLY_EMPTY_ABOUT,
                        &[("name", &name)],
                    ))),
            );
        } else {
            area = area.justify_end();
        }
        let (bubble, on_bubble) = (
            crate::ui::bubble_theme::outgoing_bubble_color(None),
            chat_theme::text_on_fill(),
        );
        for (index, message) in messages.iter().enumerate() {
            let message_id = message.id;
            let text = message.text.clone();
            let can_edit = premium && message.is_editable_text();
            let mut tools = div()
                .flex()
                .gap_1()
                .opacity(0.)
                .group_hover("quick-reply-row", |s| s.opacity(1.));
            if can_edit {
                tools = tools.child(
                    Button::new(("quick-reply-edit", index as u64))
                        .icon(IconName::Pencil)
                        .ghost()
                        .xsmall()
                        .tooltip(tr(keys::Q_OPS_EDIT_MESSAGE))
                        .accessibility_label(tr(keys::Q_OPS_EDIT_MESSAGE))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.begin_quick_reply_edit(message_id, text.clone(), window, cx);
                        })),
                );
            }
            if let (true, Some(shortcut_id)) = (premium, id) {
                tools = tools.child(
                    Button::new(("quick-reply-delete", index as u64))
                        .icon(IconName::Trash)
                        .ghost()
                        .xsmall()
                        .tooltip(tr(keys::Q_OPS_DELETE_MESSAGE))
                        .accessibility_label(tr(keys::Q_OPS_DELETE_MESSAGE))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.delete_quick_reply_message(shortcut_id, message_id, cx);
                        })),
                );
            }
            area = area.child(
                div()
                    .id(("quick-reply-message", index as u64))
                    .group("quick-reply-row")
                    .flex()
                    .justify_end()
                    .items_center()
                    .gap_1()
                    .child(tools)
                    .child({
                        let picture = self.quick_reply_picture(message, cx);
                        let line = match (&picture, message.text.is_empty()) {
                            (Some(_), true) => None,
                            (Some(_), false) => Some(message.text.clone()),
                            (None, _) => Some(message.summary()),
                        };
                        let picture_free = picture.is_none();
                        div()
                            .max_w(px(280.))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .when(!picture_free, |b| b.p_1())
                            .rounded(px(16.))
                            .bg(bubble)
                            .text_color(on_bubble)
                            .text_sm()
                            .when(editing == Some(message_id), |b| {
                                b.border_2().border_color(cx.theme().ring)
                            })
                            .children(picture)
                            .children(line.map(|line| {
                                div()
                                    .when(picture_free, |d| d.px_3().py_1p5())
                                    .when(!picture_free, |d| d.px_2().py_1())
                                    .child(line)
                            }))
                    }),
            );
        }
        let confirm = matches!(state.pane.stage, super::PaneStage::ConfirmDelete { .. });
        let mut body = div().flex().flex_col().gap_2().child(area);
        if confirm {
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .child(tr(keys::Q_OPS_DELETE_WITH_ALL_MESSAGES)),
                    )
                    .child(
                        Button::new("quick-replies-delete-cancel")
                            .label(tr(keys::CANCEL))
                            .ghost()
                            .small()
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(d) = this.quick_replies_mut() {
                                    d.pane.stage = super::PaneStage::Editing {
                                        editing: d.pane.stage.editing(),
                                    };
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("quick-replies-delete-shortcut")
                            .label(tr(keys::Q_OPS_DELETE_SHORTCUT))
                            .danger()
                            .small()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.delete_quick_reply_shortcut(window, cx);
                            })),
                    ),
            );
        }
        if editing.is_some() {
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .text_size(px(13.))
                    .text_color(cx.theme().primary)
                    .child(crate::ui::pressable::row_icon(IconName::Pencil))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(tr(keys::Q_OPS_EDITING_A_MESSAGE)),
                    )
                    .child(
                        Button::new("quick-replies-edit-cancel")
                            .icon(IconName::X)
                            .ghost()
                            .xsmall()
                            .tooltip(tr(keys::Q_OPS_CANCEL_EDIT))
                            .accessibility_label(tr(keys::Q_OPS_CANCEL_EDIT))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.cancel_quick_reply_edit(window, cx);
                            })),
                    ),
            );
        }
        body = body.child(
            div()
                .flex()
                .items_end()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .px_3()
                        .py_1()
                        .rounded(px(22.))
                        .bg(cx.theme().secondary)
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            Button::new("quick-replies-attach")
                                .icon(IconName::Paperclip)
                                .ghost()
                                .small()
                                .tooltip(tr(keys::ATTACH_PHOTO_OR_VIDEO))
                                .accessibility_label(tr(keys::ATTACH_PHOTO_OR_VIDEO))
                                .disabled(!premium || full || editing.is_some())
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.pick_quick_reply_media(window, cx);
                                })),
                        )
                        .child(
                            div().flex_1().min_w_0().child(
                                Textarea::new(&state.text_input)
                                    .appearance(false)
                                    .aria_label(tr(keys::Q_OPS_QUICK_REPLY_MESSAGE)),
                            ),
                        )
                        .child(self.quick_reply_emoji_toggle(!premium || full, cx)),
                )
                .child(
                    Button::new("quick-replies-message-save")
                        .icon(IconName::Send)
                        .primary()
                        .rounded(ButtonRounded::Size(px(22.)))
                        .w(px(44.))
                        .h(px(44.))
                        .tooltip(if editing.is_some() {
                            tr(keys::SETTINGS_SAVE)
                        } else {
                            tr(keys::Q_OPS_ADD)
                        })
                        .accessibility_label(if editing.is_some() {
                            tr(keys::SETTINGS_SAVE)
                        } else {
                            tr(keys::Q_OPS_ADD)
                        })
                        .disabled(!premium || full)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.submit_quick_reply_text(window, cx);
                        })),
                ),
        );
        if full {
            body = body.child(div().text_xs().text_color(muted).child(tr_with(
                keys::Q_OPS_A_SHORTCUT_CAN_HAVE_MESSAGES,
                &[("message_limit", &message_limit.to_string())],
            )));
        }
        body
    }

    /// The ⋮ beside a shortcut's title: rename it, or delete it.
    fn quick_replies_menu(
        &self,
        id: Option<i32>,
        premium: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let owner = cx.entity();
        Button::new("quick-replies-menu")
            .icon(IconName::EllipsisVertical)
            .ghost()
            .rounded(ButtonRounded::Size(px(18.)))
            .accessibility_label(tr(keys::Q_CHAT_MORE))
            .dropdown_menu(move |menu, _, _| {
                let rename = owner.clone();
                let delete = owner.clone();
                menu.when(premium && id.is_some(), |menu| {
                    menu.item(PopupMenuItem::new(tr(keys::REPLIES_EDIT_TITLE)).on_click(
                        move |_, window, cx| {
                            rename.update(cx, |this, cx| {
                                if let Some(id) = id {
                                    this.quick_replies_go(
                                        View::Name {
                                            rename_of: Some(id),
                                        },
                                        window,
                                        cx,
                                    );
                                }
                            });
                        },
                    ))
                })
                .item(
                    PopupMenuItem::new(tr(keys::Q_OPS_DELETE_SHORTCUT)).on_click(
                        move |_, window, cx| {
                            delete.update(cx, |this, cx| {
                                this.delete_quick_reply_shortcut(window, cx)
                            });
                        },
                    ),
                )
            })
            .into_any_element()
    }

    pub(in crate::ui) fn build_quick_replies_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::QuickReplies, |this, _, cx| {
                this.close_quick_replies(cx);
            });
        app.update(cx, |this, cx| {
            this.ask_quick_reply_pictures();
            let Some(state) = this.dialogs.quick_replies_dialog.clone() else {
                return dialog.on_close(on_close);
            };
            let premium = this.session().is_some_and(|s| s.my_is_premium());
            let mut menu = None;
            let (title, mut body) = match state.view.clone() {
                View::List => (
                    tr(keys::BUSINESS_SUBTITLE_QUICK_REPLIES).to_string(),
                    this.quick_replies_list_body(premium, cx),
                ),
                View::Name { rename_of } => (
                    if rename_of.is_some() {
                        tr(keys::REPLIES_EDIT_TITLE).to_string()
                    } else {
                        tr(keys::REPLIES_ADD_TITLE).to_string()
                    },
                    this.quick_replies_name_body(rename_of, &state, cx),
                ),
                View::Shortcut { name, id } => {
                    // The server's name wins once it is known.
                    let shown = id
                        .and_then(|id| {
                            this.session()
                                .and_then(|s| s.settings.quick_replies.shortcuts.get(&id))
                                .map(|s| s.name.clone())
                        })
                        .unwrap_or_else(|| name.clone());
                    menu = Some(this.quick_replies_menu(id, premium, cx));
                    (
                        format!("/{shown}"),
                        this.quick_replies_shortcut_body(shown, id, premium, &state, cx),
                    )
                }
            };
            let server_error = this
                .session()
                .and_then(|s| s.settings.quick_replies.error.clone());
            let danger = cx.theme().danger;
            let error = state.pane.error.clone().or(server_error);
            if let Some(line) = error {
                body = body.child(div().text_xs().text_color(danger).child(line));
            }
            let in_list = state.view == View::List;
            let back_to_business = in_list && state.back_to_business;
            let content = div()
                .flex()
                .flex_col()
                .gap_3()
                .child(body)
                .into_any_element();
            let content = Rc::new(Cell::new(Some(content)));
            dialog
                .overlay(true)
                .title(crate::ui::shell::dialog_title_with_action(
                    crate::ui::shell::dialog_heading(title),
                    menu,
                    !in_list || back_to_business,
                ))
                .content(crate::ui::shell::scrollable_dialog_content(
                    move |slot, _, _| {
                        let body = content.take().unwrap_or_else(|| div().into_any_element());
                        slot.child(body)
                    },
                ))
                // mokaGram: no Back/Close buttons below; the arrow goes up
                // (to the list, or to Business it was opened from).
                .when(!in_list || back_to_business, |dialog| {
                    dialog.on_back(cx.listener(move |this, _, window, cx| {
                        if back_to_business {
                            this.close_quick_replies(cx);
                            this.open_business(window, cx);
                        } else {
                            this.quick_replies_go(View::List, window, cx);
                        }
                    }))
                })
                .on_close(on_close)
        })
    }
}

crate::ui::shell::register_dialogs! {
    QuickReplies => DialogSpec::new(
        5437,
        |app| app.dialogs.quick_replies_dialog.is_some(),
        QiroApp::build_quick_replies_dialog,
    )
    .close(|app, _, cx| app.close_quick_replies(cx)),
}
