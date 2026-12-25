//! Revenue pages and affiliate programs in the info panel (tdesktop
//! `info/channel_statistics/earn/*`, `info/bot/earn/*` and
//! `info/bot/starref/*`), with their boxes. The data and the requests are
//! `qiro::earn`; withdrawals only open a Fragment page in the browser.
#![deny(clippy::indexing_slicing)]

use crate::ui::status_note::StatusNote;
mod boxes;
mod chart;
mod demo;
mod entries;
pub(in crate::ui) mod fixture;
mod icons;
mod join;
mod layer;
mod revenue;
mod setup;
pub(in crate::ui) mod starref_boxes;
#[cfg(test)]
#[cfg(feature = "demo-capture")]
mod tests;
mod withdraw;

pub(in crate::ui) use icons::*;
pub(crate) use layer::EarnLayer;
pub(in crate::ui) use layer::layer_top;

use super::app::QiroApp;
use super::chat_theme::text_muted;
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::earn::{EarnPanel, EarnPeer, EarnState};
use qiro::lang::{keys, tr};
use qiro::state::{InfoPanelTarget, Session};

/// tdesktop's "Learn more ›" link text.
pub(super) fn learn_more() -> &'static str {
    tr(keys::Q_MONEY_LEARN_MORE)
}

/// A section header (tdesktop `AddHeader` / `AddSubsectionTitle`).
pub(super) fn header(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .pt_1()
        .text_sm()
        .font_semibold()
        .text_color(cx.theme().foreground)
        .child(text.into())
}

/// Gray text under a block (tdesktop `DividerLabel`).
pub(super) fn about(text: impl Into<SharedString>) -> Div {
    div().text_xs().text_color(text_muted()).child(text.into())
}

/// Gray wrapped text with a link inside it ("…agree to the {terms}
/// of…", "… Learn more ›").
pub(super) fn about_link(
    id: &'static str,
    before: &str,
    link: &str,
    after: &str,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let mut text = String::from(before);
    if !text.is_empty() {
        text.push(' ');
    }
    let start = text.len();
    text.push_str(link);
    let range = start..text.len();
    if !after.is_empty() {
        text.push(' ');
        text.push_str(after);
    }
    let style = HighlightStyle {
        color: Some(cx.theme().primary),
        ..Default::default()
    };
    div().text_xs().text_color(text_muted()).child(
        InteractiveText::new(
            id,
            StyledText::new(text).with_highlights(vec![(range.clone(), style)]),
        )
        .on_click(vec![range], move |_, window, cx| on_click(window, cx)),
    )
}

/// The page's side padding inside the layer (mokaGram: cards 14 from
/// the window's edge).
const PAGE_INSET: f32 = 14.;
/// mokaGram: the space between two cards.
pub(in crate::ui) const CARD_GAP: f32 = 8.;
/// mokaGram: a card's corner and its inner padding.
const CARD_RADIUS: f32 = 22.;
const CARD_PADDING: f32 = 14.;

/// One block of a page (mokaGram): a filled card on the layer. The
/// statistics page uses it too.
pub(in crate::ui) fn card(cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p(px(CARD_PADDING))
        .rounded(px(CARD_RADIUS))
        .bg(cx.theme().tokens.group_box)
}

/// Gray text under a card, on the layer (mokaGram's footnote).
pub(super) fn footnote(text: impl Into<SharedString>) -> Div {
    about(text).px(px(CARD_PADDING)).mt(px(-2.))
}

/// A title and its about line with an icon on the left (tdesktop's
/// info rows on the affiliate pages and the learn box).
pub(super) fn info_point(
    icon: gpui_kit::assets::IconName,
    title: &'static str,
    text: &'static str,
    cx: &App,
) -> Div {
    div()
        .flex()
        .gap_3()
        .child(crate::ui::pressable::row_icon(icon).text_color(cx.theme().primary))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .min_w_0()
                .child(div().text_sm().font_semibold().child(title))
                .child(about(text)),
        )
}

/// The name of a peer for rows and boxes.
pub(super) fn peer_name(session: &Session, peer: EarnPeer) -> String {
    session.sender_label(peer.sender())
}

/// The photo path of a peer, when downloaded.
pub(super) fn peer_photo(session: &Session, peer: EarnPeer) -> Option<&str> {
    match peer {
        EarnPeer::User(id) => session
            .user_photo_path(id)
            .or_else(|| session.chat_photo_path(qiro::ids::ChatId(id))),
        EarnPeer::Chat(id) => session.chat_photo_path(qiro::ids::ChatId(id)),
    }
}

impl QiroApp {
    /// A peer's round photo (or initials).
    pub(super) fn earn_avatar(&self, session: &Session, peer: EarnPeer, size: f32) -> AnyElement {
        let roots = self.media_display_roots();
        let photo = peer_photo(session, peer)
            .and_then(|path| qiro::local_path::sandboxed_display_path(path, &roots));
        crate::ui::chat_row::chat_avatar(&peer_name(session, peer), photo.as_deref(), size)
            .into_any_element()
    }

    /// tdesktop `CreatePeerBubble`: a pill with the photo and the name.
    pub(super) fn earn_peer_bubble(&self, session: &Session, peer: EarnPeer, cx: &App) -> Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .pl_0p5()
            .pr_3()
            .py_0p5()
            .rounded_full()
            .bg(cx.theme().secondary)
            .child(self.earn_avatar(session, peer, 24.))
            .child(
                div()
                    .text_sm()
                    .font_semibold()
                    .truncate()
                    .child(peer_name(session, peer)),
            )
    }

    /// Run a driver call on the live path; a failure toasts `failure`
    /// and the demo says it needs a live session.
    pub(super) fn earn_call(
        &mut self,
        failure: &str,
        cx: &mut Context<Self>,
        call: impl FnOnce(
            &mut qiro::connect::ConnectDriver<qiro::connect::LiveSender>,
        ) -> Result<(), qiro::connect::ConnectSendError>,
    ) {
        match self.live.as_mut() {
            Some(live) => {
                if call(&mut live.driver).is_err() {
                    self.set_note(StatusNote::error(failure));
                }
            }
            None => {
                self.set_note(StatusNote::info(tr(keys::Q_MONEY_DEMO_MODE_THIS_NEEDS_A)));
            }
        }
        cx.notify();
    }

    /// The session the earn screens read and write: live or the demo's.
    pub(super) fn earn_session_mut(&mut self) -> Option<&mut Session> {
        match self.live.as_mut() {
            Some(live) => Some(&mut live.driver.session),
            None => self.demo_session.as_deref_mut(),
        }
    }

    pub(super) fn earn_mut(&mut self) -> Option<&mut EarnState> {
        self.earn_session_mut().map(|s| &mut s.payments.earn)
    }

    pub(super) fn earn_state(&self) -> Option<&EarnState> {
        self.session().map(|s| &s.payments.earn)
    }

    /// Open an earn page fresh (tdesktop `showSection`) in the layer: a
    /// page opened from another earn page stacks for the back arrow, and
    /// the info panel the layer covers comes back when it closes.
    pub(in crate::ui) fn open_earn(
        &mut self,
        panel: EarnPanel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The earn pages are the main window's info column: from a chat
        // window (Monetization) they open there.
        if self.hand_to_main_window(cx, move |app, window, cx| {
            app.open_earn(panel, window, cx);
        }) {
            return;
        }
        self.enter_earn_layer(panel);
        if self.live.is_some()
            && let Some(earn) = self.earn_mut()
        {
            // A fresh open loads again; going back keeps what was shown.
            match panel {
                EarnPanel::Revenue { .. } => earn.page = None,
                EarnPanel::Setup { .. } => earn.setup = None,
                EarnPanel::Join { .. } => earn.join = None,
            }
        }
        if let EarnPanel::Setup { .. } = panel {
            self.earn.sliders = None;
        }
        if let EarnPanel::Revenue { .. } = panel {
            // A reopened page shows the withdrawable maximum again, not
            // what was typed before.
            self.earn.prefilled = None;
        }
        self.open_info_panel_target(InfoPanelTarget::Earn(panel), window, cx);
    }

    /// The back arrow of an earn page.
    pub(super) fn earn_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.earn.layer.back_pop() {
            Some(target) => self.open_info_panel_target(target, window, cx),
            None => self.close_earn_layer(cx),
        }
    }

    /// What a page draws while its data is missing: `waiting` while the
    /// load runs, or the error with a Retry when the client refused to
    /// send it.
    pub(super) fn earn_unloaded(
        &self,
        panel: EarnPanel,
        waiting: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !self.earn.layer.refused(panel) {
            return waiting;
        }
        div()
            .id("earn-refused")
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .py_6()
            .child(
                div()
                    .text_sm()
                    .font_semibold()
                    .child(tr(keys::Q_MONEY_COULDNT_LOAD_THE_PAGE)),
            )
            .child(
                Button::new("earn-refused-retry")
                    .label(tr(keys::BOT_DOWNLOAD_RETRY))
                    .secondary()
                    .small()
                    .rounded_full()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.earn.layer.retry();
                        this.load_earn_panel(panel, super::chat_theme::is_dark_palette());
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    /// Load an earn page on the live path; the info panel's open calls it.
    pub(in crate::ui) fn load_earn_panel(&mut self, panel: EarnPanel, is_dark: bool) {
        let Some(live) = self.live.as_mut() else {
            return;
        };
        let earn = &live.driver.session.payments.earn;
        let kept = match panel {
            EarnPanel::Revenue { peer, screen } => earn
                .page
                .as_ref()
                .is_some_and(|p| p.peer == peer && p.screen == screen),
            EarnPanel::Setup { bot_user_id } => earn
                .setup
                .as_ref()
                .is_some_and(|s| s.bot_user_id == bot_user_id),
            EarnPanel::Join { peer } => earn.join.as_ref().is_some_and(|j| j.peer == peer),
        };
        if kept {
            return;
        }
        if let EarnPanel::Revenue {
            peer: EarnPeer::Chat(chat_id),
            ..
        } = panel
        {
            // The boost level behind "Switch Off Ads".
            let chat_id = qiro::ids::ChatId(chat_id);
            let _ = live.driver.fetch_chat_boost_status(chat_id);
            let _ = live.driver.fetch_chat_boost_features(chat_id);
        }
        if live.driver.open_earn_panel(panel, is_dark).is_err() {
            // The page draws the error with a Retry, not a spinner.
            self.earn.layer.refuse(panel);
            self.set_note(StatusNote::error(tr(keys::Q_MONEY_COULDNT_LOAD_THE_PAGE)));
        }
    }

    /// Poll-loop half: toasts, the browser and the setup page's close.
    pub(in crate::ui) fn drain_earn(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(earn) = self
            .live
            .as_mut()
            .map(|l| &mut l.driver.session.payments.earn)
        else {
            return false;
        };
        let notes = std::mem::take(&mut earn.notes);
        let url = earn.open_url.take();
        let closed = earn.effects.contains(&qiro::earn::EarnEffect::SetupDone);
        earn.effects.clear();
        let progressed = !notes.is_empty() || url.is_some() || closed;
        // Every note toasts, one after another through the toast queue.
        for note in notes {
            self.set_note(StatusNote::info(note));
        }
        // The revenue and affiliate pages are the main window's
        // (`earn_frame_upkeep`): a Telegram link from them opens there.
        if let Some(url) = url {
            self.as_asked_by(None, |this| this.open_link(&url, cx));
        }
        if closed
            && matches!(
                self.session().and_then(|s| s.users_state.open_info_panel),
                Some(InfoPanelTarget::Earn(EarnPanel::Setup { .. }))
            )
        {
            // tdesktop `showBackFromStack` after saving or ending.
            match self.earn.layer.back_pop() {
                Some(target) => {
                    if let Some(live) = self.live.as_mut() {
                        live.driver.set_info_panel(Some(target));
                    }
                }
                None => self.drop_earn_layer(cx),
            }
        }
        if progressed {
            cx.notify();
        }
        progressed
    }

    /// Per-frame half: things that need the window (the amount field).
    pub(in crate::ui) fn earn_frame_upkeep(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.prefill_withdraw_amount(window, cx);
        if matches!(
            self.session().and_then(|s| s.users_state.open_info_panel),
            Some(InfoPanelTarget::Earn(EarnPanel::Setup { .. }))
        ) {
            self.ensure_setup_sliders(window, cx);
        }
        self.join_upkeep();
        self.earn_balances_upkeep();
    }

    /// The content of an earn page under the layer's top bar: the page,
    /// which scrolls itself so the end of a program list can load the
    /// next page, and the setup page's pinned bottom (tdesktop
    /// `setupBottom` with `setScrollBottomSkip`).
    pub(super) fn earn_panel(&self, panel: EarnPanel, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let body = match panel {
            EarnPanel::Revenue { peer, screen } => self.revenue_page(peer, screen, cx),
            EarnPanel::Setup { bot_user_id } => self.setup_page(bot_user_id, cx),
            EarnPanel::Join { peer } => self.join_page(peer, cx),
        };
        let column = div()
            .id("earn-panel")
            .debug_selector(|| "earn-panel".into())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.earn.scroll)
            .flex()
            .flex_col()
            .gap_3()
            .px(px(PAGE_INSET))
            .pb(px(PAGE_INSET))
            .child(body);
        let mut parts = vec![column.into_any_element()];
        if let EarnPanel::Setup { bot_user_id } = panel {
            parts.extend(self.setup_footer(bot_user_id, cx));
        }
        parts
    }
}
