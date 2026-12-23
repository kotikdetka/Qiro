//! The details card of a user profile: bio, phone, username, link,
//! birthday, personal channel and the private note.
#![deny(clippy::indexing_slicing)]

use super::*;

/// What a tap on a detail row does.
#[derive(Clone)]
enum RowAction {
    /// Only copy the value (the row's copy action).
    None,
    /// Open the birthday form (your own profile).
    EditBirthday,
    /// Open the personal channel picker (your own profile).
    PickPersonalChannel,
    /// Open the main tab chooser (your own profile).
    /// Open the edit-contact box focused on the note.
    EditNote(i64),
    /// A collectible username or phone number: the box with where and for
    /// how much it was bought (tdesktop `internal:collectible_*` links).
    Collectible { entity: String, copy_text: String },
}

/// One value-over-label row of the profile details card.
struct DetailRow {
    id: &'static str,
    value: String,
    label: String,
    copy: Option<CopyAction>,
    action: RowAction,
    /// Muted value (an "Add …" call to action on your own profile).
    hint: bool,
    /// A second right-click item (the username row also copies its link).
    extra_copy: Option<CopyAction>,
}

/// A name inside the username row with its own rounded hover; the negative
/// margin keeps the text where it was without the pill.
fn name_pill(id: impl Into<gpui_kit::ElementId>, hover: Hsla) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .mx(px(-3.))
        .px(px(3.))
        .rounded(px(6.))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
}

/// The `+digits` form copied from the phone row.
fn copyable_phone(raw: &str) -> String {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    format!("+{digits}")
}

/// Your own value, as streamer mode shows it.
fn own_masked(is_self: bool, field: qiro::streamer::Field, real: String) -> String {
    if is_self {
        qiro::streamer::shown(field, &real)
    } else {
        real
    }
}

impl QiroApp {
    /// The details card of a user profile: bio, phone, username, link,
    /// birthday, personal channel and the private note. Rows copy their
    /// value on tap and in the right-click menu; the birthday and personal
    /// channel rows of your own profile open their editors instead.
    pub(in crate::ui) fn profile_details_card(
        &self,
        user_id: i64,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let session = self.session()?;
        let user = session.user(user_id)?;
        let info = session.user_full_info(user_id);
        let is_self = session.my_user_id == Some(user_id);
        let mut rows: Vec<DetailRow> = Vec::new();
        if let Some(bio) = info.map(|i| i.bio.clone()).filter(|b| !b.is_empty()) {
            rows.push(DetailRow {
                id: "info-bio",
                copy: Some(CopyAction {
                    text: bio.clone(),
                    menu: tr(keys::Q_PEOPLE_COPY_BIO),
                    toast: tr(keys::Q_PEOPLE_BIO_COPIED_TO_CLIPBOARD),
                }),
                value: bio,
                label: tr(keys::INFO_BIO_LABEL).into(),
                action: RowAction::None,
                hint: false,
                extra_copy: None,
            });
        }
        // tdesktop `PhoneOrHiddenValue`: a collectible number is a link to
        // its box; so is a username that cannot be edited.
        let collectible_phone = session
            .payments
            .hub
            .fragment
            .is_collectible_phone(&user.phone_number);
        if !user.phone_number.is_empty() {
            // Qiro order: phone, then bio (`info_profile_actions.cpp`).
            rows.insert(
                0,
                DetailRow {
                    id: "info-phone",
                    value: own_masked(
                        is_self,
                        qiro::streamer::Field::Phone,
                        format_phone(&user.phone_number),
                    ),
                    label: tr(keys::INFO_MOBILE_LABEL).into(),
                    copy: Some(CopyAction {
                        text: copyable_phone(&user.phone_number),
                        menu: tr(keys::PROFILE_COPY_PHONE),
                        toast: tr(keys::Q_PEOPLE_PHONE_NUMBER_COPIED_TO_CLIPBOARD),
                    }),
                    action: if collectible_phone {
                        RowAction::Collectible {
                            entity: copyable_phone(&user.phone_number),
                            copy_text: String::new(),
                        }
                    } else {
                        RowAction::None
                    },
                    hint: false,
                    extra_copy: None,
                },
            );
        }
        let other_usernames: Vec<String> = user
            .active_usernames
            .iter()
            .filter(|name| **name != user.username)
            .cloned()
            .collect();
        if !user.username.is_empty() {
            rows.push(DetailRow {
                id: "info-username",
                value: own_masked(
                    is_self,
                    qiro::streamer::Field::Username,
                    format!("@{}", user.username),
                ),
                // Every other active username as "also @b, @c" (tdesktop).
                label: if other_usernames.is_empty() {
                    tr(keys::INFO_USERNAME_LABEL).into()
                } else {
                    format!(
                        "{} @{}",
                        tr(keys::INFO_USERNAMES_LABEL),
                        other_usernames.join(", @")
                    )
                },
                copy: Some(CopyAction {
                    text: format!("@{}", user.username),
                    menu: tr(keys::Q_PEOPLE_COPY_USERNAME),
                    toast: tr(keys::Q_PEOPLE_USERNAME_COPIED_TO_CLIPBOARD),
                }),
                action: if user.collectible_usernames.contains(&user.username) {
                    RowAction::Collectible {
                        entity: user.username.clone(),
                        copy_text: profile_link(&user.username),
                    }
                } else {
                    RowAction::None
                },
                hint: false,
                extra_copy: Some(CopyAction {
                    text: profile_link(&user.username),
                    menu: tr(keys::CONTEXT_COPY_LINK),
                    toast: tr(keys::STAR_REF_LINK_COPIED_TITLE),
                }),
            });
        }
        match info.and_then(|i| i.extras.birthdate) {
            Some(birthday) => rows.push(DetailRow {
                id: "info-birthday",
                value: crate::ui::group_panels::format_birthday(birthday),
                label: tr(keys::Q_PEOPLE_BIRTHDAY).into(),
                copy: None,
                action: if is_self {
                    RowAction::EditBirthday
                } else {
                    RowAction::None
                },
                hint: false,
                extra_copy: None,
            }),
            None if is_self => rows.push(DetailRow {
                id: "info-birthday",
                value: tr(keys::Q_PEOPLE_ADD_YOUR_BIRTHDAY).into(),
                label: tr(keys::Q_PEOPLE_BIRTHDAY).into(),
                copy: None,
                action: RowAction::EditBirthday,
                hint: true,
                extra_copy: None,
            }),
            None => {}
        }
        if qiro::extras::shows_reg_date()
            && let Some((date, bound)) = u64::try_from(user_id)
                .ok()
                .and_then(qiro::reg_date::estimate)
        {
            let when = qiro::local_time::civil_local(date);
            let year = when.year.to_string();
            let (key, month) = match bound {
                qiro::reg_date::Bound::About => (
                    keys::Q_EXTRAS_REG_ABOUT,
                    qiro::local_time::month_name_nominative(when.month),
                ),
                qiro::reg_date::Bound::NotBefore => (
                    keys::Q_EXTRAS_REG_NOT_BEFORE,
                    qiro::local_time::month_name(when.month),
                ),
                qiro::reg_date::Bound::NotAfter => (
                    keys::Q_EXTRAS_REG_NOT_AFTER,
                    qiro::local_time::month_name(when.month),
                ),
            };
            rows.push(DetailRow {
                id: "info-reg-date",
                value: qiro::lang::tr_with(key, &[("month", month), ("year", &year)]),
                label: tr(keys::Q_EXTRAS_REG_DATE).into(),
                copy: None,
                action: RowAction::None,
                hint: false,
                extra_copy: None,
            });
        }
        // A set channel is its own card (`profile_personal_channel_card`).
        let personal = info.map_or(0, |i| i.extras.personal_chat_id);
        if is_self && !session.chats.contains_key(&personal) {
            rows.push(DetailRow {
                id: "info-personal-channel",
                value: tr(keys::Q_PEOPLE_ADD_A_PERSONAL_CHANNEL).into(),
                label: tr(keys::Q_PEOPLE_PERSONAL_CHANNEL).into(),
                copy: None,
                action: RowAction::PickPersonalChannel,
                hint: true,
                extra_copy: None,
            });
        }
        if let Some(note) = info
            .map(|i| i.extras.note.clone())
            .filter(|n| !n.is_empty())
        {
            rows.push(DetailRow {
                id: "info-note",
                copy: Some(CopyAction {
                    text: note.clone(),
                    menu: tr(keys::Q_PEOPLE_COPY_NOTE),
                    toast: tr(keys::Q_PEOPLE_NOTE_COPIED_TO_CLIPBOARD),
                }),
                value: note,
                label: tr(keys::Q_PEOPLE_NOTE_ONLY_VISIBLE_TO_YOU).into(),
                action: if user.is_contact {
                    RowAction::EditNote(user_id)
                } else {
                    RowAction::None
                },
                hint: false,
                extra_copy: None,
            });
        }
        let mut business_rows = self.business_rows(user_id, cx);
        business_rows.extend(self.ton_wallet_profile_row(user_id, cx));
        if rows.is_empty() && business_rows.is_empty() {
            return None;
        }
        // tdesktop `AddPhoneMenu`: the note needs the Fragment address from
        // the app config.
        let fragment = &session.payments.hub.fragment;
        let fragment_url = (!is_self && fragment.is_collectible_phone(&user.phone_number))
            .then(|| fragment.link.clone())
            .flatten();
        // tdesktop `AddQrButton`: on the username row, or on your own
        // number when you have no username.
        let qr_row = self
            .qr_eligible(qiro::peer_qr::state::QrPeer::User(user_id))
            .then_some(if user.username.is_empty() {
                "info-phone"
            } else {
                "info-username"
            });
        let mut card = div()
            .flex()
            .flex_col()
            .w_full()
            // Qiro `kCardRadius` and the card's 4 padding, as `panel_card`.
            .rounded(px(22.))
            .p_1()
            .bg(Into::<Hsla>::into(cx.theme().tokens.group_box));
        let muted = cx.theme().muted_foreground;
        let hover = crate::ui::pressable::hover_fill(cx.theme());
        for row in rows {
            let interactive = row.copy.is_some() || !matches!(row.action, RowAction::None);
            // With "also @b, @c" each name hovers on its own, not the row.
            let split_names = row.id == "info-username" && !other_usernames.is_empty();
            let copy = row.copy.clone();
            let action = row.action.clone();
            let owner_name = user.display_name();
            let base = div()
                .id(row.id)
                .flex()
                .flex_col()
                // Qiro `infoProfileLabeledPadding` less the card's 4.
                .pl(px(24.))
                // The QR button stands over the end of its row.
                .pr(px(if qr_row == Some(row.id) { 44. } else { 16. }))
                .pt(px(6.))
                .pb(px(4.))
                .rounded(px(18.))
                .text_size(px(13.))
                .line_height(px(19.))
                .when(interactive, |this| {
                    this.cursor_pointer()
                        .role(gpui_kit::Role::Button)
                        .aria_label(format!("{}: {}", row.label, row.value.replace('\n', ": ")))
                        .tab_index(0)
                        .when(!split_names, |this| {
                            this.hover(move |style| style.bg(hover))
                        })
                })
                .child(if row.id == "info-bio" {
                    // The bio takes part in text selection, so the menu can
                    // copy and translate just the selected part.
                    div()
                        .child(crate::ui::message_text::rich_text_line(
                            &row.value,
                            &[],
                            (user_id, 0),
                            false,
                            &self.message_ui.revealed,
                            gpui_kit::px(13.0),
                            &std::collections::HashMap::new(),
                            cx,
                        ))
                        .into_any_element()
                } else {
                    let value = crate::ui::bidi_line::aligned_block(row.value.clone())
                        .when(row.hint, |this| this.text_color(muted))
                        // Qiro: the username reads as a link.
                        .when(row.id == "info-username", |this| {
                            this.text_color(cx.theme().link)
                        });
                    if split_names {
                        name_pill("info-username-main", hover)
                            .child(value)
                            .into_any_element()
                    } else {
                        value.into_any_element()
                    }
                })
                .child(
                    if row.id == "info-username" && !other_usernames.is_empty() {
                        self.also_usernames_label(
                            &other_usernames,
                            &user.collectible_usernames,
                            (user_id, &user.display_name()),
                            muted,
                            cx,
                        )
                    } else {
                        div()
                            .mt(px(2.))
                            .text_color(muted)
                            .child(row.label.clone())
                            .into_any_element()
                    },
                )
                .when(qr_row == Some(row.id), |this| {
                    this.relative().child(
                        div()
                            .absolute()
                            .right_0()
                            .top_0()
                            .bottom_0()
                            .flex()
                            .items_center()
                            .debug_selector(|| "info-qr".into())
                            .child(
                                crate::ui::peer_qr::qr_row_button(
                                    "info-qr",
                                    cx.listener(move |this, _, _, cx| {
                                        this.open_peer_qr_box(
                                            qiro::peer_qr::state::QrPeer::User(user_id),
                                            cx,
                                        );
                                    }),
                                )
                                .text_color(cx.theme().link),
                            ),
                    )
                });
            let tapped = base.on_click(cx.listener(move |this, _, window, cx| match &action {
                RowAction::None => {
                    if let Some(copy) = &copy {
                        this.copy_profile_text(&copy.text, copy.toast, cx);
                    }
                }
                RowAction::EditBirthday => this.open_birthday_dialog(window, cx),
                RowAction::PickPersonalChannel => this.open_personal_channel_dialog(cx),
                RowAction::EditNote(user_id) => this.open_edit_contact_dialog(*user_id, window, cx),
                RowAction::Collectible { entity, copy_text } => this.open_collectible_info(
                    entity,
                    &owner_name,
                    Some(ChatId(user_id)),
                    copy_text.clone(),
                    cx,
                ),
            }));
            let extra_copy = row.extra_copy.clone();
            let bio = row.id == "info-bio";
            let fragment_note = fragment_url.clone().filter(|_| row.id == "info-phone");
            let element = match row.copy {
                Some(copy) => {
                    let owner = cx.entity().downgrade();
                    tapped
                        .context_menu(move |menu, window, cx| {
                            if bio {
                                return about_text::about_text_menu(
                                    menu,
                                    &owner,
                                    ChatId(user_id),
                                    &copy.text,
                                    copy.toast,
                                    window,
                                    cx,
                                );
                            }
                            let menu =
                                copy_menu(menu, &owner, std::iter::once(&copy).chain(&extra_copy));
                            match fragment_note.clone() {
                                Some(url) => crate::ui::profile_business::fragment_note_menu(
                                    menu,
                                    muted,
                                    url,
                                    owner.clone(),
                                ),
                                None => menu,
                            }
                        })
                        .into_any_element()
                }
                None => tapped.into_any_element(),
            };
            card = card.child(element);
        }
        for element in business_rows {
            card = card.child(element);
        }
        Some(card.into_any_element())
    }
}

impl QiroApp {
    /// Qiro's username label: "also" muted, then each other active
    /// username as a link that opens it.
    /// Each name hovers on its own; a collectible one opens its Fragment box,
    /// and the right-click menu copies its link or `@name`.
    fn also_usernames_label(
        &self,
        names: &[String],
        collectible: &[String],
        (user_id, owner_name): (i64, &str),
        muted: Hsla,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let link = cx.theme().link;
        let hover = crate::ui::pressable::hover_fill(cx.theme());
        let last = names.len().saturating_sub(1);
        div()
            .flex()
            .flex_wrap()
            .gap_x(px(4.))
            .mt(px(2.))
            .text_color(muted)
            .child(tr(keys::INFO_USERNAMES_LABEL))
            .children(names.iter().enumerate().map(|(index, name)| {
                let url = profile_link(name);
                let is_collectible = collectible.contains(name);
                let entity = name.clone();
                let owner_name = owner_name.to_string();
                let copies = [
                    CopyAction {
                        text: url.clone(),
                        menu: tr(keys::CONTEXT_COPY_LINK),
                        toast: tr(keys::STAR_REF_LINK_COPIED_TITLE),
                    },
                    CopyAction {
                        text: format!("@{name}"),
                        menu: tr(keys::Q_PEOPLE_COPY_USERNAME),
                        toast: tr(keys::Q_PEOPLE_USERNAME_COPIED_TO_CLIPBOARD),
                    },
                ];
                let owner = cx.entity().downgrade();
                div()
                    .flex()
                    .child(
                        name_pill(("info-also-username", index as u64), hover)
                            .text_color(link)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                if is_collectible {
                                    this.open_collectible_info(
                                        &entity,
                                        &owner_name,
                                        Some(ChatId(user_id)),
                                        url.clone(),
                                        cx,
                                    );
                                } else {
                                    this.dismiss_profile_modal();
                                    this.open_link(&url, cx);
                                }
                            }))
                            .context_menu(move |menu, _, _| copy_menu(menu, &owner, &copies))
                            .child(format!("@{name}")),
                    )
                    .when(index < last, |this| this.child(","))
            }))
            .into_any_element()
    }

    /// The personal channel's own card (Qiro `makePersonalChannel`):
    /// a "Channel" heading with the subscriber chip, then the channel's
    /// photo, name, last post date and two lines of the post. A click
    /// opens the channel.
    pub(in crate::ui) fn profile_personal_channel_card(
        &self,
        user_id: i64,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let session = self.session()?;
        let personal = session.user_full_info(user_id)?.extras.personal_chat_id;
        let chat = session.chats.get(&personal)?;
        let subscribers = session
            .group_member_counts(chat)
            .map_or(0, |(members, _)| members);
        let chip = qiro::personal_channel::subscribers_chip(subscribers);
        let preview = qiro::personal_channel::post_preview(chat.last_preview());
        let date = chat
            .last
            .as_ref()
            .and_then(|last| qiro::local_time::list_stamp(last.message.date));
        let roots = self.media_display_roots();
        let photo = session
            .chat_photo_path(chat.id)
            .and_then(|path| sandboxed_display_path(path, &roots));
        let theme = cx.theme();
        let (accent, muted, hover) = (
            accent(),
            theme.muted_foreground,
            crate::ui::pressable::hover_fill(theme),
        );
        let chat_id = chat.id;
        Some(
            div()
                .id("info-personal-channel")
                .flex()
                .flex_col()
                .gap(px(6.))
                .w_full()
                .py(px(10.))
                .px(px(28.))
                .rounded(px(22.))
                .bg(Into::<Hsla>::into(theme.tokens.group_box))
                .cursor_pointer()
                .role(gpui_kit::Role::Button)
                .aria_label(chat.title.clone())
                .tab_index(0)
                .hover(move |s| s.bg(hover))
                // Opens the channel, your own too (Qiro); choosing
                // another one is in Settings → My account.
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.dismiss_profile_modal();
                    this.select_listed_chat(chat_id, window, cx);
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .h(px(20.))
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_bold()
                                .text_color(accent)
                                .child(tr(keys::INFO_PERSONAL_CHANNEL_LABEL)),
                        )
                        .when_some(chip, |this, chip| {
                            this.child(
                                div()
                                    .h(px(18.))
                                    .px(px(8.))
                                    .flex()
                                    .items_center()
                                    .rounded(px(9.))
                                    .bg(accent.opacity(36. / 255.))
                                    .text_size(px(11.))
                                    .text_color(accent)
                                    .child(chip),
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(div().flex_none().child(chat_avatar(
                            &chat.title,
                            photo.as_deref(),
                            48.,
                        )))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.))
                                .min_w_0()
                                .flex_1()
                                .text_size(px(13.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .truncate()
                                                .font_semibold()
                                                .child(chat.title.clone()),
                                        )
                                        .children(date.map(|date| {
                                            div().flex_none().text_color(muted).child(date)
                                        })),
                                )
                                .when(!preview.is_empty(), |this| {
                                    this.child(div().text_color(muted).line_clamp(2).child(preview))
                                }),
                        ),
                )
                .into_any_element(),
        )
    }
}
