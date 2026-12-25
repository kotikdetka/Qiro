//! The main menu (the chat list's top-left button): Qiro's drawer,
//! a full-height panel from the left with a list of entries and the
//! Night Mode switch. Which
//! tiles exist, the filter and the keyboard moves are decided in
//! `qiro::main_menu`; this file draws them from `MainMenuUi`.
#![deny(clippy::indexing_slicing)]

use super::accounts::AccountRowEdit;
use super::app::QiroApp;
use super::navigation::NavigationAction;
use super::pressable::{PressableDiv, hover_fill};
use crate::ui::glass::GlassRole;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::switch_row::SwitchRowExt as _;
use gpui_kit::component::theme::Theme;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::main_menu::{Entry, Step, entries, matches_filter, secondary, step};
use qiro::settings::AccountRecord;

/// One entry per row: the menu is a list (Qiro's drawer).
const COLUMNS: usize = 1;

/// Closed, or open with the tile Enter opens (moved with the arrow keys;
/// `None` until an arrow is pressed or the filter has text).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MenuStage {
    Closed,
    Open { highlight: Option<usize> },
}

impl MenuStage {
    pub(super) fn is_open(self) -> bool {
        matches!(self, Self::Open { .. })
    }

    fn highlight(self) -> Option<usize> {
        match self {
            Self::Open { highlight } => highlight,
            Self::Closed => None,
        }
    }
}

/// Qiro's drawer (`window_main_menu.cpp`, Material 3): 274 wide, the
/// right corners 28.
const DRAWER_WIDTH: f32 = 274.;
const DRAWER_RADIUS: f32 = 28.;
/// A row (`mainMenuButton` + Qiro's material padding): 10 in from the
/// drawer's sides, icon 25 from the row's left, text at 67, padding 14/12
/// round a 13 px line, a pill when lit.
const ROW_MARGIN_X: f32 = 10.;
const ROW_HEIGHT: f32 = 44.;
const ROW_ICON_LEFT: f32 = 23.;
const ROW_ICON: f32 = 24.;
const ROW_TEXT_LEFT: f32 = 67.;
/// The footer's left edge (`mainMenuFooterLeft`).
const FOOTER_LEFT: f32 = 25.;

/// One drawer row's frame.
fn menu_row(id: ElementId) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .mx(px(ROW_MARGIN_X))
        .my(px(1.))
        .h(px(ROW_HEIGHT))
        .pl(px(ROW_ICON_LEFT))
        .pr(px(20.))
        .gap(px(ROW_TEXT_LEFT - ROW_ICON_LEFT - ROW_ICON))
        .rounded_full()
}

fn menu_icon(name: IconName, theme: &Theme) -> Icon {
    Icon::new(name)
        .size(px(ROW_ICON))
        .text_color(theme.foreground.opacity(0.85))
}

fn menu_label(label: &'static str, theme: &Theme) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .text_size(px(13.))
        .font_semibold()
        // mokaGram wraps a long label («Приватный режим») to two lines.
        .line_clamp(2)
        .text_color(theme.foreground)
        .child(label)
}

pub(crate) struct MainMenuUi {
    pub(super) stage: MenuStage,
    /// The header's chevron shows the account list.
    pub(super) accounts_open: bool,
    pub(super) filter: Entity<InputState>,
}

impl MainMenuUi {
    pub(super) fn new(window: &mut Window, cx: &mut Context<QiroApp>) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder(tr(keys::DLG_FILTER)));
        cx.subscribe_in(
            &filter,
            window,
            |this, state, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::Change) {
                    let typed = !state.read(cx).value().trim().is_empty();
                    if let MenuStage::Open { highlight } = &mut this.main_menu.stage {
                        *highlight = typed.then_some(0);
                    }
                    cx.notify();
                }
            },
        )
        .detach();
        Self {
            stage: MenuStage::Closed,
            accounts_open: false,
            filter,
        }
    }
}

/// The menu closes with the account it was opened on.
impl super::on_screen::Farewell for MainMenuUi {}

fn icon(entry: Entry) -> IconName {
    match entry {
        Entry::MyProfile => IconName::CircleUser,
        Entry::MyStories => IconName::CirclePlus,
        Entry::Contacts => IconName::User,
        Entry::Calls => IconName::Phone,
        Entry::EmojiStatus => IconName::Sparkles,
        Entry::Saved => IconName::Bookmark,
        Entry::NewGroup => IconName::Users,
        Entry::NewChannel => IconName::Megaphone,
        Entry::Communities => IconName::Network,
        Entry::MyGroups => IconName::Users,
        Entry::MyChannels => IconName::Megaphone,
        Entry::Downloads => IconName::Download,
        Entry::Archive => IconName::Archive,
        Entry::ArchiveToList => IconName::ArchiveRestore,
        Entry::MarkRead => IconName::CheckCheck,
        Entry::Accounts => IconName::ContactRound,
        Entry::Plugins => IconName::LayoutDashboard,
        Entry::Music => IconName::Music,
        Entry::Feed => IconName::List,
        Entry::Settings => IconName::Settings,
    }
}

fn action(entry: Entry) -> NavigationAction {
    match entry {
        Entry::MyProfile => NavigationAction::MyProfile,
        Entry::MyStories => NavigationAction::MyStories,
        Entry::Contacts => NavigationAction::Contacts,
        Entry::Calls => NavigationAction::Calls,
        Entry::EmojiStatus => NavigationAction::EmojiStatus,
        Entry::Saved => NavigationAction::Saved,
        Entry::NewGroup => NavigationAction::Group,
        Entry::NewChannel => NavigationAction::Channel,
        Entry::Communities => NavigationAction::Communities,
        Entry::MyGroups => NavigationAction::MyGroups,
        Entry::MyChannels => NavigationAction::MyChannels,
        Entry::Downloads => NavigationAction::Downloads,
        Entry::Archive => NavigationAction::Archive,
        Entry::ArchiveToList => NavigationAction::ArchiveToList,
        Entry::MarkRead => NavigationAction::MarkRead,
        Entry::Accounts => NavigationAction::Accounts,
        Entry::Plugins => NavigationAction::ExtrasPlugins,
        Entry::Music => NavigationAction::ExtrasMusic,
        Entry::Feed => NavigationAction::ExtrasFeed,
        Entry::Settings => NavigationAction::Settings,
    }
}

impl QiroApp {
    fn main_menu_label(&self, entry: Entry) -> &'static str {
        match entry {
            Entry::MyProfile => tr(keys::MENU_MY_PROFILE),
            Entry::MyStories => tr(keys::STORY_POST_BUTTON),
            Entry::Contacts => tr(keys::MENU_CONTACTS),
            Entry::Calls => tr(keys::MENU_CALLS),
            Entry::EmojiStatus => self.emoji_status_menu_label(),
            Entry::Saved => tr(keys::SAVED_MESSAGES),
            Entry::NewGroup => tr(keys::CREATE_GROUP_TITLE),
            Entry::NewChannel => tr(keys::CREATE_CHANNEL_TITLE),
            Entry::Communities => tr(keys::Q_NAVIGATION_COMMUNITIES),
            Entry::MyGroups => tr(keys::MENU_MY_GROUPS),
            Entry::MyChannels => tr(keys::MENU_MY_CHANNELS),
            Entry::Downloads => tr(keys::DOWNLOADS_SECTION),
            Entry::Archive => tr(keys::ARCHIVED_NAME),
            Entry::ArchiveToList => tr(keys::CONTEXT_ARCHIVE_TO_LIST),
            Entry::MarkRead => tr(keys::CONTEXT_MARK_READ_ALL),
            Entry::Accounts => tr(keys::Q_NAVIGATION_ACCOUNTS),
            Entry::Plugins => tr(keys::Q_EXTRAS_PLUGINS),
            Entry::Music => tr(keys::Q_MEDIA_SHARED_TAB_MUSIC),
            Entry::Feed => tr(keys::Q_EXTRAS_FEED),
            Entry::Settings => tr(keys::MENU_SETTINGS),
        }
    }

    /// The tiles the filter leaves, in grid order.
    fn main_menu_tiles(&self, cx: &App) -> Vec<Entry> {
        let archive_in_menu = qiro::chatlist_archive::show_in_main_menu(
            self.session().is_some_and(|s| s.has_archived_chats()),
            self.appearance.archive_in_main_menu,
        );
        let query = self.main_menu.filter.read(cx).value().to_string();
        entries(archive_in_menu)
            .into_iter()
            .filter(|e| matches_filter(self.main_menu_label(*e), &query))
            .collect()
    }

    pub(super) fn set_main_menu_open(
        &mut self,
        open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(self.main_menu.stage, MenuStage::Open { .. }) == open {
            return;
        }
        self.main_menu.stage = if open {
            MenuStage::Open { highlight: None }
        } else {
            MenuStage::Closed
        };
        if open {
            self.main_menu
                .filter
                .update(cx, |input, cx| input.set_value("", window, cx));
            // Keys reach the drawer: arrows, Enter, Esc.
            let handle = self.main_menu.filter.focus_handle(cx);
            window.focus(&handle, cx);
        }
        cx.notify();
    }

    fn activate_main_menu(&mut self, entry: Entry, window: &mut Window, cx: &mut Context<Self>) {
        self.set_main_menu_open(false, window, cx);
        self.navigate(action(entry), window, cx);
    }

    fn main_menu_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let move_to = match event.keystroke.key.as_str() {
            "left" => Some(Step::Left),
            "right" => Some(Step::Right),
            "up" => Some(Step::Up),
            "down" => Some(Step::Down),
            "enter" => None,
            "escape" => {
                self.set_main_menu_open(false, window, cx);
                cx.stop_propagation();
                return;
            }
            _ => return,
        };
        let tiles = self.main_menu_tiles(cx);
        match move_to {
            Some(dir) => {
                if let MenuStage::Open { highlight } = &mut self.main_menu.stage {
                    *highlight = step(*highlight, dir, tiles.len(), COLUMNS);
                }
                cx.notify();
            }
            None => {
                let Some(entry) = self
                    .main_menu
                    .stage
                    .highlight()
                    .and_then(|i| tiles.get(i).copied())
                else {
                    return;
                };
                self.activate_main_menu(entry, window, cx);
            }
        }
        cx.stop_propagation();
    }

    /// The chat list's menu button: opens the drawer.
    pub(super) fn main_navigation_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let open = matches!(self.main_menu.stage, MenuStage::Open { .. });
        let unread = self.other_accounts_unread();
        let side = match self.control_size() {
            gpui_kit::component::Size::Small => px(28.),
            _ => px(32.),
        };
        div()
            .id("main-menu")
            .group("main-menu")
            .size(side)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .role(gpui_kit::Role::Button)
            .aria_label(tr(keys::MAIN_MENU))
            .tab_index(0)
            .hover(|style| style.bg(hover_fill(cx.theme())))
            // The open drawer covers the button; its tooltip would lie on the rows.
            .when(!open, |button| {
                button.tooltip(|window, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(tr(keys::MAIN_MENU))
                        .build(window, cx)
                })
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                this.set_main_menu_open(!open, window, cx);
            }))
            .child(burger_glyph(unread.map(|u| u.muted)))
            .into_any_element()
    }

    /// Qiro's drawer: a full-height panel from the left over a dimmed
    /// window. `None` while closed.
    pub(super) fn main_menu_drawer(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !matches!(self.main_menu.stage, MenuStage::Open { .. }) {
            return None;
        }
        let focus = self.main_menu.filter.focus_handle(cx);
        // The emoji status lives under your name in the header.
        let tiles: Vec<Entry> = self
            .main_menu_tiles(cx)
            .into_iter()
            .filter(|e| *e != Entry::EmojiStatus)
            .collect();
        let highlight = self.main_menu.stage.highlight();
        // `mainMenuSkip` 6 above the rows.
        let mut list = div().flex().flex_col().pt(px(6.)).pb_1();
        for (i, entry) in tiles.iter().copied().enumerate() {
            list = list.child(self.main_menu_tile(entry, highlight == Some(i), cx));
        }
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        // Qiro: the drawer and its dimming sit under the window's title bar.
        let below_title = theme.title_bar_height;
        let drawer = div()
            .id("main-menu-panel")
            .track_focus(&focus)
            .absolute()
            .top_0()
            .bottom_0()
            .left_0()
            .w(px(DRAWER_WIDTH))
            .flex()
            .flex_col()
            .bg(theme.sidebar)
            .rounded_r(px(DRAWER_RADIUS))
            .overflow_hidden()
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .capture_key_down(cx.listener(|this, event, window, cx| {
                this.main_menu_key(event, window, cx);
            }))
            .child(
                // Everything scrolls together, header included (Qiro).
                div()
                    .id("main-menu-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .children(self.main_menu_header(cx))
                            .when(self.main_menu.accounts_open, |this| {
                                this.child(self.main_menu_accounts(cx))
                            })
                            .child(
                                list.child(self.private_mode_row(cx))
                                    .child(self.night_mode_row(cx)),
                            )
                            // mokaGram's footer (`mainMenuTelegramLabel` /
                            // `mainMenuVersionLabel`): the client's name
                            // semibold over «Version X – About», all grey.
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .pl(px(FOOTER_LEFT))
                                    .pr_4()
                                    .pt_3()
                                    .pb_4()
                                    .text_size(px(13.))
                                    .text_color(muted)
                                    .child(
                                        div()
                                            .font_semibold()
                                            .child(qiro::lang::tr(keys::Q_MISC_MENU_APP_NAME)),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .child(format!(
                                                "{} \u{2013} ",
                                                qiro::lang::tr_with(
                                                    keys::Q_MISC_MENU_VERSION,
                                                    &[("version", env!("CARGO_PKG_VERSION"))],
                                                )
                                            ))
                                            .child(
                                                div()
                                                    .id("main-menu-about")
                                                    .cursor_pointer()
                                                    .hover(|s| s.underline())
                                                    .child(tr(keys::Q_MISC_MENU_ABOUT))
                                                    .on_click(cx.listener(
                                                        |this, _, window, cx| {
                                                            this.set_main_menu_open(
                                                                false, window, cx,
                                                            );
                                                            this.open_settings_on(
                                                                qiro::settings_catalog::Page::About,
                                                                cx,
                                                            );
                                                        },
                                                    )),
                                            ),
                                    ),
                            ),
                    ),
            )
            .with_animation(
                "main-menu-drawer-in",
                Animation::new(std::time::Duration::from_millis(200)).with_easing(ease_out_quint()),
                |this, t| this.left(px(-DRAWER_WIDTH * (1. - t))),
            );
        Some(
            div()
                // square: the scrim over the window.
                .id("main-menu-scrim")
                // No press, hover or scroll reaches the chats behind.
                .occlude()
                .absolute()
                .top(below_title)
                .bottom_0()
                .left_0()
                .right_0()
                .bg(gpui_kit::black().opacity(0.45))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.set_main_menu_open(false, window, cx)),
                )
                .child(drawer)
                .into_any_element(),
        )
    }

    /// Your photo in the middle, name and emoji status under it; the menu
    /// button closes the drawer, the chevron shows your accounts.
    fn main_menu_header(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let session = self.session()?;
        let me = session.user(session.my_user_id?)?;
        let name = me.display_name();
        let photo = session.user_photo_path(me.id).and_then(|path| {
            qiro::local_path::sandboxed_display_path(path, &self.media_display_roots())
        });
        let my_id = me.id;
        let status_id = (me.is_premium && me.emoji_status_id != 0).then_some(me.emoji_status_id);
        let status = self.emoji_status_menu_label();
        // Qiro: your animated status 20px after your name.
        let status_image = status_id.and_then(|id| {
            self.status_image(
                crate::ui::status_emoji::StatusSurface::MainMenu,
                my_id,
                id,
                20.,
                cx,
            )
        });
        let accounts_open = self.main_menu.accounts_open;
        let theme = cx.theme();
        Some(
            div()
                .relative()
                .flex()
                .flex_col()
                .items_center()
                // Qiro: photo 64 at top 20, name at 84, status at 103,
                // the header 134 tall.
                .h(px(134.))
                .px(px(44.))
                .pt(px(20.))
                .child(
                    div()
                        .id("main-menu-me")
                        .cursor_pointer()
                        .rounded_full()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.activate_main_menu(Entry::MyProfile, window, cx);
                        }))
                        .child(crate::ui::chat_row::chat_avatar(
                            &name,
                            photo.as_deref(),
                            64.,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .h(px(20.))
                        .max_w_full()
                        .child(
                            div()
                                .min_w_0()
                                .text_size(px(14.))
                                .font_semibold()
                                .truncate()
                                .child(name),
                        )
                        .when_some(status_image, |this, image| {
                            this.child(
                                img(image)
                                    .id("main-menu-status-emoji")
                                    .size(px(20.))
                                    .flex_none()
                                    .object_fit(ObjectFit::Contain),
                            )
                        }),
                )
                .child(
                    div()
                        .id("main-menu-emoji-status")
                        .text_size(px(13.))
                        .text_color(theme.primary)
                        .cursor_pointer()
                        .role(gpui_kit::Role::Button)
                        .tab_index(0)
                        .hover(|this| this.opacity(0.8))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.activate_main_menu(Entry::EmojiStatus, window, cx);
                        }))
                        .child(status),
                )
                .child(
                    div().absolute().top(px(10.)).right(px(10.)).child(
                        Button::new("main-menu-close")
                            .icon(IconName::Menu)
                            .ghost()
                            .rounded_full()
                            .accessibility_label(tr(keys::MAIN_MENU))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.set_main_menu_open(false, window, cx);
                            })),
                    ),
                )
                .child(
                    div().absolute().bottom(px(8.)).right(px(10.)).child(
                        Button::new("main-menu-accounts-toggle")
                            .icon(if accounts_open {
                                IconName::ChevronUp
                            } else {
                                IconName::ChevronDown
                            })
                            .ghost()
                            .rounded_full()
                            .accessibility_label(tr(keys::Q_NAVIGATION_ACCOUNTS))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.main_menu.accounts_open = !this.main_menu.accounts_open;
                                cx.notify();
                            })),
                    ),
                )
                .into_any_element(),
        )
    }

    /// Your accounts (the one on screen ringed) and Add account.
    fn main_menu_accounts(&self, cx: &mut Context<Self>) -> AnyElement {
        use qiro::settings::{active_account, list_accounts, safe_app_root};
        let root = safe_app_root();
        let accounts = root.as_ref().map(|r| list_accounts(r)).unwrap_or_default();
        let active = root.as_ref().map(|r| active_account(r));
        let my_photo = self.session().and_then(|s| {
            let id = s.my_user_id?;
            s.user_photo_path(id).and_then(|path| {
                qiro::local_path::sandboxed_display_path(path, &self.media_display_roots())
            })
        });
        let accent = cx.theme().primary;
        let row = |id: ElementId| {
            div()
                .id(id)
                .flex()
                .items_center()
                // The avatar (32 with its ring) centred on the rows' icon
                // column, the name at the rows' text edge.
                .gap(px(ROW_TEXT_LEFT - (ROW_ICON_LEFT - 4.) - 32.))
                .mx(px(ROW_MARGIN_X))
                .my(px(1.))
                .pl(px(ROW_ICON_LEFT - 4.))
                .pr(px(20.))
                .h(px(ROW_HEIGHT))
                .rounded_full()
                .cursor_pointer()
                .role(gpui_kit::Role::Button)
                .hover(|s| s.bg(hover_fill(cx.theme())))
                .text_size(px(13.))
                .font_semibold()
        };
        let mut list = div().flex().flex_col().pb_2();
        for (ix, record) in accounts.into_iter().enumerate() {
            let is_active = active.as_ref().is_some_and(|a| a == &record.key);
            let photo = is_active.then(|| my_photo.clone()).flatten();
            let name = record.display_name.clone();
            let owner = cx.entity();
            let account = record.clone();
            let avatar = crate::ui::chat_row::chat_avatar(&name, photo.as_deref(), 28.);
            list = list.child(
                row(("main-menu-account", ix).into())
                    .aria_label(SharedString::from(name.clone()))
                    .child(
                        div()
                            .rounded_full()
                            .p(px(2.))
                            .when(is_active, |d| d.border_2().border_color(accent).p(px(1.)))
                            .child(avatar),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                    .when(!is_active, |this| {
                        let key = record.key.clone();
                        this.on_click(cx.listener(move |this, _, window, cx| {
                            this.set_main_menu_open(false, window, cx);
                            this.switch_account(&key, &name, window, cx);
                        }))
                    })
                    // tdesktop `MakeAccountButton`: the account's own menu.
                    .context_menu(move |menu, _, _| {
                        account_menu(menu, &owner, &account, is_active)
                    }),
            );
        }
        list.child(
            row("main-menu-add-account".into())
                .aria_label(tr(keys::Q_OPS_ADD_ACCOUNT))
                .child(
                    div()
                        .size(px(28.))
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
                    this.set_main_menu_open(false, window, cx);
                    this.add_account_now(window, cx);
                })),
        )
        .into_any_element()
    }

    fn main_menu_tile(
        &self,
        entry: Entry,
        highlighted: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = self.main_menu_label(entry);
        let theme = cx.theme();
        let badge = match entry {
            Entry::Accounts => self
                .other_accounts_unread()
                .map(super::background_accounts::chrome::accounts_unread_pill),
            // mokaGram's `PillLight` 12 px from the row's edge.
            Entry::Music => Some(
                div()
                    .flex_none()
                    .mr(px(-8.))
                    .child(
                        Button::new("main-menu-music-home")
                            .label(tr(keys::Q_MUSIC_HOME))
                            .ghost()
                            .h(px(32.))
                            .px(px(12.))
                            .text_size(px(14.))
                            .font_semibold()
                            .rounded_full()
                            .bg(theme.tokens.group_box)
                            .text_color(theme.primary)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.activate_main_menu(entry, window, cx);
                            })),
                    )
                    .into_any_element(),
            ),
            _ => None,
        };
        let over = hover_fill(theme);
        let glass = super::glass::lens(GlassRole::Highlight, cx);
        menu_row(("main-menu-tile", entry as usize).into())
            // square: menu_row is rounded_full.
            .cursor_pointer()
            .role(gpui_kit::Role::Button)
            .aria_label(label)
            .tab_index(0)
            .pressable_lit(theme, glass)
            .when(highlighted, |row| match glass {
                Some(lens) => row.backdrop_glass(Some(lens)),
                None => row.bg(over),
            })
            .child(menu_icon(icon(entry), theme))
            .child(menu_label(label, theme))
            .children(badge)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.activate_main_menu(entry, window, cx);
            }))
            // Qiro: New Group / New Channel open your groups / channels
            // on a right-click; the archive opens its own menu.
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    if let Some(other) = secondary(entry) {
                        this.activate_main_menu(other, window, cx);
                    } else if entry == Entry::Archive {
                        // The archive's menu opens over the drawer, which stays open.
                        this.message_ui.menu.open_archive(event.position);
                        cx.notify();
                    }
                    cx.stop_propagation();
                }),
            )
            .into_any_element()
    }

    /// Qiro's Private mode switch (`ui/extras`); a right-click opens
    /// Settings → Qiro to pick what it closes.
    fn private_mode_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let label = tr(keys::Q_EXTRAS_PRIVATE_MODE);
        let theme = cx.theme();
        menu_row("main-menu-private-mode".into())
            .child(menu_icon(IconName::Lock, theme))
            .child(menu_label(label, theme))
            .child(
                Switch::new("main-menu-private-switch")
                    .checked(self.private_mode_on())
                    .accessibility_label(label)
                    .on_click(cx.listener(|this, &on: &bool, _, cx| this.set_private_mode(on, cx))),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    this.set_main_menu_open(false, window, cx);
                    this.show_settings_sub(super::settings_window::SubPage::Qiro, cx);
                    cx.stop_propagation();
                }),
            )
            .switch_row()
            .into_any_element()
    }

    /// Night Mode stays a switch under the grid: it changes a state the
    /// window shows at once, so the menu stays open to show it.
    fn night_mode_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let label = tr(keys::MENU_NIGHT_MODE);
        let theme = cx.theme();
        menu_row("main-menu-night-mode".into())
            .child(menu_icon(IconName::Moon, theme))
            .child(menu_label(label, theme))
            .child(
                Switch::new("main-menu-night-switch")
                    .checked(self.night_mode_on())
                    .accessibility_label(label)
                    .on_click(cx.listener(|this, _: &bool, window, cx| {
                        this.navigate(NavigationAction::NightMode, window, cx);
                    })),
            )
            .switch_row()
            .into_any_element()
    }
}

/// What a right-click on an account in the drawer offers: switch to it,
/// rename it, take it off this computer (asked again in the Accounts box).
fn account_menu(
    menu: PopupMenu,
    owner: &Entity<QiroApp>,
    account: &AccountRecord,
    is_active: bool,
) -> PopupMenu {
    let item = |icon, label: &'static str| PopupMenuItem::new(label).icon(icon);
    let (to_switch, to_rename, to_remove) = (owner.clone(), owner.clone(), owner.clone());
    let (switch, rename, remove) = (account.clone(), account.clone(), account.key.clone());
    menu.when(!is_active, |menu| {
        menu.item(item(IconName::CircleUser, tr(keys::Q_OPS_SWITCH)).on_click(
            move |_, window, cx| {
                to_switch.update(cx, |this, cx| {
                    this.set_main_menu_open(false, window, cx);
                    this.switch_account(&switch.key, &switch.display_name, window, cx);
                });
            },
        ))
    })
    .item(
        item(IconName::Pencil, tr(keys::Q_PREFS_RENAME)).on_click(move |_, window, cx| {
            to_rename.update(cx, |this, cx| {
                this.set_main_menu_open(false, window, cx);
                this.open_accounts(cx);
                this.start_account_rename(&rename, window, cx);
            });
        }),
    )
    .when(!is_active, |menu| {
        menu.item(
            item(IconName::Trash, tr(keys::BOX_REMOVE))
                .danger()
                .on_click(move |_, window, cx| {
                    to_remove.update(cx, |this, cx| {
                        this.set_main_menu_open(false, window, cx);
                        this.open_accounts(cx);
                        this.account
                            .accounts
                            .dialog
                            .ask(AccountRowEdit::ConfirmRemove(remove.clone()));
                        cx.notify();
                    });
                }),
        )
    })
}

crate::ui::screenshot_demo::register_demos![
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-main-menu").setup(|app, window, cx| {
        if let Some(session) = app.demo_session.as_mut() {
            app.demo_ui
                .seq
                .store(session.last_seq, std::sync::atomic::Ordering::SeqCst);
            super::profile::apply_ready_profile_edit(session, &app.demo_ui.sink, &app.demo_ui.seq);
            // Your animated emoji status after your name (demo-sticker.tgs).
            let sink: std::sync::Arc<dyn qiro::diagnostics::DiagnosticSink> =
                app.demo_ui.sink.clone();
            let path = super::demo::demo_media_allowlist().join("demo-sticker.tgs");
            let json = super::demo::demo_file_json(4343, &path.to_string_lossy(), true);
            if let Some(owned) =
                qiro::telegram::client::copy_and_parse(&json, &app.demo_ui.seq, &sink)
            {
                session.apply(owned);
            }
            session.stickers.emoji.custom_emoji_stickers.update(|list| {
                list.push(qiro::telegram::envelope::StickerItem {
                    custom_emoji_id: Some(4343),
                    id: 4343,
                    set_id: 0,
                    emoji: "😀".to_string(),
                    width: 512,
                    height: 512,
                    format: qiro::telegram::envelope::StickerFormat::Tgs,
                    file_id: qiro::ids::FileId(4343),
                    thumb_file_id: None,
                    thumb_width: 0,
                    thumb_height: 0,
                    needs_repainting: false,
                    premium: None,
                });
            });
            if let Some(me) = session.my_user_id {
                let user = session.users.entry(me).or_default();
                user.is_premium = true;
                user.emoji_status_id = 4343;
            }
        }
        app.set_main_menu_open(true, window, cx);
        app.main_menu.accounts_open = true;
    }),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-my-profile").setup(|app, window, cx| {
        if let Some(session) = app.demo_session.as_mut() {
            app.demo_ui
                .seq
                .store(session.last_seq, std::sync::atomic::Ordering::SeqCst);
            super::profile::apply_ready_profile_edit(session, &app.demo_ui.sink, &app.demo_ui.seq);
        }
        #[cfg(feature = "demo-capture")]
        if let Some(me) = app.session().and_then(|session| session.my_user_id) {
            app.demo_profile_stories(me, true);
        }
        app.activate_main_menu(Entry::MyProfile, window, cx);
        match std::env::var("QIRO_DEMO_STORIES").as_deref() {
            Ok("archive") => {
                if let Some(chat) = app.profile_stories_chat() {
                    app.open_story_page(chat, window, cx);
                }
            }
            Ok("end") => app.inline_members.scroll.scroll_to_bottom(),
            _ => {}
        }
    }),
];

/// tdesktop's `dialogs_menu` glyph at 1x: three 18×1.5 bars 5 apart, grey
/// (`dialogsMenuIconFg`), lighter on hover. With other accounts unread the
/// top bar is cut short and the dot takes its end (`dialogs_menu_unread`,
/// `dialogs_menu_unread_dot`: 6 across, centre 24.8,9.8 of the 32 icon).
/// `Some(muted)` draws the dot.
fn burger_glyph(dot: Option<bool>) -> Div {
    use crate::ui::chat_theme::{icon_over, text_faint, unread_bg};
    let bar = |top: f32, width: f32| {
        div()
            .absolute()
            .left_0()
            .top(px(top))
            .w(px(width))
            .h(px(1.5))
            .rounded_full()
            .bg(text_faint())
            .group_hover("main-menu", |style| style.bg(icon_over()))
    };
    div()
        .relative()
        .w(px(18.))
        .h(px(11.5))
        .child(bar(0., if dot.is_some() { 13. } else { 18. }))
        .child(bar(5., 18.))
        .child(bar(10., 18.))
        .when_some(dot, |this, muted| {
            this.child(
                div()
                    .absolute()
                    .left(px(14.8))
                    .top(px(-2.95))
                    .size(px(6.))
                    .rounded_full()
                    .bg(unread_bg(muted)),
            )
        })
}
