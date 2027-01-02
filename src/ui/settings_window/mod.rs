//! The settings window: it covers the chat list and the chat while open,
//! with the page list on the left and one page on the right. Pages come
//! from `qiro::settings_catalog`. The modal is one column (Qiro): the
//! list is a screen of its own and a page opens over it with a back arrow.
#![deny(clippy::indexing_slicing)]

mod account;
mod arrival;
mod avatar_camera;
mod log_out;
mod nav;
mod notifications;
pub(in crate::ui) mod pages;
mod privacy;
pub(in crate::ui) mod rows;
mod search;
mod section_search;
mod sidebar;

pub(in crate::ui) use arrival::Arrival;
pub(in crate::ui) use nav::{SettingsNav, SettingsTrail};
pub(in crate::ui) use search::SettingsSearch;
pub(in crate::ui) use section_search::SectionSearch;

use super::actions::{CancelSearch, OpenChatSearch, OpenSearch};
use super::app::QiroApp;
use super::layer_fade::Layer;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::settings_catalog::Page;
use qiro::state::fetch::Fetch;
use qiro::telegram::requests_privacy::PrivacySettingKey;

/// The readable width of a page's column.
const PAGE_WIDTH: f32 = 640.;
/// Qiro Settings and its sections are all this high, so that going between
/// them never resizes the card; longer ones scroll.
const HUB_HEIGHT: f32 = 580.;
/// The settings modal's width: one column, as in Qiro.
pub(in crate::ui) const MODAL_WIDTH: f32 = 392.;
/// How far a box over the card stands in from its edges. Less than the
/// page's own margin (10): the page's cards and round buttons stay hidden
/// under the box, and only the card's plain edge shows around it.
pub(in crate::ui) const BOX_INSET: f32 = 8.;

/// A page reached from a row of another page, with a back arrow to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SubPage {
    /// Advanced → Experimental settings.
    Experimental,
    /// About → Ask a Question.
    AskQuestion,
    /// The list's first row, "Qiro Settings" (`ui/extras`). Back goes
    /// to the list.
    Qiro,
    /// "Qiro Settings" → Privacy (Ghost, Private mode). Back goes to
    /// "Qiro Settings".
    ExtrasPrivacy,
    /// "Qiro Settings" → Chats (seconds, «изм.», spoilers, ads). Back
    /// goes to "Qiro Settings".
    ExtrasChats,
    /// "Qiro Settings" → Deleted (kept deleted messages and edits).
    /// Back goes to "Qiro Settings".
    ExtrasDeleted,
    ExtrasCommands,
    ExtrasTools,
    ExtrasStreamer,
    /// "Qiro Settings" → Customize: mokaGram's `CustomizeBox`, the
    /// switches with no page of their own.
    ExtrasCustomize,
}

impl SubPage {
    /// A section of Qiro Settings: a page of the same size as the hub,
    /// with a search of its own.
    pub(in crate::ui) fn is_extras_section(self) -> bool {
        matches!(
            self,
            SubPage::ExtrasPrivacy
                | SubPage::ExtrasChats
                | SubPage::ExtrasDeleted
                | SubPage::ExtrasCommands
                | SubPage::ExtrasTools
                | SubPage::ExtrasStreamer
                | SubPage::ExtrasCustomize
        )
    }

    fn parent(self) -> Page {
        match self {
            SubPage::Experimental => Page::Advanced,
            SubPage::AskQuestion => Page::About,
            // Has no page of its own; Telegram asks for nothing on arrival.
            SubPage::Qiro
            | SubPage::ExtrasPrivacy
            | SubPage::ExtrasChats
            | SubPage::ExtrasDeleted
            | SubPage::ExtrasCommands
            | SubPage::ExtrasTools
            | SubPage::ExtrasStreamer
            | SubPage::ExtrasCustomize => Page::Telegram,
        }
    }
}

/// Where a window over the chats starts and how tall it may grow: under
/// the title bar with mokaGram's gap (`layer_top`), the same gap below.
/// Cards with pages (Settings, the profile, Stars) hang from there and grow
/// down with their content; every other window stands in the middle.
pub(in crate::ui) fn window_place(window: &Window, cx: &App) -> (Pixels, Pixels) {
    let height = window.viewport_size().height;
    let gap = px(crate::ui::earn::layer_top(f32::from(height)));
    let top = cx.theme().title_bar_height + gap;
    (top, (height - top - gap).max(px(120.)))
}

/// The settings card's size; it stands at `window_place`.
pub(in crate::ui) fn settings_card_size(window: &Window, cx: &App) -> (Pixels, Pixels) {
    let w = (window.viewport_size().width - px(48.))
        .min(px(MODAL_WIDTH))
        .max(px(320.));
    (w, window_place(window, cx).1.min(px(900.)))
}

/// A box over an open card (Settings, the profile): in the middle of the
/// window, `BOX_INSET` in from the card's sides, so that the card shows
/// around it.
pub(in crate::ui) fn as_nested_box(
    dialog: gpui_kit::component::dialog::Dialog,
    card_width: Pixels,
    window: &Window,
    cx: &App,
) -> gpui_kit::component::dialog::Dialog {
    let (_, room) = window_place(window, cx);
    // A narrower box keeps its own width.
    let w = dialog.own_width().min(card_width - px(2. * BOX_INSET));
    dialog
        .w(w)
        .max_w(w)
        .centered()
        .max_h(room - px(2. * BOX_INSET))
}

/// A box opened from Settings drawn as one of its pages: the same card,
/// in the same place, over Settings' own backdrop.
pub(in crate::ui) fn as_settings_sheet(
    dialog: gpui_kit::component::dialog::Dialog,
    window: &Window,
    cx: &App,
) -> gpui_kit::component::dialog::Dialog {
    let (w, h) = settings_card_size(window, cx);
    dialog
        .w(w)
        .max_w(w)
        .h(h)
        .max_h(h)
        .margin_top(window_place(window, cx).0)
        .overlay(false)
        .rounded(px(28.))
        // Same header size as a Settings page (`text_lg`).
        .title_size(px(18.))
        .entrance(gpui_kit::component::dialog::DialogEntrance::None)
}

impl QiroApp {
    /// Open the settings window, on `page` when given (else where it was).
    /// The one way Settings opens. Only the main window draws it, so from
    /// a chat window (its menu, a box it draws, a link in it) the page
    /// opens there, brought forward, not unseen behind the chat window.
    pub(super) fn open_settings(&mut self, page: Option<Page>, cx: &mut Context<Self>) {
        if self.hand_to_main_window(cx, move |app, _, cx| {
            app.open_settings(page, cx);
            cx.notify();
        }) {
            return;
        }
        match page {
            Some(page) => self.settings_go(SettingsNav::Page(page), cx),
            None if self.settings.open() => {}
            None => self.settings_go(SettingsNav::List, cx),
        }
    }

    /// The one way Settings closes: the page on screen is left, so what it
    /// opened over Settings (Log out?, the privacy rule editor) goes with it.
    pub(super) fn close_settings(&mut self) {
        self.leave_settings_page(self.shown_settings_page());
        self.settings.search.close();
        self.settings.page_scroll.set_offset(point(px(0.), px(0.)));
        // mokaGram opens Settings at the top, profile card first.
        self.settings.list_scroll.set_offset(point(px(0.), px(0.)));
        self.preferences.app_theme.editor_read = None;
        self.settings.section_search = SectionSearch::Closed;
        self.settings.trail.clear();
        self.settings.nav = SettingsNav::Closed;
    }

    pub(super) fn show_settings_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.settings_go(SettingsNav::Page(page), cx);
    }

    /// The one way Settings go forward: the place left goes on the trail,
    /// which Back walks.
    fn settings_go(&mut self, to: SettingsNav, cx: &mut Context<Self>) {
        let from = self.settings.nav;
        if from != to {
            let scrolled = self.settings.page_scroll.offset();
            self.settings.trail.step(from, to, scrolled);
            self.settings_arrive(to, Point::default(), cx);
        }
        if !from.is_open() {
            // Known before a Premium row is clicked: its preview starts at
            // once, with the clip's first look.
            if let Some(live) = self.live.as_mut() {
                let _ = live.driver.maybe_fetch_premium();
            }
            // The next pass sends the grams balance probe, which waits for
            // Settings.
            qiro::wake::UPDATES.poke();
        }
        cx.notify();
    }

    /// Settings are at `to` now. When the page changes, the old one lets go
    /// of its drafts and pickers and the new one asks for what it shows.
    fn settings_arrive(
        &mut self,
        to: SettingsNav,
        scrolled: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.settings.section_search = SectionSearch::Closed;
        let left = self.settings.page();
        if left == to.page() {
            self.settings.nav = to;
            return;
        }
        if self.settings.open() {
            self.leave_settings_page(self.shown_settings_page());
        }
        self.settings.page_scroll.set_offset(scrolled);
        self.settings.nav = to;
        if let Some(page) = to.page() {
            self.arrive_settings_page(page, cx);
        }
    }

    /// What a page asks for each time it is entered. A search result for the
    /// page already shown runs this too, after the page let go of its drafts.
    pub(super) fn arrive_settings_page(&mut self, page: Page, cx: &mut Context<Self>) {
        match page {
            Page::Notifications => self.fetch_notification_settings(),
            // tdesktop asks for the passkeys whenever the screen opens.
            Page::Privacy => {
                self.request_passkeys();
                self.fetch_privacy();
            }
            Page::Devices => self.fetch_sessions(),
            Page::Connection => self.fetch_proxy_list(),
            Page::DataStorage => self.arrive_data_storage(),
            // A box left from another account's visit (a switch leaves no
            // page) goes: the next render makes a fresh one, which asks
            // this account's TDLib for its packs.
            Page::Language => self.leave_language_settings(),
            Page::System => qiro::link_handler::read_now(),
            Page::Calls => self.fetch_call_settings(),
            Page::Appearance => {
                self.retry_failed_wallpapers();
                self.ask_for_wallpapers(cx);
            }
            _ => {}
        }
    }

    /// The Calls page's own data: who can call and peer-to-peer (the rules
    /// Privacy shows too) and the auto-download settings "Use less data for
    /// calls" changes. It was drawn as loading until another screen asked.
    fn fetch_call_settings(&mut self) {
        if let Some(live) = self.live.as_mut() {
            for key in [PrivacySettingKey::AllowCalls, PrivacySettingKey::PeerToPeer] {
                let _ = live.driver.fetch_privacy_rules(key);
            }
            let _ = live.driver.fetch_auto_download_presets();
            // The "Accept calls on this device" row reads the sessions.
            let _ = live.driver.maybe_fetch_active_sessions();
        }
    }

    /// The page a wide window shows: Account until one is chosen. Leaving
    /// it on a narrow window, which shows the list then, drops nothing.
    fn shown_settings_page(&self) -> Page {
        self.settings.page().unwrap_or(Page::Account)
    }

    /// What a page opened over Settings goes when the page does.
    pub(super) fn leave_settings_page(&mut self, page: Page) {
        // The place a search result sent to goes with the page it was on: no
        // wash or animation tick is left waiting for a row that is gone.
        self.settings.arrival = None;
        match page {
            Page::Account => self
                .settings
                .set_box(crate::ui::settings_state::SettingsBox::LogOut, false),
            Page::Privacy => self.leave_privacy(),
            Page::Notifications => self.leave_notification_settings(),
            Page::Language => self.leave_language_settings(),
            Page::Devices => self.leave_devices(),
            Page::DataStorage => self.leave_data_storage(),
            // The test lives with its section, as in tdesktop. So does an
            // armed "Press a key": left armed, it ate the next key typed
            // anywhere and bound push-to-talk to it.
            Page::Appearance => self.leave_wallpaper_gallery(),
            Page::System => self.preferences.link_handler_recheck = Default::default(),
            Page::Calls => {
                self.call_boxes.mic_test = Default::default();
                self.preferences.keybinding.end_ptt_capture();
            }
            _ => {}
        }
    }

    pub(super) fn show_settings_sub(&mut self, sub: SubPage, cx: &mut Context<Self>) {
        let hub = SettingsNav::Sub(SubPage::Qiro);
        if sub.is_extras_section() && self.settings.nav != hub {
            // Back from a section leads to the hub, wherever it was opened.
            self.settings_go(hub, cx);
        }
        self.settings_go(SettingsNav::Sub(sub), cx);
        if sub == SubPage::ExtrasTools {
            self.ping_datacenters(cx);
        }
        self.preferences.advanced.forget_import_offer();
        let scroll = if sub.is_extras_section() {
            &self.settings.section_scroll
        } else {
            &self.settings.sub_scroll
        };
        scroll.set_offset(point(px(0.), px(0.)));
    }

    /// Escape with nothing open over Settings, wherever the focus is.
    pub(in crate::ui) fn settings_escape(&mut self, _: &Window, cx: &mut Context<Self>) {
        self.settings_back(cx);
    }

    /// One step back, to where the user came from; from the place Settings
    /// were opened on, out of Settings.
    fn settings_back(&mut self, cx: &mut Context<Self>) {
        match self.settings.trail.back() {
            Some((to, scrolled)) => self.settings_arrive(to, scrolled, cx),
            None => self.close_settings(),
        }
        cx.notify();
    }

    /// The page the window shows: the chosen one, Account by default.
    fn settings_page_shown(&self) -> Page {
        self.settings.page().unwrap_or(Page::Account)
    }

    /// Settings as a modal card over the chats, hung from the top of the
    /// window (`window_place`); a click on the dimmed backdrop closes it.
    pub(in crate::ui) fn settings_modal(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Tall like Qiro's: the window's height less a margin.
        let (w, h) = settings_card_size(window, cx);
        let (top, _) = window_place(window, cx);
        let h = match self.settings.sub() {
            Some(sub) if sub == SubPage::Qiro || sub.is_extras_section() => h.min(px(HUB_HEIGHT)),
            _ => h,
        };
        let card = div()
            .id("settings-modal-card")
            .debug_selector(|| "settings-modal-card".into())
            .relative()
            .top(self.layer_rise(Layer::Settings, cx))
            .w(w)
            .h(h)
            .flex()
            .rounded(px(28.))
            .overflow_hidden()
            .clip_rounded()
            .bg(cx.theme().background)
            .shadow_lg()
            // Clicks inside the card stay in it.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.settings_window(window, cx));
        // click-through-ok: it occludes, and the card stops its own presses.
        div()
            // square: the dim behind Settings.
            .id("settings-modal")
            .absolute()
            .inset_0()
            // Blocks the chats under it: their lists take wheel events in
            // the capture phase and would starve the page's scroll.
            .occlude()
            .flex()
            .items_start()
            .justify_center()
            .pt(top)
            .bg(gpui_kit::black().opacity(0.45))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.close_layers(cx)),
            )
            .child(card)
            .into_any_element()
    }

    /// The whole settings window: the inside of the settings modal.
    pub(in crate::ui) fn settings_window(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // The modal is one column at any window size (Qiro).
        let narrow = true;
        // The layout follows the window's width here too (the chat columns
        // note it otherwise), so Floating's cards frame Settings.
        self.note_window_width(window, cx);
        self.settle_arrival(window, cx);
        self.settings_search_input(window, cx);
        if !window.has_active_dialog(cx) && window.focused(cx).is_none() {
            window.focus(&self.settings.focus, cx);
        }
        if self.settings.page() == Some(Page::Language) {
            self.ensure_language_box(window, cx);
        }
        let searching = self.settings_searching(window, cx);
        let page = (!narrow || self.settings.page().is_some()).then(|| self.settings_page_shown());
        // One region: the list, the results or a page. Going deeper slides
        // in from the right, back slides out (the folder pages' slide).
        let content = if searching {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .h_full()
                .pb(px(14.))
                .child(div().px_4().pt_4().children(self.settings_search_field(cx)))
                .child(self.settings_search_view(cx))
                .into_any_element()
        } else if let Some(page) = page {
            self.settings_page_view(page, cx).into_any_element()
        } else {
            div()
                .debug_selector(|| "settings-sidebar".into())
                // A flex column so the list below gets a definite height
                // and scrolls.
                .flex()
                .flex_col()
                .min_h_0()
                .h_full()
                .flex_1()
                .min_w_0()
                .child(self.settings_sidebar(narrow, searching, cx))
                .into_any_element()
        };
        let shown = (!searching).then(|| (self.settings.nav, self.settings.trail.depth()));
        let now = cx.background_executor().now();
        let animate = !super::motion::interface_animations_off() && !cx.reduce_motion();
        if self.settings.slide.settle(
            shown,
            animate,
            |(_, from), (_, to)| Some(to >= from),
            &super::chat_list::folder_slide::FOLDER_SLIDE,
            window,
            now,
        ) {
            self.request_app_tick(60, cx);
        }
        let content =
            self.settings
                .slide
                .draw(content, &super::chat_list::folder_slide::FOLDER_SLIDE, now);
        div()
            .id("settings-window")
            .debug_selector(|| "settings-window".into())
            .track_focus(&self.settings.focus)
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.settings_search_key(event, window, cx) {
                    cx.stop_propagation();
                }
            }))
            // Escape and Find are app-wide bindings: answered here first,
            // so they act on Settings rather than on the chats behind it.
            .on_action(cx.listener(|this, _: &CancelSearch, window, cx| {
                if this.preferences.keybinding.waiting().is_some() {
                    return;
                }
                if this.search_field_focused(window, cx) {
                    this.clear_settings_search(window, cx);
                } else if !this.dismiss_topmost_layer(window, cx) {
                    this.settings_escape(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &OpenChatSearch, window, cx| {
                this.focus_settings_search(None, window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenSearch, window, cx| {
                this.focus_settings_search(None, window, cx);
            }))
            .child(content)
            .into_any_element()
    }

    /// The right side: a page title and the page in a readable column.
    fn settings_page_view(&mut self, page: Page, cx: &mut Context<Self>) -> Div {
        let sub = self.settings.sub();
        let section = sub.is_some_and(SubPage::is_extras_section);
        let back = !self.settings.trail.is_empty();
        let hub = sub == Some(SubPage::Qiro);
        let title = match sub {
            Some(sub) => pages::sub_title(sub),
            None => qiro::lang::tr(page.title()),
        };
        let body = match sub {
            Some(sub) => {
                let query = self.settings.section_search.query(cx);
                let _filter = rows::RowFilter::new(&query);
                self.settings_sub_body(sub, cx)
            }
            None => self.settings_page_body(page, cx),
        };
        // The modal is the card: no frame of its own inside it. The title
        // stays put over the scrolling body and the bottom inset keeps the
        // body off the card's rounded corners (clips are square in GPUI).
        let header = div()
            .flex_none()
            .w_full()
            .max_w(px(PAGE_WIDTH))
            .mx_auto()
            .px(px(10.))
            // With no arrow the title starts where the hub's does.
            .when(!back, |this| this.pl(px(24.)))
            .pt(px(14.))
            .pb(px(8.))
            .flex()
            .items_center()
            .gap_2()
            .when(back, |this| {
                this.child(
                    Button::new("settings-page-back")
                        .icon(IconName::ArrowLeft)
                        .ghost()
                        .rounded_full()
                        .size(px(36.))
                        // mokaGram's settings hub: a bare arrow, no plate.
                        .when(!hub, |button| button.bg(cx.theme().secondary))
                        .accessibility_label(qiro::lang::tr(qiro::lang::keys::Q_CHAT_BACK))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.settings_back(cx);
                        })),
                )
            })
            // Qiro: the page title as small as the list's, close on the right.
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .map(|this| match self.section_search_field() {
                        Some(field) => this.child(field),
                        None => this.text_lg().font_semibold().truncate().child(title),
                    }),
            )
            .when(hub || section, |this| {
                this.child(
                    Button::new("settings-page-search")
                        .icon(IconName::Search)
                        .ghost()
                        .rounded_full()
                        .size(px(36.))
                        .bg(cx.theme().secondary)
                        .accessibility_label(qiro::lang::tr(
                            qiro::lang::keys::Q_EXTRAS_SECTION_SEARCH,
                        ))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if section {
                                this.toggle_section_search(window, cx);
                            } else {
                                this.focus_settings_search(None, window, cx);
                            }
                        })),
                )
            })
            .child(
                Button::new("settings-page-close")
                    .icon(IconName::Close)
                    .ghost()
                    .rounded_full()
                    .size(px(36.))
                    .bg(cx.theme().secondary)
                    .accessibility_label(qiro::lang::tr(qiro::lang::keys::Q_SETTINGS_BACK_TO_CHATS))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.close_settings();
                        cx.notify();
                    })),
            );
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .child(header)
            .child(
                div()
                    .id(SharedString::from(format!("settings-page-{}", page.id())))
                    .debug_selector(move || format!("settings-page-{}", page.id()))
                    .track_scroll(self.settings_scroll(page))
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(crate::ui::settings_window::rows::CARD_GAP))
                            .w_full()
                            .max_w(px(PAGE_WIDTH))
                            .mx_auto()
                            .px(px(10.))
                            .pt(px(6.))
                            .pb(px(14.))
                            .child(body),
                    ),
            )
    }
}

crate::ui::screenshot_demo::register_demos![
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-settings")
        .setup(|app, _, cx| app.demo_settings(Page::Account, cx)),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-settings-list").setup(|app, _, cx| {
        app.demo_settings(Page::Account, cx);
        app.settings.nav = SettingsNav::List;
    }),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-settings-privacy")
        .setup(|app, _, cx| app.demo_settings(Page::Privacy, cx)),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-settings-privacy-blocked").setup(
        |app, _, cx| {
            app.demo_blocked_users();
            app.demo_settings(Page::Privacy, cx)
        }
    ),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-settings-chats")
        .setup(|app, _, cx| app.demo_settings(Page::Chats, cx)),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-settings-telegram")
        .setup(|app, _, cx| app.demo_settings(Page::Telegram, cx)),
    // QIRO_DEMO_EXCEPTIONS opens the private chats' exceptions; `pick` the
    // box that adds one.
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-settings-notifications").setup(
        |app, _, cx| {
            app.demo_settings(Page::Notifications, cx);
            #[cfg(any(test, feature = "demo-capture"))]
            if let Ok(mode) = std::env::var("QIRO_DEMO_EXCEPTIONS") {
                app.demo_notification_exceptions(mode == "pick");
            }
        }
    ),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-settings-folders").setup(
        |app, _, cx| {
            if let Some(session) = app.demo_session.as_mut() {
                for (id, name, icon) in [
                    (1, "Work", "Work"),
                    (2, "Family", "Love"),
                    (3, "News", "Channels"),
                ] {
                    session
                        .chat_list
                        .chat_folders
                        .push(qiro::telegram::envelope::ChatFolderInfo {
                            id,
                            name: name.into(),
                            icon_name: icon.into(),
                            color_id: -1,
                            name_entities: Vec::new(),
                            is_shareable: false,
                            has_my_invite_links: false,
                        });
                }
            }
            app.demo_settings(Page::Folders, cx)
        }
    ),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-settings-appearance")
        .setup(|app, _, cx| app.demo_settings(Page::Appearance, cx)),
    // Glass effects on, landed on its tuning panel. QIRO_DEMO_GLASS_DIALS
    // ("bend=120,frost=20", stored steps) moves dials off the shipped look.
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-settings-glass-tuning").setup(
        |app, _, cx| {
            let tuning = crate::ui::glass::tuner::demo_dials(
                std::env::var("QIRO_DEMO_GLASS_DIALS")
                    .as_deref()
                    .unwrap_or(""),
            );
            app.set_appearance(cx, |a| {
                a.material = qiro::glass::Material::Glass;
                a.glass_tuning = tuning;
            });
            app.demo_settings(Page::Appearance, cx);
            app.settings.arrival = Some(Arrival::new(
                "appearance.glass_effects",
                cx.background_executor().now(),
            ));
        }
    ),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-settings-system")
        .setup(|app, _, cx| app.demo_settings(Page::System, cx)),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-settings-power")
        .setup(|app, _, cx| app.demo_settings(Page::Power, cx)),
    // The page scrolled: proves the modal's page column scrolls.
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-settings-power-scrolled").setup(
        |app, _, cx| {
            app.demo_settings(Page::Power, cx);
            app.settings
                .page_scroll
                .set_offset(point(px(0.), px(-2000.)));
        }
    ),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-settings-calls")
        .setup(|app, _, cx| app.demo_settings(Page::Calls, cx)),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-settings-connection")
        .setup(|app, _, cx| app.demo_settings(Page::Connection, cx)),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-settings-shortcuts")
        .setup(|app, _, cx| app.demo_settings(Page::Shortcuts, cx)),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-settings-about")
        .setup(|app, _, cx| app.demo_settings(Page::About, cx)),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-settings-log-out").setup(
        |app, _, cx| {
            app.demo_settings(Page::Account, cx);
            // box-host: demo
            app.settings
                .set_box(crate::ui::settings_state::SettingsBox::LogOut, true);
        }
    ),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-settings-search").setup(
        |app, window, cx| {
            app.demo_settings(Page::Account, cx);
            app.focus_settings_search(Some("notif"), window, cx);
        }
    ),
];

impl QiroApp {
    /// Screenshot demo: a long blocked-users list with the next page on its
    /// way (`ui/scroll_load.rs`).
    fn demo_blocked_users(&mut self) {
        let sink: std::sync::Arc<dyn qiro::diagnostics::DiagnosticSink> = self.demo_ui.sink.clone();
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        let seq = std::sync::atomic::AtomicU64::new(session.last_seq);
        let names = [
            "Maya", "Leo", "Noa", "Omar", "Ines", "Kai", "Ruth", "Sam", "Tara", "Ugo",
        ];
        let mut ids = Vec::new();
        for (ix, name) in names.iter().enumerate() {
            let id = 9000 + ix as i64;
            let json = format!(
                r#"{{"@type":"updateUser","user":{{"id":{id},"first_name":"{name}","last_name":"Blocked","type":{{"@type":"userTypeRegular"}}}}}}"#
            );
            if let Some(owned) = qiro::telegram::client::copy_and_parse(&json, &seq, &sink) {
                session.apply(owned);
            }
            ids.push(id);
        }
        session.settings.blocked_total = 120;
        session.settings.blocked_senders = Fetch::Loading {
            stale: Some(ids),
            request: qiro::ids::RequestId(1),
        };
        self.demo_ui.seq.store(
            seq.load(std::sync::atomic::Ordering::SeqCst),
            std::sync::atomic::Ordering::SeqCst,
        );
    }

    /// Screenshot demos: Settings on `page`, signed in as the demo profile.
    fn demo_settings(&mut self, page: Page, cx: &mut Context<Self>) {
        if let Some(session) = self.demo_session.as_mut() {
            self.demo_ui
                .seq
                .store(session.last_seq, std::sync::atomic::Ordering::SeqCst);
            super::profile::apply_ready_profile_edit(
                session,
                &self.demo_ui.sink,
                &self.demo_ui.seq,
            );
        }
        self.open_settings(Some(page), cx);
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
mod tests;

#[cfg(test)]
#[cfg(feature = "demo-capture")]
mod close_tests;
