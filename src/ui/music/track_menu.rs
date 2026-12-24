//! The menu of a track, wherever the track is drawn.
use super::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use qiro::soundcloud::library::Origin;

/// Where the menu's track stands: some rows are only there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Spot {
    List,
    /// A playlist of ours, by id.
    Playlist(String),
    Queue,
}

/// Fill `menu` for `track`.
pub(super) fn track_menu(
    menu: PopupMenu,
    app: &WeakEntity<QiroApp>,
    track: &Track,
    spot: &Spot,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let Some(owner) = app.upgrade() else {
        return menu;
    };
    let (liked, playlists) = {
        let library = &owner.read(cx).music.library;
        let own: Vec<(String, String)> = library
            .playlists
            .iter()
            .filter(|list| list.origin == Origin::Here)
            .map(|list| (list.id.clone(), list.name.clone()))
            .collect();
        (library.is_liked(&track.id), own)
    };
    let entry = |label: &'static str, icon: IconName, act: Action| {
        let (app, track) = (app.clone(), track.clone());
        PopupMenuItem::new(label)
            .icon(icon)
            .on_click(move |_, window, cx| {
                let _ = app.update(cx, |this, cx| {
                    this.track_action(&act, track.clone(), window, cx);
                });
            })
    };
    let mut menu = menu
        .item(entry(
            tr(keys::Q_MUSIC_RADIO),
            IconName::Radio,
            Action::Radio,
        ))
        .item(entry(tr(keys::Q_AV_PLAY), IconName::Play, Action::Play))
        .item(entry(
            if liked {
                tr(keys::FAVED_STICKERS_REMOVE)
            } else {
                tr(keys::FAVED_STICKERS_ADD)
            },
            IconName::Heart,
            Action::Like,
        ));
    let (target, song) = (app.clone(), track.clone());
    menu = menu.submenu_with_icon(
        Some(Icon::new(IconName::ListMusic)),
        tr(keys::Q_MUSIC_ADD_TO_PLAYLIST),
        window,
        cx,
        move |mut menu, _, _| {
            for (id, name) in &playlists {
                let (app, song, id) = (target.clone(), song.clone(), id.clone());
                menu = menu.item(PopupMenuItem::new(name.clone()).on_click(move |_, _, cx| {
                    let _ = app.update(cx, |this, cx| {
                        this.music.library.add_to_playlist(&id, &song);
                        this.save_music_library(cx);
                    });
                }));
            }
            let (app, song) = (target.clone(), song.clone());
            menu.item(
                PopupMenuItem::new(tr(keys::Q_MUSIC_CREATE_PLAYLIST))
                    .icon(IconName::Plus)
                    .on_click(move |_, window, cx| {
                        let _ = app.update(cx, |this, cx| {
                            this.start_playlist_name(
                                rows::Naming::New(Some(Box::new(song.clone()))),
                                window,
                                cx,
                            );
                        });
                    }),
            )
        },
    );
    if let Spot::Playlist(id) = spot {
        menu = menu.item(entry(
            tr(keys::Q_MUSIC_REMOVE_FROM_PLAYLIST),
            IconName::Trash,
            Action::Unlist(id.clone()),
        ));
    }
    menu = if *spot == Spot::Queue {
        menu.item(entry(
            tr(keys::Q_MUSIC_UP),
            IconName::ArrowUp,
            Action::Shift(false),
        ))
        .item(entry(
            tr(keys::Q_MUSIC_DOWN),
            IconName::ArrowDown,
            Action::Shift(true),
        ))
        .item(entry(
            tr(keys::Q_MUSIC_UNQUEUE),
            IconName::Trash,
            Action::Unqueue,
        ))
    } else {
        menu.item(entry(
            tr(keys::Q_MUSIC_PLAY_NEXT),
            IconName::ListStart,
            Action::Queue(true),
        ))
        .item(entry(
            tr(keys::Q_MUSIC_PLAY_LAST),
            IconName::ListEnd,
            Action::Queue(false),
        ))
    };
    menu.separator()
        .item(entry(
            tr(keys::CONTEXT_FORWARD_MSG),
            IconName::Forward,
            Action::Forward,
        ))
        .item(entry(
            tr(keys::MEDIA_DOWNLOAD),
            IconName::Download,
            Action::Download,
        ))
        .item(entry(
            tr(keys::CONTEXT_COPY_LINK),
            IconName::Link,
            Action::CopyLink,
        ))
}

#[derive(Clone)]
enum Action {
    Radio,
    Play,
    Like,
    Unlist(String),
    Queue(bool),
    Shift(bool),
    Unqueue,
    Forward,
    Download,
    CopyLink,
}

impl QiroApp {
    fn track_action(
        &mut self,
        action: &Action,
        track: Track,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            Action::Radio => self.play_radio(track, cx),
            Action::Play => {
                if self.music.queue.tracks.contains(&track) {
                    self.play_cloud(track, cx);
                } else {
                    self.play_cloud_list(Rc::from([track]), 0, cx);
                }
            }
            Action::Like => self.toggle_music_like(&track, cx),
            Action::Unlist(id) => {
                self.music.library.remove_from_playlist(id, &track.id);
                self.save_music_library(cx);
            }
            Action::Queue(next) => self.queue_track(track, *next, cx),
            Action::Shift(down) => self.music.queue.shift(&track.id, *down),
            Action::Unqueue => self.music.queue.remove(&track.id),
            Action::Forward => self.forward_track(track, window, cx),
            Action::Download => self.download_track(track, cx),
            Action::CopyLink => self.copy_track_link(&track, cx),
        }
        cx.notify();
    }
}
