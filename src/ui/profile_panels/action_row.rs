//! The buttons under a profile's name (tdesktop `TopBar::setupActions` in
//! `info_profile_top_bar.cpp`): Message or Join, Mute, then at most three
//! of Call, Discuss, Manage, Video chat, Gift, Report and Leave, then
//! More. Which buttons show is `qiro::profile_actions`; this file turns
//! the session into its facts and wires each button to Qiro's flow.
#![deny(clippy::indexing_slicing)]

use super::TileLook;
use super::more_menu::fill_profile_menu;
use super::mute_bell::mute_bell;
use crate::ui::app::QiroApp;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr, tr_with};
use qiro::profile_actions::{ProfilePeerKind, ProfileTile, TileFacts, profile_tiles};
use qiro::telegram::envelope::{
    ChatKind, MUTE_FOR_1_HOUR, MUTE_FOR_2_DAYS, MUTE_FOR_8_HOURS, MUTE_FOREVER,
};

/// Qiro `infoProfileTopBarActionButtonSize`.
const TILE_HEIGHT: f32 = 52.;
/// mokaGram `infoProfileTopBarActionButtonIconSize`.
const TILE_ICON: f32 = 23.;

/// Whose profile the row belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum ProfilePeer {
    User(i64),
    Chat(ChatId),
}

/// The profile's peer as the row and its More menu see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct ProfileTarget {
    pub(in crate::ui) kind: ProfilePeerKind,
    /// The chat that Mute and the menu's chat entries act on (a user's
    /// private chat once it exists).
    pub(in crate::ui) chat: Option<ChatId>,
    pub(in crate::ui) user: Option<i64>,
}

impl QiroApp {
    pub(in crate::ui) fn profile_target(&self, peer: ProfilePeer) -> Option<ProfileTarget> {
        let session = self.session()?;
        match peer {
            ProfilePeer::User(user_id) => Some(ProfileTarget {
                kind: ProfilePeerKind::User {
                    is_bot: session.is_bot_user(user_id),
                },
                chat: session.private_chat_with(user_id),
                user: Some(user_id),
            }),
            ProfilePeer::Chat(chat_id) => {
                let kind = match session.chats.get(&chat_id.0)?.kind {
                    ChatKind::Private { user_id } => {
                        return self.profile_target(ProfilePeer::User(user_id.0));
                    }
                    ChatKind::BasicGroup { .. } => ProfilePeerKind::BasicGroup,
                    ChatKind::Supergroup {
                        is_channel: false, ..
                    } => ProfilePeerKind::Megagroup,
                    ChatKind::Supergroup {
                        is_channel: true, ..
                    } => ProfilePeerKind::Channel,
                    ChatKind::Secret { .. } | ChatKind::Unknown => return None,
                };
                Some(ProfileTarget {
                    kind,
                    chat: Some(chat_id),
                    user: None,
                })
            }
        }
    }

    /// Whether the viewer is in the group or channel (`amIn`); people are
    /// always "joined".
    pub(in crate::ui) fn profile_joined(&self, target: ProfileTarget) -> bool {
        match (target.user, target.chat, self.session()) {
            (Some(_), ..) => true,
            (None, Some(chat), Some(session)) => !session.chat_not_joined(chat),
            _ => false,
        }
    }

    /// tdesktop `EditPeerInfoBox::Available`: a bot the viewer owns, or a
    /// group or channel whose Edit box the viewer may open.
    pub(in crate::ui) fn profile_can_manage(&self, target: ProfileTarget) -> bool {
        let Some(session) = self.session() else {
            return false;
        };
        match (target.user, target.chat) {
            (Some(user_id), _) => session
                .user(user_id)
                .is_some_and(|user| user.is_bot && user.can_be_edited),
            // Only the owner and admins manage: not a plain member.
            (None, Some(chat)) => {
                session.group_edit_box_available(chat)
                    && session
                        .chats
                        .get(&chat.0)
                        .and_then(|c| c.member_status())
                        .is_some_and(|status| {
                            matches!(
                                status,
                                qiro::telegram::envelope::ChannelMemberStatus::Creator
                                    | qiro::telegram::envelope::ChannelMemberStatus::Administrator
                            )
                        })
            }
            _ => false,
        }
    }

    /// tdesktop `CanSendStarGiftTo`: another person while Premium is sold,
    /// or a channel that takes gifts and that the viewer does not own.
    pub(in crate::ui) fn profile_can_gift(&self, target: ProfileTarget) -> bool {
        let Some(session) = self.session() else {
            return false;
        };
        match target.kind {
            ProfilePeerKind::User { is_bot: false } => {
                target.chat.is_some()
                    && target.user != session.my_user_id
                    && session.premium_possible()
            }
            ProfilePeerKind::Channel => target.chat.is_some_and(|chat| {
                !session.chat_is_owner(chat)
                    && session
                        .chat_supergroup(chat)
                        .and_then(|id| session.supergroup_full_info(id))
                        .is_some_and(|info| info.profile.can_send_gift)
            }),
            _ => false,
        }
    }

    /// Why the user cannot be called, when the privacy settings forbid it.
    fn profile_call_blocked_reason(&self, user_id: i64) -> Option<&'static str> {
        let extras = &self.session()?.user_full_info(user_id)?.extras;
        extras
            .calls_private
            .then(|| tr(keys::Q_PEOPLE_THIS_USERS_PRIVACY_SETTINGS_DONT))
    }

    fn profile_tile_facts(&self, target: ProfileTarget, has_menu: bool) -> TileFacts {
        let session = self.session();
        let chat = target
            .chat
            .and_then(|id| session.and_then(|s| s.chats.get(&id.0)));
        let can_call = target.user.is_some_and(|user_id| {
            session.is_some_and(|s| {
                Self::can_start_secret_chat_with(s, user_id)
                    && !s
                        .user_full_info(user_id)
                        // Qiro shows Call unless calls are disabled: a
                        // privacy block keeps it, and its click says why.
                        .is_some_and(|info| info.extras.calls_blocked && !info.extras.calls_private)
            })
        });
        let video_chat = chat.is_some_and(|chat| {
            chat.video_chat
                .as_ref()
                .is_some_and(|call| call.group_call_id != 0)
                || session.is_some_and(|s| s.chat_can_manage_video_chats(chat.id))
        });
        TileFacts {
            kind: target.kind,
            joined: self.profile_joined(target),
            has_chat: chat.is_some(),
            can_call,
            has_discussion: target
                .chat
                .is_some_and(|id| session.is_some_and(|s| s.discussion_chat_id(id).is_some())),
            can_manage: self.profile_can_manage(target),
            video_chat,
            can_gift: self.profile_can_gift(target),
            owner_or_admin: target
                .chat
                .is_some_and(|id| session.is_some_and(|s| s.chat_owner_or_admin(id))),
            has_menu,
            can_add_story: target.chat.is_some_and(|chat| self.can_post_story_to(chat)),
        }
    }

    /// The row under a profile's name, `None` when it has no buttons.
    pub(in crate::ui) fn profile_action_row(
        &self,
        peer: ProfilePeer,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let session = self.session()?;
        // A worn gift or a profile color colours the cover; the tiles
        // darken it.
        let tinted = self.cover_tinted(peer);
        let look = super::profile_tile_look(tinted, cx);
        if let ProfilePeer::User(user_id) = peer
            && session.my_user_id == Some(user_id)
        {
            let edit = click_tile(
                "info-panel-edit-profile",
                "icons/profile-edit-info.svg",
                // mokaGram's short tile label (`lng_profile_action_short_edit_info`).
                tr(keys::Q_PEOPLE_EDIT_SHORT),
                look,
                cx,
                |this, _, cx| this.open_account_page(cx),
            );
            // mokaGram: New story beside Edit on your own profile.
            let story = click_tile(
                "info-panel-add-story",
                "icons/profile-add-story.svg",
                tr(keys::STORY_ADD_BUTTON),
                look,
                cx,
                move |this, window, cx| {
                    this.dismiss_profile_modal();
                    this.start_new_story(ChatId(user_id), None, window, cx);
                },
            );
            // Qiro: and "More" when your own profile has a menu; mokaGram
            // `addMore` leaves it out of the side column (`isSide`), where
            // the chat header's ⋮ holds the menu.
            let side = !self.profile_modal_active();
            let more = (!side)
                .then(|| self.profile_target(peer))
                .flatten()
                .map(|target| self.profile_menu_model(target))
                .filter(|menu| !menu.entries.is_empty())
                .map(|menu| self.profile_more_tile(&menu, look, cx));
            // mokaGram: Set Photo first on your own profile.
            let photo = click_tile(
                "info-panel-set-photo",
                "icons/profile-set-photo.svg",
                tr(keys::PROFILE_SET_PHOTO_BUTTON),
                look,
                cx,
                |this, window, cx| {
                    this.dismiss_profile_modal();
                    this.choose_photo_or_video(
                        crate::ui::profile_photo_sources::PhotoTarget::Profile,
                        window,
                        cx,
                    );
                },
            );
            let count = 3 + usize::from(more.is_some());
            return Some(
                tile_row(count)
                    .child(photo)
                    .child(story)
                    .child(edit)
                    .children(more)
                    .into_any_element(),
            );
        }
        let target = self.profile_target(peer)?;
        let menu = self.profile_menu_model(target);
        // mokaGram `addMore`: no More in the side column (`isSide`).
        let has_menu = !menu.entries.is_empty() && self.profile_modal_active();
        let tiles = profile_tiles(&self.profile_tile_facts(target, has_menu));
        if tiles.is_empty() {
            return None;
        }
        let mut row = tile_row(tiles.len());
        for kind in tiles {
            row = row.child(self.profile_tile(kind, target, &menu, look, cx));
        }
        Some(row.into_any_element())
    }

    fn profile_tile(
        &self,
        kind: ProfileTile,
        target: ProfileTarget,
        menu: &super::more_menu::ProfileMenuModel,
        look: TileLook,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let chat = target.chat;
        let user = target.user;
        match kind {
            ProfileTile::Message => click_tile(
                "info-panel-message",
                "icons/profile-message.svg",
                tr(keys::PROFILE_ACTION_SHORT_MESSAGE),
                look,
                cx,
                move |this, window, cx| {
                    if let Some(user_id) = user {
                        this.dismiss_profile_modal();
                        this.open_user_chat(user_id, window, cx);
                    }
                },
            ),
            ProfileTile::Join => click_tile(
                "info-panel-join",
                "icons/profile-join.svg",
                tr(keys::PROFILE_ACTION_SHORT_JOIN),
                look,
                cx,
                move |this, _, cx| {
                    if let Some(chat_id) = chat {
                        this.join_channel(chat_id, cx);
                    }
                },
            ),
            ProfileTile::Mute => self.profile_mute_tile(chat, look, cx),
            ProfileTile::AddStory => {
                let Some(chat_id) = chat else {
                    return div().into_any_element();
                };
                // tdesktop `setupStoryDrop`: a photo or video dropped on
                // it opens the new story with it.
                div()
                    .id("info-panel-add-story-drop")
                    .w_full()
                    .rounded_lg()
                    .drag_over::<ExternalPaths>(|style, _, _, _| style.opacity(0.7))
                    .on_drop(cx.listener(move |this, paths: &ExternalPaths, window, cx| {
                        this.dismiss_profile_modal();
                        let paths = paths.paths().to_vec();
                        this.start_new_story(chat_id, Some(paths), window, cx);
                    }))
                    .child(click_tile(
                        "info-panel-add-story",
                        "icons/profile-add-story.svg",
                        tr(keys::STORY_ADD_BUTTON),
                        look,
                        cx,
                        move |this, window, cx| {
                            this.dismiss_profile_modal();
                            this.start_new_story(chat_id, None, window, cx);
                        },
                    ))
                    .into_any_element()
            }
            ProfileTile::Call => self.profile_call_tile(user, look, cx),
            ProfileTile::Discuss => click_tile(
                "info-panel-discuss",
                "icons/profile-message.svg",
                tr(keys::PROFILE_ACTION_SHORT_DISCUSS),
                look,
                cx,
                move |this, window, cx| this.open_profile_discussion(chat, window, cx),
            ),
            ProfileTile::Manage => click_tile(
                "info-panel-manage",
                "icons/profile-manage.svg",
                tr(keys::PROFILE_ACTION_SHORT_MANAGE),
                look,
                cx,
                move |this, window, cx| this.open_profile_manage(target, window, cx),
            ),
            ProfileTile::VideoChat | ProfileTile::LiveStream => click_tile(
                "info-panel-video-chat",
                "icons/profile-live-stream.svg",
                if kind == ProfileTile::LiveStream {
                    tr(keys::PROFILE_ACTION_SHORT_LIVE_STREAM)
                } else {
                    tr(keys::PROFILE_ACTION_SHORT_VIDEO_CHAT)
                },
                look,
                cx,
                move |this, window, cx| {
                    if let Some(chat_id) = chat {
                        this.start_or_join_video_chat(chat_id, window, cx);
                    }
                },
            ),
            ProfileTile::Gift => click_tile(
                "info-panel-gift",
                "icons/profile-gift.svg",
                tr(keys::PROFILE_ACTION_SHORT_GIFT),
                look,
                cx,
                move |this, window, cx| {
                    if let Some(chat_id) = chat {
                        this.open_send_gift_for(chat_id, window, cx);
                    }
                },
            ),
            ProfileTile::Report => click_tile(
                "info-panel-report",
                "icons/profile-report.svg",
                tr(keys::PROFILE_ACTION_SHORT_REPORT),
                look,
                cx,
                move |this, _, cx| {
                    if let Some(chat_id) = chat {
                        this.open_message_report(chat_id, Vec::new(), cx);
                    }
                },
            ),
            ProfileTile::Leave => click_tile(
                "info-panel-leave",
                "icons/profile-leave.svg",
                tr(keys::PROFILE_ACTION_SHORT_LEAVE),
                look,
                cx,
                move |this, window, cx| {
                    if let Some(chat_id) = chat {
                        this.leave_from_profile(chat_id, window, cx);
                    }
                },
            ),
            ProfileTile::More => self.profile_more_tile(menu, look, cx),
        }
    }

    fn profile_call_tile(
        &self,
        user: Option<i64>,
        look: TileLook,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let reason = user.and_then(|id| self.profile_call_blocked_reason(id));
        let call = tile(
            "info-panel-call",
            tile_icon("icons/profile-call.svg", look),
            tr(keys::PROFILE_ACTION_SHORT_CALL),
            look,
        );
        match reason {
            // Qiro: the tile stays and its click says why.
            Some(reason) => call
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_note(crate::ui::status_note::StatusNote::info(reason));
                    cx.notify();
                }))
                .into_any_element(),
            None => call
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(user_id) = user {
                        this.start_call_for_user(user_id, false, cx);
                    }
                }))
                .into_any_element(),
        }
    }

    /// mokaGram's side column keeps the profile menu as ⋮ in its top bar
    /// (`addMore` skips the tile there): the same menu as More.
    pub(in crate::ui) fn profile_header_more(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        use qiro::state::InfoPanelTarget;
        let session = self.session()?;
        let target = self.shown_info_target()?;
        let peer = match target {
            InfoPanelTarget::User(user_id) => ProfilePeer::User(user_id),
            other => ProfilePeer::Chat(session.info_target_chat(other)?),
        };
        let menu = self.profile_menu_model(self.profile_target(peer)?);
        if menu.entries.is_empty() {
            return None;
        }
        let owner = cx.entity().downgrade();
        Some(
            Button::new("info-panel-more")
                .accessibility_label(tr(keys::PROFILE_ACTION_SHORT_MORE))
                .icon(IconName::EllipsisVertical)
                .ghost()
                .rounded_full()
                .dropdown_menu(move |popup, window, cx| {
                    fill_profile_menu(popup, &menu, &owner, window, cx)
                })
                .into_any_element(),
        )
    }

    fn profile_more_tile(
        &self,
        menu: &super::more_menu::ProfileMenuModel,
        look: TileLook,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let owner = cx.entity().downgrade();
        let menu = menu.clone();
        tile(
            "info-panel-more",
            tile_icon("icons/profile-more.svg", look),
            tr(keys::PROFILE_ACTION_SHORT_MORE),
            look,
        )
        .on_click(|event, window, cx| {
            if matches!(event, ClickEvent::Keyboard(_)) {
                window.dispatch_action(
                    Box::new(gpui_kit::base::actions::Confirm { secondary: false }),
                    cx,
                );
            }
        })
        .dropdown_menu(move |popup, window, cx| fill_profile_menu(popup, &menu, &owner, window, cx))
        .into_any_element()
    }

    /// Mute: a click mutes forever or unmutes (`ToggleMuteForever`), the
    /// right-click menu is tdesktop's `FillMuteMenu`.
    fn profile_mute_tile(
        &self,
        chat: Option<ChatId>,
        look: TileLook,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let session = self.session();
        let summary = chat.and_then(|id| session.and_then(|s| s.chats.get(&id.0)));
        let muted = summary.is_some_and(|c| session.is_some_and(|s| s.effective_muted(c)));
        let sound_off = summary.is_some_and(|c| {
            let settings = &c.notification_settings;
            !settings.use_default_sound && settings.sound_id == 0
        });
        let owner = cx.entity().downgrade();
        tile(
            "info-panel-mute",
            mute_bell(
                chat.map_or(0, |chat| chat.0),
                muted,
                px(TILE_ICON),
                look.ink,
            ),
            if muted {
                tr(keys::PROFILE_ACTION_SHORT_UNMUTE)
            } else {
                tr(keys::PROFILE_ACTION_SHORT_MUTE)
            },
            look,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(chat_id) = chat {
                this.apply_chat_mute(chat_id, if muted { 0 } else { MUTE_FOREVER }, cx);
            }
        }))
        .context_menu(move |menu, _, _| match chat {
            Some(chat_id) => mute_menu(menu, &owner, chat_id, muted, sound_off),
            None => menu,
        })
        .into_any_element()
    }

    /// Discuss and View discussion: the channel's linked group.
    pub(in crate::ui) fn open_profile_discussion(
        &mut self,
        chat: Option<ChatId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let discussion = chat.and_then(|id| self.session()?.discussion_chat_id(id));
        if let Some(discussion) = discussion {
            self.dismiss_profile_modal();
            self.select_listed_chat(ChatId(discussion), window, cx);
        }
    }

    /// Manage: the bot's edit screen or the group or channel's Edit box.
    pub(in crate::ui) fn open_profile_manage(
        &mut self,
        target: ProfileTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (target.user, target.chat) {
            (Some(bot_id), _) => self.open_bot_edit(bot_id, window, cx),
            (None, Some(chat_id)) => self.open_group_edit_box(chat_id, window, cx),
            _ => {}
        }
    }

    /// Leave: an owner first picks who inherits, everyone else confirms.
    pub(in crate::ui) fn leave_from_profile(
        &mut self,
        chat_id: ChatId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.open_owner_leave(chat_id, window, cx) {
            self.open_group_confirm(crate::ui::GroupConfirmAction::LeaveChat { chat_id }, cx);
        }
    }
}

fn tile_row(count: usize) -> Div {
    div()
        .grid()
        .grid_cols(u16::try_from(count).unwrap_or(1))
        .gap(px(10.))
        .w_full()
}

/// A tile whose click runs `run` on the app.
pub(in crate::ui) fn click_tile(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    look: TileLook,
    cx: &mut Context<QiroApp>,
    run: impl Fn(&mut QiroApp, &mut Window, &mut Context<QiroApp>) + 'static,
) -> AnyElement {
    tile(id, tile_icon(icon, look), label, look)
        .on_click(cx.listener(move |this, _, window, cx| run(this, window, cx)))
        .into_any_element()
}

/// mokaGram's filled icon at `path`.
fn tile_icon(path: &'static str, look: TileLook) -> Icon {
    Icon::empty()
        .path(path)
        .size(px(TILE_ICON))
        .text_color(look.ink)
}

/// One labeled button of the row.
/// Qiro Material3 action button: a filled tile (radius 20, height 52),
/// the 23px icon 6 from the top over its 11px label.
fn tile(id: &'static str, icon: impl IntoElement, label: &'static str, look: TileLook) -> Button {
    Button::new(id)
        .secondary()
        .rounded(ButtonRounded::Size(px(20.)))
        .bg(look.fill)
        .w_full()
        .px_1()
        .h(px(TILE_HEIGHT))
        .accessibility_label(label)
        .child(
            div()
                .flex()
                .size_full()
                .flex_col()
                .items_center()
                .pt(px(6.))
                .gap(px(1.))
                .child(icon)
                // A label wider than the tile ends in "…" instead of losing both ends.
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .text_center()
                        .truncate()
                        .text_color(look.ink)
                        .text_size(px(tile_font(label)))
                        .line_height(px(14.))
                        .child(label),
                ),
        )
}

/// mokaGram shrinks a long tile label from 11 down to 9px
/// (`infoProfileTopBarActionButtonFont` / `MinFontSize`) before it cuts it.
/// shortcut: guessed from the character count, not measured; measure the
/// text if a label still cuts at 9px.
fn tile_font(label: &str) -> f32 {
    match label.chars().count() {
        0..=11 => 11.,
        12..=13 => 10.,
        _ => 9.,
    }
}

/// tdesktop `MuteMenu::FillMuteMenu`: Select tone, sound on or off, the
/// preset durations, Mute for..., then Mute forever or Unmute.
fn mute_menu(
    mut menu: PopupMenu,
    owner: &WeakEntity<QiroApp>,
    chat_id: ChatId,
    muted: bool,
    sound_off: bool,
) -> PopupMenu {
    let act = |owner: &WeakEntity<QiroApp>, f: fn(&mut QiroApp, ChatId, &mut Context<QiroApp>)| {
        let owner = owner.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            let _ = owner.update(cx, |this, cx| f(this, chat_id, cx));
        }
    };
    menu = menu
        .item(
            PopupMenuItem::new(tr(keys::MUTE_MENU_SOUND_SELECT))
                .icon(IconName::Music)
                .on_click(act(owner, |this, chat_id, cx| {
                    this.dismiss_profile_modal();
                    this.open_mute_menu_for(chat_id, false, cx);
                })),
        )
        .item(
            PopupMenuItem::new(if sound_off {
                tr(keys::MUTE_MENU_SOUND_ON)
            } else {
                tr(keys::MUTE_MENU_SOUND_OFF)
            })
            .icon(if sound_off {
                IconName::Volume2
            } else {
                IconName::VolumeX
            })
            .on_click({
                let owner = owner.clone();
                move |_, _, cx| {
                    let _ = owner.update(cx, |this, cx| {
                        let (use_default, sound_id) =
                            qiro::mute_menu::sound_toggle_target(sound_off);
                        this.apply_chat_sound(chat_id, use_default, sound_id, cx);
                    });
                }
            }),
        );
    for seconds in [MUTE_FOR_1_HOUR, MUTE_FOR_8_HOURS, MUTE_FOR_2_DAYS] {
        let owner = owner.clone();
        menu = menu.item(
            PopupMenuItem::new(tr_with(
                keys::MUTE_MENU_DURATION_ANY,
                &[(
                    "duration",
                    qiro::mute_menu::mute_period_text(seconds).as_str(),
                )],
            ))
            .icon(IconName::BellOff)
            .on_click(move |_, _, cx| {
                let _ = owner.update(cx, |this, cx| this.apply_chat_mute(chat_id, seconds, cx));
            }),
        );
    }
    menu.item(
        PopupMenuItem::new(tr(keys::MUTE_MENU_DURATION))
            .icon(IconName::Timer)
            .on_click(act(owner, |this, chat_id, cx| {
                this.dismiss_profile_modal();
                this.open_mute_menu_for(chat_id, true, cx);
            })),
    )
    .item(
        PopupMenuItem::new(if muted {
            tr(keys::MUTE_MENU_UNMUTE)
        } else {
            tr(keys::MUTE_MENU_DURATION_FOREVER)
        })
        .icon(if muted {
            IconName::Bell
        } else {
            IconName::BellOff
        })
        .on_click({
            let owner = owner.clone();
            move |_, _, cx| {
                let _ = owner.update(cx, |this, cx| {
                    this.apply_chat_mute(chat_id, if muted { 0 } else { MUTE_FOREVER }, cx);
                });
            }
        }),
    )
}
