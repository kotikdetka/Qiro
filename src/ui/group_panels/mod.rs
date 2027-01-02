//! info panels (user/supergroup/community).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::chat_row::compact_count;
use super::chat_row::initials_avatar;
use super::profile_panels::list_pages::{is_list_page, list_page_body};
use super::profile_panels::{CopyAction, copy_menu};
use super::*;
use crate::ui::status_note::StatusNote;
use crate::ui::user_error::user_error_for;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr, tr_with, trn, trn_with};
use qiro::local_path::sandboxed_display_path;
use qiro::profile_tab::ProfileTab;
use qiro::state::Session;
use qiro::state::{InfoPanelTarget, SupergroupMembersFetch};
use qiro::telegram::envelope::ChatKind;
use std::path::PathBuf;
/// Parity slice: data for the channel/supergroup conversation header —
/// subscriber/member count, and the linked discussion
/// chat id (`linked_chat_id`, 0 = none).
pub(super) struct SupergroupHeaderExtras {
    pub(super) is_channel: bool,
    pub(super) member_count: Option<i32>,
    /// Members online (groups, while open); 0 when unknown.
    pub(super) online_count: i32,
}

impl QiroApp {
    /// Slice G10: community info panel body (delegates to
    /// dialogs/community.rs so this file only holds the thin method).
    pub(super) fn community_info_panel(
        &self,
        community_id: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        community::render_community_info_panel(self, community_id, cx)
    }

    pub(super) fn open_user_panel(
        &mut self,
        user_id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_info_panel_target(InfoPanelTarget::User(user_id), window, cx);
    }

    /// Open an info panel: set the target, then fetch its data on the live
    /// path (full info + profile photo for users, full info for
    /// supergroups). The demo path only sets the target — the fixture
    /// pre-seeds the data.
    pub(super) fn open_info_panel_target(
        &mut self,
        target: InfoPanelTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Only the main window draws the info column (chat windows leave
        // it out): asked from a chat window (View Profile, Statistics, a
        // viewer's sender name), it opens there, brought forward, and its
        // search fields are built with the main window.
        if self.hand_to_main_window(cx, move |app, window, cx| {
            app.open_info_panel_target(target, window, cx);
        }) {
            return;
        }
        // Another profile starts at its top; the one a list page belongs to
        // is found where it was left.
        let list_page = is_list_page(target);
        let keeps_scroll = list_page
            || self.session().is_some_and(|session| {
                session.users_state.open_info_panel.is_some_and(|open| {
                    open == target || session.info_list_page_parent(open) == Some(target)
                })
            });
        if !keeps_scroll {
            self.inline_members.scroll.set_offset(Point::default());
        }
        let column = match self.dialogs.profile_modal.as_ref() {
            Some(modal) => modal.previous,
            None => self.open_info_target(),
        };
        self.profile_modal_replaced_by(target);
        if self.dialogs.profile_modal.is_none()
            && let Some(left) = column.filter(|left| *left != target)
        {
            super::chat_ui_state::step_onto(&mut self.dialogs.info_back, left, target);
        }
        self.forget_emoji_access_shown();
        if let InfoPanelTarget::CommonGroups(user_id) = target {
            self.reset_common_groups_search(user_id, window, cx);
        } else {
            self.common_groups.close();
        }
        // Phase D3a: resolve the chat for a supergroup info-panel target
        // before the live driver is borrowed mutably below.
        let invite_panel_chat_id = match target {
            InfoPanelTarget::Supergroup(supergroup_id) => self.session().and_then(|session| {
                session.chats.values().find_map(|chat| match chat.kind {
                    ChatKind::Supergroup {
                        supergroup_id: id, ..
                    } if id == supergroup_id => Some(chat.id),
                    _ => None,
                })
            }),
            _ => None,
        };
        // Slice G1: resolve the basic-group chat before the driver
        // borrow below.
        let g1_basic_chat = match target {
            InfoPanelTarget::BasicGroup(basic_group_id) => self.session().and_then(|session| {
                session.chats.values().find_map(|chat| match chat.kind {
                    ChatKind::BasicGroup { basic_group_id: id } if id == basic_group_id => {
                        Some(chat.id)
                    }
                    _ => None,
                })
            }),
            _ => None,
        };
        if let Some(live) = self.live.as_mut() {
            live.driver.set_info_panel(Some(target));
            // The Fragment address and number prefixes come from the app config.
            let _ = live.driver.ensure_earn_app_config();
            // Shared-media counts for the open chat (Telegram Desktop's
            // "N photos · N videos …" rows).
            if !list_page
                && !matches!(
                    target,
                    InfoPanelTarget::Statistics(_)
                        | InfoPanelTarget::Community(_)
                        | InfoPanelTarget::Earn(_)
                )
                && let Some(chat_id) = live.driver.session.open_chat_id()
            {
                let _ = live.driver.fetch_chat_media_counts(chat_id);
            }
            let stats_dark = super::chat_theme::is_dark_palette();
            let fetch = match target {
                InfoPanelTarget::User(user_id) => {
                    // The saved music behind the profile's music button.
                    let _ = live.driver.fetch_playlist(user_id, false);
                    // A private chat's id is its user's.
                    let _ = live.driver.fetch_pinned_gifts(ChatId(user_id));
                    let _ = live.driver.fetch_user_ton_wallet_address(user_id);
                    let _ = live.driver.ensure_private_chat(user_id);
                    let own = live.driver.session.my_user_id == Some(user_id);
                    fetch_profile_stories(live, ChatId(user_id), own);
                    // B10: the groups you share with the user, listed under
                    // the media counts (yourself has none).
                    if live.driver.session.my_user_id != Some(user_id) {
                        let _ = live.driver.fetch_groups_in_common(user_id);
                    }
                    // The cover's story ring, for someone outside the story
                    // lists TDLib keeps current.
                    if !live.driver.session.stories.tray.contains_key(&user_id) {
                        let _ = live.driver.get_chat_active_stories(ChatId(user_id));
                    }
                    live.driver.fetch_user_full_info(user_id).map(|_| ())
                }
                // The Saved Messages cover counts its chats.
                InfoPanelTarget::SavedMessages => live.driver.load_saved_topics().map(|_| ()),
                InfoPanelTarget::Supergroup(supergroup_id) => {
                    let mut result = live
                        .driver
                        .fetch_supergroup_full_info(supergroup_id)
                        .map(|_| ());
                    if let Some(chat_id) = invite_panel_chat_id {
                        let own = live
                            .driver
                            .session
                            .chats
                            .get(&chat_id.0)
                            .is_some_and(|chat| chat.is_channel() && chat.is_admin_or_creator());
                        fetch_profile_stories(live, chat_id, own);
                        // Phase D3a: invite-link / join-request lists for
                        // admins; the driver no-ops when the
                        // `can_invite_users` gate is closed.
                        // Phase D3b: the administrator list, ahead of the
                        // page only for who manages it (owner or
                        // `can_promote_members`).
                        let administrators = if live.driver.session.chat_can_manage_admins(chat_id)
                        {
                            live.driver.fetch_chat_administrators(chat_id).map(|_| ())
                        } else {
                            Ok(())
                        };
                        for fetch in [
                            live.driver.fetch_chat_invite_links(chat_id).map(|_| ()),
                            live.driver.fetch_chat_join_requests(chat_id).map(|_| ()),
                            // B8: other admins' link counts (owner only).
                            live.driver
                                .fetch_chat_invite_link_counts(chat_id)
                                .map(|_| ()),
                            administrators,
                        ] {
                            if fetch.is_err() {
                                result = fetch;
                            }
                        }
                        // Slice G2: channel boost status (channels only;
                        // cached and deduped by the driver).
                        let is_channel =
                            live.driver
                                .session
                                .chats
                                .get(&chat_id.0)
                                .is_some_and(|chat| {
                                    matches!(
                                        chat.kind,
                                        ChatKind::Supergroup {
                                            is_channel: true,
                                            ..
                                        }
                                    )
                                });
                        if is_channel && let Err(err) = live.driver.fetch_chat_boost_status(chat_id)
                        {
                            result = Err(err);
                        }
                        // B10: similar channels (cached and deduped by the
                        // driver; best-effort, the section just stays out).
                        if is_channel {
                            let _ = live.driver.fetch_pinned_gifts(chat_id);
                            let _ = live.driver.fetch_similar_chats(chat_id);
                        }
                        // Slice G2: welcome-message pack for admins who may
                        // send them (the driver dedupes on a cached pack).
                        if live.driver.session.chat_can_send_welcome_messages(chat_id)
                            && let Err(err) = live.driver.load_chat_welcome_messages(chat_id)
                        {
                            result = Err(err);
                        }
                    }
                    result
                }
                // The graphs' colors follow the theme (`is_dark`).
                InfoPanelTarget::Statistics(chat_id) => live
                    .driver
                    .fetch_chat_statistics(ChatId(chat_id), stats_dark)
                    .map(|_| ()),
                // Slice G1: basic-group member list; the chat lookup
                // happened before the driver borrow.
                InfoPanelTarget::BasicGroup(_) => match g1_basic_chat {
                    Some(chat_id) => live.driver.fetch_basic_group_members(chat_id).map(|_| ()),
                    None => Ok(()),
                },
                // Slice G10: community full info (cached + deduped by
                // the driver); the answer is the `communityFullInfo` pack.
                InfoPanelTarget::Community(community_id) => live
                    .driver
                    .get_community_full_info(community_id)
                    .map(|_| ()),
                // Cached and deduped by the driver, asked with the profile.
                InfoPanelTarget::SimilarChannels(chat_id) => {
                    live.driver.fetch_similar_chats(ChatId(chat_id)).map(|_| ())
                }
                InfoPanelTarget::CommonGroups(user_id) => {
                    live.driver.fetch_groups_in_common(user_id).map(|_| ())
                }
                InfoPanelTarget::BotPreviews(bot) => live.driver.open_bot_previews(bot),
                // Loaded below, once the driver borrow ends.
                InfoPanelTarget::Earn(_) => Ok(()),
            };
            if let Err(err) = fetch {
                self.set_note(StatusNote::error(user_error_for(
                    keys::Q_NOTES_FAILED_GROUP_INFO,
                    &err,
                )));
            } else if let InfoPanelTarget::User(user_id) = target
                && let Err(err) = live.driver.download_user_photo(user_id)
            {
                self.set_note(StatusNote::error(user_error_for(
                    keys::Q_NOTES_FAILED_GROUP_PHOTO,
                    &err,
                )));
            }
        } else if let Some(session) = self.demo_session.as_mut() {
            session.set_open_info_panel(Some(target));
        }
        if let InfoPanelTarget::Earn(panel) = target {
            self.load_earn_panel(panel, super::chat_theme::is_dark_palette());
        }
        // Slice G2: the event-log section's search box (created lazily;
        // its value syncs to the panel chat's stored query). The per-admin
        // filter lives in the session and follows the chat.
        if let Some(chat_id) = invite_panel_chat_id {
            self.ensure_event_log_search(chat_id, window, cx);
        }
        self.inline_members_opened(target, window, cx);
        cx.notify();
    }

    /// Escape in the info column: the page it was led here from, else out.
    pub(super) fn info_panel_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.dialogs.info_back.last().copied() {
            Some(target) => self.open_info_panel_target(target, window, cx),
            None => self.close_info_panel(cx),
        }
    }

    pub(super) fn close_info_panel(&mut self, cx: &mut Context<Self>) {
        self.dialogs.info_back.clear();
        if let Some(live) = self.live.as_mut() {
            live.driver.set_info_panel(None);
        } else if let Some(session) = self.demo_session.as_mut() {
            session.users_state.open_info_panel = None;
        }
        self.common_groups.close();
        self.forget_emoji_access_shown();
        // The members block belongs to the panel that closed.
        self.inline_members.reset();
        cx.notify();
    }

    /// Right-side info panel for the open `InfoPanelTarget` (user profile
    /// or group info). Rendered next to the conversation in the shell.
    /// Telegram Desktop's shared-media rows ("161 photos", "10 videos" …,
    /// "6 groups in common") for the open chat; a row opens that tab of
    /// the shared-media gallery. `None` until a count arrives.
    pub(super) fn media_counts_section(
        &self,
        groups_in_common: i32,
        // `userFullInfo.gift_count`, when the chat's own counts have none.
        profile_gifts: i32,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        use qiro::state::SharedMediaTab;
        let session = self.session()?;
        // The counts belong to the open chat: they describe the panel's
        // peer only when the panel is that chat's own (not a group
        // member's profile opened from a sender avatar).
        let counts = session
            .open_chat_id()
            .filter(|chat_id| {
                let open = self.shown_info_target();
                session.chat_info_target(*chat_id) == open
                    || session.info_panel_target_for_chat(*chat_id) == open
            })
            .and_then(|chat_id| session.media.chat_media_counts.get(&chat_id.0));
        // The posts lead (`posts_count_row`). The rest: gifts, then photos, videos, files, audio, links, polls, voice, GIFs.
        use qiro::state::{COUNT_KEY_GIFTS, COUNT_KEY_POLLS};
        let filters = qiro::telegram::requests::MEDIA_COUNT_FILTERS;
        let filter_key = |index: usize| filters.get(index).map(|(_, key)| *key);
        let order: [(u8, IconName, SharedMediaTab, Option<qiro::lang::PluralKey>); 9] = [
            (0, IconName::Image, SharedMediaTab::Media, filter_key(0)),
            (1, IconName::Video, SharedMediaTab::Media, filter_key(1)),
            (2, IconName::File, SharedMediaTab::Files, filter_key(2)),
            (
                3,
                IconName::AudioLines,
                SharedMediaTab::Music,
                filter_key(3),
            ),
            (4, IconName::Link, SharedMediaTab::Links, filter_key(4)),
            (
                COUNT_KEY_POLLS,
                IconName::ChartBar,
                SharedMediaTab::Polls,
                Some(keys::Q_MEDIA_COUNT_POLLS),
            ),
            (5, IconName::Mic, SharedMediaTab::Voice, filter_key(5)),
            (6, IconName::Film, SharedMediaTab::Gifs, filter_key(6)),
            (COUNT_KEY_GIFTS, IconName::Gift, SharedMediaTab::Gifts, None),
        ];
        let mut rows: Vec<main_tab::TabRow> = Vec::new();
        let mut gifts_row: Option<Stateful<Div>> = None;
        for (count_key, icon, tab, key) in order {
            let Some(&count) = counts
                .and_then(|counts| counts.get(&count_key))
                .filter(|count| **count > 0)
            else {
                continue;
            };
            let Some(key) = key else {
                gifts_row = Some(self.gifts_count_row(count, cx));
                continue;
            };
            rows.push((
                ProfileTab::ALL
                    .into_iter()
                    .find(|main| main.shared_media_tab() == Some(tab)),
                crate::ui::pressable::profile_row(
                    ("info-media-count", u64::from(count_key)),
                    icon,
                    trn_with(key, count, &[("count", &compact_count(count))]),
                    false,
                    cx,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.open_shared_media_tab(tab, cx))),
            ));
        }
        if gifts_row.is_none() && profile_gifts > 0 {
            gifts_row = Some(self.gifts_count_row(profile_gifts, cx));
        }
        if let Some(gifts) = gifts_row {
            rows.insert(0, (Some(ProfileTab::Gifts), gifts));
        }
        if let Some(posts) = self.posts_count_row(cx) {
            rows.insert(0, (Some(ProfileTab::Posts), posts));
        }
        let mut rows = self.main_tab_rows(rows, cx);
        if groups_in_common > 0
            && let Some(InfoPanelTarget::User(user_id)) = self.shown_info_target()
        {
            rows.push(
                crate::ui::pressable::profile_row(
                    "info-groups-in-common",
                    IconName::Users,
                    qiro::lang::trn(keys::PROFILE_COMMON_GROUPS, groups_in_common),
                    false,
                    cx,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_info_panel_target(InfoPanelTarget::CommonGroups(user_id), window, cx);
                }))
                .into_any_element(),
            );
        }
        rows.extend(self.bot_previews_row(cx));
        (!rows.is_empty()).then(|| {
            crate::ui::pressable::panel_card(cx)
                .children(rows)
                .into_any_element()
        })
    }

    /// Qiro: "N gifts" with the first three gifts' stickers after it.
    fn gifts_count_row(&self, count: i32, cx: &mut Context<Self>) -> Stateful<Div> {
        use qiro::state::SharedMediaTab;
        let roots = self.media_display_roots();
        let previews: Vec<AnyElement> = self
            .session()
            .and_then(|session| {
                session
                    .media
                    .shared_media
                    .tab_at(SharedMediaTab::Gifts)
                    .map(|tab| {
                        tab.items
                            .iter()
                            .filter_map(|item| match &item.visual {
                                qiro::state::SharedMediaVisual::Gift(gift) => Some(gift),
                                _ => None,
                            })
                            .take(3)
                            .enumerate()
                            .map(|(index, gift)| {
                                self.gift_sticker(
                                    ("info-gifts-preview", index as u64),
                                    gift.gift.sticker.as_ref(),
                                    20.,
                                    &roots,
                                    cx,
                                )
                            })
                            .collect()
                    })
            })
            .unwrap_or_default();
        crate::ui::pressable::profile_row(
            "info-gifts-count",
            IconName::Gift,
            qiro::lang::trn(keys::Q_PEOPLE_PROFILE_GIFTS_COUNT, count),
            false,
            cx,
        )
        // Qiro: the stickers follow the text closely, not at the row gap.
        .when(!previews.is_empty(), |row| {
            row.child(div().flex().gap(px(4.)).ml(px(-14.)).children(previews))
        })
        .on_click(cx.listener(|this, _, _, cx| {
            this.open_shared_media_tab(qiro::state::SharedMediaTab::Gifts, cx)
        }))
    }

    /// Open the shared-media gallery on `tab`.
    pub(super) fn open_shared_media_tab(
        &mut self,
        tab: qiro::state::SharedMediaTab,
        cx: &mut Context<Self>,
    ) {
        let chat = self.session().and_then(|session| {
            let target = self.shown_info_target();
            target.map_or(session.open_chat_id(), |target| {
                session.info_target_chat(target)
            })
        });
        self.open_shared_media_ui_for(chat, cx);
        self.select_shared_media_tab_ui(tab, cx);
        // Qiro: inside the profile box the box's content becomes the
        // gallery, with a back arrow (`profile_modal_overlay`).
        self.profile_modal_show_media();
    }

    /// The info panel is in the right column.
    pub(super) fn info_panel_open(&self) -> bool {
        !self.profile_modal_active()
            && !self.earn_layer_open()
            && self
                .session()
                .is_some_and(|s| s.users_state.open_info_panel.is_some())
    }

    /// The info panel target on screen: the open one, or the one sliding
    /// out with the side column after it closed (`panel_reveal`).
    pub(super) fn shown_info_target(&self) -> Option<InfoPanelTarget> {
        self.session()?
            .users_state
            .open_info_panel
            .or_else(|| self.drawn_panels().info)
    }

    pub(super) fn info_panel(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.drawn_panels().info?;
        self.info_panel_body(cx)
    }

    /// `info_panel` past its cheap check. A debug build reserves this
    /// builder's whole frame on entry, so frames that show nothing skip
    /// it (docs/decisions/main-thread-stack.md).
    /// The outer function repeats this body's first check; keep the two in step.
    #[inline(never)]
    fn info_panel_body(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        // A profile opened from a sender avatar is presented as a modal
        // layer (`profile_modal_overlay`), not in the right column.
        // Earn pages open in their own layer (`earn_layer`).
        self.drawn_panels().info?;
        let (title, content) = self.info_panel_parts(cx)?;
        let body = match self.shown_info_target().filter(|page| is_list_page(*page)) {
            Some(page) => list_page_body(page, content),
            None => self
                .profile_scroll_body("info-panel-body", content, cx)
                .into_any_element(),
        };
        // Its width is the shell's (`shell_layout`).
        Some(
            div()
                .id("info-panel")
                .flex_1()
                .min_w_0()
                .h_full()
                .map(|this| {
                    crate::ui::chrome::frames::panel_frame(
                        this,
                        &self.chrome(),
                        cx.theme(),
                        self.card_glass(cx).as_ref(),
                    )
                })
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_3()
                        .py_2()
                        .map(|this| {
                            crate::ui::chrome::frames::panel_header_rule(
                                this,
                                &self.chrome(),
                                cx.theme(),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .min_w_0()
                                .children(self.list_page_back(cx))
                                .child(div().font_semibold().truncate().child(title)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .children(self.profile_header_more(cx))
                                .children(self.bot_previews_menu(cx))
                                .child(
                                    Button::new("info-panel-close")
                                        .accessibility_label(tr(
                                            keys::Q_PEOPLE_CLOSE_INFORMATION_PANEL,
                                        ))
                                        .icon(IconName::X)
                                        .ghost()
                                        .tooltip(tr(keys::Q_PEOPLE_CLOSE_PANEL))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.close_info_panel(cx);
                                        })),
                                ),
                        ),
                )
                // Phase B2: the content scrolls — the encryption-key
                // section can push a contact panel past the window
                // height.
                .child(
                    self.info_body_frame(
                        div()
                            .relative()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .child(body),
                        cx,
                    ),
                )
                .into_any_element(),
        )
    }

    /// The scrolling body of a profile, one for the side column and the
    /// modal: the whole profile scrolls as one (Qiro), the members
    /// block included, and that block's next page loads as it nears the end.
    pub(super) fn profile_scroll_body(
        &self,
        id: &'static str,
        content: AnyElement,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.inline_members.scroll)
            .on_scroll(cx.listener(|this, _, _, cx| {
                this.maybe_load_more_inline(true, cx);
                this.profile_stories_more(true, cx);
            }))
            .child(content)
    }

    /// Title and content of the open info panel, shared by the right
    /// column and the profile modal.
    pub(super) fn info_panel_parts(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<(&'static str, AnyElement)> {
        let target = self.shown_info_target()?;
        let (title, content) = match target {
            InfoPanelTarget::User(user_id) => (
                tr(person_info_title(self.session()?, user_id)),
                self.user_info_panel(user_id, cx),
            ),
            InfoPanelTarget::SavedMessages => (
                tr(keys::SAVED_MESSAGES),
                self.saved_messages_cover(cx)
                    .children(self.media_counts_section(0, 0, cx))
                    .into_any_element(),
            ),
            InfoPanelTarget::Supergroup(supergroup_id) => (
                tr(supergroup_info_title(self.session()?, supergroup_id)),
                self.supergroup_info_panel(supergroup_id, cx),
            ),
            // Slice G1: basic-group info panel (members, permissions,
            // invite link, leave/delete).
            InfoPanelTarget::BasicGroup(basic_group_id) => (
                tr(keys::INFO_GROUP_TITLE),
                self.basic_group_info_panel(basic_group_id, cx),
            ),
            // Phase D2: channel/group statistics view.
            InfoPanelTarget::Statistics(chat_id) => (
                tr(keys::Q_PEOPLE_STATISTICS),
                self.chat_statistics_panel(chat_id, cx),
            ),
            // Slice G10: community info (name edit, counts, chats).
            InfoPanelTarget::Community(community_id) => (
                tr(keys::Q_PEOPLE_COMMUNITY_INFO),
                self.community_info_panel(community_id, cx),
            ),
            InfoPanelTarget::SimilarChannels(chat_id) => (
                tr(keys::SIMILAR_CHANNELS_TITLE),
                self.similar_channels_page(chat_id, cx),
            ),
            InfoPanelTarget::CommonGroups(user_id) => (
                tr(keys::PROFILE_COMMON_GROUPS_SECTION),
                self.common_groups_page(user_id, cx),
            ),
            InfoPanelTarget::BotPreviews(bot) => (
                tr(keys::BOT_MEDIA_PREVIEWS),
                self.bot_previews_page(bot, cx),
            ),
            InfoPanelTarget::Earn(panel) => (
                panel.title(),
                div()
                    .children(self.earn_panel(panel, cx))
                    .into_any_element(),
            ),
        };
        Some((title, content))
    }
}

/// `+15550101031` → `+1 555 010 1031`-style grouping for readability;
/// numbers that don't look like E.164 pass through unchanged.
pub(in crate::ui) fn format_phone(raw: &str) -> String {
    // Grouping by country code, as Telegram's phone formatter does for the
    // common ones; other codes keep their digits.
    const PATTERNS: [(&str, &[usize]); 17] = [
        ("1", &[3, 3, 4]),
        ("7", &[3, 3, 2, 2]),
        ("20", &[2, 4, 4]),
        ("33", &[1, 2, 2, 2, 2]),
        ("34", &[3, 3, 3]),
        ("39", &[3, 3, 4]),
        ("44", &[4, 6]),
        ("49", &[3, 4, 4]),
        ("55", &[2, 5, 4]),
        ("61", &[1, 4, 4]),
        ("86", &[3, 4, 4]),
        ("91", &[5, 5]),
        ("375", &[2, 3, 2, 2]),
        ("380", &[2, 3, 2, 2]),
        ("972", &[2, 3, 4]),
        ("996", &[3, 6]),
        ("998", &[2, 3, 2, 2]),
    ];
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 7 || digits.len() > 15 {
        return raw.to_string();
    }
    for (code, groups) in PATTERNS {
        let rest = match digits.strip_prefix(code) {
            Some(rest) if rest.len() == groups.iter().sum::<usize>() => rest,
            _ => continue,
        };
        let mut out = format!("+{code}");
        let mut at = 0;
        for len in groups {
            out.push(' ');
            out.push_str(rest.get(at..at + len).unwrap_or_default());
            at += len;
        }
        return out;
    }
    format!("+{digits}")
}

/// "July 30, 1965 (61 years old)" — Telegram Desktop's birthday row.
pub(super) fn format_birthday(date: qiro::telegram::envelope::Birthdate) -> String {
    let month = qiro::local_time::month_name(date.month);
    match date.year {
        Some(year) => {
            let today = qiro::local_time::civil_local(qiro::local_time::now_unix());
            let mut age = today.year as i32 - year;
            if (today.month, today.day) < (date.month, date.day) {
                age -= 1;
            }
            let age = trn(keys::Q_PEOPLE_AGE_YEARS, age);
            tr_with(
                keys::Q_PEOPLE_YEARS_OLD,
                &[
                    ("month", month),
                    ("day", &date.day.to_string()),
                    ("year", &year.to_string()),
                    ("age", &age),
                ],
            )
        }
        None => tr_with(
            keys::MONTH_DAY,
            &[("month", month), ("day", &date.day.to_string())],
        ),
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
mod info_title_tests;
#[cfg(test)]
#[cfg(feature = "demo-capture")]
mod invite_disclosure_tests;
mod link_rows;
mod main_tab;
mod user_info_panel;

/// The info panel title of a person (`Info::Profile::Widget::title`):
/// My Profile for yourself, Bot Info for a bot, else User Info.
pub(super) fn person_info_title(session: &Session, user_id: i64) -> qiro::lang::Key {
    if session.my_user_id == Some(user_id) {
        keys::MENU_MY_PROFILE
    } else if session
        .user(user_id)
        .is_some_and(|u| u.is_bot && !u.is_support)
    {
        keys::INFO_BOT_TITLE
    } else {
        keys::INFO_USER_TITLE
    }
}

/// Group Info for a supergroup, Channel Info for a broadcast channel.
pub(super) fn supergroup_info_title(session: &Session, supergroup_id: i64) -> qiro::lang::Key {
    if session.supergroup_is_channel(supergroup_id) {
        keys::INFO_CHANNEL_TITLE
    } else {
        keys::INFO_GROUP_TITLE
    }
}

/// The stories of the profile that opens; with `own`, also the size of the
/// archive and the albums. Best effort: the profile opens without them.
fn fetch_profile_stories(live: &mut qiro::connect::LiveConnect, chat: ChatId, own: bool) {
    let _ = live
        .driver
        .get_chat_posted_to_chat_page_stories(chat, 0, 30);
    let _ = live.driver.get_chat_story_albums(chat);
    if own {
        let _ = live.driver.get_chat_archived_stories(chat, 0, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::{format_birthday, format_phone};

    #[test]
    fn a_birthday_reads_with_and_without_a_year() {
        let yearless = qiro::telegram::envelope::Birthdate {
            day: 1,
            month: 1,
            year: None,
        };
        assert_eq!(format_birthday(yearless), "January 1");
        let dated = qiro::telegram::envelope::Birthdate {
            day: 1,
            month: 1,
            year: Some(2000),
        };
        let text = format_birthday(dated);
        assert!(text.starts_with("January 1, 2000 ("), "{text}");
        assert!(text.ends_with(')'), "{text}");
    }

    #[test]
    fn phone_numbers_group_for_reading() {
        assert_eq!(format_phone("15550101031"), "+1 555 010 1031");
        assert_eq!(format_phone("+15550101031"), "+1 555 010 1031");
        assert_eq!(format_phone("+972502002287"), "+972 50 200 2287");
        assert_eq!(format_phone("442071838750"), "+44 2071 838750");
        // Unknown country codes keep their digits rather than guessing groups.
        assert_eq!(format_phone("3530861234567"), "+3530861234567");
        assert_eq!(format_phone("12"), "12");
    }
}
