//! The open chat's header menu (the vertical ellipsis). Which entries show,
//! and in which order, is decided in `qiro::chat_header_menu`; this maps each
//! entry to its label and the existing flow it opens.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::navigation::NavigationAction;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::*;
use qiro::chat_header_menu::{HeaderEntry, HeaderFacts, header_entries};
use qiro::ids::ChatId;
use qiro::lang::{keys, tr};
use qiro::state::InfoPanelTarget;
use qiro::telegram::envelope::ChatKind;
use qiro::ton_wallet::WalletSurface;

impl QiroApp {
    pub(super) fn chat_navigation_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let session = self.session();
        let chat = session.and_then(|s| s.open_chat_id().and_then(|id| s.chats.get(&id.0)));
        let muted = session.zip(chat).is_some_and(|(s, c)| s.effective_muted(c));
        let archived = chat.is_some_and(|c| c.in_archive());
        let live = self.live.is_some();
        let owner = cx.entity().downgrade();
        let chat_id = chat.map(|c| c.id);
        // What the entries were built for: a click acts on that chat on
        // that screen, or not at all.
        let epoch = self.screen_epoch();
        let is_secret = chat.is_some_and(|c| matches!(c.kind, ChatKind::Secret { .. }));
        let ttl_ready = chat.is_some_and(|c| {
            if is_secret {
                c.can_post()
            } else {
                // tdesktop's "Auto-Delete" item: private chats, basic groups
                // and supergroups/channels where the user can change info.
                qiro::auto_delete::can_edit_regular_ttl(qiro::auto_delete::TtlFacts {
                    kind: &c.kind,
                    can_change_info: c.can_change_info(),
                }) && c.supported()
            }
        });
        let discussion = chat_id.and_then(|id| session?.discussion_chat_id(id));
        // tdesktop hides "Export chat history" for chats with protected content.
        let exportable = live
            && chat_id.is_some_and(|id| session.is_some_and(|s| !s.chat_has_protected_content(id)));
        // "View as Topics" / "View as Messages" for a forum without tabs
        // (tdesktop `addViewAsTopics`), and "View as Chats" / "View as
        // Messages" for Saved Messages.
        let view_toggle: Option<&'static str> = chat_id.and_then(|id| {
            let session = session?;
            let as_topics = session.chat_views_as_topics(id);
            if session.is_saved_messages(id) {
                return Some(if as_topics {
                    tr(keys::Q_CHAT_VIEW_AS_MESSAGES)
                } else {
                    tr(keys::Q_CHAT_VIEW_AS_CHATS)
                });
            }
            (chat?.is_forum_chat()
                && !session.subsection_tabs_used_for(id)
                && session.open_forum_topic().is_none())
            .then_some(if as_topics {
                tr(keys::Q_CHAT_VIEW_AS_MESSAGES)
            } else {
                tr(keys::Q_CHAT_VIEW_AS_TOPICS)
            })
        });
        let supergroup_stats = chat.is_some_and(|c| match c.kind {
            ChatKind::Supergroup { supergroup_id, .. } => session
                .and_then(|s| s.supergroup_full_info(supergroup_id))
                .is_some_and(|info| info.can_get_statistics),
            _ => false,
        });
        let can_view_revenue = chat.is_some_and(|c| match c.kind {
            ChatKind::Supergroup { supergroup_id, .. } => session
                .and_then(|s| s.supergroup_full_info(supergroup_id))
                .is_some_and(|info| {
                    info.admin.can_get_revenue_statistics
                        || info.admin.can_get_star_revenue_statistics
                }),
            _ => false,
        });
        let private_user = chat_id.and_then(|id| session?.private_chat_user_id(id));
        // Manage is for groups and channels here; a bot's edit screen stays
        // in its profile.
        let manage_target = chat_id
            .filter(|_| private_user.is_none())
            .and_then(|id| {
                self.profile_target(crate::ui::profile_panels::action_row::ProfilePeer::Chat(id))
            })
            .filter(|target| self.profile_can_manage(*target));
        let entries = chat
            .map(|c| {
                header_entries(&HeaderFacts {
                    kind: &c.kind,
                    is_self: private_user.is_some()
                        && private_user == session.and_then(|s| s.my_user_id),
                    is_bot: private_user.is_some_and(|u| session.is_some_and(|s| s.is_bot_user(u))),
                    live,
                    can_post: c.can_post(),
                    polls_allowed: qiro::poll::chat_allows_polls(c.permissions.as_ref()),
                    can_be_reported: c.can_be_reported && live,
                    can_get_statistics: supergroup_stats,
                    can_view_revenue,
                    exportable,
                    can_translate: self.chat_translate_menu_offered(c.id),
                    has_view_toggle: view_toggle.is_some(),
                    can_create_topic: live
                        && c.is_forum_chat()
                        && session.is_some_and(|s| s.chat_can_manage_topics(c.id)),
                    has_discussion: discussion.is_some(),
                    auto_delete_ready: ttl_ready,
                    gifts_ok: live
                        && (matches!(c.kind, ChatKind::Private { user_id } if user_id.0 > 0)
                            || matches!(
                                c.kind,
                                ChatKind::Supergroup {
                                    is_channel: true,
                                    ..
                                }
                            )),
                    can_send_money: private_user.is_some_and(|user| {
                        session.is_some_and(|s| s.ton_wallet.profile_address(user).is_some())
                    }),
                    new_window: self.can_open_chat_window(c),
                    in_topic: session.is_some_and(|s| s.open_forum_topic().is_some()),
                    can_manage: live && manage_target.is_some(),
                    can_post_story: live
                        && (self.can_post_story_to(c.id)
                            || private_user.is_some()
                                && private_user == session.and_then(|s| s.my_user_id)),
                    keeps_history: self.chat_prefs.history.save_deleted
                        || self.chat_prefs.history.save_edited,
                    ghost_hides_read: self.chat_prefs.ghost.may_hide_read(),
                    is_direct_messages: session
                        .is_some_and(|s| s.direct_messages_role(c.id).is_some()),
                })
            })
            .unwrap_or_default();
        let entries = qiro_order(entries);
        let ghost_excepted =
            chat_id.is_some_and(|id| self.chat_prefs.ghost.read_chats.contains(&id.0));
        let anchor = self.header_menu_anchor();
        let icons = entries
            .iter()
            .map(|entry| self.header_menu_icon(entry_icon(*entry, muted, archived)))
            .collect::<Vec<_>>();
        crate::ui::conversation::top_bar_button(
            Button::new("chat-more-menu").icon(gpui_kit::assets::IconName::EllipsisVertical),
        )
        .accessibility_label(tr(keys::Q_CHAT_CHAT_ACTIONS))
        .on_click(|event, window, cx| {
            if matches!(event, ClickEvent::Keyboard(_)) {
                window.dispatch_action(
                    Box::new(gpui_kit::base::actions::Confirm { secondary: false }),
                    cx,
                );
            }
        })
        .dropdown_menu_with_anchor(anchor, move |mut menu, _, _| {
            for (entry, icon) in entries.iter().zip(icons.iter().copied()) {
                let (label, action) =
                    entry_label(*entry, muted, archived, view_toggle, ghost_excepted);
                let owner = owner.clone();
                let entry = *entry;
                let item = PopupMenuItem::new(label);
                let item = match icon {
                    Some(icon) => item.icon(icon),
                    None => item,
                };
                menu = menu.item(item.on_click(move |_, window, cx| {
                    let _ = owner.update(cx, |this, cx| {
                        let Some(chat_id) = chat_id else {
                            return;
                        };
                        // Another chat opened (a notification, Alt+Down,
                        // a link) or the account switched while the
                        // popup was up: its entries are not for this one.
                        if this.screen_epoch() != epoch
                            || this.session().and_then(|s| s.open_chat_id()) != Some(chat_id)
                        {
                            return;
                        }
                        match action {
                            Some(action) => this.navigate(action, window, cx),
                            None => this.run_header_entry(entry, chat_id, discussion, window, cx),
                        }
                    });
                }));
            }
            menu
        })
        .into_any_element()
    }

    /// The entries that are not a plain `NavigationAction`.
    fn run_header_entry(
        &mut self,
        entry: HeaderEntry,
        chat_id: ChatId,
        discussion: Option<i64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match entry {
            HeaderEntry::ViewProfile(_) => {
                if let Some(target) = self.session().and_then(|s| s.chat_info_target(chat_id)) {
                    self.open_info_panel_target(target, window, cx);
                }
            }
            HeaderEntry::ToStart => {
                if let Some(live) = self.live.as_mut()
                    && live.driver.jump_to_chat_start().is_err()
                {
                    self.screen.connection.set_note_for(
                        &self.screen.windows,
                        crate::ui::status_note::StatusNote::error(tr(
                            keys::Q_MISC_COULD_NOT_JUMP_TO_THAT,
                        )),
                    );
                }
            }
            HeaderEntry::Manage => {
                if let Some(target) = self.profile_target(
                    crate::ui::profile_panels::action_row::ProfilePeer::Chat(chat_id),
                ) {
                    self.open_profile_manage(target, window, cx);
                }
            }
            HeaderEntry::PostStory => self.start_new_story(chat_id, None, window, cx),
            HeaderEntry::KeptHistory => self.open_kept_box(chat_id, window, cx),
            HeaderEntry::Boost(_) => self.open_boost_box_for(chat_id, cx),
            HeaderEntry::Statistics => {
                self.open_info_panel_target(InfoPanelTarget::Statistics(chat_id.0), window, cx);
            }
            HeaderEntry::Monetization => self.open_earn(
                qiro::earn::EarnPanel::Revenue {
                    peer: qiro::earn::EarnPeer::Chat(chat_id.0),
                    screen: qiro::earn::EarnScreen::Monetization,
                },
                window,
                cx,
            ),
            HeaderEntry::CreatePoll => self.open_poll_dialog(window, cx),
            HeaderEntry::Wallpaper => self.open_chat_look_dialog(chat_id.0, cx),
            HeaderEntry::Report => self.open_message_report(chat_id, Vec::new(), cx),
            HeaderEntry::ViewDiscussion => {
                if let Some(discussion) = discussion {
                    self.select_listed_chat(ChatId(discussion), window, cx);
                }
            }
            HeaderEntry::AutoDelete => self.open_ttl_picker(chat_id, cx),
            HeaderEntry::Translate => {
                // Shown again: the Hide's answer no longer matters.
                self.forget_hide();
                self.set_translate_bar_hidden(chat_id, false, cx);
            }
            HeaderEntry::GhostRead => {
                self.set_chat_prefs(cx, |c| c.ghost.toggle_read_chat(chat_id.0));
            }
            HeaderEntry::SendMoney => self.show_wallet_notice(WalletSurface::SendMoney, cx),
            HeaderEntry::CloseSecretChat => self.open_close_secret_chat_confirm(chat_id, cx),
            _ => {}
        }
        cx.notify();
    }
}

/// Qiro's ⋮ order leads (Notifications, Info, Boost, Poll, Theme,
/// Export); Qiro's other entries follow in `header_entries`' order.
/// mokaGram puts "Go to start" after Info and "Manage" after it.
fn qiro_order(mut entries: Vec<HeaderEntry>) -> Vec<HeaderEntry> {
    entries.sort_by_key(|entry| match entry {
        HeaderEntry::Mute => 0,
        HeaderEntry::ViewProfile(_) => 1,
        HeaderEntry::ToStart => 2,
        HeaderEntry::Manage => 3,
        HeaderEntry::PostStory => 4,
        HeaderEntry::Boost(_) => 5,
        HeaderEntry::CreatePoll => 6,
        HeaderEntry::Wallpaper => 7,
        // Stable sort: the kept history and Ghost stay right after Export.
        HeaderEntry::Export | HeaderEntry::KeptHistory | HeaderEntry::GhostRead => 8,
        _ => 9,
    });
    entries
}

/// Each entry's icon, as the chat row's and the message's menus carry
/// theirs (Telegram Desktop's top bar menu has one on every row).
fn entry_icon(entry: HeaderEntry, muted: bool, archived: bool) -> IconName {
    match entry {
        HeaderEntry::Mute if muted => IconName::Bell,
        HeaderEntry::Mute => IconName::BellOff,
        HeaderEntry::NewTopic => IconName::MessageCirclePlus,
        HeaderEntry::ViewProfile(_) => IconName::CircleUser,
        HeaderEntry::ToStart => IconName::ArrowUp,
        HeaderEntry::Manage => IconName::Settings,
        HeaderEntry::PostStory => IconName::CirclePlus,
        HeaderEntry::KeptHistory => IconName::RotateCcwClock,
        HeaderEntry::ViewAsTopics => IconName::List,
        HeaderEntry::Boost(_) => IconName::Gem,
        HeaderEntry::CreatePoll => IconName::ChartBar,
        HeaderEntry::Wallpaper => IconName::Image,
        HeaderEntry::ViewDiscussion => IconName::MessagesSquare,
        HeaderEntry::Export => IconName::Download,
        HeaderEntry::GhostRead => IconName::EyeOff,
        HeaderEntry::Translate => IconName::Languages,
        HeaderEntry::Report => IconName::Flag,
        HeaderEntry::Archive if archived => IconName::ArchiveRestore,
        HeaderEntry::Archive => IconName::Archive,
        HeaderEntry::Folders => IconName::Folder,
        HeaderEntry::SharedMedia => IconName::Images,
        HeaderEntry::Statistics => IconName::ChartColumn,
        HeaderEntry::Monetization => IconName::CircleDollarSign,
        HeaderEntry::AutoDelete => IconName::Clock,
        HeaderEntry::ReceivedGifts | HeaderEntry::Gift => IconName::Gift,
        HeaderEntry::SendMoney => IconName::Coins,
        HeaderEntry::NewWindow => IconName::ExternalLink,
        HeaderEntry::CloseSecretChat => IconName::Lock,
    }
}

/// The label of an entry and, when an existing `NavigationAction` handles
/// it, that action.
fn entry_label(
    entry: HeaderEntry,
    muted: bool,
    archived: bool,
    view_toggle: Option<&'static str>,
    ghost_excepted: bool,
) -> (&'static str, Option<NavigationAction>) {
    use NavigationAction as N;
    match entry {
        HeaderEntry::Mute => (
            if muted {
                tr(keys::Q_CHAT_UNMUTE_NOTIFICATIONS)
            } else {
                tr(keys::Q_CHAT_MUTE_NOTIFICATIONS)
            },
            Some(N::ChatMute),
        ),
        HeaderEntry::NewTopic => (tr(keys::Q_CHAT_NEW_TOPIC), Some(N::NewTopic)),
        HeaderEntry::ViewProfile(label) => (label, None),
        HeaderEntry::ViewAsTopics => (
            view_toggle.unwrap_or(tr(keys::Q_CHAT_VIEW_AS_TOPICS)),
            Some(N::ViewAsTopics),
        ),
        HeaderEntry::ToStart => (tr(keys::Q_CHAT_GO_TO_START), None),
        HeaderEntry::Manage => (tr(keys::PROFILE_ACTION_SHORT_MANAGE), None),
        HeaderEntry::PostStory => (tr(keys::STORY_POST_BUTTON), None),
        HeaderEntry::KeptHistory => (tr(keys::Q_EXTRAS_KEPT_HISTORY), None),
        HeaderEntry::Boost(label) => (label, None),
        HeaderEntry::CreatePoll => (tr(keys::Q_CHAT_CREATE_POLL), None),
        HeaderEntry::Wallpaper => (tr(keys::CHAT_THEME_WALLPAPER), None),
        HeaderEntry::ViewDiscussion => (tr(keys::Q_CHAT_VIEW_DISCUSSION), None),
        HeaderEntry::Export => (tr(keys::PROFILE_EXPORT_CHAT), Some(N::ExportChat)),
        HeaderEntry::GhostRead => (
            if ghost_excepted {
                tr(keys::Q_EXTRAS_GHOST_HIDE_READ_HERE)
            } else {
                tr(keys::Q_EXTRAS_GHOST_READ_HERE)
            },
            None,
        ),
        HeaderEntry::Translate => (tr(keys::CONTEXT_TRANSLATE), None),
        HeaderEntry::Report => (tr(keys::Q_CHAT_REPORT), None),
        HeaderEntry::Archive => (
            if archived {
                tr(keys::Q_CHAT_UNARCHIVE_CHAT)
            } else {
                tr(keys::Q_PREFS_SWIPE_ARCHIVE)
            },
            Some(N::ChatArchive),
        ),
        HeaderEntry::Folders => (tr(keys::FILTERS_MENU_ADD), Some(N::ChatFolders)),
        HeaderEntry::SharedMedia => (tr(keys::Q_CHAT_SHARED_MEDIA), Some(N::SharedMedia)),
        HeaderEntry::Statistics => (tr(keys::Q_CHAT_STATISTICS), None),
        HeaderEntry::Monetization => (tr(keys::Q_CHAT_MONETIZATION), None),
        HeaderEntry::AutoDelete => (tr(keys::MANAGE_MESSAGES_TTL_MENU), None),
        HeaderEntry::ReceivedGifts => (tr(keys::Q_CHAT_RECEIVED_GIFTS), Some(N::ChatGifts)),
        HeaderEntry::Gift => (tr(keys::Q_CHAT_SEND_A_GIFT), Some(N::SendGift)),
        HeaderEntry::SendMoney => (tr(keys::WALLET_PROFILE_SEND_MONEY), None),
        HeaderEntry::NewWindow => (tr(keys::CONTEXT_NEW_WINDOW), Some(N::NewWindow)),
        HeaderEntry::CloseSecretChat => (tr(keys::Q_CHAT_CLOSE_SECRET_CHAT), None),
    }
}
