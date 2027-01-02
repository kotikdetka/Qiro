//! Profile layer opened by clicking a sender's avatar in a group.
//!
//! Telegram Desktop's userpic click is `Element::fromLink` ->
//! `showPeerInfo(from)` -> `Info::Memento`, whose `createLayer` yields an
//! `Info::LayerWidget` (a dimmed modal layer over the window) whenever the
//! window is wide enough for it, and a main-column section otherwise.
//! Qiro's windows are always layer-wide, so the same profile content the
//! right-hand info panel shows (`info_panel_parts`) is presented as a
//! centered modal here: Escape or a click outside closes it.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::bidi_line::name_line;
use super::motion::{Glide, ease_out_circ};
use super::profile_panels::action_row::ProfilePeer;
use super::profile_panels::list_pages::{is_list_page, list_page_body};
use crate::ui::dismiss_layer::DismissLayer;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::state::InfoPanelTarget;
use qiro::telegram::envelope::MessageSender;
use std::time::{Duration, Instant};

/// Qiro `infoDesiredWidth`; at least `infoMinimalLayerMargin` (48)
/// stays free on each side of a narrow window.
pub(super) const MODAL_WIDTH: f32 = 392.;
const MODAL_MARGIN: f32 = 48.;
const OPEN_FADE: Duration = Duration::from_millis(160);
const CLOSE_FADE: Duration = Duration::from_millis(110);
/// How far the card rises while fading in.
const RISE: f32 = 14.;
/// Scroll distance over which the corner buttons get their plate.
const PLATE_SCROLL: f32 = 40.;
/// Where the scroll has taken the name out of sight, and how far on the
/// header that keeps it is whole.
const HEADER_FROM: f32 = 150.;
const HEADER_RAMP: f32 = 40.;
const HEADER_HEIGHT: f32 = 60.;

/// Where the modal's fade stands; the glide (0 = hidden, 1 = shown) is
/// part of the stage.
enum ModalFade {
    /// Shown (or fading in).
    Open(Glide),
    /// Fading out; the panel closes when the fade ends. The timer is held
    /// here: the modal replaced (reopened) or dismissed drops it, so an old
    /// timer never ends a newer fade.
    Closing { glide: Glide, _timer: Task<()> },
}

impl ModalFade {
    fn glide(&self) -> &Glide {
        match self {
            Self::Open(glide) | Self::Closing { glide, .. } => glide,
        }
    }

    fn is_closing(&self) -> bool {
        matches!(self, Self::Closing { .. })
    }
}

/// The open profile modal: which panel it shows and its fade.
pub(super) struct ProfileModal {
    pub(super) target: InfoPanelTarget,
    /// What the info column showed before the modal took it over: the
    /// modal's close puts it back.
    pub(super) previous: Option<InfoPanelTarget>,
    /// The profiles the modal came through (a group, then its member), the
    /// latest last: Back and Escape return to them.
    back: Vec<InfoPanelTarget>,
    /// A media counter opened the shared-media gallery in the box (Qiro
    /// swaps the box's content and shows a back arrow).
    media: bool,
    /// The gallery's tab row, and the tab it was last scrolled to, so the
    /// active tab is shown whole (`shared_media_modal_tabs`).
    fade: ModalFade,
}

impl QiroApp {
    /// Avatar click: open the sender's profile as a modal; senders with
    /// no profile (unknown chat) do nothing, like tdesktop.
    pub(super) fn open_avatar_profile(
        &mut self,
        sender: MessageSender,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Only the main window draws the modal (chat windows show no info
        // panel): a click in a chat window opens it there, brought forward,
        // and its search field is built with the main window.
        if self.hand_to_main_window(cx, move |app, window, cx| {
            app.open_avatar_profile(sender, window, cx);
        }) {
            return;
        }
        let Some(target) = self
            .session()
            .and_then(|session| session.avatar_profile_target(sender))
        else {
            return;
        };
        self.open_profile_modal_target(target, window, cx);
    }

    /// Show `target` as the centered profile card (the header's name click);
    /// the right column stays for the header's panel toggle.
    pub(super) fn open_profile_modal_target(
        &mut self,
        target: InfoPanelTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.hand_to_main_window(cx, move |app, window, cx| {
            app.open_profile_modal_target(target, window, cx);
        }) {
            return;
        }
        // Your More menu offers Drafts when there are some: read them now.
        if matches!(target, InfoPanelTarget::User(id)
            if self.session().and_then(|session| session.my_user_id) == Some(id))
        {
            self.has_story_drafts(None);
        }
        let now = Instant::now();
        let mut glide = Glide::settled(0., now, ease_out_circ);
        glide.go(1., OPEN_FADE, self.frame.window_active.get(), now);
        // A modal opened from inside another keeps the column it found.
        if self.profile_modal_active() {
            self.open_info_panel_target(target, window, cx);
            return;
        }
        let previous = match self.dialogs.profile_modal.take() {
            Some(modal) => modal.previous,
            None => self
                .session()
                .and_then(|session| session.users_state.open_info_panel),
        };
        self.dialogs.profile_modal = Some(ProfileModal {
            target,
            previous,
            back: Vec::new(),
            media: false,
            fade: ModalFade::Open(glide),
        });
        self.open_info_panel_target(target, window, cx);
    }

    /// Whether the modal is the presenter of the open info panel.
    pub(super) fn profile_modal_active(&self) -> bool {
        self.dialogs.profile_modal.as_ref().is_some_and(|modal| {
            self.session()
                .is_some_and(|session| session.users_state.open_info_panel == Some(modal.target))
        })
    }

    /// A media counter in the box opened the gallery: the box shows it.
    pub(super) fn profile_modal_show_media(&mut self) {
        if self.profile_modal_active()
            && let Some(modal) = self.dialogs.profile_modal.as_mut()
        {
            modal.media = true;
        }
    }

    /// The box shows the shared-media gallery (or a Playlist page) in place
    /// of the profile.
    pub(super) fn profile_modal_shows_media(&self) -> bool {
        self.profile_modal_active()
            && self
                .dialogs
                .profile_modal
                .as_ref()
                .is_some_and(|modal| modal.media)
            && self.session().is_some_and(|session| {
                let media = &session.media.shared_media;
                media.open() || media.playlist_user().is_some()
            })
    }

    /// The gallery's back arrow (and Esc): the box shows the profile again.
    pub(super) fn profile_modal_media_back(&mut self, cx: &mut Context<Self>) {
        if self
            .session()
            .is_some_and(|session| session.media.shared_media.playlist_user().is_some())
        {
            self.close_playlist_ui(cx);
            return;
        }
        if let Some(modal) = self.dialogs.profile_modal.as_mut() {
            modal.media = false;
        }
        self.close_shared_media_ui(cx);
    }

    /// Fade the modal out, then close its panel (snaps when the window is
    /// in the background).
    pub(super) fn close_profile_modal(&mut self, cx: &mut Context<Self>) {
        let animate = self.frame.window_active.get();
        let Some(modal) = self.dialogs.profile_modal.as_mut() else {
            return;
        };
        if modal.fade.is_closing() {
            return;
        }
        let now = Instant::now();
        let ModalFade::Open(mut glide) = std::mem::replace(
            &mut modal.fade,
            ModalFade::Open(Glide::settled(0., now, ease_out_circ)),
        ) else {
            return;
        };
        glide.go(0., CLOSE_FADE, animate, now);
        if !animate || !glide.animating(now) {
            if let Some(modal) = self.dialogs.profile_modal.take() {
                self.restore_info_panel(modal, cx);
            }
            return;
        }
        let timer = self.spawn_scoped(cx, async move |this, cx| {
            cx.background_executor().timer(CLOSE_FADE).await;
            this.update(cx, |this, cx| {
                if let Some(modal) = this
                    .dialogs
                    .profile_modal
                    .take_if(|modal| modal.fade.is_closing())
                {
                    this.restore_info_panel(modal, cx);
                }
            })
            .ok();
        });
        if let Some(modal) = self.dialogs.profile_modal.as_mut() {
            modal.fade = ModalFade::Closing {
                glide,
                _timer: timer,
            };
        }
        cx.notify();
    }

    /// The modal's close: the info column goes back to what it showed
    /// before (closed, or the chat's own info), not closed whatever it was;
    /// a gallery the box showed closes with it.
    fn restore_info_panel(&mut self, modal: ProfileModal, cx: &mut Context<Self>) {
        if modal.media {
            self.close_shared_media_ui(cx);
        }
        let Some(previous) = modal.previous else {
            self.close_info_panel(cx);
            return;
        };
        if !self.defer_in_main_window(cx, move |this, window, cx| {
            // The column shows its page again, with the same way back.
            let back = std::mem::take(&mut this.dialogs.info_back);
            this.open_info_panel_target(previous, window, cx);
            this.dialogs.info_back = back;
        }) {
            self.close_info_panel(cx);
        }
    }

    /// Run `f` with the main window, after this update; `false` when there
    /// is no main window.
    pub(super) fn defer_in_main_window(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> bool {
        let Some(main) = self.main_window.handle else {
            return false;
        };
        let screen = self.screen_epoch();
        let app = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = main.update(cx, |_, window, cx| {
                let _ = app.update(cx, |this, cx| {
                    this.in_screen_scope(screen, cx, |this, cx| {
                        this.in_window_scope(None, cx, |this, cx| f(this, window, cx));
                    });
                });
            });
        });
        true
    }

    /// The main window's chat changed under the modal: the modal belonged
    /// to the old chat's member and goes, and the info column is what it
    /// was before the modal, so the chat open's "the column follows the
    /// chat" sees a column only when the user had one open.
    pub(super) fn profile_modal_leaves_chat(&mut self, cx: &mut Context<Self>) {
        if self.windows.scope.is_some() {
            return;
        }
        self.dismiss_profile_modal();
        cx.notify();
    }

    /// A button inside the modal navigated elsewhere (Message, a group in
    /// common, Mute's Sound..., Share): the modal goes and the info column
    /// is what it was before the modal, at once, so what the button opens
    /// next (a chat whose column follows the old one) finds the user's
    /// column, not the member's profile. Also on a switch: the column is
    /// the session's and comes back with the account.
    pub(super) fn dismiss_profile_modal(&mut self) {
        let Some(modal) = self.dialogs.profile_modal.take() else {
            return;
        };
        if let Some(live) = self.live.as_mut() {
            live.driver.set_info_panel(modal.previous);
        } else if let Some(session) = self.demo_session.as_mut() {
            session.users_state.open_info_panel = modal.previous;
        }
        if modal.previous.is_none() {
            self.common_groups.close();
        }
        if modal.media {
            self.close_modal_gallery();
        }
    }

    /// Another info target opens while the modal is up. A profile (a member
    /// row inside a group's modal) is the modal's next page, with a way
    /// back. Anything else (Statistics) takes the column, and the modal goes
    /// instead of coming back later with a stale column to give back.
    pub(super) fn profile_modal_replaced_by(&mut self, target: InfoPanelTarget) {
        let shown = self.profile_modal_active();
        let Some(modal) = self
            .dialogs
            .profile_modal
            .as_mut()
            .filter(|modal| modal.target != target)
        else {
            return;
        };
        let profile = matches!(
            target,
            InfoPanelTarget::User(_)
                | InfoPanelTarget::Supergroup(_)
                | InfoPanelTarget::BasicGroup(_)
                | InfoPanelTarget::Community(_)
        ) || is_list_page(target);
        if !shown || !profile || modal.fade.is_closing() {
            self.dialogs.profile_modal = None;
            return;
        }
        match modal.back.iter().position(|place| *place == target) {
            Some(at) => modal.back.truncate(at),
            None => modal.back.push(modal.target),
        }
        modal.target = target;
        if std::mem::take(&mut modal.media) {
            self.close_modal_gallery();
        }
    }

    /// Back and Escape in the modal: the profile it came from, else out.
    pub(super) fn profile_modal_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let to = self
            .dialogs
            .profile_modal
            .as_ref()
            .and_then(|modal| modal.back.last().copied());
        match to {
            Some(to) => self.open_info_panel_target(to, window, cx),
            None => self.close_profile_modal(cx),
        }
    }

    fn close_modal_gallery(&mut self) {
        if let Some(live) = self.live.as_mut() {
            live.driver.close_shared_media();
        } else if let Some(session) = self.demo_session.as_mut() {
            session.media.shared_media.close();
        }
    }

    /// A page of the box: Qiro `infoLayerTopBar` (56 high, 16 at the
    /// sides, clear of the X) with the way back, then the list.
    fn profile_modal_page(
        &self,
        title: &'static str,
        body: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_1()
                    .h(px(56.))
                    .pl(px(16.))
                    .pr(px(54.))
                    .child(
                        Button::new("profile-modal-back")
                            .icon(gpui_kit::assets::IconName::ArrowLeft)
                            .ghost()
                            .accessibility_label(qiro::lang::tr(qiro::lang::keys::Q_CHAT_BACK))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.profile_modal_back(window, cx);
                            })),
                    )
                    .child(div().flex_1().font_semibold().truncate().child(title))
                    .children(self.bot_previews_menu(cx)),
            )
            .child(body)
            .into_any_element()
    }

    /// The modal layer, above the window content.
    pub(super) fn profile_modal_overlay(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.profile_modal_active() {
            return None;
        }
        self.profile_modal_overlay_body(window, cx)
    }

    /// `profile_modal_overlay` past its cheap check. A debug build reserves this
    /// builder's whole frame on entry, so frames that show nothing skip
    /// it (docs/decisions/main-thread-stack.md).
    /// The outer function repeats this body's first check; keep the two in step.
    #[inline(never)]
    fn profile_modal_overlay_body(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.profile_modal_active() {
            return None;
        }
        let modal = self.dialogs.profile_modal.as_ref()?;
        let now = Instant::now();
        let shown = modal.fade.glide().value(now).clamp(0., 1.);
        if modal.fade.glide().animating(now) {
            self.request_animation_tick(60, cx);
        }
        let (top, max_height) = super::settings_window::window_place(window, cx);
        let media = self.profile_modal_shows_media();
        // A list of the profile (similar channels, groups in common): a
        // page with a header of its own, like the gallery.
        let page = (!media && is_list_page(modal.target)).then_some(modal.target);
        let mut info_title = "";
        let body = if media {
            self.shared_media_view(true, cx)?
        } else if let Some(page) = page {
            let (title, content) = self.info_panel_parts(cx)?;
            self.profile_modal_page(title, list_page_body(page, content), cx)
        } else {
            let (title, content) = self.info_panel_parts(cx)?;
            info_title = title;
            self.profile_scroll_body("profile-modal-body", content, cx)
                .into_any_element()
        };
        // Bare over the cover; scrolled content under the corner buttons
        // brings their plate in with the scroll.
        let framed = media || page.is_some();
        let offset = if framed {
            0.
        } else {
            -f32::from(self.inline_members.scroll.offset().y)
        };
        let scrolled = (offset / PLATE_SCROLL).clamp(0., 1.);
        let header = ((offset - HEADER_FROM) / HEADER_RAMP).clamp(0., 1.);
        // White over a colored cover, until the plate comes in.
        let peer = session_info_peer(self);
        let ink = if !framed && scrolled < 0.5 && peer.is_some_and(|peer| self.cover_tinted(peer)) {
            gpui_kit::white()
        } else {
            cx.theme().foreground
        };
        let plate = cx
            .theme()
            .secondary
            .opacity(if framed { 1. } else { scrolled });
        let card = div()
            .id("profile-modal-card")
            .relative()
            .top(px((1. - shown) * RISE))
            // Under the archive's page, which covers it whole, nothing of it
            // shows along the rounded edge.
            .opacity(if self.stories.page.is_some() {
                0.
            } else {
                shown
            })
            .w(px(MODAL_WIDTH.min(
                f32::from(window.viewport_size().width) - 2. * MODAL_MARGIN,
            )))
            .max_h(max_height)
            // A page fills the box: its list scrolls inside it.
            .when(framed, |card| card.h(max_height))
            .flex()
            .flex_col()
            // Qiro: the box is radius 28 on the window colour, no title
            // row; a click outside, Esc or the X closes it.
            .rounded(px(28.))
            .bg(cx.theme().background)
            .shadow_lg()
            // The rounded corners cut what scrolls under them.
            .clip_rounded()
            .child(body)
            .when(header > 0., |card| {
                card.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .w_full()
                        .h(px(HEADER_HEIGHT))
                        .px(px(60.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(cx.theme().background)
                        .opacity(header)
                        .when(header > 0.5, |bar| bar.block_mouse_except_scroll())
                        .child(
                            div().min_w_0().truncate().font_semibold().child(name_line(
                                match modal.target {
                                    InfoPanelTarget::Community(id) => Some(self.community_name(id)),
                                    _ => peer.and_then(|peer| peer_name(self, peer)),
                                }
                                .unwrap_or_else(|| info_title.to_string()),
                            )),
                        ),
                )
            })
            .when(!framed && !modal.back.is_empty(), |card| {
                card.child(
                    div().absolute().top(px(12.)).left(px(12.)).child(
                        Button::new("profile-modal-back")
                            .icon(Icon::new(gpui_kit::assets::IconName::ArrowLeft).text_color(ink))
                            .ghost()
                            .rounded_full()
                            .bg(plate)
                            .accessibility_label(qiro::lang::tr(qiro::lang::keys::Q_CHAT_BACK))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.profile_modal_back(window, cx);
                            })),
                    ),
                )
            })
            // mokaGram's X in the top-right corner of the box.
            .child(
                div()
                    .absolute()
                    .top(px(if framed { 10. } else { 12. }))
                    .right(px(12.))
                    .child(
                        Button::new("profile-modal-close")
                            .icon(Icon::new(gpui_kit::assets::IconName::Close).text_color(ink))
                            .ghost()
                            .size(px(36.))
                            .rounded_full()
                            .bg(plate)
                            .accessibility_label(qiro::lang::tr(qiro::lang::keys::CLOSE))
                            .on_click(cx.listener(|this, _, _, cx| this.close_profile_modal(cx))),
                    ),
            );
        Some(
            DismissLayer::new(
                "profile-modal",
                cx.listener(|this, _, _, cx| this.close_layers(cx)),
            )
            .layer(|layer| {
                layer
                    .flex()
                    .items_start()
                    .justify_center()
                    .pt(top)
                    .bg(gpui_kit::black().opacity(0.45 * shown))
            })
            .content(card)
            .into_any_element(),
        )
    }
}

/// The name on `peer`'s profile.
fn peer_name(app: &QiroApp, peer: ProfilePeer) -> Option<String> {
    let session = app.session()?;
    match peer {
        ProfilePeer::User(id) => session.user(id).map(|user| user.display_name()),
        ProfilePeer::Chat(id) => session.chats.get(&id.0).map(|chat| chat.title.clone()),
    }
}

/// Whose profile the info panel holds.
fn session_info_peer(app: &QiroApp) -> Option<ProfilePeer> {
    let session = app.session()?;
    match session.users_state.open_info_panel? {
        InfoPanelTarget::User(id) => Some(ProfilePeer::User(id)),
        _ => session.info_panel_chat().map(ProfilePeer::Chat),
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "profile_modal_tests.rs"]
mod profile_modal_tests;
