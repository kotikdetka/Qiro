//! The settings window's left column: the way back to the chats, your
//! profile, the page list, and the version at the bottom.
#![deny(clippy::indexing_slicing)]

use super::QiroApp;
use crate::ui::pressable::PressableDiv as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::settings_catalog::Page;

/// The sidebar icon of each page.
fn page_icon(page: Page) -> IconName {
    match page {
        Page::Account => IconName::CircleUser,
        Page::Notifications => IconName::Bell,
        Page::Privacy => IconName::KeyRound,
        Page::Devices => IconName::Monitor,
        Page::Chats => IconName::MessageCircle,
        Page::Appearance => IconName::Palette,
        Page::Folders => IconName::Folder,
        Page::DataStorage => IconName::ChartPie,
        Page::Connection => IconName::Zap,
        Page::Calls => IconName::Music,
        Page::Power => IconName::BatteryCharging,
        Page::Language => IconName::Speech,
        Page::Shortcuts => IconName::Keyboard,
        Page::System => IconName::Settings,
        Page::Telegram => IconName::Star,
        Page::About => IconName::Info,
        Page::Advanced => IconName::SlidersHorizontal,
    }
}

/// The filled square behind each page's icon (Telegram's settings colours;
/// fixed, like the platform's, in light and dark).
pub(super) fn page_tint(page: Page) -> Hsla {
    rgb(match page {
        Page::Account => 0x3e8ef7,
        Page::Notifications => 0xf2544c,
        Page::Privacy => 0x8e8e93,
        Page::Chats => 0x3ec762,
        Page::Folders => 0x34aadc,
        Page::Advanced => 0x8e8e93,
        Page::Calls => 0x7c6cf2,
        Page::Power => 0x9a5ef0,
        Page::Language => 0xb75be6,
        Page::Appearance => 0xf79a2a,
        Page::DataStorage => 0x3ec762,
        Page::Connection => 0x34aadc,
        Page::Devices => 0xf79a2a,
        Page::Shortcuts => 0x8e8e93,
        Page::System => 0x8e8e93,
        Page::Telegram => 0x3e8ef7,
        Page::About => 0x2ec4b6,
    })
    .into()
}

/// The list's cards, top to bottom, as mokaGram's main settings: one card
/// from account to language (Advanced, sound and camera, battery among
/// them), then the rest (communities, about). Storage, connection,
/// sessions and system open from the Advanced page; Telegram's paid pages
/// are the Premium card.
const PAGE_GROUPS: [&[Page]; 2] = [
    &[
        Page::Account,
        Page::Notifications,
        Page::Privacy,
        Page::Chats,
        Page::Folders,
        // Appearance opens from Qiro Settings → Customization, as mokaGram.
        Page::Advanced,
        Page::Calls,
        Page::Power,
        Page::Language,
    ],
    &[Page::About],
];

/// The pages the Advanced page links to (mokaGram keeps them there).
pub(in crate::ui) const ADVANCED_LINKS: [Page; 4] = [
    Page::DataStorage,
    Page::Connection,
    Page::Devices,
    Page::System,
];

impl QiroApp {
    /// The page list as Qiro draws it: a title bar with round buttons,
    /// your profile card, then cards of rows with coloured icons.
    pub(super) fn settings_sidebar(
        &self,
        _narrow: bool,
        _searching: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        use super::rows::{group, link_row_tinted};
        use crate::ui::navigation::NavigationAction as Nav;
        // Qiro: the language's own name on its row, in the accent.
        let current = qiro::lang::current_pack_id();
        let language: SharedString = self
            .language
            .recent
            .iter()
            .find(|choice| choice.pack_id == current)
            .map(|choice| choice.native_name.clone())
            .filter(|name| !name.is_empty())
            // The recent list loads with the language page; until then the
            // pack's own name comes from the language table.
            .unwrap_or_else(|| qiro::translate::language_native_name(&current))
            .into();
        let page_row = |page: Page, cx: &mut Context<Self>| {
            link_row_tinted(
                SharedString::from(format!("settings-nav-{}", page.id())),
                Some(page_icon(page)),
                Some(page_tint(page)),
                tr(page.title()),
                (page == Page::Language).then(|| language.clone()),
                cx.listener(move |this, _, _, cx| this.show_settings_page(page, cx)),
                cx,
            )
        };
        let card = |pages: &[Page], cx: &mut Context<Self>| {
            let rows: Vec<AnyElement> = pages
                .iter()
                .copied()
                .map(|page| page_row(page, cx))
                .collect();
            group(None, rows).into_any_element()
        };
        let tg_row = |action: Nav,
                      icon: IconName,
                      tint: u32,
                      title: &'static str,
                      value: Option<SharedString>,
                      cx: &mut Context<Self>| {
            link_row_tinted(
                SharedString::from(format!("settings-row-{action:?}")),
                Some(icon),
                Some(rgb(tint).into()),
                title,
                value,
                cx.listener(move |this, _, window, cx| this.navigate(action, window, cx)),
                cx,
            )
        };
        let stars = self
            .session()
            .and_then(|s| s.payments.hub.balance)
            .filter(|b| b.stars > 0)
            .map(|b| SharedString::from(b.stars.to_string()));
        let [first, extra] = PAGE_GROUPS;
        // Qiro's own row opens its settings; a card of its own on top.
        let qiro = group(
            None,
            [link_row_tinted(
                "settings-nav-qiro",
                Some(IconName::Palette),
                Some(rgb(0x9a5ef0).into()),
                tr(keys::Q_SETTINGS_QIRO),
                None,
                cx.listener(|this, _, _, cx| this.show_settings_sub(super::SubPage::Qiro, cx)),
                cx,
            )],
        )
        .into_any_element();
        let mut premium = vec![
            tg_row(
                Nav::Premium,
                IconName::StarFill,
                0x9a5ef0,
                tr(keys::PREMIUM_SUMMARY_TITLE),
                None,
                cx,
            ),
            tg_row(
                Nav::Stars,
                IconName::Sparkles,
                0xf5a623,
                tr(keys::Q_NAVIGATION_STARS),
                stars,
                cx,
            ),
            tg_row(
                Nav::Business,
                IconName::Briefcase,
                0x34aadc,
                tr(keys::BUSINESS_TITLE),
                None,
                cx,
            ),
        ];
        // Qiro shows "Premium Gifting" where Premium can be bought.
        if self.session().is_some_and(|s| s.premium_possible()) {
            premium.push(link_row_tinted(
                "settings-row-SendGift",
                Some(IconName::Gift),
                Some(rgb(0x2ec4b6).into()),
                tr(keys::SETTINGS_GIFT_PREMIUM),
                None,
                cx.listener(|this, _, window, cx| this.open_gift_recipients(window, cx)),
                cx,
            ));
        }
        let premium = group(None, premium).into_any_element();
        // Qiro's communities are not in Qiro's burger: their home is
        // here, with the other qiro-only pages.
        let mut extra_rows: Vec<AnyElement> = extra
            .iter()
            .copied()
            .map(|page| page_row(page, cx))
            .collect();
        extra_rows.insert(
            0,
            link_row_tinted(
                "settings-row-Communities",
                Some(IconName::Users),
                Some(rgb(0x3e8ef7).into()),
                tr(keys::Q_NAVIGATION_COMMUNITIES),
                None,
                cx.listener(|this, _, window, cx| {
                    this.close_settings();
                    this.navigate(Nav::Communities, window, cx);
                }),
                cx,
            ),
        );
        let extra_card = group(None, extra_rows).into_any_element();
        // The title stays put and the list scrolls in a viewport inset from
        // the card's rounded corners (GPUI clips are square).
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .pb(px(14.))
            .child(
                div()
                    .flex_none()
                    .px(px(10.))
                    .pb(px(6.))
                    .child(self.settings_sidebar_header(cx)),
            )
            .child(
                div()
                    .id("settings-sidebar")
                    .track_scroll(&self.settings.list_scroll)
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .px(px(10.))
                            .pb(px(14.))
                            .children(self.settings_profile_card(cx))
                            .child(qiro)
                            .child(card(first, cx))
                            .child(self.settings_scale_card(cx))
                            .child(premium)
                            .child(extra_card)
                            // Help sits last, as in Qiro.
                            .child(self.settings_help_card(cx))
                            .child(self.settings_sidebar_footer(cx)),
                    ),
            )
            .into_any_element()
    }

    /// Qiro's "Default interface scale": a switch, and a slider over
    /// the scale steps once it is off.
    fn settings_scale_card(&self, cx: &mut Context<Self>) -> AnyElement {
        use qiro::settings::{INTERFACE_SCALE_DEFAULT, interface_scale_steps};
        // mokaGram `SetupInterfaceScale`: every 5 % from 50 to 300, so
        // 100 % sits a fifth of the way along.
        let steps = interface_scale_steps();
        let pct = self.appearance.interface_scale_pct;
        let at = steps.iter().position(|&s| s >= pct).unwrap_or(0);
        let accent = cx.theme().primary;
        let track = cx.theme().muted_foreground.opacity(0.3);
        let last = steps.len().saturating_sub(1) as f32;
        let mut stops = div().absolute().inset_0().flex();
        for (i, step) in steps.into_iter().enumerate() {
            stops = stops.child(
                div()
                    .id(("settings-scale-step", i))
                    .flex_1()
                    .h_full()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_appearance(cx, |a| a.interface_scale_pct = step);
                    })),
            );
        }
        // The stops split the track evenly; the thumb sits at a stop's centre.
        let thumb_at = (at as f32 + 0.5) / (last + 1.);
        let slider = div()
            .relative()
            .flex_1()
            .h(px(20.))
            .child(
                div()
                    .absolute()
                    .left(relative(0.5 / (last + 1.)))
                    .right(relative(0.5 / (last + 1.)))
                    .top(px(8.))
                    .h(px(4.))
                    .rounded_full()
                    .bg(track),
            )
            .child(
                div()
                    .absolute()
                    .left(relative(0.5 / (last + 1.)))
                    .w(relative(thumb_at - 0.5 / (last + 1.)))
                    .top(px(8.))
                    .h(px(4.))
                    .rounded_full()
                    .bg(accent),
            )
            .child(
                div()
                    .absolute()
                    .left(relative(thumb_at))
                    .ml(px(-8.))
                    .top(px(2.))
                    .size(px(16.))
                    .rounded_full()
                    .bg(accent),
            )
            .child(stops);
        let body = div()
            .flex()
            .flex_col()
            .gap_1()
            // mokaGram's row carries `menuIconShowInChat` (an eye in its
            // default icon pack).
            .child(super::rows::switch_row_icon(
                "settings-default-scale",
                Some(IconName::Eye),
                tr(keys::Q_PREFS_DEFAULT_SCALE),
                None,
                pct == INTERFACE_SCALE_DEFAULT,
                None,
                cx.listener(move |this, &on: &bool, _, cx| {
                    let next = if on { INTERFACE_SCALE_DEFAULT } else { 125 };
                    this.set_appearance(cx, |a| a.interface_scale_pct = next);
                }),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px(px(14.))
                    .pb_2()
                    .child(slider)
                    .child(
                        div()
                            .w(px(40.))
                            .text_right()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("{pct}%")),
                    ),
            )
            .into_any_element();
        super::rows::group(None, [body]).into_any_element()
    }

    /// Qiro's help card: FAQ with the shortcuts key on its right,
    /// Features and Ask a Question.
    fn settings_help_card(&self, cx: &mut Context<Self>) -> AnyElement {
        use super::rows::{group, info_row, link_row_tinted};
        let faq = div()
            .relative()
            .child(info_row(
                "settings-faq",
                IconName::CircleQuestionMark,
                0xf79a2a,
                tr(keys::SETTINGS_FAQ),
                None,
                cx.listener(|this, _, _, cx| this.open_link(qiro::settings_account::FAQ_URL, cx)),
                cx,
            ))
            .child(
                div().absolute().right(px(6.)).top(px(2.)).child(
                    Button::new("settings-keys-legend")
                        .icon(IconName::Keyboard)
                        .ghost()
                        .rounded_full()
                        .size(px(36.))
                        .tooltip(tr(keys::Q_SETTINGS_PAGE_SHORTCUTS))
                        .accessibility_label(tr(keys::Q_SETTINGS_PAGE_SHORTCUTS))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.show_settings_page(Page::Shortcuts, cx)
                        })),
                ),
            )
            .into_any_element();
        let features = link_row_tinted(
            "settings-features",
            Some(IconName::Lightbulb),
            Some(rgb(0xf5a623).into()),
            tr(keys::SETTINGS_FEATURES),
            None,
            cx.listener(|this, _, _, cx| this.open_link(qiro::settings_account::FEATURES_URL, cx)),
            cx,
        );
        let ask = link_row_tinted(
            "settings-ask-question",
            Some(IconName::MessageCircle),
            Some(rgb(0x3ec762).into()),
            tr(keys::SETTINGS_ASK_QUESTION),
            None,
            cx.listener(|this, _, _, cx| this.show_settings_sub(super::SubPage::AskQuestion, cx)),
            cx,
        );
        group(None, [faq, features, ask]).into_any_element()
    }

    /// The title, search and close as round buttons (Qiro).
    fn settings_sidebar_header(&self, cx: &mut Context<Self>) -> Div {
        let round = |id: &'static str, icon: IconName, label: &'static str| {
            Button::new(id)
                .icon(icon)
                .ghost()
                .rounded_full()
                .size(px(36.))
                .bg(cx.theme().secondary)
                .tooltip(label)
                .accessibility_label(label)
        };
        div()
            .flex()
            .items_center()
            .gap_2()
            .w_full()
            .pl(px(14.))
            .pt(px(14.))
            .pb_1()
            .child(
                div()
                    .flex_1()
                    .text_lg()
                    .font_semibold()
                    .child(tr(keys::MENU_SETTINGS)),
            )
            .child(
                round(
                    "settings-search-open",
                    IconName::Search,
                    tr(keys::Q_SETTINGS_SEARCH),
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.focus_settings_search(None, window, cx);
                })),
            )
            // mokaGram's ⋮: add account, edit profile, log out (red).
            .child({
                let owner = cx.entity().downgrade();
                round(
                    "settings-more",
                    IconName::EllipsisVertical,
                    tr(keys::PROFILE_ACTION_SHORT_MORE),
                )
                .dropdown_menu(move |menu, _, _| {
                    let (add, edit, out) = (owner.clone(), owner.clone(), owner.clone());
                    menu.item(
                        PopupMenuItem::new(tr(keys::Q_OPS_ADD_ACCOUNT))
                            .icon(IconName::UserPlus)
                            .on_click(move |_, window, cx| {
                                let _ = add.update(cx, |this, cx| this.add_account_now(window, cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new(tr(keys::Q_PEOPLE_EDIT_PROFILE))
                            .icon(IconName::Pencil)
                            .on_click(move |_, _, cx| {
                                let _ = edit.update(cx, |this, cx| {
                                    this.show_settings_page(Page::Account, cx)
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new(tr(keys::Q_PREFS_LOG_OUT))
                            .icon(IconName::LogOut)
                            .danger()
                            .on_click(move |_, _, cx| {
                                let _ = out.update(cx, |this, cx| {
                                    this.settings.set_box(
                                        crate::ui::settings_state::SettingsBox::LogOut,
                                        true,
                                    );
                                    this.open_box(crate::ui::shell::DialogKind::LogOut);
                                    cx.notify();
                                });
                            }),
                    )
                })
            })
            .child(
                round(
                    "settings-close",
                    IconName::Close,
                    tr(keys::Q_SETTINGS_BACK_TO_CHATS),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.close_settings();
                    cx.notify();
                })),
            )
    }

    /// Your photo, name, username and phone on a card; opens Account.
    fn settings_profile_card(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let session = self.session()?;
        let me = session.user(session.my_user_id?)?;
        use qiro::streamer::{Field, shown};
        let name = shown(Field::Name, &me.display_name());
        let phone = if me.phone_number.is_empty() {
            String::new()
        } else {
            shown(
                Field::Phone,
                &crate::ui::group_panels::format_phone(&me.phone_number),
            )
        };
        let username =
            (!me.username.is_empty()).then(|| shown(Field::Username, &format!("@{}", me.username)));
        let photo = session.user_photo_path(me.id).and_then(|path| {
            qiro::local_path::sandboxed_display_path(path, &self.media_display_roots())
        });
        let muted = cx.theme().muted_foreground;
        let accent = cx.theme().primary;
        Some(
            div()
                .id("settings-profile")
                .flex()
                .items_center()
                .gap(px(14.))
                .w_full()
                .p(px(12.))
                .rounded(px(super::rows::CARD_RADIUS))
                .bg(cx.theme().tokens.group_box)
                .cursor_pointer()
                .role(Role::Button)
                .tab_index(0)
                .hover(|this| this.bg(crate::ui::pressable::hover_fill(cx.theme())))
                .focus_ring_visible(cx.theme())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.show_settings_page(Page::Account, cx);
                }))
                // Qiro: hovering the photo shows a camera along its
                // bottom; it opens the photo sources menu.
                .child(
                    div()
                        .id("settings-profile-avatar")
                        .group("settings-profile-avatar")
                        .relative()
                        .flex_none()
                        .size(px(72.))
                        .rounded_full()
                        .overflow_hidden()
                        .child(crate::ui::chat_row::chat_avatar(
                            &name,
                            photo.as_deref(),
                            72.,
                        ))
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .bottom_0()
                                .w_full()
                                .h(px(24.))
                                .flex()
                                .justify_center()
                                .opacity(0.)
                                .group_hover("settings-profile-avatar", |s| s.opacity(1.))
                                // The card under it opens the Account page.
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .child({
                                    let owner = cx.entity().downgrade();
                                    Button::new("settings-profile-avatar-camera")
                                        .icon(Icon::new(IconName::Camera).size(px(16.)))
                                        .custom(
                                            ButtonCustomVariant::new(cx)
                                                .color(gpui_kit::black().opacity(0.45))
                                                .foreground(gpui_kit::white())
                                                .hover(gpui_kit::black().opacity(0.55))
                                                .active(gpui_kit::black().opacity(0.65)),
                                        )
                                        .w_full()
                                        .h(px(24.))
                                        .rounded(ButtonRounded::Size(px(0.)))
                                        .tooltip(tr(keys::PROFILE_SET_PHOTO_BUTTON))
                                        .accessibility_label(tr(keys::PROFILE_SET_PHOTO_BUTTON))
                                        .dropdown_menu(move |menu, _, cx| {
                                            super::account::photo_sources_menu(
                                                menu,
                                                owner.clone(),
                                                cx,
                                            )
                                        })
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(div().text_base().font_semibold().truncate().child(name))
                        .children(
                            username.map(|u| div().text_xs().text_color(muted).truncate().child(u)),
                        )
                        .child(div().text_sm().truncate().child(phone)),
                )
                // Qiro: set a photo and show your QR, top-right.
                .child(
                    div()
                        .ml_auto()
                        .self_start()
                        .flex()
                        .gap_1()
                        .child(
                            Button::new("settings-profile-photo")
                                .icon(Icon::new(IconName::Camera).size(px(20.)).text_color(accent))
                                .ghost()
                                .size(px(36.))
                                .tooltip(tr(keys::Q_EXTRAS_PROFILE_SCREENSHOT))
                                // Qiro's screenshot button opens
                                // «Скриншот профиля»; a new photo is set from
                                // the avatar's camera menu.
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    if let Some(me) = this.session().and_then(|s| s.my_user_id) {
                                        this.open_profile_screenshot(me, cx);
                                    }
                                })),
                        )
                        .child(
                            Button::new("settings-profile-qr")
                                .icon(Icon::new(IconName::QrCode).size(px(20.)).text_color(accent))
                                .ghost()
                                .size(px(36.))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.open_own_qr_box(cx);
                                })),
                        ),
                )
                .into_any_element(),
        )
    }

    /// The version with its release notes.
    fn settings_sidebar_footer(&self, cx: &mut Context<Self>) -> Div {
        div().flex().flex_col().gap_1().w_full().child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .gap_1()
                .px_2()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(
                    div()
                        .id("settings-version")
                        .truncate()
                        .child(qiro::settings_account::current_version_line()),
                )
                .child(
                    Button::new("settings-whats-new")
                        .label(tr(keys::Q_PREFS_WHATS_NEW))
                        .link()
                        .xsmall()
                        .on_click(cx.listener(|this, _, _, cx| this.open_whats_new(cx))),
                ),
        )
    }

    /// The Advanced page's links to the device pages, rows like the list's.
    pub(in crate::ui) fn settings_page_links(&self, cx: &mut Context<Self>) -> AnyElement {
        let rows: Vec<AnyElement> = ADVANCED_LINKS
            .iter()
            .copied()
            .map(|page| {
                super::rows::link_row_tinted(
                    SharedString::from(format!("settings-nav-{}", page.id())),
                    Some(page_icon(page)),
                    Some(page_tint(page)),
                    tr(page.title()),
                    None,
                    cx.listener(move |this, _, _, cx| this.show_settings_page(page, cx)),
                    cx,
                )
            })
            .collect();
        super::rows::group(None, rows).into_any_element()
    }
}
