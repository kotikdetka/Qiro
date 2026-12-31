//! Video userpics everywhere: [`avatar`] is the photo circle every screen
//! draws, and when the photo is a video its small clip plays over it,
//! whoever's it is (`Session::userpic_video`). Screens only pass the still
//! photo's path; whose photo it is, is found here once per path.
//!
//! The players are the pool's ([`super::userpic_videos`], its
//! `Surface::Anywhere`). Each clip is drawn by a live view of its own, so a
//! new picture redraws the avatar and nothing around it.
//!
//! The rows that hand their own clip to the animation layer (messages and
//! the chat list, `userpic_video_rows`) and the info cover (`video_avatar`)
//! draw over [`still_avatar`].
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::userpic_video_rows::UserpicFetch;
use super::userpic_videos::{Surface, UserpicFrame, UserpicVideos};
use gpui_kit::component::Sizable as _;
use gpui_kit::component::avatar::Avatar;
use gpui_kit::*;
use qiro::ids::{AccountKey, FileId};
use qiro::state::{PhotoOwner, UserpicVideo};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

/// Photos remembered before all are looked up afresh.
const MAX_PHOTOS: usize = 4096;

thread_local! {
    static AVATARS: RefCell<Avatars> = RefCell::default();
}

/// What the avatars drawn so far show.
#[derive(Default)]
struct Avatars {
    app: Option<WeakEntity<QiroApp>>,
    account: Option<AccountKey>,
    /// The players; `None` while no clip may open (locked, or no account).
    videos: Option<Rc<UserpicVideos>>,
    photos: HashMap<Arc<Path>, Photo>,
    owners: HashMap<PhotoOwner, OwnerClip>,
}

/// Whose a still photo's file is.
enum Photo {
    /// Drawn in these views, not looked up yet: the lookup asked for, or
    /// else the next main-window frame, does it.
    New(HashSet<EntityId>),
    /// Nobody's with a video photo.
    Still,
    Of(PhotoOwner),
}

#[derive(Default)]
struct OwnerClip {
    /// The clip, once its file is here.
    clip: Option<(FileId, PathBuf)>,
    /// The views that drew the avatar since the clip last changed.
    views: HashSet<EntityId>,
}

/// A clip ready to play over its still.
struct Ready {
    videos: Rc<UserpicVideos>,
    owner: PhotoOwner,
    clip: FileId,
    path: PathBuf,
}

impl Avatars {
    /// The clip of the photo at `path`, drawn in `view`, and the app to ask
    /// when a lookup has to be scheduled for it.
    fn look_up(
        &mut self,
        path: &Arc<Path>,
        view: EntityId,
    ) -> (Option<Ready>, Option<WeakEntity<QiroApp>>) {
        let Some(videos) = &self.videos else {
            return (None, None);
        };
        match self.photos.get_mut(path) {
            Some(Photo::Still) => (None, None),
            Some(Photo::New(views)) => {
                views.insert(view);
                (None, None)
            }
            Some(Photo::Of(owner)) => {
                let Some(found) = self.owners.get_mut(owner) else {
                    return (None, None);
                };
                found.views.insert(view);
                let ready = found.clip.as_ref().map(|(clip, path)| Ready {
                    videos: videos.clone(),
                    owner: *owner,
                    clip: *clip,
                    path: path.clone(),
                });
                (ready, None)
            }
            None => {
                let scheduled = self.photos.values().any(|p| matches!(p, Photo::New(_)));
                self.photos
                    .insert(path.clone(), Photo::New(HashSet::from([view])));
                (None, self.app.clone().filter(|_| !scheduled))
            }
        }
    }
}

fn with<R>(f: impl FnOnce(&mut Avatars) -> R) -> Option<R> {
    AVATARS.with(|avatars| avatars.try_borrow_mut().ok().map(|mut a| f(&mut a)))
}

/// The pool's id of `owner`: chats are negative there or not a user's id.
pub(super) fn owner_key(owner: PhotoOwner) -> i64 {
    match owner {
        PhotoOwner::User(id) => id,
        PhotoOwner::Chat(id) => id.0,
    }
}

/// The photo at `path` in a circle, never its clip.
pub(super) fn still_avatar(name: &str, path: Arc<Path>, size: Pixels) -> Avatar {
    Avatar::new()
        .name(name)
        .with_size(size)
        // Decoded at the drawn size, not the file's (`image_budget`).
        .src(super::image_budget::sized_image(
            super::image_budget::SizedSource::Path(path),
            size,
        ))
}

/// The photo at `path` in a circle, playing when it is a video.
pub(super) fn avatar(name: &str, path: &Path, size: Pixels) -> AnyElement {
    let path: Arc<Path> = Arc::from(path);
    let still = still_avatar(name, path.clone(), size);
    if !super::video_player::supported() {
        return still.into_any_element();
    }
    PlayingAvatar { still, path, size }.into_any_element()
}

#[derive(IntoElement)]
struct PlayingAvatar {
    still: Avatar,
    path: Arc<Path>,
    size: Pixels,
}

impl RenderOnce for PlayingAvatar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let view = window.current_view();
        let (ready, ask) = with(|avatars| avatars.look_up(&self.path, view)).unwrap_or_default();
        if let Some(app) = ask {
            // screen-scope: the avatars drawn are those of whichever account is on screen.
            cx.defer(move |cx| {
                let _ = app.update(cx, |app, cx| app.sync_avatar_clips(cx));
            });
        }
        let Some(ready) = ready else {
            return self.still.into_any_element();
        };
        let size = f32::from(self.size);
        let key = (Surface::Anywhere(size as u32), owner_key(ready.owner));
        let videos = ready.videos;
        if videos
            .frame_anywhere(key, ready.clip, size, ready.path, cx)
            .is_none()
        {
            return self.still.into_any_element();
        }
        // Held in a wrapper: the state's own notifies would redraw `view`.
        let clip = window
            .use_keyed_state(
                SharedString::from(format!("playing-avatar-{}-{}", key.1, size as u32)),
                cx,
                |_, cx| ClipView(cx.new(|_| AvatarClip { videos, key, size })),
            )
            .read(cx)
            .0
            .clone();
        div()
            .relative()
            .flex_none()
            .size(self.size)
            .child(self.still)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .child(clip.live()),
            )
            .into_any_element()
    }
}

struct ClipView(Entity<AvatarClip>);

/// Draws one avatar's clip. Paints only: it may redraw alone.
struct AvatarClip {
    videos: Rc<UserpicVideos>,
    key: super::userpic_videos::Key,
    size: f32,
}

impl Render for AvatarClip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let player = self.videos.current(self.key);
        div()
            .size(px(self.size))
            .children(player.map(|player| UserpicFrame::picture(&player, self.size)))
    }
}

impl QiroApp {
    /// Look up whose the newly drawn photos are, and follow their clips:
    /// one still unknown is asked for, one not here downloads, and the
    /// views showing a clip that changed redraw. Runs at the start of every
    /// main-window frame and when a new photo is drawn.
    pub(super) fn sync_avatar_clips(&mut self, cx: &mut Context<Self>) {
        let locked = self.refused_while_locked();
        let app = cx.weak_entity();
        let roots = self.media_display_roots();
        let pool = &self.players.userpic_videos;
        let session = self.session();
        let synced = with(|avatars| {
            let account = session.map(|session| session.account.clone());
            if avatars.app.as_ref() != Some(&app)
                || avatars.account != account
                || avatars.photos.len() > MAX_PHOTOS
            {
                *avatars = Avatars {
                    app: Some(app),
                    account,
                    ..Avatars::default()
                };
            }
            let Some(session) = session.filter(|_| !locked) else {
                avatars.videos = None;
                return Default::default();
            };
            avatars.videos = Some(pool.clone());
            for (path, photo) in &mut avatars.photos {
                let Photo::New(views) = photo else {
                    continue;
                };
                let owner = path
                    .file_name()
                    .and_then(|name| session.video_userpic_owner(name));
                *photo = match owner {
                    Some(owner) => {
                        let entry = avatars.owners.entry(owner).or_default();
                        entry.views.extend(std::mem::take(views));
                        Photo::Of(owner)
                    }
                    None => Photo::Still,
                };
            }
            let mut fetches = Vec::new();
            let mut redraw = HashSet::new();
            for (owner, shown) in &mut avatars.owners {
                let clip = match session.userpic_video(*owner) {
                    UserpicVideo::Still => None,
                    UserpicVideo::Unknown => {
                        fetches.push(UserpicFetch::FullInfo(*owner));
                        None
                    }
                    UserpicVideo::Clip(clip) => Some(clip),
                };
                if clip == shown.clip.as_ref().map(|(clip, _)| *clip) {
                    continue;
                }
                let ready = clip.and_then(|clip| {
                    let file = session.media.files.get(&clip.0);
                    let Some(path) = file.and_then(|file| file.usable_path()) else {
                        if session.should_download(clip) {
                            fetches.push(UserpicFetch::Clip(clip));
                        }
                        return None;
                    };
                    let path = qiro::local_path::sandboxed_display_path(path, &roots)?;
                    Some((clip, path))
                });
                if ready != shown.clip {
                    shown.clip = ready;
                    redraw.extend(shown.views.drain());
                }
            }
            (fetches, redraw)
        });
        let (fetches, redraw): (Vec<UserpicFetch>, HashSet<EntityId>) = synced.unwrap_or_default();
        for fetch in fetches {
            self.defer_userpic_fetch(fetch, cx);
        }
        if !redraw.is_empty() {
            // Not while the frame that found them draws.
            cx.defer(move |cx| redraw.into_iter().for_each(|view| cx.notify(view)));
        }
    }
}
