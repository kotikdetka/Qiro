//! The forward box: a modal chat chooser for the selected messages.
//!
//! mokaGram's `ShowForwardMessagesBox` (window/window_peer_menu.cpp): the
//! title, a search card, the folder tabs, Saved Messages first and one row
//! per chat. A click takes the chat at once; a right click ticks it, and
//! then clicks tick more, a comment field slides in and Send appears. The
//! right click on Send holds the forward options, send without sound and
//! schedule. See `docs/decisions/forward-box.md`.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::chat_row::{chat_avatar, saved_messages_avatar};
use super::chrome::person_row::{PERSON_AVATAR, avatar_with_check, person_lines};
use super::chrome::pills::{active_pill, light_pill, pill_row};
use super::folder_tabs::FolderSlotKind;
use super::pressable::PressableDiv;
use super::scheduled::ScheduleTarget;
use super::shell::{DialogKind, QiroShell};
use super::surface_reveal::{self, Attached, slide_open};
use gpui_kit::assets::IconName;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::input::Textarea;
use gpui_kit::component::menu::{ContextMenuExt, PopupMenu, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr, tr_with};
use qiro::schedule::ScheduleKind;
use qiro::share_box::ShareSend;
use std::path::PathBuf;

/// `boxWideWidth`.
pub(super) const BOX_WIDTH: f32 = 364.;
/// `peerListBoxItem`: 56 tall, a 42 photo, 16 to the name.
const ROW_HEIGHT: f32 = 56.;
const ROW_GAP: f32 = 16.;
/// `boxMaxListHeight`: the list is as tall as its chats, between this and
/// three times this (`PeerListBox::prepare`).
const LIST_HEIGHT: f32 = 492.;
/// The fewest rows the list keeps in a short window.
const MIN_ROWS: f32 = 3.;
/// Room the title, search, tabs, comment, footer and the window's edge
/// take around the list.
const CHROME_HEIGHT: f32 = 330.;
/// A row's hover and check fill: Qiro's pill, min(h/2, 16).
const ROW_PILL: f32 = 16.;
const SEARCH_HEIGHT: f32 = 40.;
const COLUMN_GAP: Pixels = px(8.);

/// One chat a chooser offers, already resolved for drawing.
pub(super) struct DestRow {
    pub(super) id: ChatId,
    title: String,
    saved: bool,
    photo: Option<PathBuf>,
    status: Option<(String, bool)>,
    checked: bool,
}

/// What a click on a chooser row does.
#[derive(Clone, Copy)]
pub(super) enum RowPick {
    /// Forward there, or tick the chat once something is ticked.
    Forward,
    /// Take the reply to this chat ("Reply in Another Chat").
    Reply,
    /// Put a shared link into this chat's composer (the share chooser).
    ShareLink,
}

/// The list height for `rows` chats in a window `viewport` tall.
pub(super) fn list_height(viewport: Pixels, rows: usize) -> Pixels {
    let room = (f32::from(viewport) - CHROME_HEIGHT).max(MIN_ROWS * ROW_HEIGHT);
    px((rows as f32 * ROW_HEIGHT)
        .clamp(LIST_HEIGHT, LIST_HEIGHT * 3.)
        .min(room))
}

/// The frame of a chat chooser: centred, the title on the left, no close
/// button.
pub(super) fn chooser_dialog(dialog: Dialog, title: impl Into<SharedString>) -> Dialog {
    box_frame(dialog, title, 14.)
}

/// The box itself, its content `side` from its edges.
pub(super) fn box_frame(dialog: Dialog, title: impl Into<SharedString>, side: f32) -> Dialog {
    dialog
        .overlay(true)
        .w(px(BOX_WIDTH))
        .px(px(side))
        .pt(px(8.))
        .pb(px(14.))
        .centered()
        .close_button(false)
        .title(
            // `boxTitleHeight` 48, `boxTitlePosition` (24, 13).
            div()
                .w_full()
                .pl(px(24. - side))
                .h(px(32.))
                .flex()
                .items_center()
                .text_size(px(16.))
                .font_semibold()
                .child(super::shell::dialog_heading(title)),
        )
}

/// What the list says with nothing to show.
pub(super) fn chooser_empty(text: &'static str, cx: &App) -> Div {
    div()
        .h(px(100.))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(13.))
        .text_color(cx.theme().muted_foreground)
        .child(text)
}

/// One chat of a chooser: userpic, name and status line.
pub(super) fn chooser_row(row: DestRow, pick: RowPick, cx: &mut Context<QiroApp>) -> AnyElement {
    let selected_fill = cx.theme().primary.opacity(0.10);
    let id = row.id;
    let shown_title = if row.saved {
        tr(keys::SAVED_MESSAGES).to_string()
    } else {
        row.title.clone()
    };
    let label = match pick {
        RowPick::Forward => format!(
            "{shown_title}, {}",
            if row.checked {
                tr(keys::Q_OPS_SELECTED)
            } else {
                tr(keys::Q_OPS_NOT_SELECTED)
            }
        ),
        RowPick::Reply => tr_with(keys::FORUM_REPLY_IN, &[("topic", &shown_title)]),
        RowPick::ShareLink => shown_title.clone(),
    };
    let pic = if row.saved {
        saved_messages_avatar(PERSON_AVATAR)
    } else {
        chat_avatar(&row.title, row.photo.as_deref(), PERSON_AVATAR).into_any_element()
    };
    let pic = avatar_with_check(
        ("forward-check-pop", id.0 as u64),
        pic,
        PERSON_AVATAR,
        row.checked,
        cx,
    );
    let (status, online) = row.status.unwrap_or_default();
    let owner = cx.entity().downgrade();
    let row_view = div()
        .id((
            match pick {
                RowPick::Forward => "forward-dest",
                RowPick::Reply => "reply-dest",
                RowPick::ShareLink => "share-link-dest",
            },
            id.0 as u64,
        ))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(ROW_GAP))
        .h(px(ROW_HEIGHT))
        .px_2()
        .rounded(px(ROW_PILL))
        .role(gpui_kit::Role::Button)
        .aria_label(label)
        .tab_index(0)
        .when(row.checked, |this| this.bg(selected_fill))
        .pressable(cx.theme())
        .on_click(cx.listener(move |this, _, window, cx| match pick {
            RowPick::Forward => this.pick_share_destination(id, window, cx),
            RowPick::Reply => {
                this.choose_reply_chat(id, window, cx);
                this.close_kit_dialog_if_done(DialogKind::ReplyElsewhere, window, cx);
            }
            RowPick::ShareLink => {
                this.choose_share_chat(id, cx);
                this.close_kit_dialog_if_done(DialogKind::DeepLinkShare, window, cx);
            }
        }))
        .child(pic)
        .child(person_lines(shown_title, status, online, cx));
    if !matches!(pick, RowPick::Forward) || row.checked {
        return row_view.into_any_element();
    }
    // The way into choosing several (`lng_bot_choose_chat`).
    row_view
        .context_menu(move |menu, _, _| {
            let owner = owner.clone();
            menu.item(
                PopupMenuItem::new(tr(keys::BOT_CHOOSE_CHAT)).on_click(move |_, _, cx| {
                    let _ = owner.update(cx, |this, cx| {
                        if !this.share.is_ticked(id) {
                            this.toggle_share_destination(id, cx);
                        }
                    });
                }),
            )
        })
        .into_any_element()
}

impl QiroApp {
    /// The chooser's search field with its magnifier.
    pub(super) fn chooser_search(&self, label: &'static str, cx: &App) -> Div {
        let muted = cx.theme().muted_foreground;
        div()
            .relative()
            .flex()
            .items_center()
            .child(crate::ui::chrome::list_parts::search_field(
                Textarea::new(&self.share.search_input)
                    .aria_label(label)
                    .w_full()
                    .pl(px(34.))
                    .h(px(SEARCH_HEIGHT)),
                self.chrome_metrics(),
            ))
            .child(
                div()
                    .absolute()
                    .left(px(12.))
                    .top_0()
                    .bottom_0()
                    .flex()
                    .items_center()
                    .child(Icon::new(IconName::Search).size(px(16.)).text_color(muted)),
            )
    }

    /// The chats a chooser lists for the typed query, ready to draw.
    pub(super) fn chooser_rows(&self, query: &str) -> Vec<DestRow> {
        let Some(session) = self.session() else {
            return Vec::new();
        };
        let roots = self.media_display_roots();
        let mut rows: Vec<DestRow> = self
            .share_box_chats(session, query)
            .into_iter()
            .map(|chat| DestRow {
                id: chat.id,
                title: chat.title.clone(),
                saved: session.is_saved_messages(chat.id),
                photo: session
                    .chat_photo_path(chat.id)
                    .and_then(|path| qiro::local_path::sandboxed_display_path(path, &roots)),
                status: session.share_row_status(chat),
                checked: self.share.is_ticked(chat.id),
            })
            .collect();
        // Saved Messages leads every chooser, as in Telegram.
        if let Some(ix) = rows.iter().position(|row| row.saved) {
            let saved = rows.remove(ix);
            rows.insert(0, saved);
        }
        rows
    }

    /// The folder tabs over the list: only with folders, and not while a
    /// search looks through everything.
    fn forward_folder_strip(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let current = self.share.forward.folder();
        let slots: Vec<_> = self
            .folder_slots()
            .into_iter()
            .filter_map(|slot| match slot.kind {
                FolderSlotKind::All => Some((None, slot.name)),
                FolderSlotKind::Folder(id) => Some((Some(id), slot.name)),
                FolderSlotKind::Unread | FolderSlotKind::Archived => None,
            })
            .collect();
        if slots.len() < 2 {
            return None;
        }
        let chips: Vec<AnyElement> = slots
            .into_iter()
            .map(|(folder, name)| {
                self.filter_chip(
                    ("forward-folder", folder.map_or(0, |id| id as u64 + 1)),
                    &name,
                    folder == current,
                    move |this, _, cx| {
                        this.share.forward.set_folder(folder);
                        cx.notify();
                    },
                    cx,
                )
                .into_any_element()
            })
            .collect();
        Some(
            div()
                .id("forward-folders")
                .flex()
                .flex_none()
                .gap(px(4.))
                .px_1()
                .overflow_x_scroll()
                .children(chips)
                .into_any_element(),
        )
    }

    /// The search card, the folder tabs, the list, and the comment field
    /// once a chat is ticked.
    fn forward_box_body(&mut self, viewport: Pixels, cx: &mut Context<Self>) -> AnyElement {
        if self
            .chat_ui
            .schedule_picker
            .as_ref()
            .is_some_and(|picker| picker.target == ScheduleTarget::Share)
        {
            // Schedule is a step of the box, not a second dialog over it.
            return self.schedule_popup(cx);
        }
        let query = self.share.search_input.read(cx).value().to_string();
        let rows = self.chooser_rows(&query);
        let (total, searching) = self.session().map_or((0, false), |s| {
            (
                s.share_destinations("").len(),
                s.messages.share_search.is_searching(),
            )
        });
        let strip = query
            .trim()
            .is_empty()
            .then(|| self.forward_folder_strip(cx))
            .flatten();
        // A folder's list has its own scroll, so another tab starts at its
        // top.
        let list = div()
            .id((
                "forward-dest-list",
                self.share
                    .forward
                    .folder()
                    .map_or(0, |folder| folder as u64 + 1),
            ))
            .flex()
            .flex_col()
            .h(list_height(viewport, total))
            .overflow_y_scroll();
        let list = if rows.is_empty() {
            list.child(chooser_empty(
                if searching {
                    tr(keys::Q_OPS_SEARCHING)
                } else {
                    tr(keys::BOT_CHATS_NOT_FOUND)
                },
                cx,
            ))
        } else {
            list.children(
                rows.into_iter()
                    .map(|row| chooser_row(row, RowPick::Forward, cx))
                    .collect::<Vec<_>>(),
            )
        };
        div()
            .flex()
            .flex_col()
            .gap(COLUMN_GAP)
            .child(self.chooser_search(tr(keys::Q_OPS_SEARCH_FORWARDING_DESTINATIONS), cx))
            .children(strip)
            .child(list)
            .children(self.forward_comment_slot(cx))
            .into_any_element()
    }

    /// The comment, sliding in with the first tick and out with the last.
    fn forward_comment_slot(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let now = surface_reveal::now();
        let ticked = (self.share.tick_count() > 0).then_some(());
        let animate = surface_reveal::animate(cx);
        let presence = &mut self.frame.surfaces.forward_comment;
        let drawn = presence.follow(ticked, 0, animate, now);
        if presence.moving(now) {
            self.request_animation_tick(60, cx);
        }
        let drawn = drawn?;
        let field = super::chrome::list_parts::search_field(
            Textarea::new(&self.share.comment_input)
                .aria_label(tr(keys::Q_OPS_COMMENT))
                .w_full(),
            self.chrome_metrics(),
        );
        Some(slide_open(
            field.into_any_element(),
            drawn.shown,
            self.frame.surfaces.forward_comment_size.height.clone(),
            px(SEARCH_HEIGHT),
            COLUMN_GAP,
            Attached::Bottom,
        ))
    }

    /// Cancel, and Send once a chat is ticked. A box the viewer opened at
    /// a video's position also copies the link to it.
    fn forward_box_footer(&self, owner: WeakEntity<Self>, cx: &mut Context<Self>) -> AnyElement {
        let copy = self.share.forward.has_share_at().then(|| {
            light_pill("forward-box-copy-link", tr(keys::CONTEXT_COPY_LINK), cx)
                .on_click(cx.listener(|this, _, _, cx| this.share_copy_link(cx)))
        });
        let send =
            (self.share.tick_count() > 0).then(|| {
                div()
                    .id("share-send-wrap")
                    .child(active_pill("share-send", tr(keys::SHARE_CONFIRM)).on_click(
                        cx.listener(|this, _, window, cx| {
                            this.submit_share(ShareSend::Normal, window, cx);
                            this.close_kit_dialog_if_done(DialogKind::ForwardBox, window, cx);
                        }),
                    ))
                    .context_menu(self.forward_send_menu(owner))
            });
        pill_row()
            .children(copy)
            .when(self.share.forward.has_share_at(), |row| {
                row.child(div().flex_1())
            })
            .child(
                light_pill("forward-box-cancel", tr(keys::CANCEL), cx).on_click(cx.listener(
                    |this, _, window, cx| {
                        this.close_forward_picker(window, cx);
                        this.close_kit_dialog_if_done(DialogKind::ForwardBox, window, cx);
                    },
                )),
            )
            .children(send)
            .into_any_element()
    }

    /// The right click on Send: the forward options, then without sound
    /// and later.
    fn forward_send_menu(
        &self,
        owner: WeakEntity<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
        let multiple = self.forward_draft().is_some_and(|d| d.count() > 1);
        let (send_copy, remove_caption) = self
            .share
            .forward
            .draft()
            .map_or((false, false), |d| (d.send_copy, d.remove_caption));
        let single_saved = self
            .share
            .single_tick()
            .and_then(|id| self.session().map(|s| s.is_saved_messages(id)))
            .unwrap_or(false);
        let schedule_label = match ScheduleKind::for_saved_messages(single_saved) {
            ScheduleKind::Reminder => tr(keys::Q_OPS_REMIND_ME),
            ScheduleKind::Schedule => tr(keys::Q_OPS_SCHEDULE),
        };
        let (hide_names, hide_captions) = if multiple {
            (
                tr(keys::Q_OPS_HIDE_SENDER_NAMES),
                tr(keys::Q_OPS_HIDE_CAPTIONS),
            )
        } else {
            (
                tr(keys::Q_OPS_HIDE_SENDER_NAME),
                tr(keys::Q_OPS_HIDE_CAPTION),
            )
        };
        move |menu, _, _| {
            let act = |run: fn(&mut QiroApp, &mut Window, &mut Context<QiroApp>)| {
                let owner = owner.clone();
                move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                    let _ = owner.update(cx, |this, cx| run(this, window, cx));
                }
            };
            menu.item(
                PopupMenuItem::new(hide_names)
                    .checked(send_copy)
                    .on_click(act(|this, _, cx| {
                        let on = this.share.forward.draft().is_some_and(|d| d.send_copy);
                        this.set_forward_send_copy(!on, cx);
                    })),
            )
            .item(
                PopupMenuItem::new(hide_captions)
                    .checked(remove_caption)
                    .on_click(act(|this, _, cx| this.toggle_forward_remove_caption(cx))),
            )
            .separator()
            .item(
                PopupMenuItem::new(tr(keys::Q_OPS_SEND_WITHOUT_SOUND)).on_click(act(
                    |this, window, cx| {
                        this.submit_share(ShareSend::Silent, window, cx);
                        this.close_kit_dialog_if_done(DialogKind::ForwardBox, window, cx);
                    },
                )),
            )
            .item(
                PopupMenuItem::new(schedule_label).on_click(act(|this, window, cx| {
                    this.open_schedule_picker(ScheduleTarget::Share, window, cx);
                })),
            )
        }
    }

    pub(super) fn build_forward_box_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::ForwardBox, |this, window, cx| {
                this.close_forward_picker(window, cx);
            });
        let owner = app.downgrade();
        let scheduling = app
            .read(cx)
            .chat_ui
            .schedule_picker
            .as_ref()
            .is_some_and(|picker| picker.target == ScheduleTarget::Share);
        let footer = (!scheduling)
            .then(|| app.update(cx, |this, cx| this.forward_box_footer(owner.clone(), cx)));
        let body_app = app.clone();
        let dialog =
            chooser_dialog(dialog, tr(keys::FORWARD_CHOOSE)).content(move |content, window, cx| {
                let viewport = window.viewport_size().height;
                let body = body_app.update(cx, |this, cx| {
                    if this.share.forward.take_first_draw() {
                        let search = this.share.search_input.clone();
                        window.defer(cx, move |window, cx| {
                            search.update(cx, |input, cx| input.focus(window, cx));
                        });
                    }
                    this.forward_box_body(viewport, cx)
                });
                content.child(body)
            });
        let dialog = match footer {
            Some(footer) => dialog.footer(footer),
            None => dialog,
        };
        dialog.on_close(on_close)
    }
}

crate::ui::shell::register_dialogs! {
    /// The forward box over the window (tdesktop `ShowForwardMessagesBox`).
    ForwardBox => DialogSpec::new(
        2930,
        |app| app.share.forward.picker_open() && app.forward_draft().is_some(),
        QiroApp::build_forward_box_dialog,
    )
    .per_window()
    .close(|app, window, cx| app.close_forward_picker(window, cx)),
}

#[cfg(test)]
mod tests {
    use super::list_height;
    use gpui_kit::px;

    #[test]
    fn the_list_is_as_tall_as_its_chats_within_the_window() {
        assert_eq!(list_height(px(1000.), 2), px(492.));
        assert_eq!(list_height(px(1000.), 10), px(560.));
        assert_eq!(list_height(px(1000.), 200), px(670.));
        assert_eq!(list_height(px(3000.), 200), px(1476.));
        assert_eq!(list_height(px(300.), 200), px(168.));
    }
}
