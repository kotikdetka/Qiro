//! The video userpics their slice's animation layer draws
//! ([`super::userpic_videos`]): beside a sender's messages and in the chat
//! list's rows, the places tdesktop calls `validateVideoUserpic`
//! (history_inner_widget, history_view_list_widget, dialogs_inner_widget).
//! Every other avatar plays by itself ([`super::playing_avatar`]).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::history_row::{RowChrome, SenderAvatar};
use super::userpic_videos::{Surface, UserpicFrame};
use gpui_kit::*;
use qiro::ids::{ChatId, FileId};
use qiro::state::{ChatSummary, PhotoOwner, UserpicVideo};
use qiro::telegram::envelope::{ChatKind, MessageSender};

/// The userpic's side beside messages (`message_chrome`).
pub(super) const HISTORY_USERPIC: f32 = 32.;

impl QiroApp {
    /// `owner`'s playing clip on `surface`, `size` pt;
    /// `None` keeps the still. A clip still unknown asks for the owner's
    /// full info; one not downloaded yet downloads.
    pub(super) fn userpic_frame(
        &self,
        surface: Surface,
        owner: PhotoOwner,
        size: f32,
        cx: &mut Context<Self>,
    ) -> Option<UserpicFrame> {
        if !super::video_player::supported() {
            return None;
        }
        let session = self.session()?;
        let clip = match session.userpic_video(owner) {
            UserpicVideo::Still => return None,
            UserpicVideo::Unknown => {
                self.defer_userpic_fetch(UserpicFetch::FullInfo(owner), cx);
                return None;
            }
            UserpicVideo::Clip(clip) => clip,
        };
        // A clip whose file entry TDLib has not reported yet downloads too:
        // `should_download` asks for a file nobody knows.
        let usable = session
            .media
            .files
            .get(&clip.0)
            .and_then(|file| file.usable_path());
        let Some(path) = usable else {
            if session.should_download(clip) {
                self.defer_userpic_fetch(UserpicFetch::Clip(clip), cx);
            }
            return None;
        };
        let roots = self.media_display_roots();
        let videos = &self.players.userpic_videos;
        let key = (surface, super::playing_avatar::owner_key(owner));
        let player = videos.frame(
            key,
            clip,
            size,
            || qiro::local_path::sandboxed_display_path(path, &roots),
            cx,
        )?;
        Some(UserpicFrame::new(videos.clone(), key, player))
    }

    pub(super) fn defer_userpic_fetch(&self, fetch: UserpicFetch, cx: &mut Context<Self>) {
        self.defer_screen(cx, move |this, _| {
            let Some(live) = this.live.as_mut() else {
                return;
            };
            let _ = match fetch {
                UserpicFetch::FullInfo(PhotoOwner::User(user_id)) => {
                    live.driver.fetch_userpic_full_info(user_id).map(drop)
                }
                UserpicFetch::FullInfo(PhotoOwner::Chat(chat_id)) => {
                    live.driver.fetch_userpic_chat_info(chat_id)
                }
                UserpicFetch::Clip(file_id) => live.driver.download_file(file_id, 1).map(drop),
            };
        });
    }

    /// A history row's userpic: the chrome's, with the sender's clip.
    pub(super) fn history_sender_avatar(
        &self,
        chrome: &RowChrome,
        sender: Option<MessageSender>,
        cx: &mut Context<Self>,
    ) -> Option<SenderAvatar> {
        let (name, photo) = chrome.sender_avatar.clone()?;
        let owner = sender.map(|sender| match sender {
            MessageSender::User { user_id } => PhotoOwner::User(user_id),
            MessageSender::Chat { chat_id } => PhotoOwner::Chat(ChatId(chat_id)),
        });
        let video = owner.filter(|_| !name.is_empty()).and_then(|owner| {
            let surface = self.history_userpic_surface();
            self.userpic_frame(surface, owner, HISTORY_USERPIC, cx)
        });
        Some(SenderAvatar { name, photo, video })
    }

    /// A chat-list row's clip, except Saved Messages'.
    pub(super) fn chat_row_userpic(
        &self,
        chat: &ChatSummary,
        saved: bool,
        size: f32,
        cx: &mut Context<Self>,
    ) -> Option<UserpicFrame> {
        if saved {
            return None;
        }
        let owner = match chat.kind {
            ChatKind::Private { user_id } => PhotoOwner::User(user_id.0),
            _ => PhotoOwner::Chat(chat.id),
        };
        self.userpic_frame(Surface::ChatList, owner, size, cx)
    }

    /// The history surface of the window being built: the main window's,
    /// or that of the chat window in scope (each history keeps its own
    /// players, as each tdesktop history widget does).
    pub(super) fn history_userpic_surface(&self) -> Surface {
        Surface::History(self.windows.scope)
    }

    /// The view to redraw for the history being built: its window's
    /// conversation slice.
    pub(super) fn history_redraw_target(&self) -> Option<EntityId> {
        self.slices.current()
    }

    /// Whether something covers the chat of the window being built, as
    /// tdesktop pauses the clips for any `GifPauseReason` (a layer, the
    /// emoji panel, inline results, a round video with sound).
    fn userpics_covered(&self) -> bool {
        self.viewer.state.is_open()
            || self.stories.viewer.is_open()
            || self.kit_dialog_open()
            || self.profile_modal_active()
            || self.media_panel_open()
            || self.chat_ui.inline.is_open()
            || self.players.inline_videos.any_sounding()
    }

    /// At the start of every main-window frame: the clips hold still while
    /// no Qiro window is in front, and the main window's while something
    /// covers its chat.
    pub(super) fn sync_userpic_videos(
        &mut self,
        active: bool,
        scale: f32,
        history_drawn: bool,
        cx: &mut Context<Self>,
    ) {
        self.sync_avatar_clips(cx);
        if let Some(session) = self.session() {
            self.players.userpic_videos.own(&session.account);
        }
        self.players.userpic_videos.frame_start(
            !active,
            self.userpics_covered(),
            scale,
            history_drawn,
        );
        // The clips no surface sweeps, playing again.
        self.players.userpic_videos.arm_timer(cx);
    }

    /// At each render of `chat`'s window, its state in place: its clips
    /// hold still while something covers its chat.
    pub(super) fn sync_window_userpic_videos(&self, chat: ChatId) {
        self.players
            .userpic_videos
            .cover_window(chat, self.userpics_covered());
    }
}

#[derive(Clone, Copy)]
pub(super) enum UserpicFetch {
    FullInfo(PhotoOwner),
    Clip(FileId),
}
