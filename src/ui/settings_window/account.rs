//! The Account page (tdesktop "My Account"): your photo and name on top,
//! then a row per profile field with its current value, your accounts,
//! contacts, and Log out at the end.
#![deny(clippy::indexing_slicing)]

use super::QiroApp;
use super::rows::{ROW_TITLE_SIZE, danger_row, group, info_row, link_row, switch_row};
use crate::ui::dialogs::edit_profile::ProfileField;
use crate::ui::navigation::NavigationAction as Nav;
use crate::ui::profile_photo_sources::{PhotoTarget, SourceMode};
use crate::ui::settings_window::rows::ROW_CAPTION_SIZE;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::peer_color::PeerColorTab;

/// What the profile rows show, read once per render.
#[derive(Default)]
struct Profile {
    name: String,
    phone: String,
    username: String,
    bio: String,
    birthday: Option<String>,
    channel: Option<String>,
    photo: Option<std::path::PathBuf>,
    badges: Vec<qiro::peer_badge::TitleBadge>,
    me: i64,
}

impl QiroApp {
    fn account_profile(&self) -> Option<Profile> {
        let session = self.session()?;
        let me = session.my_user_id?;
        let user = session.user(me)?;
        let info = session.user_full_info(me);
        let channel = info
            .map_or(0, |i| i.extras.personal_chat_id)
            .ne(&0)
            .then(|| info.and_then(|i| session.chats.get(&i.extras.personal_chat_id)))
            .flatten()
            .map(|chat| chat.title.clone());
        Some(Profile {
            me,
            badges: qiro::peer_badge::header_badges(
                user.verification,
                user.is_premium && session.premium_badges_shown(),
                user.emoji_status_id,
            ),
            name: qiro::streamer::shown(qiro::streamer::Field::Name, &user.display_name()),
            phone: if user.phone_number.is_empty() {
                String::new()
            } else {
                // Streamer mode masks it wherever this card shows it.
                qiro::streamer::shown(
                    qiro::streamer::Field::Phone,
                    &crate::ui::group_panels::format_phone(&user.phone_number),
                )
            },
            username: user.editable_username.clone(),
            bio: info.map(|i| i.bio.clone()).unwrap_or_default(),
            birthday: info
                .and_then(|i| i.extras.birthdate)
                .map(crate::ui::group_panels::format_birthday),
            channel,
            photo: session.user_photo_path(me).and_then(|path| {
                qiro::local_path::sandboxed_display_path(path, &self.media_display_roots())
            }),
        })
    }

    pub(super) fn account_page(&mut self, cx: &mut Context<Self>) -> Div {
        let profile = self.account_profile().unwrap_or_else(|| {
            // Until Telegram names you: what the account was last known by.
            let face = self.on_screen_account_face();
            Profile {
                name: face.name,
                photo: face.photo,
                ..Profile::default()
            }
        });
        let add = || SharedString::from(tr(keys::SETTINGS_CHANNEL_ADD));
        let suggestion = self.settings_phone_suggestion(cx);
        let phone_ids: &'static [&'static str] = if suggestion.is_some() {
            &["account.phone_number", "account.change_number"]
        } else {
            &[
                "account.phone_number",
                "account.change_number",
                "account.phone_suggestion",
            ]
        };
        // Qiro "Информация": a bio card, then tinted rows with the
        // value in the accent colour.
        let bio_card = self.setting_spot(
            &["account.bio"],
            info_row(
                "settings-row-bio",
                IconName::Info,
                0xff9500,
                if profile.bio.is_empty() {
                    SharedString::from(tr(keys::BIO_PLACEHOLDER))
                } else {
                    profile.bio.replace('\n', " ").into()
                },
                profile.bio.is_empty().then(add),
                Self::edit_field_listener(ProfileField::Bio, cx),
                cx,
            ),
            cx,
        );
        let identity_rows = vec![
            self.setting_spot(
                &["account.first_name", "account.last_name"],
                info_row(
                    "settings-row-name",
                    IconName::User,
                    0x3a8bff,
                    tr(keys::SETTINGS_NAME_LABEL),
                    Some(profile.name.clone().into()),
                    Self::edit_field_listener(ProfileField::Name, cx),
                    cx,
                ),
                cx,
            ),
            self.setting_spot(
                phone_ids,
                info_row(
                    "settings-row-phone",
                    IconName::Phone,
                    0x34c759,
                    tr(keys::SETTINGS_PHONE_LABEL),
                    Some(profile.phone.clone().into()),
                    cx.listener(|this, _, _, cx| this.open_change_phone_dialog(cx)),
                    cx,
                ),
                cx,
            ),
            self.setting_spot(
                &["account.username", "account.collectible_usernames"],
                info_row(
                    "settings-row-username",
                    IconName::AtSign,
                    0x2ec4b6,
                    tr(keys::SETTINGS_USERNAME_LABEL),
                    Some(if profile.username.is_empty() {
                        tr(keys::SETTINGS_USERNAME_ADD).into()
                    } else {
                        qiro::streamer::shown(
                            qiro::streamer::Field::Username,
                            &format!("@{}", profile.username),
                        )
                        .into()
                    }),
                    Self::edit_field_listener(ProfileField::Username, cx),
                    cx,
                ),
                cx,
            ),
        ];
        let extra_rows = vec![
            self.setting_spot(
                &["account.personal_channel"],
                info_row(
                    "settings-row-personal-channel",
                    IconName::Megaphone,
                    0x3a8bff,
                    tr(keys::SETTINGS_CHANNEL_LABEL),
                    Some(profile.channel.clone().map_or_else(add, Into::into)),
                    cx.listener(|this, _, _, cx| this.open_personal_channel_dialog(cx)),
                    cx,
                ),
                cx,
            ),
            self.setting_spot(
                &["account.name_color"],
                info_row(
                    "settings-row-name-color",
                    IconName::Palette,
                    0xaf52de,
                    tr(keys::SETTINGS_THEME_NAME_COLOR),
                    None,
                    cx.listener(|this, _, _, cx| {
                        this.open_peer_color_dialog(PeerColorTab::Profile, cx)
                    }),
                    cx,
                ),
                cx,
            ),
            info_row(
                "settings-row-qr-code",
                IconName::QrCode,
                0x5856d6,
                tr(keys::GROUP_INVITE_CONTEXT_QR),
                None,
                cx.listener(|this, _, _, cx| this.open_own_qr_box(cx)),
                cx,
            ),
        ];
        let birthday_row = self.setting_spot(
            &["account.birthday"],
            info_row(
                "settings-row-birthday",
                IconName::Gift,
                0xff2d55,
                tr(keys::SETTINGS_BIRTHDAY_LABEL),
                Some(profile.birthday.clone().map_or_else(add, Into::into)),
                cx.listener(|this, _, window, cx| this.open_birthday_dialog(window, cx)),
                cx,
            ),
            cx,
        );
        div()
            .flex()
            .flex_col()
            .gap(px(crate::ui::settings_window::rows::CARD_GAP))
            .w_full()
            .child(self.setting_spot(&["account.photo"], self.account_header(&profile, cx), cx))
            .children(suggestion.map(|card| {
                div()
                    .mb_2()
                    .child(self.setting_spot(&["account.phone_suggestion"], card, cx))
            }))
            .child(group(None, [bio_card]))
            .child(group(None, identity_rows))
            .child(group(None, extra_rows))
            .child(group(None, [birthday_row]))
            .child(group(
                Some(tr(keys::Q_SETTINGS_ACCOUNT_SEC_ACCOUNTS)),
                [self.setting_spot(
                    &["account.accounts", "account.add_account"],
                    self.account_list(cx),
                    cx,
                )],
            ))
            .children(self.birthday_contacts_block(cx))
            .child(group(
                Some(tr(keys::Q_SETTINGS_ACCOUNT_SEC_SESSION)),
                [
                    self.setting_spot(
                        &[
                            "account.delete_account",
                            "account.auto_delete",
                            "account.account_ttl",
                        ],
                        self.account_nav_row(
                            Nav::Account,
                            tr(keys::Q_NAVIGATION_ACCOUNT_DELETION_AND_INACTIVITY),
                            cx,
                        ),
                        cx,
                    ),
                    // Log out ends the Account page (owner, 2026-10-21: here,
                    // not pinned to the sidebar).
                    self.setting_spot(
                        &["account.log_out"],
                        danger_row(
                            "settings-row-log-out",
                            IconName::LogOut,
                            tr(keys::Q_PREFS_LOG_OUT),
                            cx.listener(|this, _, _, cx| {
                                this.settings
                                    .set_box(crate::ui::settings_state::SettingsBox::LogOut, true);
                                this.open_box(crate::ui::shell::DialogKind::LogOut);
                                cx.notify();
                            }),
                            cx,
                        ),
                        cx,
                    ),
                ],
            ))
    }

    /// Your accounts as Qiro lists them: photo (the one on screen in
    /// an accent ring) and name; a click switches. Add account last.
    fn account_list(&self, cx: &mut Context<Self>) -> AnyElement {
        use qiro::settings::{active_account, safe_app_root};
        let active = safe_app_root().map(|r| active_account(&r));
        let accent = cx.theme().primary;
        let hover = cx.theme().foreground.opacity(0.06);
        let row = |id: ElementId| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap(px(14.))
                .px(px(10.))
                .h(px(48.))
                .rounded(px(12.))
                .cursor_pointer()
                .role(gpui_kit::Role::Button)
                .hover(move |s| s.bg(hover))
                .text_size(ROW_TITLE_SIZE)
                .font_medium()
        };
        let list = div().flex().flex_col();
        let mut list = crate::ui::account_drag::account_drop_area(list, cx);
        for record in self.shown_accounts(cx) {
            let is_active = active.as_ref().is_some_and(|a| a == &record.key);
            let crate::ui::account_face::AccountFace { name, photo } = self.account_face(&record);
            let row = row(SharedString::from(format!("settings-account-{}", record.key)).into())
                .aria_label(SharedString::from(name.clone()))
                .child(
                    div()
                        .rounded_full()
                        .p(px(2.))
                        .when(is_active, |d| d.border_2().border_color(accent).p(px(1.)))
                        .child(crate::ui::chat_row::chat_avatar(
                            &name,
                            photo.as_deref(),
                            32.,
                        )),
                )
                .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                .when(!is_active, |this| {
                    let key = record.key.clone();
                    this.on_click(cx.listener(move |this, _, window, cx| {
                        this.close_settings();
                        this.switch_account(&key, &name, window, cx);
                    }))
                });
            let row = self.account_drag_source(&record, row, cx);
            list = list.child(self.account_place(&record, 48., row, cx));
        }
        list.child(
            row("settings-add-account".into())
                .aria_label(tr(keys::Q_OPS_ADD_ACCOUNT))
                .child(
                    div()
                        .size(px(32.))
                        .m(px(2.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(accent)
                        .text_color(gpui_kit::white())
                        .child(Icon::new(IconName::Plus).size_4()),
                )
                .child(tr(keys::Q_OPS_ADD_ACCOUNT))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.close_settings();
                    this.add_account_now(window, cx);
                })),
        )
        .into_any_element()
    }

    /// Contacts: sync with the servers, import a vCard, delete synced ones.
    pub(super) fn account_contacts(&self, cx: &mut Context<Self>) -> AnyElement {
        let sync_on = self
            .session()
            .map(|s| s.settings.contact_prefs.sync_enabled)
            .unwrap_or(true);
        let notice = self
            .session()
            .and_then(|s| s.users_state.contacts_notice.clone());
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(group(
                Some(tr(keys::CONTACTS_HEADER)),
                [
                    // Desktop has no address book: the switch keeps the
                    // Contacts tab up to date with the servers.
                    self.setting_spot(
                        &["privacy.sync_contacts"],
                        switch_row(
                            "contacts-sync-toggle",
                            tr(keys::Q_PREFS_SYNC_CONTACTS),
                            Some(tr(keys::Q_PREFS_KEEPS_THE_CONTACTS_TAB_UP)),
                            sync_on,
                            cx.listener(|this, &on, _, cx| this.set_contact_sync(on, cx)),
                            cx,
                        ),
                        cx,
                    ),
                    self.setting_spot(
                        &["privacy.import_contacts"],
                        link_row(
                            "contacts-import-open",
                            tr(keys::Q_PREFS_IMPORT_CONTACTS),
                            None,
                            cx.listener(|this, _, window, cx| {
                                this.open_import_contacts_dialog(window, cx)
                            }),
                            cx,
                        ),
                        cx,
                    ),
                    self.setting_spot(
                        &["privacy.delete_synced_contacts"],
                        danger_row(
                            "contacts-delete-synced",
                            IconName::Delete,
                            tr(keys::Q_PREFS_DELETE_SYNCED_CONTACTS),
                            cx.listener(|this, _, _, cx| {
                                this.open_group_confirm(
                                    crate::ui::GroupConfirmAction::DeleteSyncedContacts,
                                    cx,
                                );
                            }),
                            cx,
                        ),
                        cx,
                    ),
                ],
            ))
            .when_some(notice, |this, notice| {
                this.child(
                    div()
                        .px_1()
                        .text_size(ROW_CAPTION_SIZE)
                        .text_color(cx.theme().muted_foreground)
                        .child(notice),
                )
            })
            .into_any_element()
    }

    fn edit_field_listener(
        field: ProfileField,
        cx: &mut Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |this, _, window, cx| this.open_profile_field(field, window, cx))
    }

    fn account_nav_row(
        &self,
        action: Nav,
        title: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        link_row(
            SharedString::from(format!("settings-row-{action:?}")),
            title,
            None,
            cx.listener(move |this, _, window, cx| this.navigate(action, window, cx)),
            cx,
        )
    }

    /// The large photo, name, and phone · @username; clicking edits.
    fn account_header(&self, profile: &Profile, cx: &mut Context<Self>) -> AnyElement {
        let mut detail = profile.phone.clone();
        if !profile.username.is_empty() {
            if !detail.is_empty() {
                detail.push_str(" · ");
            }
            detail.push_str(&qiro::streamer::shown(
                qiro::streamer::Field::Username,
                &format!("@{}", profile.username),
            ));
        }
        let qiro_badge = self
            .qiro_badge(
                crate::ui::status_emoji::StatusSurface::Profile,
                profile.me,
                cx,
            )
            .map(|face| crate::ui::qiro_badge_ui::qiro_badge_element(face, None));
        div()
            .id("settings-account-header")
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .w_full()
            .py_2()
            .child(self.account_photo(profile, cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .max_w_full()
                    .children(qiro_badge)
                    .child(
                        div()
                            .text_xl()
                            .font_semibold()
                            .truncate()
                            .child(profile.name.clone()),
                    )
                    .children(profile.badges.iter().map(|&badge| {
                        let glyph = match badge {
                            qiro::peer_badge::TitleBadge::EmojiStatus(id) => self.status_glyph(
                                crate::ui::status_emoji::StatusSurface::Profile,
                                ("settings-account", profile.me),
                                id,
                                cx,
                            ),
                            _ => None,
                        };
                        crate::ui::chat_row::title_badge_element(badge, glyph, None, cx)
                    })),
            )
            .child(
                div()
                    .text_size(ROW_CAPTION_SIZE)
                    .text_color(cx.theme().muted_foreground)
                    .child(detail),
            )
            .children(crate::ui::qiro_badge_ui::qiro_badge_line(profile.me, false))
            .into_any_element()
    }

    /// The photo opens your photos in the viewer (the edit box when there
    /// is none); the camera badge holds Qiro's sources menu.
    fn account_photo(&self, profile: &Profile, cx: &mut Context<Self>) -> AnyElement {
        const SIZE: f32 = 96.;
        let me = profile.me;
        let has_photo = profile.photo.is_some();
        let owner = cx.entity().downgrade();
        let badge = Button::new("settings-account-photo-add")
            .primary()
            .rounded(ButtonRounded::Size(px(16.)))
            .size(px(32.))
            .p_0()
            .border_2()
            .border_color(cx.theme().background)
            .icon(Icon::new(IconName::Camera).size(px(16.)))
            .tooltip(tr(keys::PROFILE_SET_PHOTO_BUTTON))
            .accessibility_label(tr(keys::PROFILE_SET_PHOTO_BUTTON))
            .dropdown_menu(move |menu, _, cx| photo_sources_menu(menu, owner.clone(), cx));
        div()
            .relative()
            .size(px(SIZE))
            .child(
                div()
                    .id("settings-account-photo")
                    .rounded_full()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if has_photo {
                            this.open_peer_photos(qiro::state::PhotoOwner::User(me), cx)
                        } else {
                            this.choose_photo_or_video(PhotoTarget::Profile, window, cx)
                        }
                    }))
                    .child(crate::ui::chat_row::chat_avatar(
                        &profile.name,
                        profile.photo.as_deref(),
                        SIZE,
                    )),
            )
            .child(div().absolute().right(px(-2.)).bottom(px(-2.)).child(badge))
            .into_any_element()
    }
}

/// Qiro's photo sources menu (photo or video, camera, clipboard,
/// emoji) for your own photo: the Account page badge and the avatar on
/// the Settings list share it.
pub(super) fn photo_sources_menu(
    menu: gpui_kit::component::menu::PopupMenu,
    owner: WeakEntity<QiroApp>,
    cx: &App,
) -> gpui_kit::component::menu::PopupMenu {
    let pasteable = crate::ui::photo_editor_profile::clipboard_image(cx).is_some();
    let item = |label: &str,
                icon: IconName,
                action: fn(&mut QiroApp, &mut Window, &mut Context<QiroApp>)| {
        let owner = owner.clone();
        PopupMenuItem::new(label.to_string())
            .icon(icon)
            .on_click(move |_, window, cx| {
                let _ = owner.update(cx, |this, cx| action(this, window, cx));
            })
    };
    let menu = menu
        .item(item(
            tr(keys::ATTACH_PHOTO_OR_VIDEO),
            IconName::Image,
            |this, window, cx| this.choose_photo_or_video(PhotoTarget::Profile, window, cx),
        ))
        .item(item(
            tr(keys::Q_PEOPLE_CAMERA),
            IconName::Camera,
            |this, window, cx| {
                this.open_profile_field(ProfileField::Photo, window, cx);
                this.open_photo_source(SourceMode::Camera, window, cx)
            },
        ));
    let menu = if pasteable {
        menu.item(item(
            tr(keys::PROFILE_PHOTO_FROM_CLIPBOARD),
            IconName::Copy,
            |this, window, cx| this.paste_photo_from_clipboard(PhotoTarget::Profile, window, cx),
        ))
    } else {
        menu
    };
    menu.item(item(
        tr(keys::Q_PEOPLE_USE_AN_EMOJI),
        IconName::FaceSlightlySmiling,
        |this, window, cx| {
            this.open_profile_field(ProfileField::Photo, window, cx);
            this.open_photo_source(SourceMode::Emoji, window, cx)
        },
    ))
}
