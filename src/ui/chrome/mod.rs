//! The window layout in the UI (docs/decisions/floating-layout.md): the
//! chrome a window draws this frame, read through [`QiroApp::chrome`], and
//! the helpers render sites pass their elements through. Render sites never
//! ask which layout is on (`scripts/check-layout-style.py`).
#![deny(clippy::indexing_slicing)]

pub(in crate::ui) mod bars;
pub(in crate::ui) mod chat_picker;
pub(in crate::ui) mod dropdown;
pub(in crate::ui) mod empty_state;
pub(in crate::ui) mod frame;
pub(in crate::ui) mod frames;
pub(in crate::ui) mod history_parts;
pub(in crate::ui) mod list_parts;
pub(in crate::ui) mod menu_pop;
pub(in crate::ui) mod menu_shape;
pub(in crate::ui) mod miniature;
pub(in crate::ui) mod person_row;
pub(in crate::ui) mod pills;
pub(in crate::ui) mod radius;

use crate::ui::app::QiroApp;
use gpui_kit::TestSupportExt;
use gpui_kit::component::theme::ActiveTheme;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::layout_style::{
    BackdropKind, Chrome, ChromeMetrics, Contrast, LayoutStyle, Look, Power, Readings,
    contrast_ratio, look_for, metrics_of, resolve,
};

/// WCAG 2.1 relative luminance of a colour.
pub(in crate::ui) fn luminance(color: Hsla) -> f32 {
    let rgb = Rgba::from(color);
    let channel = |c: f32| {
        let c = c.clamp(0., 1.);
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(rgb.r) + 0.7152 * channel(rgb.g) + 0.0722 * channel(rgb.b)
}

/// Where a chat's wallpaper is painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum WallpaperSeat {
    /// Behind the history, which reports its area for gradient bubbles.
    History,
    /// Under the whole window, title strip included, behind the cards.
    Window,
}

/// How one page gives way to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum PageSwitch {
    Cut,
    Cross,
}

/// How strongly the message under an open menu is tinted.
const MENU_TARGET_TINT: f32 = 0.35;

/// Web K's composer height glide.
const COMPOSER_GLIDE_MS: u16 = 250;

impl QiroApp {
    /// The layout in force: the `QIRO_DEMO_LAYOUT` override when set, else
    /// the Appearance choice. The Settings card and the onboarding card
    /// show this one, so a demo run with the override shows it selected.
    pub(in crate::ui) fn layout_choice(&self) -> LayoutStyle {
        qiro::layout_style::choice(self.appearance.layout, LayoutStyle::demo_override())
    }

    /// How one page gives way to the next in this window (a folder
    /// page): cut in Classic, crossed in Floating. Chats open at once in both.
    pub(in crate::ui) fn page_switch(&self) -> PageSwitch {
        match self.look() {
            Look::Lines => PageSwitch::Cut,
            Look::Cards => PageSwitch::Cross,
        }
    }

    /// How many milliseconds the rows take to follow the composer's new
    /// height (Web K's W12): 0, at once, in Classic and with reduced motion.
    pub(in crate::ui) fn composer_glide_ms(&self, cx: &App) -> u16 {
        match self.look() {
            Look::Cards if !cx.reduce_motion() => COMPOSER_GLIDE_MS,
            Look::Lines | Look::Cards => 0,
        }
    }

    /// How the open chat's row is drawn in this window.
    pub(in crate::ui) fn selected_row(&self) -> qiro::layout_style::SelectedRow {
        self.look().selected_row()
    }

    /// The look of the window whose state is in place.
    pub(in crate::ui) fn look(&self) -> Look {
        look_for(
            self.appearance.layout,
            LayoutStyle::demo_override(),
            f32::from(self.slices.window.width.get()),
        )
    }

    /// The metrics of the window whose state is in place, which need no
    /// theme: the shell's columns read them.
    pub(in crate::ui) fn chrome_metrics(&self) -> &'static ChromeMetrics {
        metrics_of(self.look())
    }

    /// The room around this window's cards; `None` where its columns are
    /// lined and nothing stands apart.
    pub(in crate::ui) fn card_gutter(&self) -> Option<f32> {
        match crate::ui::shell_layout::Columns::of(self.chrome_metrics()) {
            crate::ui::shell_layout::Columns::Lined => None,
            crate::ui::shell_layout::Columns::Cards { gutter, .. } => Some(gutter),
        }
    }

    /// Where this window's width puts the chat list: a drawer in
    /// Floating's band of 601 to 925, beside the chat otherwise. It needs
    /// no other column's width, so the folder rail can ask it.
    pub(in crate::ui) fn list_dock_by_width(&self) -> crate::ui::shell_layout::ListDock {
        let width = f32::from(self.slices.window.width.get());
        match crate::ui::shell_layout::Columns::of(self.chrome_metrics()).drawer_at(width) {
            true => crate::ui::shell_layout::ListDock::Drawer,
            false => crate::ui::shell_layout::ListDock::Beside,
        }
    }

    /// Where the chat's wallpaper is painted: behind the history
    /// (Classic), or under the whole window, behind the cards (Floating).
    pub(in crate::ui) fn wallpaper_seat(&self) -> WallpaperSeat {
        match self.look() {
            Look::Lines => WallpaperSeat::History,
            Look::Cards => WallpaperSeat::Window,
        }
    }

    /// The composer in the conversation's column: floating over the
    /// history's foot in Classic (`history_insets` keeps the rows clear).
    pub(in crate::ui) fn composer_place<E: Styled>(&self, this: E) -> E {
        match self.look() {
            Look::Lines => this.absolute().left_0().right_0().bottom_0(),
            Look::Cards => this,
        }
    }

    /// Whether the bare input row splits into circles and a field pill
    /// (`composer_surface`).
    pub(in crate::ui) fn composer_splits(&self) -> bool {
        match self.look() {
            Look::Lines => true,
            Look::Cards => false,
        }
    }

    /// Whether Send is an accent glyph on the composer's grey circle, not
    /// a filled accent button.
    pub(in crate::ui) fn bare_send_button(&self) -> bool {
        match self.look() {
            Look::Lines => true,
            Look::Cards => false,
        }
    }

    /// The header and the bars under it (pinned, translate, ...) at the
    /// history's head: one block with round lower corners in Classic.
    /// `over_wallpaper`: what is under the block stands on the chat's
    /// wallpaper, so the corners show it too.
    pub(in crate::ui) fn history_head<E: ParentElement>(
        &self,
        this: E,
        header: Option<AnyElement>,
        bars: Vec<AnyElement>,
        over_wallpaper: bool,
        cx: &App,
    ) -> E {
        match self.look() {
            Look::Lines if header.is_some() => {
                let behind = div().relative().flex_none();
                let behind = if over_wallpaper {
                    let look = self.chat_look(self.viewed_chat().map(|chat| chat.0), cx);
                    super::wallpaper::paint_wallpaper(
                        behind,
                        look.wallpaper.as_ref(),
                        look.dimming,
                        super::wallpaper_cache::Slot::Head,
                    )
                } else {
                    behind
                };
                this.child(behind.child(top_block(header, bars, cx)))
            }
            Look::Lines | Look::Cards => this.children(header).children(bars),
        }
    }

    /// The info column's body: Classic's section cards sit on the window
    /// colour under the top card.
    pub(in crate::ui) fn info_body_frame<E: Styled>(&self, this: E, cx: &App) -> E {
        match self.look() {
            Look::Lines => this.bg(cx.theme().background),
            Look::Cards => this,
        }
    }

    /// The chat header's frame: Classic's line under it, or nothing of its
    /// own: it is the first row of the bars' card (`stack_card`).
    /// Classic: no line and no fill; `top_block` paints both, round.
    pub(in crate::ui) fn header_frame<E: Styled>(&self, this: E, _cx: &App) -> E {
        this
    }

    /// The column of the composer: the bars (reply, edit, forward, link),
    /// then the row's own frame (`composer_frame`). Classic floats it 14
    /// from the sides and 10 from the bottom, and each bar is a pill of its
    /// own (`composer_bar_pill`); Floating keeps all of it in one card.
    pub(in crate::ui) fn composer_column<E: Styled + InteractiveElement>(
        &self,
        this: E,
        split: bool,
    ) -> E {
        let inset = px(self.density().composer_inset_y);
        let this = this.flex().flex_col().gap(self.composer_bar_gap());
        match self.look() {
            Look::Lines if split => this.mx(px(14.)).mb(px(10.)).pt(inset),
            Look::Lines => this.mx(px(14.)).mb(px(10.)),
            Look::Cards => this.px_3().py(inset).block_mouse_except_scroll(),
        }
    }

    /// Between two bars, and a bar and the row under it.
    pub(in crate::ui) fn composer_bar_gap(&self) -> Pixels {
        match self.look() {
            Look::Lines => px(10.),
            Look::Cards => px(8.),
        }
    }

    /// A bar over the composer's row: Classic's own pill on the field's
    /// fill; a plain row of the card in Floating.
    pub(in crate::ui) fn composer_bar_pill<E: Styled + InteractiveElement>(
        &self,
        bar: E,
        cx: &App,
    ) -> E {
        match self.look() {
            Look::Lines => bar
                .rounded_full()
                .bg(cx.theme().sidebar)
                .block_mouse_except_scroll(),
            Look::Cards => bar,
        }
    }

    /// The composer's frame: Classic's line over it, or nothing of its own:
    /// it is a row of the composer's card (`stack_card`).
    /// `split`: the bare input row, whose attach, field and send
    /// carry their own fills (`composer_surface`), so the frame has none.
    pub(in crate::ui) fn composer_frame<E: Styled + InteractiveElement>(
        &self,
        this: E,
        split: bool,
        cx: &App,
    ) -> E {
        let inset = px(self.density().composer_inset_y);
        match self.look() {
            Look::Lines if split => this.pb(inset),
            // The one-bubble bar floats over the history too (split pills
            // block on their own).
            Look::Lines => this
                .px_3()
                .py(inset)
                .rounded(px(EXTRAS_BAR_RADIUS))
                .bg(cx.theme().sidebar)
                .block_mouse_except_scroll(),
            Look::Cards => this,
        }
    }

    /// Where the conversation's parts sit in this window's frame, from
    /// the pane's measured width and the pills' measured heights.
    pub(in crate::ui) fn conversation_frame(&self) -> frame::ConversationFrame {
        let metrics = self.chrome_metrics();
        match metrics.look {
            Look::Lines => frame::ConversationFrame::Stacked,
            Look::Cards => {
                let (top, composer) = self.slices.window.pill_heights();
                let placed = frame::floating_frame(frame::FrameInput {
                    pane: f32::from(self.history.measure.get().pane()),
                    gutter: metrics.gutter,
                    bar_gap: metrics.bar_gap,
                    chat_column: metrics.chat_column.unwrap_or(0.),
                    top: f32::from(top),
                    composer: f32::from(composer),
                });
                frame::ConversationFrame::Floating(frame::Pills {
                    gutter: px(metrics.gutter),
                    column: metrics.chat_column.map(px),
                    lanes_left: px(self.left_tabs_reserved()),
                    insets: placed.insets,
                })
            }
        }
    }

    /// How far the history's rows keep clear of the pills over them.
    pub(in crate::ui) fn history_insets(&self) -> frame::HistoryInsets {
        match self.look() {
            // The composer floats over the history's foot (`conversation_column`).
            Look::Lines => frame::HistoryInsets {
                bottom: self.slices.composer_height(),
                ..frame::HistoryInsets::ZERO
            },
            Look::Cards => self.conversation_frame().insets(),
        }
    }

    /// A chat's left tab column: Classic's plain column, or a card.
    pub(in crate::ui) fn tab_column_frame<E: Styled + FluentBuilder>(
        &self,
        this: E,
        cx: &App,
    ) -> E {
        let theme = cx.theme();
        match self.look() {
            Look::Lines => this.bg(theme.background),
            Look::Cards => {
                let chrome = self.chrome();
                let glass = self.card_glass(cx);
                frames::card(
                    frames::surface(this, &chrome, theme, glass.as_ref()),
                    &chrome,
                    theme,
                    glass.as_ref(),
                )
            }
        }
    }

    /// The glass the Floating cards draw while Glass effects is on and
    /// resolves to glass (the `Card` recipe), else `None`: the opaque
    /// card. Classic has no cards, so never any.
    pub(in crate::ui) fn card_glass(&self, cx: &App) -> Option<LensStyle> {
        match self.look() {
            Look::Lines => None,
            Look::Cards => super::glass::lens(super::glass::GlassRole::Card, cx),
        }
    }

    /// A list row's corners: Qiro draws the selected and hovered chat
    /// row as a pill with radius 18 (`dialogs_layout.cpp` `drawRoundedRect(inner, 18, 18)`).
    pub(in crate::ui) fn list_row_corners(&self, _cx: &App) -> Pixels {
        px(18.)
    }

    /// The glass a lit list row wears on a glass card (the `Highlight`
    /// recipe), else `None`: rows keep their fills.
    pub(in crate::ui) fn list_row_glass(&self, cx: &App) -> Option<LensStyle> {
        self.card_glass(cx)
            .and_then(|_| super::glass::lens(super::glass::GlassRole::Highlight, cx))
    }

    /// A chat row's resting fill: the list's own, or none on a glass card,
    /// where an opaque row would hide the glass.
    pub(in crate::ui) fn list_row_fill(&self, cx: &App) -> Hsla {
        match self.card_glass(cx) {
            Some(_) => transparent_black(),
            None => cx.theme().sidebar,
        }
    }

    /// A chat row's fill: [`Self::list_row_fill`], with the hover fill
    /// over it in Floating while the row's menu is open, so the menu shows
    /// which chat it is for (Web K marks the row under its menu).
    pub(in crate::ui) fn row_fill_under_menu(&self, chat: qiro::ids::ChatId, cx: &App) -> Hsla {
        let fill = self.list_row_fill(cx);
        let target = self
            .message_ui
            .menu
            .row()
            .is_some_and(|menu| menu.chat_id == chat);
        match (self.look(), target) {
            (Look::Cards, true) => over_fill(fill, crate::ui::pressable::hover_fill(cx.theme())),
            (Look::Cards, false) | (Look::Lines, _) => fill,
        }
    }

    /// Where the chat header's ⋮ menu opens from its button: towards the
    /// card's inside in Floating, so it stays in the header card.
    pub(in crate::ui) fn header_menu_anchor(&self) -> gpui_kit::Anchor {
        // Towards the chat in every look, so it never covers the info panel.
        gpui_kit::Anchor::TopRight
    }

    /// The icon a header ⋮ menu entry shows, in every look, like Qiro's
    /// top bar menu (user's call).
    pub(in crate::ui) fn header_menu_icon(
        &self,
        icon: gpui_kit::assets::IconName,
    ) -> Option<gpui_kit::assets::IconName> {
        Some(icon)
    }

    /// The tint Floating lays on the message its menu is open on (Web K
    /// marks it, so the menu shows whose it is); none in Classic.
    pub(in crate::ui) fn menu_target_tint(
        &self,
        chat: qiro::ids::ChatId,
        message: qiro::ids::MessageId,
        cx: &App,
    ) -> Option<Hsla> {
        let target = self
            .message_ui
            .menu
            .open()
            .is_some_and(|open| open.at.chat_id == chat && open.at.message_id == message);
        match (self.look(), target) {
            (Look::Cards, true) => Some(cx.theme().selection.opacity(MENU_TARGET_TINT)),
            (Look::Cards, false) | (Look::Lines, _) => None,
        }
    }

    /// What the window whose state is in place draws this frame, as its
    /// frame resolved it (`note_window_width`).
    pub(in crate::ui) fn chrome(&self) -> Chrome {
        self.slices.window.chrome.get()
    }

    fn chrome_readings(&self, cx: &App) -> Readings {
        let theme = cx.theme();
        let backdrop = match self.window_wallpaper(cx) {
            Some(_) => BackdropKind::Picture,
            None => BackdropKind::Plain {
                card_contrast: contrast_ratio(
                    luminance(theme.sidebar),
                    luminance(theme.background),
                ),
            },
        };
        Readings {
            contrast: if super::chat_theme::high_contrast() {
                Contrast::High
            } else {
                Contrast::Normal
            },
            power: if qiro::battery_saving::forcing() {
                Power::Saver
            } else {
                Power::Normal
            },
            backdrop,
        }
    }

    /// The wallpaper behind the window's chat: the open chat's own, else
    /// the account's.
    fn window_wallpaper(&self, cx: &App) -> Option<super::wallpaper::Wallpaper> {
        let chat = self.viewed_chat().map(|chat| chat.0);
        self.chat_look(chat, cx).wallpaper
    }

    /// A window's frame begins: store its width and resolve its chrome
    /// once for the frame. When the chrome changed (a resize across 600
    /// px, a wallpaper with another contrast), render the cached slices
    /// again, as their own bounds may not have changed.
    pub(in crate::ui) fn note_window_width(&self, window: &Window, cx: &mut Context<Self>) {
        self.slices.window.width.set(window.viewport_size().width);
        let look = self.look();
        let chrome = resolve(look, || self.chrome_readings(cx));
        menu_shape::note_drawn_window(window.window_handle().window_id(), look, cx);
        if self.slices.window.chrome.replace(chrome) != chrome {
            self.notify_slices(cx);
        }
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "chrome_tests.rs"]
mod tests;

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "cards_tests.rs"]
mod cards_tests;

/// `tint` laid over a row's `fill`. `Hsla::blend` keeps the fill's alpha,
/// so over a glass card's clear row it would draw nothing: there the tint
/// is the fill.
fn over_fill(fill: Hsla, tint: Hsla) -> Hsla {
    if fill.is_transparent() {
        tint
    } else {
        fill.blend(tint)
    }
}

/// Qiro's chat header and composer corners (`history_widget.cpp`,
/// `history_view_top_bar_widget.cpp`).
pub(in crate::ui) const EXTRAS_BAR_RADIUS: f32 = 22.;

/// Qiro's split composer (`history_widget.cpp` paint): attach and send
/// each on a 40 circle, the field a pill between them, 6 apart.
pub(in crate::ui) const EXTRAS_COMPOSER_SIDE: f32 = 40.;
pub(in crate::ui) const EXTRAS_COMPOSER_GAP: f32 = 6.;

/// A 40 circle round one of the split composer's buttons.
pub(in crate::ui) fn composer_surface(button: AnyElement, cx: &App) -> AnyElement {
    div()
        .flex_none()
        .size(px(EXTRAS_COMPOSER_SIDE))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(cx.theme().sidebar)
        // The surfaces float over the history: clicks stop here, the wheel still scrolls it.
        .block_mouse_except_scroll()
        .child(button)
        .into_any_element()
}

/// The split composer's field pill (radius min(22, h/2)); `tools` stand
/// inside it at the right end, by the field's last line.
pub(in crate::ui) fn composer_pill(
    field: AnyElement,
    tools: Vec<AnyElement>,
    cx: &App,
) -> AnyElement {
    div()
        .id("composer-pill")
        .test_support()
        .flex_1()
        .min_w_0()
        .flex()
        .items_end()
        // The kit field adds its own 16: the text starts 24 in.
        .pl(px(8.))
        .pr(px(if tools.is_empty() { 14. } else { 4. }))
        .rounded(px(EXTRAS_BAR_RADIUS))
        .bg(cx.theme().sidebar)
        .block_mouse_except_scroll()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .min_h(px(EXTRAS_COMPOSER_SIDE))
                .flex()
                .items_center()
                .child(field),
        )
        .children(
            tools
                .into_iter()
                .map(|tool| crate::ui::conversation::composer_slot(tool, EXTRAS_COMPOSER_SIDE)),
        )
        .into_any_element()
}

/// Classic's header with the bars under it, as Telegram Desktop's forks
/// draw them: the bars are a darker strip that comes out from under the
/// header, and both round off below (22).
fn top_block(header: Option<AnyElement>, bars: Vec<AnyElement>, cx: &App) -> AnyElement {
    use crate::ui::chat_theme::{chat_header_bg, header_bars_bg};
    let fill = chat_header_bg().unwrap_or_else(|| cx.theme().sidebar.into());
    let strip = if bars.is_empty() {
        fill
    } else {
        header_bars_bg(fill)
    };
    div()
        .relative()
        .flex_none()
        .flex()
        .flex_col()
        .bg(strip)
        .rounded_b(px(EXTRAS_BAR_RADIUS))
        .overflow_hidden()
        .children(header.map(|header| {
            div()
                .flex_none()
                .bg(fill)
                .rounded_b(px(EXTRAS_BAR_RADIUS))
                .child(header)
        }))
        .children(bars)
        .into_any_element()
}
