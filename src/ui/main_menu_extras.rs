//! Main menu entries beyond the basics (tdesktop `window_main_menu.cpp`):
//! Set Emoji Status, My Stories, and the My Groups / My Channels lists
//! (`window_main_menu_helpers.cpp` `AddMyChannelsBox`). The emoji status
//! selector it opens lives in `media_panel/status.rs`.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::chat_list_state::MyChats;
use super::folder_share::finish_dialog;
use super::shell::{DialogKind, QiroShell};
use crate::ui::status_note::StatusNote;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr};
use qiro::local_path::sandboxed_display_path;
use qiro::main_menu::{emoji_status_label, is_my_created_chat};
use qiro::telegram::envelope::ChatKind;

/// One row of the My Groups / My Channels list.
struct MyChatRow {
    id: ChatId,
    title: String,
    /// Subscribers / members when known, else the chat kind.
    subtitle: String,
    photo: Option<std::path::PathBuf>,
}

impl QiroApp {
    /// The menu's emoji status entry text, from the account's current status.
    pub(super) fn emoji_status_menu_label(&self) -> &'static str {
        let has_status = self
            .session()
            .and_then(|s| s.my_user_id.and_then(|id| s.user(id)))
            .is_some_and(|u| u.emoji_status_id != 0);
        emoji_status_label(has_status)
    }

    /// Set Emoji Status: opens the status selector under the menu, or
    /// the Premium preview when the account has no Premium (tdesktop
    /// `MainMenu::chooseEmojiStatus`).
    pub(super) fn open_emoji_status_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.session().is_some_and(|s| s.my_is_premium()) {
            self.open_premium_at(qiro::premium_hub::PremiumFeature::EmojiStatus, cx);
            return;
        }
        self.open_status_selector(point(px(8.), px(52.)), window, cx);
    }

    /// The one closer of the My Groups / My Channels box.
    pub(super) fn close_my_chats(&mut self) {
        self.chat_list.my_chats = Default::default();
    }

    pub(super) fn open_my_chats(&mut self, channels: bool, cx: &mut Context<Self>) {
        self.chat_list.my_chats = if channels {
            MyChats::Channels
        } else {
            MyChats::Groups
        };
        self.open_box(DialogKind::MyChats);
        cx.notify();
    }

    /// Set `id` as the status for `secs` (`0` keeps it until removed);
    /// `None` removes the status. A collectible goes out as its gift.
    /// `false`: nothing was sent (another change is out, or it failed).
    pub(super) fn change_emoji_status_for(
        &mut self,
        id: Option<i64>,
        secs: i32,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Some(live) = self.live.as_mut() {
            let collectible = id.is_some_and(|id| {
                live.driver
                    .session
                    .stickers
                    .emoji
                    .upgraded_gift_statuses()
                    .iter()
                    .any(|s| {
                        s.gift
                            .as_ref()
                            .is_some_and(|g| g.model_custom_emoji_id == id)
                    })
            });
            let sent = match id {
                Some(id) if collectible => live.driver.change_collectible_emoji_status(id, secs),
                _ => live.driver.change_emoji_status(id, secs),
            };
            let out = matches!(sent, Ok(Some(_)));
            self.set_note(match sent {
                Ok(Some(_)) => StatusNote::silent(tr(keys::Q_MISC_UPDATING_EMOJI_STATUS)),
                Ok(None) => StatusNote::silent(tr(keys::Q_MISC_AN_EMOJI_STATUS_IS_ALREADY)),
                Err(_) => StatusNote::error(tr(keys::Q_MISC_COULD_NOT_UPDATE_EMOJI_STATUS)),
            });
            cx.notify();
            return out;
        }
        let Some(session) = self.demo_session.as_mut() else {
            return false;
        };
        // The offline demo accepts the change the way TDLib would.
        if let Some(me) = session.my_user_id
            && let Some(user) = session.users.get_mut(&me)
        {
            user.emoji_status_id = id.unwrap_or(0);
            user.emoji_status_until = id.map(|_| 0);
        }
        cx.notify();
        true
    }

    fn my_chat_rows(&self, channels: bool) -> Vec<MyChatRow> {
        let roots = self.media_display_roots();
        let Some(session) = self.session() else {
            return Vec::new();
        };
        let mut rows: Vec<_> = session
            .chats
            .values()
            .filter(|c| is_my_created_chat(c, channels))
            .map(|c| {
                let channel = matches!(
                    c.kind,
                    ChatKind::Supergroup {
                        is_channel: true,
                        ..
                    }
                );
                let count = session.group_member_counts(c).map_or(0, |(m, _)| m);
                let subtitle = if count > 0 {
                    qiro::lang::trn_decimal(
                        if channel {
                            keys::CHAT_STATUS_SUBSCRIBERS
                        } else {
                            keys::CHAT_STATUS_MEMBERS
                        },
                        i64::from(count),
                    )
                } else {
                    match c.kind {
                        _ if channel => tr(keys::Q_MISC_CHANNEL),
                        ChatKind::Supergroup { .. } => tr(keys::Q_MISC_SUPERGROUP),
                        _ => tr(keys::Q_MISC_GROUP),
                    }
                    .to_string()
                };
                MyChatRow {
                    id: c.id,
                    title: c.title.clone(),
                    subtitle,
                    photo: session
                        .chat_photo_path(c.id)
                        .and_then(|path| sandboxed_display_path(path, &roots)),
                }
            })
            .collect();
        rows.sort_by_key(|r| r.title.to_lowercase());
        rows
    }

    pub(super) fn build_my_chats_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close = QiroShell::on_close_kind(app, shell, DialogKind::MyChats, |this, _, cx| {
            this.close_my_chats();
            cx.notify();
        });
        app.update(cx, |this, cx| {
            let channels = this.chat_list.my_chats == MyChats::Channels;
            let rows = this.my_chat_rows(channels);
            let muted = cx.theme().muted_foreground;
            let hover = cx.theme().foreground.opacity(0.06);
            let mut body = div().id("my-chats").flex().flex_col().gap_0p5();
            if rows.is_empty() {
                body = body.child(div().text_sm().text_color(muted).child(if channels {
                    tr(keys::Q_MISC_YOU_HAVE_NOT_CREATED_ANY)
                } else {
                    tr(keys::Q_MISC_YOU_HAVE_NOT_CREATED_ANY_2)
                }));
            }
            for row in rows {
                let chat_id = row.id;
                // Forward-chooser row: avatar, title, count (Qiro).
                body = body.child(
                    div()
                        .id(SharedString::from(format!("my-chat-{}", chat_id.0)))
                        .flex()
                        .items_center()
                        .gap_3()
                        .h(px(56.))
                        .px_2()
                        .rounded(px(12.))
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .child(crate::ui::chat_row::chat_avatar(
                            &row.title,
                            row.photo.as_deref(),
                            42.,
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .flex_1()
                                .child(
                                    div()
                                        .text_size(px(15.))
                                        .font_semibold()
                                        .truncate()
                                        .child(row.title),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(muted)
                                        .truncate()
                                        .child(row.subtitle),
                                ),
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.close_my_chats();
                            this.select_listed_chat(chat_id, window, cx);
                            this.close_kit_dialog_if_done(DialogKind::MyChats, window, cx);
                        })),
                );
            }
            let footer = div().flex().justify_end().child(
                Button::new("my-chats-close")
                    .label(tr(keys::CLOSE))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.close_my_chats();
                        cx.notify();
                        this.close_kit_dialog_if_done(DialogKind::MyChats, window, cx);
                    })),
            );
            finish_dialog(
                dialog,
                if channels {
                    tr(keys::Q_MISC_MY_CHANNELS)
                } else {
                    tr(keys::Q_MISC_MY_GROUPS)
                }
                .to_string(),
                body.into_any_element(),
                Some(footer.into_any_element()),
                on_close,
            )
        })
    }
}

crate::ui::shell::register_dialogs! {
    /// The main menu's My Groups / My Channels list.
    MyChats => DialogSpec::new(
        1410,
        |app| app.chat_list.my_chats != MyChats::Closed,
        QiroApp::build_my_chats_dialog,
    )
    .close(|app, _, cx| {
            app.close_my_chats();
            cx.notify();
        }),
}
