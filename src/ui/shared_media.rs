//! shared-media panel.
#![deny(clippy::indexing_slicing)]

use super::app::{PaneMode, QiroApp};
use crate::ui::empty_state::EmptyState;
use crate::ui::status_note::StatusNote;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr, tr_with};
use qiro::state::{SharedMediaTab, SharedMediaTabStatus};
use qiro::telegram::envelope::ChatKind;

/// The profile box's side inset (Qiro profile sections, 14).
pub(super) const MODAL_BODY_INSET: f32 = 14.;

impl QiroApp {
    /// Phase B2: the "Encryption key" section of a secret chat partner's
    /// Slice media-shared-gallery: per-chat shared-media gallery panel
    /// beside the conversation (TGX profile → Media / Files / Music / Links /
    /// Voice / GIFs). Each tab fetches one `searchChatMessages` page with its
    /// `searchMessagesFilter*` filter; tabs cache their first page. Loading,
    /// empty, and failed are three distinct per-tab states — the empty state
    /// never shows while a fetch is in flight.
    /// The gallery (or a user's playlist) is in the right column.
    pub(super) fn shared_media_panel_open(&self) -> bool {
        !self.profile_modal_shows_media()
            && self.session().is_some_and(|session| {
                let media = &session.media.shared_media;
                media.open()
                    && media.chat_id().is_some()
                    && media.tab_at(media.active_tab).is_some()
            })
    }

    /// A user's playlist opened outside the profile box (from the player
    /// bar): Qiro's floating card under the top bar, centred on the
    /// window. A press outside closes it.
    pub(super) fn playlist_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.profile_modal_shows_media() {
            return None;
        }
        let user_id = self.session()?.media.shared_media.playlist_user()?;
        let theme = cx.theme();
        Some(
            // click-through-ok: it occludes, and the card stops its own presses.
            div()
                .id("playlist-overlay")
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .justify_center()
                .items_start()
                .pt(px(76.))
                .pb(px(24.))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| this.close_playlist_ui(cx)),
                )
                .child(
                    div()
                        .id("playlist-card")
                        .w(px(392.))
                        .max_h_full()
                        .flex()
                        .flex_col()
                        .bg(theme.popover)
                        // Qiro `BoxParts::CardRadius` (22).
                        .rounded(px(22.))
                        .overflow_hidden()
                        .clip_rounded()
                        .shadow(crate::ui::chrome::frames::card_shadow(theme))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(self.playlist_panel(user_id, cx)),
                )
                .into_any_element(),
        )
    }

    pub(super) fn shared_media_panel(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let shared = &self.session()?.media.shared_media;
        if !shared.open() {
            return None;
        }
        self.shared_media_panel_body(cx)
    }

    #[inline(never)]
    fn shared_media_panel_body(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        // The profile box shows it instead (`profile_modal_overlay`).
        if self.profile_modal_shows_media() {
            return None;
        }
        self.shared_media_view(false, cx)
    }

    /// `shared_media_panel` past its cheap check. A debug build reserves this
    /// builder's whole frame on entry, so frames that show nothing skip
    /// it (docs/decisions/main-thread-stack.md).
    /// `in_modal`: drawn in the profile box, with a back arrow in place of
    /// the column's frame and close button.
    pub(super) fn shared_media_view(
        &self,
        in_modal: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let session = self.session()?;
        // Outside the profile box the playlist floats (`playlist_overlay`).
        if let Some(user_id) = session.media.shared_media.playlist_user()
            && in_modal
        {
            return Some(self.playlist_panel(user_id, cx));
        }
        if !session.media.shared_media.open() {
            return None;
        }
        let chat_id = session.media.shared_media.chat_id()?;
        let chat = session.chats.get(&chat_id.0);
        let is_channel = chat.is_some_and(|c| {
            matches!(
                c.kind,
                ChatKind::Supergroup {
                    is_channel: true,
                    ..
                }
            )
        });
        let active_tab = session.media.shared_media.active_tab;
        let tab = session.media.shared_media.tab_at(active_tab)?;
        let status = tab.status.clone();
        let searching = !tab.query.is_empty();
        // `error` stays an owned clone: the panel tree is boxed into
        // `AnyElement` (requires 'static), so borrowed `&str` children don't
        // compile here — same for the row labels below.
        let error = tab.error().to_string();

        // Its width is the shell's (`shell_layout`).
        let mut panel = div()
            .id("shared-media-panel")
            .flex_1()
            .min_w_0()
            .h_full()
            .when(!in_modal, |this| {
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
                    .gap_1()
                    // Qiro `infoLayerTopBar`: 56 high, 16 at the sides.
                    // The box's own X (36, 12 from the edge) stays clear.
                    .when(in_modal, |this| {
                        this.h(px(56.)).pl(px(16.)).pr(px(54.)).flex_shrink_0()
                    })
                    .when(!in_modal, |this| this.px_3().py_2())
                    .when(in_modal, |this| {
                        this.child(
                            Button::new("shared-media-back")
                                .icon(IconName::ArrowLeft)
                                .ghost()
                                .accessibility_label(tr(keys::Q_OPS_CLOSE_SHARED_MEDIA))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.profile_modal_media_back(cx);
                                })),
                        )
                    })
                    .when(!in_modal, |this| {
                        crate::ui::chrome::frames::panel_header_rule(
                            this,
                            &self.chrome(),
                            cx.theme(),
                        )
                    })
                    .child(
                        div()
                            .font_semibold()
                            .truncate()
                            .child(active_tab.label_in(is_channel).to_string()),
                    )
                    .child(div().flex_1())
                    .children(
                        self.shared_media_calendar_button(active_tab, in_modal, cx)
                            .filter(|_| !searching),
                    )
                    .when(!in_modal, |this| {
                        this.child(
                            div()
                                .id("shared-media-close")
                                .role(gpui_kit::Role::Button)
                                .aria_label(tr(keys::Q_OPS_CLOSE_SHARED_MEDIA))
                                .tab_index(0)
                                .cursor_pointer()
                                .px_2()
                                .py_1()
                                .rounded(px(16.))
                                .text_color(cx.theme().muted_foreground)
                                .child("✕")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_shared_media_ui(cx);
                                })),
                        )
                    }),
            )
            .children(self.shared_media_search_row(active_tab, cx));

        let tab_name = active_tab.label_in(is_channel).to_lowercase();
        let content: AnyElement = match status {
            SharedMediaTabStatus::Idle | SharedMediaTabStatus::Loading { .. } => {
                super::scroll_load::waiting_block("shared-media-loading").into_any_element()
            }
            SharedMediaTabStatus::Failed(_) => {
                EmptyState::new("shared-media-failed", IconName::TriangleAlert)
                    .title(tr_with(
                        keys::Q_LEFTOVERS_COULD_NOT_LOAD_MEDIA,
                        &[("tab", &tab_name)],
                    ))
                    .hint(error.clone())
                    .action(
                        Button::new("shared-media-retry")
                            .label(tr(keys::BOT_DOWNLOAD_RETRY))
                            .secondary()
                            .small()
                            .rounded_full()
                            .accessibility_label(tr(keys::Q_OPS_RETRY_LOADING_SHARED_MEDIA))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.retry_shared_media_ui(cx);
                            })),
                    )
                    .into_any_element()
            }
            SharedMediaTabStatus::Empty if searching => {
                self.shared_media_search_empty_state(active_tab, cx)
            }
            SharedMediaTabStatus::Empty => {
                self.shared_media_empty_state(active_tab, is_channel, cx)
            }
            SharedMediaTabStatus::Ready { .. }
                if matches!(active_tab, SharedMediaTab::Stories | SharedMediaTab::Gifts) =>
            {
                self.shared_media_grid(active_tab, cx)
            }
            SharedMediaTabStatus::Ready { .. }
                if matches!(
                    active_tab,
                    SharedMediaTab::Media
                        | SharedMediaTab::Photos
                        | SharedMediaTab::Videos
                        | SharedMediaTab::Gifs
                ) =>
            {
                self.shared_media_tile_grid(active_tab, cx)
            }
            SharedMediaTabStatus::Ready { .. } => self.shared_media_ready_list(active_tab, cx),
        };
        if let Some(bar) = self.shared_media_selection_bar(active_tab, cx) {
            panel = panel.child(bar);
        }
        // In the profile box the body keeps the profile's 14 side inset
        // (the grid adds its own 3) and clears the box's radius-28 corners.
        let content = if in_modal {
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .px(px(MODAL_BODY_INSET - qiro::state::GRID_PAD))
                .pb(px(MODAL_BODY_INSET))
                .child(content)
                .into_any_element()
        } else {
            content
        };
        panel = panel.child(content);
        Some(panel.into_any_element())
    }

    /// Slice media-shared-gallery: the ONE empty-state renderer for all six
    /// tabs (ponytail: parameterized per tab, not six bespoke panels).
    /// Glyph + TGX title + TGX description (`SharedMediaTab::empty_title` /
    /// `empty_hint`), in the app's existing muted-centered empty-state
    /// style ("No downloads yet." pattern).
    pub(super) fn shared_media_empty_state(
        &self,
        tab: SharedMediaTab,
        is_channel: bool,
        _cx: &mut Context<Self>,
    ) -> AnyElement {
        EmptyState::new(("shared-media-empty", tab.index() as u64), tab_icon(tab))
            .title(tab.empty_title())
            .hint(tab.empty_hint(is_channel))
            .into_any_element()
    }

    /// Slice media-shared-gallery: open the gallery for the open chat (live
    /// fetches the active tab; the demo fixture seeds session state
    /// directly, so the demo path only opens the panel).
    pub(super) fn open_shared_media_ui(&mut self, cx: &mut Context<Self>) {
        let chat = self.session().and_then(|session| session.open_chat_id());
        self.open_shared_media_ui_for(chat, cx);
    }

    /// [`Self::open_shared_media_ui`] for `chat` (a profile's own chat).
    pub(super) fn open_shared_media_ui_for(
        &mut self,
        chat: Option<qiro::ids::ChatId>,
        cx: &mut Context<Self>,
    ) {
        if self.pane_mode() != PaneMode::Ready {
            return;
        }
        let split = self.chat_prefs.profile_media_tabs_expanded;
        if let Some(live) = self.live.as_mut() {
            let gallery = &mut live.driver.session.media.shared_media;
            if !gallery.open() {
                gallery.media_split = split;
            }
        }
        let opened = if let Some(live) = self.live.as_mut() {
            match live.driver.open_shared_media_for(chat) {
                Ok(true) => {
                    self.set_note(StatusNote::silent(tr(keys::Q_OPS_SHARED_MEDIA)));
                    true
                }
                Ok(false) => {
                    self.set_note(StatusNote::silent(tr(keys::Q_OPS_SELECT_A_CHAT_TO_BROWSE)));
                    false
                }
                Err(_) => {
                    self.set_note(StatusNote::error(tr(
                        keys::Q_OPS_COULD_NOT_OPEN_SHARED_MEDIA,
                    )));
                    false
                }
            }
        } else if let Some(session) = self.demo_session.as_mut() {
            match chat {
                Some(chat_id) => {
                    session.media.shared_media.open_for(chat_id);
                    self.set_note(StatusNote::silent(tr(keys::Q_OPS_SHARED_MEDIA)));
                    true
                }
                None => {
                    self.set_note(StatusNote::silent(tr(keys::Q_OPS_SELECT_A_CHAT_TO_BROWSE)));
                    false
                }
            }
        } else {
            false
        };
        if opened {
            cx.notify();
        }
    }

    pub(super) fn close_shared_media_ui(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            live.driver.close_shared_media();
        } else if let Some(session) = self.demo_session.as_mut() {
            session.media.shared_media.close();
        }
        self.set_note(StatusNote::silent(tr(keys::Q_OPS_SHARED_MEDIA_CLOSED)));
        cx.notify();
    }

    /// Slice media-shared-gallery: tab switch — fetches only unfetched tabs
    /// (live); demo tabs never fetch (fixture-seeded).
    pub(super) fn select_shared_media_tab_ui(
        &mut self,
        tab: SharedMediaTab,
        cx: &mut Context<Self>,
    ) {
        if let Some(live) = self.live.as_mut() {
            if live.driver.select_shared_media_tab(tab).is_err() {
                self.set_note(StatusNote::error(tr(keys::Q_OPS_COULD_NOT_LOAD_THAT_TAB)));
            }
        } else if let Some(session) = self.demo_session.as_mut() {
            session.media.shared_media.select_tab_dropping_search(tab);
        }
        cx.notify();
    }

    pub(super) fn retry_shared_media_ui(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            let tab = live.driver.session.media.shared_media.active_tab;
            if live.driver.fetch_shared_media(tab).is_err() {
                self.set_note(StatusNote::error(tr(
                    keys::Q_OPS_COULD_NOT_RETRY_LOADING_SHARED,
                )));
            }
        }
        cx.notify();
    }

    /// Slice media-shared-gallery: gallery row click — close the gallery and
    /// jump to the message (live only; demo rows are inert).
    pub(super) fn jump_to_shared_media_item_ui(
        &mut self,
        message_id: qiro::ids::MessageId,
        cx: &mut Context<Self>,
    ) {
        let session = self.session();
        let gallery = session.and_then(|session| session.media.shared_media.chat_id());
        let from_modal = self.profile_modal_shows_media();
        if let Some(chat) =
            gallery.filter(|chat| session.and_then(|s| s.open_chat_id()) != Some(*chat))
        {
            // A profile's gallery for a chat that is not open (a group
            // member's): open that chat at the message.
            self.dismiss_profile_modal();
            self.close_shared_media_ui(cx);
            self.defer_in_main_window(cx, move |this, window, cx| {
                this.go_to_message_in(chat, message_id, window, cx);
            });
            return;
        }
        if from_modal {
            self.dismiss_profile_modal();
        }
        if let Some(live) = self.live.as_mut() {
            match live.driver.jump_to_shared_media_item(message_id) {
                Ok(_) => self.set_note(StatusNote::silent(tr(keys::Q_OPS_JUMPED_TO_MESSAGE))),
                Err(_) => self.set_note(StatusNote::error(tr(
                    keys::Q_OPS_COULD_NOT_OPEN_THAT_MESSAGE,
                ))),
            }
        }
        cx.notify();
    }
}

/// The icon a shared media tab's empty state shows.
pub(super) fn tab_icon(tab: SharedMediaTab) -> IconName {
    match tab {
        SharedMediaTab::Media | SharedMediaTab::Photos => IconName::Image,
        SharedMediaTab::Videos => IconName::Film,
        SharedMediaTab::Files => IconName::File,
        SharedMediaTab::Music => IconName::Music,
        SharedMediaTab::Links => IconName::Link,
        SharedMediaTab::Polls => IconName::ChartBar,
        SharedMediaTab::Voice => IconName::Mic,
        SharedMediaTab::Gifs => IconName::SquarePlay,
        SharedMediaTab::Stories => IconName::CircleDashed,
        SharedMediaTab::Gifts => IconName::Gift,
    }
}
