//! The story albums of a profile and what a right click on one of its
//! stories offers (Telegram Desktop `Info::Stories::InnerWidget` tabs and
//! the story items of `Info::Media::ListWidget`).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::name_box::AskName;
use super::profile_stories::{PAGE, chip, drag_chip, moved_to};
use super::share_state::ShareChoice;
use super::status_note::StatusNote;
use super::user_error::user_error_for;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::menu::{ContextMenuExt, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr, tr_with};
use qiro::profile_tab::ProfileTab;
use qiro::story_page::{StoryPageOpKind, StoryPageOpState};
use std::path::PathBuf;

/// What a profile shows of its stories.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) enum ProfileAlbum {
    /// Every posted story.
    #[default]
    All,
    /// One album of this chat; another chat's profile shows all its stories.
    Album { chat: ChatId, id: i32 },
    /// The album being created under this chat: it opens once it is there,
    /// the one not among `known`.
    Created { chat: ChatId, known: Vec<i32> },
}

impl ProfileAlbum {
    /// The album to show under `chat`, which has `albums`.
    fn chosen(&self, chat: ChatId, albums: impl IntoIterator<Item = i32>) -> Option<i32> {
        let mut albums = albums.into_iter();
        match self {
            Self::Album { chat: of, id } if *of == chat => albums.find(|album| album == id),
            Self::Created { chat: of, known } if *of == chat => {
                albums.find(|album| !known.contains(album))
            }
            _ => None,
        }
    }
}

/// An album chip being dragged to another place.
#[derive(Debug, Clone)]
struct AlbumDrag {
    chat: ChatId,
    album: i32,
    name: SharedString,
}

impl Render for AlbumDrag {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        drag_chip(self.name.clone(), cx)
    }
}

/// A story of an album being dragged to another place in it.
#[derive(Debug, Clone)]
struct StoryDrag {
    chat: ChatId,
    album: i32,
    story: i32,
    picture: Option<PathBuf>,
}

impl Render for StoryDrag {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(84.))
            .h(px(112.))
            .rounded(px(10.))
            .bg(cx.theme().muted)
            .shadow_md()
            .opacity(0.9)
            .children(self.picture.clone().map(|picture| {
                img(picture)
                    .size_full()
                    .rounded(px(10.))
                    .object_fit(ObjectFit::Cover)
            }))
    }
}

impl QiroApp {
    /// The album chosen under `chat`'s profile, while it still exists.
    pub(super) fn profile_album(&self, chat: ChatId) -> Option<i32> {
        self.stories
            .profile_album
            .chosen(chat, self.story_album_ids(chat))
    }

    fn story_album_ids(&self, chat: ChatId) -> Vec<i32> {
        self.session()
            .and_then(|session| session.stories.albums.get(&chat.0))
            .map(|albums| albums.iter().map(|album| album.id).collect())
            .unwrap_or_default()
    }

    /// One change of `chat`'s stories; its failure shows under the albums.
    fn edit_stories(
        &mut self,
        chat: ChatId,
        what: &str,
        send: impl FnOnce(
            &mut qiro::connect::LiveConnect,
        )
            -> Result<Option<qiro::ids::RequestId>, qiro::connect::ConnectSendError>,
        cx: &mut Context<Self>,
    ) {
        self.story_chat_send(
            Some(chat),
            what,
            |live, sent| {
                sent.extend(send(live)?);
                Ok(())
            },
            cx,
        );
    }

    /// The last failed change of an album or a story on this profile.
    pub(super) fn failed_story_edit(&self, chat: ChatId) -> Option<String> {
        let op = self
            .session()?
            .stories
            .page_ops
            .status_for(Some(chat))
            .filter(|op| {
                matches!(
                    op.kind,
                    StoryPageOpKind::CreateAlbum
                        | StoryPageOpKind::RenameAlbum
                        | StoryPageOpKind::ReorderAlbums
                        | StoryPageOpKind::DeleteAlbum
                        | StoryPageOpKind::AddAlbumStories
                        | StoryPageOpKind::RemoveAlbumStories
                        | StoryPageOpKind::ReorderAlbumStories
                        | StoryPageOpKind::ToggleProfileStory
                        | StoryPageOpKind::PinStories
                )
            })?;
        match &op.state {
            StoryPageOpState::Failed { reason, .. } => Some(tr_with(
                keys::Q_MEDIA_FAILED,
                &[("label", op.kind.label()), ("reason", &reason.to_string())],
            )),
            _ => None,
        }
    }

    /// The tabs over the grid. `addable`: a profile you manage that has
    /// stories to put into a new album.
    pub(super) fn album_chips(
        &self,
        chat: ChatId,
        albums: &[(i32, SharedString)],
        chosen: Option<i32>,
        addable: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let editable = self.edits_stories_of(chat);
        let reordering = editable && self.stories.album_reorder == Some(chat);
        let mut row = div()
            .id("profile-story-albums")
            .flex()
            .flex_none()
            .min_w_full()
            .justify_center()
            .gap(px(2.))
            .px(px(20.))
            .py(px(16.))
            .role(Role::TabList);
        if !albums.is_empty() {
            let all = chip(
                "profile-album-all",
                tr(keys::STORIES_ALBUM_ALL),
                chosen.is_none(),
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.stories.profile_album = ProfileAlbum::All;
                cx.notify();
            }));
            // Your own posts again after another main tab.
            let other_main = self
                .session()
                .and_then(|session| session.main_profile_tab(chat))
                .is_some_and(|main| main != ProfileTab::Posts);
            row = row.child(if other_main && self.profile_stories_chat() == Some(chat) {
                self.with_main_tab_menu(all, chat, ProfileTab::Posts, cx)
            } else {
                all.into_any_element()
            });
        }
        let link = self.stories_username(chat);
        for (album, name) in albums {
            let album = *album;
            let chip = chip(
                ("profile-album", album as u64),
                name.clone(),
                chosen == Some(album),
                cx,
            )
            .on_click(
                cx.listener(move |this, _, _, cx| this.choose_profile_album(chat, album, cx)),
            );
            let chip = if reordering {
                let drag = AlbumDrag {
                    chat,
                    album,
                    name: name.clone(),
                };
                let over = super::pressable::hover_fill(cx.theme());
                chip.on_drag(drag, |drag, _, _, cx| cx.new(|_| drag.clone()))
                    .drag_over::<AlbumDrag>(move |style, _, _, _| style.rounded_full().bg(over))
                    .on_drop(cx.listener(move |this, drag: &AlbumDrag, _, cx| {
                        this.drop_profile_album(chat, drag, album, cx);
                    }))
            } else {
                chip
            };
            row = row.child(if editable {
                let link = link
                    .as_ref()
                    .map(|name| format!("https://t.me/{name}/a/{album}"));
                let (app, name) = (cx.weak_entity(), name.clone());
                chip.context_menu(move |menu, _, _| {
                    if reordering {
                        return menu.item(reorder_item(&app, chat, true));
                    }
                    let (add, share) = (app.clone(), app.clone());
                    let (rename, delete) = (app.clone(), app.clone());
                    let (link, name) = (link.clone(), name.clone());
                    menu.item(
                        PopupMenuItem::new(tr(keys::STORIES_ALBUM_ADD_BUTTON))
                            .icon(IconName::Plus)
                            .on_click(move |_, window, cx| {
                                let _ = add.update(cx, |this, cx| {
                                    this.add_to_profile_album(chat, album, window, cx);
                                });
                            }),
                    )
                    .when_some(link, |menu, link| {
                        menu.item(
                            PopupMenuItem::new(tr(keys::STORIES_ALBUM_SHARE))
                                .icon(IconName::Share2)
                                .on_click(move |_, _, cx| {
                                    let link = link.clone();
                                    let _ = share
                                        .update(cx, |this, cx| this.share_profile_link(link, cx));
                                }),
                        )
                    })
                    .item(
                        PopupMenuItem::new(tr(keys::STORIES_ALBUM_EDIT))
                            .icon(IconName::Pencil)
                            .on_click(move |_, window, cx| {
                                let name = name.to_string();
                                let _ = rename.update(cx, |this, cx| {
                                    this.ask_rename_profile_album(chat, album, name, window, cx);
                                });
                            }),
                    )
                    .item(reorder_item(&app, chat, false))
                    .item(
                        PopupMenuItem::new(tr(keys::STORIES_ALBUM_DELETE))
                            .icon(IconName::Trash)
                            .danger()
                            .on_click(move |_, window, cx| {
                                let _ = delete.update(cx, |this, cx| {
                                    this.ask_delete_profile_album(chat, album, window, cx);
                                });
                            }),
                    )
                })
                .into_any_element()
            } else {
                chip.into_any_element()
            });
        }
        if addable {
            row = row.child(
                chip(
                    "profile-album-new",
                    format!("+{}", tr(keys::STORIES_ALBUM_ADD)),
                    false,
                    cx,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.ask_new_profile_album(chat, window, cx);
                })),
            );
        }
        // One line that scrolls sideways, centred while it fits.
        div()
            .id("profile-story-albums-scroll")
            .flex()
            .w_full()
            .overflow_x_scroll()
            .child(row)
            .into_any_element()
    }

    /// The name in the links to `chat`'s stories.
    pub(super) fn stories_username(&self, chat: ChatId) -> Option<String> {
        let session = self.session()?;
        let name = if chat.0 > 0 {
            session.users.get(&chat.0)?.username.clone()
        } else {
            session.chat_usernames(chat)?.active.first()?.clone()
        };
        (!name.is_empty()).then_some(name)
    }

    /// Pick chats to send a link of the profile to.
    pub(super) fn share_profile_link(&mut self, link: String, cx: &mut Context<Self>) {
        self.dismiss_profile_modal();
        self.in_asking_window(cx, |this, cx| {
            this.share.choosing = Some(ShareChoice::Text(link));
            cx.notify();
        });
        cx.notify();
    }

    /// Send a story of the profile to `dest`.
    pub(super) fn forward_profile_story(&mut self, dest: ChatId, poster: ChatId, story: i32) {
        let options = self.send_options_to(dest);
        let sent = self.live.as_mut().map(|live| {
            live.driver
                .share_story_to_chat(dest, poster, story, &options)
        });
        self.set_note(match sent {
            Some(Ok(_)) => StatusNote::silent(tr(keys::Q_MEDIA_STORY_SENT)),
            Some(Err(err)) => StatusNote::error(user_error_for(
                keys::Q_MEDIA_COULD_NOT_SHARE_THE_STORY,
                &err,
            )),
            None => StatusNote::silent(tr(keys::Q_MEDIA_DEMO_SHARING_RUNS_WITH_LIVE)),
        });
    }

    fn choose_profile_album(&mut self, chat: ChatId, album: i32, cx: &mut Context<Self>) {
        self.stories.profile_album = ProfileAlbum::Album { chat, id: album };
        self.load_album_stories(chat, album);
        cx.notify();
    }

    fn load_album_stories(&mut self, chat: ChatId, album: i32) {
        let loaded = self
            .session()
            .and_then(|session| session.stories.album_stories.get(&(chat.0, album)))
            .map_or(0, |ids| i32::try_from(ids.len()).unwrap_or(i32::MAX));
        if let Some(live) = self.live.as_mut() {
            let _ = live
                .driver
                .get_story_album_stories(chat, album, loaded, PAGE);
        }
    }

    fn add_to_profile_album(
        &mut self,
        chat: ChatId,
        album: i32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_story_page(chat, window, cx);
        self.load_album_stories(chat, album);
        self.open_album_picker(album, cx);
    }

    fn ask_new_profile_album(&mut self, chat: ChatId, window: &mut Window, cx: &mut Context<Self>) {
        let ask = AskName {
            title: tr(keys::STORIES_ALBUM_NEW_TITLE),
            about: Some(tr(keys::STORIES_ALBUM_NEW_TEXT)),
            placeholder: tr(keys::STORIES_ALBUM_NEW_PH),
            value: String::new(),
            ok: tr(keys::STORIES_ALBUM_NEW_CREATE),
        };
        self.ask_name(
            ask,
            move |this, name, _, cx| {
                this.stories.profile_album = ProfileAlbum::Created {
                    chat,
                    known: this.story_album_ids(chat),
                };
                this.edit_stories(
                    chat,
                    tr(keys::Q_MEDIA_CREATE_STORY_ALBUM),
                    |live| live.driver.create_story_album(chat, &name, &[]).map(Some),
                    cx,
                );
            },
            window,
            cx,
        );
    }

    fn ask_rename_profile_album(
        &mut self,
        chat: ChatId,
        album: i32,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ask = AskName {
            title: tr(keys::STORIES_ALBUM_EDIT),
            about: None,
            placeholder: tr(keys::STORIES_ALBUM_NEW_PH),
            value: name,
            ok: tr(keys::SETTINGS_SAVE),
        };
        self.ask_name(
            ask,
            move |this, name, _, cx| {
                this.edit_stories(
                    chat,
                    tr(keys::Q_MEDIA_RENAME_STORY_ALBUM),
                    |live| {
                        live.driver
                            .set_story_album_name(chat, album, &name)
                            .map(Some)
                    },
                    cx,
                );
            },
            window,
            cx,
        );
    }

    fn drop_profile_album(
        &mut self,
        chat: ChatId,
        drag: &AlbumDrag,
        over: i32,
        cx: &mut Context<Self>,
    ) {
        if drag.chat != chat {
            return;
        }
        let Some(order) = moved_to(&self.story_album_ids(chat), drag.album, over) else {
            return;
        };
        self.edit_stories(
            chat,
            tr(keys::Q_MEDIA_REORDER_STORY_ALBUMS),
            |live| live.driver.reorder_story_albums(chat, &order).map(Some),
            cx,
        );
    }

    fn ask_delete_profile_album(
        &mut self,
        chat: ChatId,
        album: i32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ask_story_edit(
            tr(keys::STORIES_ALBUM_DELETE_SURE),
            Some(tr(keys::BOX_DELETE)),
            move |this, cx| {
                this.edit_stories(
                    chat,
                    tr(keys::Q_MEDIA_DELETE_STORY_ALBUM),
                    |live| live.driver.delete_story_album(chat, album).map(Some),
                    cx,
                );
            },
            window,
            cx,
        );
    }

    /// "Are you sure?" before a change of the stories; `danger` names the
    /// button of a deletion.
    pub(super) fn ask_story_edit(
        &mut self,
        sure: &'static str,
        danger: Option<&'static str>,
        on_ok: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let app = self.scoped_app(cx);
        let on_ok = std::rc::Rc::new(on_ok);
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (app, on_ok) = (app.clone(), on_ok.clone());
            alert
                .description(sure)
                .ok_text(danger.unwrap_or(tr(keys::BOX_OK)))
                .when(danger.is_some(), |alert| {
                    alert.ok_variant(ButtonVariant::Danger)
                })
                .cancel_text(tr(keys::CANCEL))
                .show_cancel(true)
                .on_ok(move |_, _, cx| {
                    let _ = app.update(cx, |this, cx| on_ok(this, cx));
                    true
                })
        });
    }

    pub(super) fn empty_album(
        &self,
        chat: ChatId,
        album: i32,
        editable: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .py_6()
            .px(px(22.))
            .text_center()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr(keys::STORIES_ALBUM_EMPTY_TITLE)),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(keys::STORIES_ALBUM_EMPTY_TEXT)),
            )
            .when(editable, |this| {
                this.child(
                    Button::new("profile-album-fill")
                        .label(tr(keys::STORIES_ALBUM_ADD_BUTTON))
                        .primary()
                        .rounded_full()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.add_to_profile_album(chat, album, window, cx);
                        })),
                )
            })
            .into_any_element()
    }

    /// A tile of `album` that takes the place of the one it is dropped on.
    pub(super) fn dragged_in_album(
        &self,
        tile: Stateful<Div>,
        chat: ChatId,
        album: i32,
        story: i32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let drag = StoryDrag {
            chat,
            album,
            story,
            picture: self
                .session()
                .and_then(|session| session.stories.stories.get(&(chat.0, story)))
                .and_then(|story| self.media_tile_path(&story.content)),
        };
        tile.on_drag(drag, |drag, _, _, cx| cx.new(|_| drag.clone()))
            .drag_over::<StoryDrag>(|style, _, _, _| style.opacity(0.6))
            .on_drop(cx.listener(move |this, drag: &StoryDrag, _, cx| {
                if (drag.chat, drag.album) != (chat, album) {
                    return;
                }
                let order = this
                    .session()
                    .and_then(|session| session.stories.album_stories.get(&(chat.0, album)))
                    .and_then(|ids| moved_to(ids, drag.story, story));
                let Some(order) = order else {
                    return;
                };
                this.edit_stories(
                    chat,
                    tr(keys::Q_MEDIA_REORDER_ALBUM_STORIES),
                    |live| {
                        live.driver
                            .reorder_story_album_stories(chat, album, &order)
                            .map(Some)
                    },
                    cx,
                );
            }))
    }

    /// The right-click menu of a story you manage: to the profile or to the
    /// archive, pin, delete, as far as the story allows each.
    pub(super) fn story_tile_menu(
        &self,
        tile: impl ContextMenuExt + IntoElement + 'static,
        chat: ChatId,
        id: i32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some((session, story)) = self
            .session()
            .and_then(|session| Some((session, session.stories.stories.get(&(chat.0, id))?)))
        else {
            return tile.into_any_element();
        };
        let posted = story.is_posted_to_chat_page;
        let toggles = story.can_toggle_is_posted_to_chat_page;
        let deletes = story.can_be_deleted;
        // Your own stories only, as in `computeSelectionData`.
        let forwards = story.can_be_forwarded && session.my_user_id == Some(chat.0);
        if !toggles && !deletes && !forwards {
            return tile.into_any_element();
        }
        let pinned = session
            .stories
            .chat_page_stories
            .get(&chat.0)
            .is_some_and(|page| page.pinned_story_ids.contains(&id));
        let app = cx.weak_entity();
        tile.context_menu(move |menu, _, _| {
            let (toggle, pin, delete) = (app.clone(), app.clone(), app.clone());
            menu.when(toggles, |menu| {
                menu.item(
                    PopupMenuItem::new(tr(if posted {
                        keys::MEDIAVIEW_ARCHIVE_STORY
                    } else {
                        keys::MEDIAVIEW_SAVE_TO_PROFILE
                    }))
                    .icon(if posted {
                        Icon::empty().path("icons/stories-archive.svg")
                    } else {
                        Icon::empty().path("icons/stories-recent.svg")
                    })
                    .on_click(move |_, window, cx| {
                        let _ = toggle.update(cx, |this, cx| {
                            this.ask_story_edit(
                                tr(if posted {
                                    keys::STORIES_ARCHIVE_SURE
                                } else {
                                    keys::STORIES_SAVE_SURE
                                }),
                                None,
                                move |this, cx| {
                                    this.edit_stories(
                                        chat,
                                        tr(if posted {
                                            keys::MEDIAVIEW_ARCHIVE_STORY
                                        } else {
                                            keys::MEDIAVIEW_SAVE_TO_PROFILE
                                        }),
                                        |live| {
                                            live.driver
                                                .toggle_story_is_posted_to_chat_page(
                                                    chat, id, !posted,
                                                )
                                                .map(Some)
                                        },
                                        cx,
                                    );
                                },
                                window,
                                cx,
                            );
                        });
                    }),
                )
            })
            .when(toggles && posted, |menu| {
                menu.item(
                    PopupMenuItem::new(tr(if pinned {
                        keys::CONTEXT_UNPIN_FROM_TOP
                    } else {
                        keys::CONTEXT_PIN_TO_TOP
                    }))
                    .icon(if pinned {
                        IconName::PinOff
                    } else {
                        IconName::Pin
                    })
                    .on_click(move |_, _, cx| {
                        let _ = pin.update(cx, |this, cx| this.toggle_profile_pin(chat, id, cx));
                    }),
                )
            })
            .when(forwards, |menu| {
                let app = app.clone();
                menu.item(
                    PopupMenuItem::new(tr(keys::CONTEXT_FORWARD_MSG))
                        .icon(IconName::Forward)
                        .on_click(move |_, _, cx| {
                            let _ = app.update(cx, |this, cx| {
                                this.in_asking_window(cx, |this, cx| {
                                    this.share.choosing = Some(ShareChoice::Story {
                                        poster: chat,
                                        story: id,
                                    });
                                    cx.notify();
                                });
                            });
                        }),
                )
            })
            .when(deletes, |menu| {
                menu.item(
                    PopupMenuItem::new(tr(keys::BOX_DELETE))
                        .icon(IconName::Trash)
                        .danger()
                        .on_click(move |_, window, cx| {
                            let _ = delete.update(cx, |this, cx| {
                                this.ask_story_edit(
                                    tr(keys::STORIES_DELETE_ONE_SURE),
                                    Some(tr(keys::BOX_DELETE)),
                                    move |this, cx| {
                                        this.edit_stories(
                                            chat,
                                            tr(keys::BOX_DELETE),
                                            |live| live.driver.delete_story(chat, id),
                                            cx,
                                        );
                                    },
                                    window,
                                    cx,
                                );
                            });
                        }),
                )
            })
        })
        .into_any_element()
    }

    /// Pin or unpin a posted story: `setChatPinnedStories` takes the whole
    /// new list.
    fn toggle_profile_pin(&mut self, chat: ChatId, story_id: i32, cx: &mut Context<Self>) {
        let mut pinned: Vec<i32> = self
            .session()
            .and_then(|session| session.stories.chat_page_stories.get(&chat.0))
            .map(|posted| posted.pinned_story_ids.clone())
            .unwrap_or_default();
        if pinned.contains(&story_id) {
            pinned.retain(|id| *id != story_id);
        } else {
            pinned.push(story_id);
        }
        self.story_chat_send(
            Some(chat),
            tr(keys::Q_MEDIA_PIN_STORIES),
            |live, sent| {
                sent.push(live.driver.set_chat_pinned_stories(chat, &pinned)?);
                Ok(())
            },
            cx,
        );
    }
}

/// "Reorder", or "Apply" while the chips are being dragged.
fn reorder_item(app: &WeakEntity<QiroApp>, chat: ChatId, reordering: bool) -> PopupMenuItem {
    let app = app.clone();
    PopupMenuItem::new(tr(if reordering {
        keys::GIFT_COLLECTION_REORDER_EXIT
    } else {
        keys::GIFT_COLLECTION_REORDER
    }))
    .icon(if reordering {
        Icon::new(IconName::Check)
    } else {
        Icon::empty().path("icons/reorder.svg")
    })
    .on_click(move |_, _, cx| {
        let _ = app.update(cx, |this, cx| {
            this.stories.album_reorder = (!reordering).then_some(chat);
            cx.notify();
        });
    })
}

#[cfg(test)]
mod tests {
    use super::{ChatId, ProfileAlbum};
    use core::prelude::v1::test;

    #[test]
    fn a_new_album_opens_once_it_is_there_and_only_under_its_profile() {
        let created = ProfileAlbum::Created {
            chat: ChatId(1),
            known: vec![3, 4],
        };
        assert_eq!(created.chosen(ChatId(1), [3, 4]), None);
        assert_eq!(created.chosen(ChatId(1), [3, 4, 9]), Some(9));
        assert_eq!(created.chosen(ChatId(2), [9]), None);
        let album = ProfileAlbum::Album {
            chat: ChatId(1),
            id: 3,
        };
        assert_eq!(album.chosen(ChatId(1), [3, 4]), Some(3));
        assert_eq!(album.chosen(ChatId(1), [4]), None, "it was deleted");
    }
}
