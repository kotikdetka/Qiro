//! Methods moved out of `group_panels.rs` to keep files under 1000 lines.

use super::*;
use crate::ui::profile_panels::action_row::ProfilePeer;
use crate::ui::profile_photo_sources::cover_photo_menu;
use gpui_kit::TestSupportExt;
use qiro::lang::{keys, tr, tr_with};
use qiro::premium_hub::premium_box::StatusOf;

impl QiroApp {
    /// A group or channel's info-panel avatar; with a photo it opens the
    /// photo viewer on it, the earlier photos after it.
    fn chat_photo_avatar(
        &self,
        chat_id: ChatId,
        title: &str,
        photo: Option<&std::path::Path>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let avatar = self.info_cover_avatar(
            qiro::state::PhotoOwner::Chat(chat_id),
            crate::ui::message_text::kit_still_avatar(
                title,
                photo,
                px(crate::ui::video_avatar::COVER_SIZE),
            ),
        );
        let has_photo = self
            .session()
            .and_then(|s| s.chats.get(&chat_id.0))
            .is_some_and(|chat| chat.photo_file_id.is_some());
        let owner = cx.entity().downgrade();
        let changes = self.chat_cover_photo(chat_id);
        if !has_photo {
            return match changes {
                Some(cover) => div()
                    .id(("info-panel-chat-photo-change", chat_id.0 as u64))
                    .child(avatar)
                    .context_menu(move |menu, _, cx| cover_photo_menu(menu, &owner, cover, cx))
                    .into_any_element(),
                None => avatar.into_any_element(),
            };
        }
        div()
            .id(("info-panel-chat-photo-open", chat_id.0 as u64))
            .cursor_pointer()
            .role(gpui_kit::Role::Button)
            .aria_label(tr(keys::Q_PEOPLE_VIEW_PHOTOS))
            .tab_index(0)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.open_peer_photos(qiro::state::PhotoOwner::Chat(chat_id), cx)
            }))
            .child(avatar)
            .test_support()
            .context_menu(move |menu, _, cx| match changes {
                Some(cover) => cover_photo_menu(menu, &owner, cover, cx),
                None => menu,
            })
            .into_any_element()
    }

    /// The elements of a profile header's badges (`Info::Profile::Badge`);
    /// an emoji status plays through `status_glyph`, a worn collectible
    /// names itself over it.
    fn info_header_badges(
        &self,
        badges: Vec<qiro::peer_badge::TitleBadge>,
        peer: ProfilePeer,
        name: &str,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let owner = match peer {
            ProfilePeer::User(id) => id,
            ProfilePeer::Chat(id) => id.0,
        };
        badges
            .into_iter()
            .map(|badge| {
                let glyph = match badge {
                    qiro::peer_badge::TitleBadge::EmojiStatus(id) => self.status_glyph(
                        crate::ui::status_emoji::StatusSurface::Profile,
                        owner,
                        id,
                        cx,
                    ),
                    _ => None,
                };
                let mut element = crate::ui::chat_row::title_badge_element(badge, glyph, None, cx);
                if let Some(emoji) = badge.premium_status() {
                    let of = StatusOf {
                        peer: owner,
                        name: name.to_string(),
                        emoji,
                    };
                    element = self.status_click("profile-status", element, of, cx);
                }
                match (badge, self.worn_gift(peer)) {
                    (qiro::peer_badge::TitleBadge::EmojiStatus(_), Some(gift))
                        if !gift.title.is_empty() =>
                    {
                        crate::ui::profile_cover::with_worn_gift_pill(element, gift)
                    }
                    _ => element,
                }
            })
            .collect()
    }

    /// User profile panel: photo (downloaded `userFullInfo.photo` size, or
    /// an initials avatar), name, status, username/phone rows, bio, and an
    /// Add contact affordance for known non-contacts.
    pub(in crate::ui) fn user_info_panel(
        &self,
        user_id: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let session = self.session();
        let is_self = session
            .and_then(|s| s.my_user_id)
            .is_some_and(|me| me == user_id);
        let user = session.and_then(|s| s.user(user_id)).cloned();
        let info = session.and_then(|s| s.user_full_info(user_id)).cloned();
        let name = user
            .as_ref()
            .map(|u| u.display_name())
            .unwrap_or_else(|| tr_with(keys::Q_PEOPLE_USER, &[("user_id", &user_id.to_string())]));
        let status = user.as_ref().map(|u| self.user_cover_status(u, cx));
        let qiro_badge = self
            .qiro_badge(crate::ui::status_emoji::StatusSurface::Profile, user_id, cx)
            .map(|face| crate::ui::qiro_badge_ui::qiro_badge_element(face, None));
        let roots = self.media_display_roots();
        let photo_path: Option<PathBuf> = session
            .and_then(|s| {
                info.as_ref()
                    .and_then(|i| i.photo_file_id)
                    .and_then(|id| s.media.files.get(&id))
                    .and_then(|file| file.usable_path())
                    .or_else(|| s.user_photo_path(user_id))
            })
            .and_then(|path| sandboxed_display_path(path, &roots));
        let avatar: AnyElement = match photo_path {
            Some(path) => img(path)
                .id(("info-panel-photo", user_id as u64))
                .w(px(80.))
                .h(px(80.))
                .aspect_ratio(px(80.) / px(80.))
                .rounded_full()
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => initials_avatar(&name, 80.).into_any_element(),
        };
        let avatar = self.info_cover_avatar(qiro::state::PhotoOwner::User(user_id), avatar);
        // B10: a profile with a photo opens the photo gallery in the media
        // viewer.
        let has_photo = info.as_ref().is_some_and(|i| i.photo_id.is_some())
            || user.as_ref().is_some_and(|u| u.photo_small_file_id != 0);
        let avatar = self.user_cover_avatar(user_id, avatar, has_photo, cx);
        let avatar = self.pinned_gifts_around(ProfilePeer::User(user_id), avatar, cx);
        let name_for_copy = name.clone();
        let verify_icon = self.user_bot_verify_icon_path(user_id);
        // Verified check, Premium star or animated status after the name
        // (`Info::Profile::Badge`).
        let badges = user
            .as_ref()
            .map(|u| {
                qiro::peer_badge::header_badges(
                    u.verification,
                    u.is_premium && session.is_some_and(|s| s.premium_badges_shown()),
                    u.emoji_status_id,
                )
            })
            .unwrap_or_default();
        let badges = self.info_header_badges(badges, ProfilePeer::User(user_id), &name, cx);
        let header = div()
            .flex()
            .flex_col()
            .items_center()
            // Qiro: the name sits 9px under the 80px photo.
            .gap(px(9.))
            .w_full()
            .child(avatar)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(1.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .max_w_full()
                            .when_some(verify_icon, |this, path| {
                                this.child(crate::ui::bot_verify_icon::bot_verify_icon(path))
                            })
                            .children(qiro_badge)
                            .child(
                                div()
                                    .id(("info-panel-name", user_id as u64))
                                    // Qiro `boxTitle`: 16 semibold.
                                    .text_size(px(16.))
                                    .line_height(px(20.))
                                    .font_semibold()
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.copy_profile_text(
                                            &name_for_copy,
                                            tr(keys::Q_PEOPLE_NAME_COPIED_TO_CLIPBOARD),
                                            cx,
                                        );
                                    }))
                                    .max_w_full()
                                    .truncate()
                                    .child(super::bidi_line::name_line(name.clone())),
                            )
                            .children(badges),
                    )
                    .children(status)
                    .children(crate::ui::qiro_badge_ui::qiro_badge_line(
                        user_id,
                        self.cover_tinted(ProfilePeer::User(user_id)),
                    )),
            );
        // Qiro: the cover, the buttons and the pills sit straight on
        // the box; a worn gift's backdrop fills all of it, edge to edge.
        // Qiro: else the person's profile color and emoji (mokaGram).
        let peer = ProfilePeer::User(user_id);
        let mut top = self
            .paint_peer_cover(crate::ui::profile_panels::profile_top_card(cx), peer)
            .child(header);
        let pill_look = crate::ui::profile_panels::profile_tile_look(self.cover_tinted(peer), cx);
        // Primary actions as a row of labeled icon tiles
        // (`profile_panels::action_row`).
        if let Some(tiles) = self.profile_action_row(ProfilePeer::User(user_id), cx) {
            top = top.child(tiles);
        }
        // Qiro: the song and the balance as pills right under the
        // buttons. The balance is a public TON wallet card's, or your own.
        let balance = info
            .as_ref()
            .and_then(|i| i.extras.ton_wallet_card_balance)
            .or_else(|| {
                is_self
                    .then(|| session.and_then(|s| s.payments.hub.grams.balance_nano))
                    .flatten()
            })
            .filter(|nanos| *nanos > 0)
            .map(|nanos| {
                // The whole part 13 semibold, the fraction 11 (Qiro pill).
                let (whole, fraction) = qiro::ton_wallet::balance_parts(nanos);
                // The gem: half way from the cover's color to white, the
                // accent on a plain card.
                let gem = match self.peer_cover_look(peer) {
                    Some(look) => Hsla::from(rgb(look.edge)).blend(gpui_kit::white().opacity(0.5)),
                    None => Hsla::from(crate::ui::chat_theme::accent_strong()),
                };
                crate::ui::profile_panels::profile_pill(
                    "profile-balance-pill",
                    None,
                    div()
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .text_color(if self.cover_tinted(peer) {
                                    gpui_kit::white().opacity(0.75)
                                } else {
                                    cx.theme().muted_foreground
                                })
                                .child(format!("{}:", tr(keys::Q_MONEY_BALANCE))),
                        )
                        .child(
                            gpui_kit::component::Icon::empty()
                                .path("icons/ton-gem.svg")
                                .size(px(15.))
                                .flex_none()
                                .ml(px(3.))
                                .mr(px(2.))
                                .text_color(gem),
                        )
                        .child(div().font_semibold().child(whole))
                        .child(div().font_semibold().text_size(px(11.)).child(fraction)),
                    pill_look,
                )
                .flex_none()
                .relative()
                // The card slides out of the pill: keep where it is.
                .child({
                    let seen = self.payments.wallet_pill.clone();
                    canvas(move |bounds, _, _| seen.set(Some(bounds)), |_, _, _, _| {})
                        .absolute()
                        .inset_0()
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_wallet_card(user_id, nanos, window, cx);
                }))
                .into_any_element()
            });
        let music = self.playlist_music_button(user_id, pill_look, cx);
        if music.is_some() || balance.is_some() {
            top = top.child(
                div()
                    .flex()
                    .justify_center()
                    .gap(px(6.))
                    .w_full()
                    .min_w_0()
                    // 10 under the buttons, not the cover's 16.
                    .mt(px(-6.))
                    .children(music)
                    .children(balance),
            );
        }
        let mut body = crate::ui::profile_panels::profile_sections();
        if let Some(warning) = self.unofficial_client_warning(user_id, cx) {
            body = body.child(warning);
        }
        // Qiro: the personal channel is the first card.
        if let Some(card) = self.profile_personal_channel_card(user_id, cx) {
            body = body.child(card);
        }
        // Details: value over label, left-aligned like a contact card.
        // Rows copy on tap and in the right-click menu (B10).
        if let Some(card) = self.profile_details_card(user_id, cx) {
            body = body.child(card);
        }
        // The verifying bot's description (tdesktop `addBotVerify`).
        if let Some(verification) = session.and_then(|s| s.user_bot_verification(user_id))
            && let Some(text) = qiro::bot_verification::profile_description(
                Some(verification),
                user.as_ref().is_some_and(|u| u.has_main_web_app),
            )
        {
            body =
                body.child(self.bot_verification_row(text, verification.icon_custom_emoji_id, cx));
        }
        body = body.children(self.bot_profile_blocks(user_id, cx));
        if let Some(rows) = self.bot_command_rows(user_id, cx) {
            body = body.child(rows);
        }
        let groups_in_common = info.as_ref().map_or(0, |i| i.extras.groups_in_common);
        let gifts = info.as_ref().map_or(0, |i| i.extras.gift_count);
        // Yours has its own three rows and no shared media.
        body = body.children(if is_self {
            self.own_profile_rows(user_id, gifts, cx)
        } else {
            self.media_counts_section(groups_in_common, gifts, cx)
        });
        body = body.children(self.profile_stories_section(cx));
        // Share, Edit and Delete contact, then Block, one card after the
        // media (tdesktop `ActionsFiller::fillUserActions`); a bot's Report
        // is its own card before it.
        if !is_self && user.is_some() {
            let blocked = info.as_ref().is_some_and(|i| i.blocked);
            let is_bot = user.as_ref().is_some_and(|u| u.is_bot);
            if let Some(report) = self.bot_report_row(user_id, cx) {
                body = body.child(crate::ui::pressable::panel_card(cx).child(report));
            }
            let mut danger = crate::ui::pressable::panel_card(cx)
                .children(self.profile_contact_rows(user_id, cx));
            if user.as_ref().is_some_and(|u| u.is_contact) {
                danger = danger.child(
                    crate::ui::pressable::profile_row(
                        "info-panel-delete-contact",
                        gpui_kit::assets::IconName::UserX,
                        tr(keys::INFO_DELETE_CONTACT),
                        // Qiro: an ordinary row; only Block is red.
                        false,
                        cx,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_group_confirm(GroupConfirmAction::DeleteContact { user_id }, cx);
                    })),
                );
            }
            danger = danger.child(
                crate::ui::pressable::profile_row(
                    "info-panel-block-user",
                    gpui_kit::assets::IconName::Ban,
                    match (is_bot, blocked) {
                        (true, true) => tr(keys::PROFILE_RESTART_BOT),
                        (true, false) => tr(keys::PROFILE_BLOCK_BOT),
                        (false, true) => tr(keys::PROFILE_UNBLOCK_USER),
                        (false, false) => tr(keys::PROFILE_BLOCK_USER),
                    },
                    !blocked,
                    cx,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    if is_bot {
                        this.toggle_bot_block(user_id, blocked, window, cx);
                        return;
                    }
                    this.open_group_confirm(
                        GroupConfirmAction::BlockContact {
                            user_id,
                            block: !blocked,
                        },
                        cx,
                    );
                }))
                .test_support(),
            );
            body = body.child(danger);
        }
        // Phase B2: encryption-key section — only when the open chat is a
        // Ready secret chat with this user (the key is meaningful once
        // the session is established). Missing/short hashes render the
        // still-loading note inside the section.
        if let Some(record) = session
            .as_ref()
            .and_then(|s| s.open_ready_secret_chat_for_user(user_id))
        {
            body = body.child(self.encryption_key_section(record, cx));
            body = body.child(self.secret_passcode_hint(user_id, cx));
        }
        crate::ui::profile_panels::profile_stack(top, body)
    }

    /// Phase S1: per-secret-chat passcode hint (TGX `SecretPasscodeInfo`,
    /// paraphrased, with the peer's name). The hint only — setting an
    /// additional per-chat passcode needs a full app passcode feature,
    /// which is out of this slice.
    pub(in crate::ui) fn secret_passcode_hint(
        &self,
        user_id: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = Self::secret_peer_name(self.session(), user_id, tr(keys::Q_PEOPLE_THIS_CHAT));
        div()
            .flex()
            .flex_col()
            .w_full()
            .gap_2()
            .pt_2()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(keys::Q_PEOPLE_PASSCODE)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr_with(
                        keys::Q_PEOPLE_SECRET_PASSCODE_ABOUT,
                        &[("name", &name)],
                    )),
            )
            .into_any_element()
    }

    /// The panel of a group whose chat is not known: its name alone.
    fn unknown_group_panel(title: String) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .items_center()
            .p_4()
            .child(div().text_lg().font_semibold().child(title))
            .into_any_element()
    }

    /// Supergroup/channel panel: title, member count, description.
    pub(in crate::ui) fn supergroup_info_panel(
        &self,
        supergroup_id: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let session = self.session();
        let Some((title, chat_id, is_channel)) = session
            .and_then(|s| s.supergroup_chat(supergroup_id))
            .and_then(|chat| match chat.kind {
                ChatKind::Supergroup { is_channel, .. } => {
                    Some((chat.title.clone(), chat.id, is_channel))
                }
                _ => None,
            })
        else {
            // No chat for this supergroup (removed, left, not loaded): its
            // id is not a chat id, so no row acts on it.
            return Self::unknown_group_panel(tr_with(
                keys::Q_PEOPLE_GROUP,
                &[("supergroup_id", &supergroup_id.to_string())],
            ));
        };
        let info = session
            .and_then(|s| s.groups.supergroup_full_infos.get(&supergroup_id))
            .cloned();
        let description = info
            .as_ref()
            .map(|i| i.description.clone())
            .unwrap_or_default();
        let members = info.as_ref().map(|i| i.member_count).unwrap_or(0);
        let mut body = self.supergroup_identity(chat_id, title.clone(), is_channel, members, cx);
        body = body.children(self.profile_action_row(ProfilePeer::Chat(chat_id), cx));
        let top = body;
        let mut body = crate::ui::profile_panels::profile_sections();
        let about = (!description.is_empty()).then(|| {
            // tdesktop strips external links from a group's description.
            let entities = info
                .as_ref()
                .map(|i| i.description_entities.clone())
                .unwrap_or_default();
            let entities = if is_channel {
                entities
            } else {
                qiro::text::about::strip_external_links(&description, &entities)
            };
            self.about_text_block(chat_id, &description, &entities, cx)
        });
        // Qiro `makeInfo`: description, link and location share one card.
        body = body.children(self.group_link_card(supergroup_id, chat_id, &title, about, cx));
        body = body.children(self.joined_date_card(chat_id, is_channel, cx));
        if let Some(verification) =
            session.and_then(|s| s.supergroup_bot_verification(supergroup_id))
            && let Some(text) =
                qiro::bot_verification::profile_description(Some(verification), false)
        {
            body =
                body.child(self.bot_verification_row(text, verification.icon_custom_emoji_id, cx));
        }
        // Phase D2: statistics entry point — shown only when
        // `supergroupFullInfo.can_get_statistics` is true (schema 1.8.67,
        // line 2792); `getChatStatistics` errors when it is false.
        if info.as_ref().is_some_and(|i| i.can_get_statistics) {
            let stats_chat_id = chat_id;
            body = body.child(
                Button::new("open-channel-statistics")
                    .label(tr(keys::Q_PEOPLE_STATISTICS))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_info_panel_target(
                            InfoPanelTarget::Statistics(stats_chat_id.0),
                            window,
                            cx,
                        );
                    })),
            );
        }
        if let Some(section) = self.media_counts_section(0, 0, cx) {
            body = body.child(section);
        }
        // B10: channels similar to this one (`getChatSimilarChats`).
        if is_channel && let Some(section) = self.similar_channels_section(chat_id, cx) {
            body = body.child(section);
        }
        body = body.children(self.channel_balance_row(chat_id, cx));
        // Slice G1: group/channel management — members, permissions,
        // invite link, join requests, username, broadcast upgrade,
        // leave/delete. Every row is capability-gated inside.
        // tdesktop's channel actions: Join Channel, Leave channel (in the
        // management section), then Report for a channel the viewer does
        // not own.
        let join_row = if is_channel {
            self.channel_join_row(chat_id, cx)
        } else {
            None
        };
        // A channel the viewer has not joined has nothing to manage, so the
        // section (an empty header) is left out.
        let not_joined = join_row.is_some();
        // Qiro `fillChannelActions`: Join and Report share one card; a
        // subscriber's Leave and Report do too (mokaGram's red card).
        let report_row = if is_channel {
            self.channel_report_row(chat_id, cx)
        } else {
            None
        };
        if !not_joined {
            body = body.children(
                self.group_management_section(chat_id, is_channel, false, report_row, cx),
            );
        } else {
            body = body.child(
                crate::ui::pressable::panel_card(cx)
                    .children(join_row)
                    .children(report_row),
            );
        }
        // A channel's subscriber list is for its admins (`canViewMembers`).
        let sees_members = !is_channel
            || self
                .session()
                .is_some_and(|s| s.chat_owner_or_admin(chat_id));
        body = body.children(
            sees_members
                .then(|| self.inline_members_block(InfoPanelTarget::Supergroup(supergroup_id), cx))
                .flatten()
                .map(|block| crate::ui::pressable::panel_card(cx).p_2().child(block)),
        );
        crate::ui::profile_panels::profile_stack(top, body)
    }

    /// The top of `supergroup_info_panel`: avatar, title with badges and
    /// the member count with how many are online. A method of its own, so the panel's
    /// frame does not also hold this builder chain
    /// (docs/decisions/main-thread-stack.md).
    fn supergroup_identity(
        &self,
        chat_id: ChatId,
        title: String,
        is_channel: bool,
        members: i32,
        cx: &mut Context<Self>,
    ) -> Div {
        let session = self.session();
        let online = session
            .and_then(|s| {
                s.chats
                    .get(&chat_id.0)
                    .and_then(|c| s.group_member_counts(c))
            })
            .map_or(0, |(_, online)| online);
        // Parity slice: the panel avatar reuses the chat-list avatar (photo
        // or colored initials).
        let roots = self.media_display_roots();
        let photo = session
            .and_then(|s| s.chat_photo_path(chat_id))
            .and_then(|path| sandboxed_display_path(path, &roots));
        let verify_icon = session
            .and_then(|s| s.chats.get(&chat_id.0))
            .and_then(|chat| self.bot_verify_icon_path(chat));
        // Verified check, emoji status or SCAM / FAKE chip after the title
        // (`Info::Profile::Badge`).
        let badges = session
            .and_then(|s| {
                s.chats
                    .get(&chat_id.0)
                    .map(|chat| s.chat_header_badges(chat))
            })
            .unwrap_or_default();
        let badges = self.info_header_badges(badges, ProfilePeer::Chat(chat_id), &title, cx);
        let peer = ProfilePeer::Chat(chat_id);
        let tinted = self.cover_tinted(peer);
        let avatar = self.chat_photo_avatar(chat_id, &title, photo.as_deref(), cx);
        let avatar = self.pinned_gifts_around(peer, avatar, cx);
        self.paint_peer_cover(crate::ui::profile_panels::profile_top_card(cx), peer)
            .child(avatar)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    // Qiro: the name 9 under the photo (the card gaps 16).
                    .mt(px(-7.))
                    .gap(px(1.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .max_w_full()
                            .when_some(verify_icon, |this, path| {
                                this.child(crate::ui::bot_verify_icon::bot_verify_icon(path))
                            })
                            .child(
                                div()
                                    .min_w_0()
                                    // Qiro `boxTitle`: 16 semibold.
                                    .text_size(px(16.))
                                    .line_height(px(20.))
                                    .font_semibold()
                                    .truncate()
                                    .child(super::bidi_line::one_line_plain(title.clone())),
                            )
                            .children(badges),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .text_color(if tinted {
                                gpui_kit::white().opacity(0.75)
                            } else {
                                cx.theme().muted_foreground
                            })
                            .when(members > 0, |this| {
                                this.child(qiro::inline_members::member_status_line(
                                    members, is_channel, online,
                                ))
                            }),
                    ),
            )
    }

    /// Slice G1: basic-group info panel. Basic groups have no
    /// `supergroupFullInfo` — the panel shows the title, the member
    /// list entry point (`getBasicGroupFullInfo`), and the management
    /// section.
    pub(in crate::ui) fn basic_group_info_panel(
        &self,
        basic_group_id: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some((title, chat_id)) = self.session().and_then(|s| {
            s.chats.values().find_map(|chat| match chat.kind {
                ChatKind::BasicGroup { basic_group_id: id } if id == basic_group_id => {
                    Some((chat.title.clone(), chat.id))
                }
                _ => None,
            })
        }) else {
            return Self::unknown_group_panel(tr_with(
                keys::Q_PEOPLE_GROUP_2,
                &[("basic_group_id", &basic_group_id.to_string())],
            ));
        };
        let member_count = self
            .session()
            .and_then(|s| s.groups.basic_group_members.get(&chat_id.0))
            .and_then(|fetch| match fetch {
                SupergroupMembersFetch::Loaded { total_count, .. } => Some(*total_count),
                _ => None,
            });
        let online = self
            .session()
            .and_then(|s| {
                s.chats
                    .get(&chat_id.0)
                    .and_then(|c| s.group_member_counts(c))
            })
            .map_or(0, |(_, online)| online);
        let roots = self.media_display_roots();
        let photo = self
            .session()
            .and_then(|s| s.chat_photo_path(chat_id))
            .and_then(|path| sandboxed_display_path(path, &roots));
        let mut body = crate::ui::profile_panels::profile_top_card(cx)
            .child(self.chat_photo_avatar(chat_id, &title, photo.as_deref(), cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    // Qiro: the name 9 under the photo (the card gaps 16).
                    .mt(px(-7.))
                    .gap(px(1.))
                    .child(
                        div()
                            .text_size(px(16.))
                            .line_height(px(20.))
                            .font_semibold()
                            .max_w_full()
                            .truncate()
                            .child(super::bidi_line::one_line_plain(title.clone())),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .text_color(cx.theme().muted_foreground)
                            .when_some(member_count, |this, count| {
                                this.child(qiro::inline_members::member_status_line(
                                    count, false, online,
                                ))
                            }),
                    ),
            );
        body = body.children(self.profile_action_row(ProfilePeer::Chat(chat_id), cx));
        let top = body;
        let mut body = crate::ui::profile_panels::profile_sections();
        // `basicGroupFullInfo.description`, plain text.
        let description = self
            .session()
            .and_then(|s| s.chat_description(chat_id))
            .unwrap_or_default()
            .to_string();
        if !description.is_empty() {
            body = body.child(
                crate::ui::pressable::panel_card(cx).child(self.about_text_block(
                    chat_id,
                    &description,
                    &[],
                    cx,
                )),
            );
        }
        body = body.children(self.joined_date_card(chat_id, false, cx));
        if let Some(section) = self.media_counts_section(0, 0, cx) {
            body = body.child(section);
        }
        body = body.children(self.group_management_section(chat_id, false, true, None, cx));
        body = body.children(
            self.inline_members_block(InfoPanelTarget::BasicGroup(basic_group_id), cx)
                .map(|block| crate::ui::pressable::panel_card(cx).p_2().child(block)),
        );
        crate::ui::profile_panels::profile_stack(top, body)
    }
}

impl QiroApp {
    /// mokaGram: "You joined this group: October 10 at 3:22".
    fn joined_date_card(
        &self,
        chat_id: ChatId,
        is_channel: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let joined = self
            .session()
            .and_then(|s| s.chats.get(&chat_id.0))
            .and_then(|chat| chat.my_joined_date)
            .filter(|date| *date > 0)?;
        let now = qiro::local_time::civil_local(qiro::local_time::now_unix());
        let date =
            qiro::local_time::viewer_stamp(&qiro::local_time::civil_local(i64::from(joined)), &now);
        let key = if is_channel {
            keys::Q_PEOPLE_YOU_JOINED_CHANNEL
        } else {
            keys::Q_PEOPLE_YOU_JOINED_GROUP
        };
        Some(
            crate::ui::pressable::panel_card(cx)
                .child(
                    div()
                        .px(px(24.))
                        .py(px(10.))
                        .text_size(px(13.))
                        .text_color(cx.theme().muted_foreground)
                        .child(tr_with(key, &[("date", &date)])),
                )
                .into_any_element(),
        )
    }
}
