//! «Лента»: the posts of the user's channels, or of the chats of a category
//! they made, newest first (Mokagram's `mokagram/feed`). What to show and
//! what to ask for is decided in `qiro::channel_feed`.
#![deny(clippy::indexing_slicing)]

use super::pages::ExtrasPage;
use crate::ui::QiroApp;
use crate::ui::chrome::empty_state::empty_state;
use crate::ui::history::bubble_width::BubbleRoom;
use crate::ui::message_media::{photo_display_path, voice_note_row};
use crate::ui::scroll_load::{loading_row, scrolled_near_end};
use crate::ui::settings_window::rows::{ROW_CAPTION_SIZE, ROW_TITLE_SIZE, card, card_note};
use crate::ui::shell::{DialogKind, QiroShell, dialog_title, one_shot_dialog_content};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::channel_feed::{
    FeedCategory, FeedPost, FeedPrefs, MAX_CATEGORIES, MAX_NAME, MAX_POSTS, MAX_SOURCES, PAGE,
    Rest, load_feed_prefs, save_feed_prefs,
};
use qiro::ids::{AccountKey, ChatId, MessageId};
use qiro::lang::{keys, tr, tr_with};
use qiro::settings::{AccountPaths, safe_app_root};
use qiro::telegram::envelope::MessageContent;

/// Mokagram's card radius and userpic, and the feed's width.
const FEED_RADIUS: f32 = 22.;
const FEED_USERPIC: f32 = 40.;
pub(super) const FEED_WIDTH: f32 = 720.;
/// A post's picture: how wide the card leaves it, and how tall it may be.
const PICTURE_WIDTH: f32 = 632.;
const PICTURE_HEIGHT: (f32, f32) = (120., 380.);
const PICTURE_RADIUS: f32 = 14.;
/// The chats the category box lists at once; the search reaches the rest.
const LISTED: usize = 60;

/// The open feed: whose categories, which one is picked and how much of the
/// list is wanted.
pub(in crate::ui) struct FeedView {
    account: AccountKey,
    pub(super) prefs: FeedPrefs,
    /// `None` is every channel of the chat list.
    picked: Option<usize>,
    limit: usize,
    pub(super) scroll: ScrollHandle,
}

impl FeedView {
    fn category(&self) -> Option<&FeedCategory> {
        self.prefs.categories.get(self.picked?)
    }
}

/// The box that makes a category (`index` is `None`) or changes one.
pub(in crate::ui) struct FeedEdit {
    index: Option<usize>,
    name: Entity<InputState>,
    search: Entity<InputState>,
    sources: Vec<i64>,
}

fn feed_paths(account: &AccountKey) -> Option<AccountPaths> {
    safe_app_root().map(|root| AccountPaths::for_root(&root, account))
}

impl QiroApp {
    pub(in crate::ui) fn open_feed(&mut self, cx: &mut Context<Self>) {
        let Some(account) = self.session().map(|session| session.account.clone()) else {
            return;
        };
        let prefs = feed_paths(&account)
            .map(|paths| load_feed_prefs(&paths))
            .unwrap_or_default();
        self.forget_feed_pages();
        self.open_extras_page(
            ExtrasPage::Feed(FeedView {
                account,
                prefs,
                picked: None,
                limit: PAGE,
                scroll: ScrollHandle::new(),
            }),
            cx,
        );
    }

    fn feed_view(&self) -> Option<&FeedView> {
        match &self.message_ui.extras_page {
            Some(ExtrasPage::Feed(view)) => Some(view),
            _ => None,
        }
    }

    pub(super) fn feed_view_mut(&mut self) -> Option<&mut FeedView> {
        match &mut self.message_ui.extras_page {
            Some(ExtrasPage::Feed(view)) => Some(view),
            _ => None,
        }
    }

    /// The pages held are dropped, so the list is asked for anew.
    fn forget_feed_pages(&mut self) {
        if let Some(session) = self.session_mut() {
            session.chat_list.feed.clear();
        }
    }

    fn feed_sources(&self, view: &FeedView) -> Vec<ChatId> {
        match view.category() {
            Some(category) => category.sources.iter().map(|id| ChatId(*id)).collect(),
            None => self
                .session()
                .map(|session| session.feed_channels())
                .unwrap_or_default(),
        }
    }

    fn pick_feed_category(&mut self, picked: Option<usize>, cx: &mut Context<Self>) {
        if let Some(view) = self.feed_view_mut() {
            view.picked = picked;
            view.limit = PAGE;
            view.scroll.set_offset(point(px(0.), px(0.)));
        }
        cx.notify();
    }

    fn refresh_feed(&mut self, cx: &mut Context<Self>) {
        self.forget_feed_pages();
        let picked = self.feed_view().and_then(|view| view.picked);
        self.pick_feed_category(picked, cx);
    }

    /// Run by the frame while the feed is open: asks for the pages the list
    /// waits for and the pictures it shows, and lets it grow near its end.
    pub(in crate::ui) fn feed_upkeep(&mut self, cx: &mut Context<Self>) {
        // A demo has nothing to ask.
        if self.live.is_none() {
            return;
        }
        let Some((view, session)) = self.feed_view().zip(self.session()) else {
            return;
        };
        let plan = session.feed_plan(&self.feed_sources(view), view.limit);
        let grow = plan.rest == Rest::More
            && view.limit < MAX_POSTS
            && plan.posts.len() == view.limit
            && scrolled_near_end(&view.scroll);
        let pictures: Vec<_> = plan
            .posts
            .iter()
            .filter_map(|post| match post.media.as_ref()? {
                MessageContent::Photo(photo) => Some(photo.notification_size()?.file_id),
                _ => None,
            })
            .filter(|file| session.should_download(*file))
            .collect();
        if let Some(live) = self.live.as_mut() {
            live.driver.download_thumbnails(&pictures);
            for chat in plan.ask {
                // Not sent: the source is marked failed and the note shows.
                let _ = live.driver.fetch_feed_page(chat);
            }
        }
        if grow {
            if let Some(view) = self.feed_view_mut() {
                view.limit = (view.limit + PAGE).min(MAX_POSTS);
            }
            cx.notify();
        }
    }

    fn feed_header(&self, view: &FeedView, cx: &mut Context<Self>) -> AnyElement {
        let mut chips = div()
            .flex()
            .flex_1()
            .min_w_0()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .child(self.filter_chip(
                "feed-all",
                tr(keys::Q_EXTRAS_FEED_ALL),
                view.category().is_none(),
                |this, _, cx| this.pick_feed_category(None, cx),
                cx,
            ));
        for (index, category) in view.prefs.categories.iter().enumerate() {
            chips = chips.child(self.filter_chip(
                ("feed-category", index),
                &category.name,
                view.picked == Some(index),
                move |this, _, cx| this.pick_feed_category(Some(index), cx),
                cx,
            ));
        }
        let tool = |id: &'static str, icon, label| {
            Button::new(id)
                .icon(icon)
                .ghost()
                .small()
                .rounded_full()
                .tooltip(label)
        };
        div()
            .flex()
            .items_start()
            .gap(px(8.))
            .child(chips)
            .when(view.prefs.categories.len() < MAX_CATEGORIES, |row| {
                row.child(
                    tool("feed-new", IconName::Plus, tr(keys::Q_EXTRAS_FEED_NEW)).on_click(
                        cx.listener(|this, _, window, cx| this.open_feed_edit(None, window, cx)),
                    ),
                )
            })
            .when(view.category().is_some(), |row| {
                let picked = view.picked;
                row.child(
                    tool("feed-edit", IconName::Pencil, tr(keys::Q_EXTRAS_FEED_EDIT)).on_click(
                        cx.listener(move |this, _, window, cx| {
                            this.open_feed_edit(picked, window, cx);
                        }),
                    ),
                )
            })
            .child(
                tool(
                    "feed-refresh",
                    IconName::RefreshCw,
                    tr(keys::Q_EXTRAS_FEED_REFRESH),
                )
                .on_click(cx.listener(|this, _, _, cx| this.refresh_feed(cx))),
            )
            .into_any_element()
    }

    fn feed_picture(&self, post: &FeedPost, cx: &App) -> Option<AnyElement> {
        let MessageContent::Photo(photo) = post.media.as_ref()? else {
            return None;
        };
        let session = self.session()?;
        let path = photo_display_path(photo, &session.media.files, &self.media_display_roots());
        let mini = photo.minithumbnail.as_ref().filter(|m| !m.data.is_empty());
        let source = match (path, mini) {
            (Some(path), _) => img(path),
            (None, Some(mini)) => img(crate::ui::mini_image::mini_image(mini)),
            (None, None) => return None,
        };
        let ratio = photo
            .largest_size()
            .filter(|size| size.width > 0)
            .map_or(1., |size| size.height as f32 / size.width as f32);
        Some(
            div()
                .w_full()
                .h(px(
                    (PICTURE_WIDTH * ratio).clamp(PICTURE_HEIGHT.0, PICTURE_HEIGHT.1)
                ))
                .rounded(px(PICTURE_RADIUS))
                .clip_rounded()
                .bg(cx.theme().muted)
                .child(source.size_full().object_fit(ObjectFit::Cover))
                .into_any_element(),
        )
    }

    /// The post's voice message, played here. Its text is asked for in the
    /// chat, where the message is loaded.
    fn feed_voice(&self, post: &FeedPost, cx: &mut Context<Self>) -> Option<AnyElement> {
        let MessageContent::VoiceNote(note) = post.media.as_ref()? else {
            return None;
        };
        let media = &self.session()?.media;
        let message = MessageId(post.message);
        let seek = self.seek_bar_view(post.chat, message, f64::from(note.duration));
        let row = voice_note_row(
            post.chat,
            message,
            false,
            note,
            &media.files,
            &media.downloads,
            &seek,
            BubbleRoom::wide(true),
            0,
            false,
            cx,
        );
        // Message ids repeat between chats, and the row's own id is one.
        let id = SharedString::from(format!("feed-voice-{}-{}", post.chat.0, post.message));
        Some(div().id(id).child(row).into_any_element())
    }

    fn feed_card(&self, post: FeedPost, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let (chat, message) = (post.chat, MessageId(post.message));
        let title = self
            .session()
            .and_then(|session| session.chats.get(&chat.0))
            .map(|chat| chat.title.clone())
            .unwrap_or_default();
        let picture = self.feed_picture(&post, cx);
        let voice = self.feed_voice(&post, cx);
        card(cx)
            .rounded(px(FEED_RADIUS))
            .p(px(20.))
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(self.community_chat_avatar(chat.0, &title, FEED_USERPIC))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(ROW_TITLE_SIZE)
                            .font_semibold()
                            .truncate()
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(ROW_CAPTION_SIZE)
                            .text_color(muted)
                            .flex_none()
                            .child(qiro::extras::feed_date(post.date)),
                    ),
            )
            .children(picture)
            .children(voice)
            .when(!post.text.is_empty(), |card| {
                card.child(
                    div()
                        .text_size(ROW_TITLE_SIZE)
                        .line_clamp(8)
                        .child(post.text),
                )
            })
            .child(
                div()
                    .id(SharedString::from(format!(
                        "extras-feed-{}-{}",
                        chat.0, message.0
                    )))
                    .role(gpui_kit::Role::Link)
                    .aria_label(tr(keys::REPLY_SHOW_IN_CHAT))
                    .tab_index(0)
                    .cursor_pointer()
                    .text_size(ROW_TITLE_SIZE)
                    .text_color(cx.theme().link)
                    .hover(|style| style.underline())
                    .child(tr(keys::REPLY_SHOW_IN_CHAT))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.close_extras_page(cx);
                        this.close_kit_dialog_if_done(DialogKind::ExtrasPage, window, cx);
                        this.go_to_message_in(chat, message, window, cx);
                    })),
            )
            .into_any_element()
    }

    pub(super) fn extras_feed_body(&self, view: &FeedView, cx: &mut Context<Self>) -> AnyElement {
        let sources = self.feed_sources(view);
        let Some(session) = self.session() else {
            return div().into_any_element();
        };
        let plan = session.feed_plan(&sources, view.limit);
        let failed = session.feed_failed(&sources);
        let waiting = plan.rest == Rest::Pages;
        let empty = plan.posts.is_empty() && !waiting;
        let cards: Vec<_> = plan
            .posts
            .into_iter()
            .map(|post| self.feed_card(post, cx))
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(self.feed_header(view, cx))
            .when(failed, |body| {
                body.child(card_note(tr(keys::Q_EXTRAS_FEED_FAILED), cx))
            })
            .when(empty, |body| {
                let text = if view.category().is_some() {
                    keys::Q_EXTRAS_FEED_CATEGORY_EMPTY
                } else {
                    keys::Q_EXTRAS_FEED_EMPTY
                };
                body.child(
                    empty_state("extras-feed-empty", IconName::List, tr(text), cx).pb(px(72.)),
                )
            })
            .children(cards)
            .when(waiting && self.live.is_some(), |body| {
                body.child(loading_row("extras-feed-loading", cx))
            })
            .when(!empty && !waiting && view.category().is_none(), |body| {
                body.child(card_note(tr(keys::Q_EXTRAS_FEED_NOTE), cx))
            })
            .into_any_element()
    }

    pub(super) fn open_feed_edit(
        &mut self,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let held = index
            .and_then(|index| self.feed_view()?.prefs.categories.get(index))
            .cloned()
            .unwrap_or_default();
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(tr(keys::Q_EXTRAS_FEED_NAME))
                .default_value(held.name)
        });
        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(tr(keys::Q_EXTRAS_SECTION_SEARCH))
                .search_field()
        });
        for input in [&name, &search] {
            cx.subscribe_in(input, window, |_, _, event: &InputEvent, _, cx| {
                if let InputEvent::Change = event {
                    cx.notify();
                }
            })
            .detach();
        }
        name.update(cx, |name, cx| name.focus(window, cx));
        self.message_ui.feed_edit = Some(FeedEdit {
            index,
            name,
            search,
            sources: held.sources,
        });
        cx.notify();
    }

    fn close_feed_edit(&mut self, cx: &mut Context<Self>) {
        self.message_ui.feed_edit = None;
        cx.notify();
    }

    fn toggle_feed_source(&mut self, chat: i64, cx: &mut Context<Self>) {
        if let Some(edit) = self.message_ui.feed_edit.as_mut() {
            if let Some(at) = edit.sources.iter().position(|id| *id == chat) {
                edit.sources.remove(at);
            } else if edit.sources.len() < MAX_SOURCES {
                edit.sources.push(chat);
            }
        }
        cx.notify();
    }

    /// The category as typed and ticked, when it can be saved.
    fn feed_edit_result(&self, cx: &App) -> Option<FeedCategory> {
        let edit = self.message_ui.feed_edit.as_ref()?;
        let name: String = edit
            .name
            .read(cx)
            .value()
            .trim()
            .chars()
            .take(MAX_NAME)
            .collect();
        (!name.is_empty() && !edit.sources.is_empty()).then(|| FeedCategory {
            name,
            sources: edit.sources.clone(),
        })
    }

    /// Save the box's category, or delete it (`category` is `None`), and
    /// return to the feed.
    fn finish_feed_edit(
        &mut self,
        category: Option<FeedCategory>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let index = self.message_ui.feed_edit.as_ref().and_then(|e| e.index);
        if let Some(view) = self.feed_view_mut() {
            let list = &mut view.prefs.categories;
            let picked = match (index.filter(|at| *at < list.len()), category) {
                (Some(at), Some(category)) => {
                    if let Some(held) = list.get_mut(at) {
                        *held = category;
                    }
                    Some(at)
                }
                (Some(at), None) => {
                    list.remove(at);
                    None
                }
                (None, Some(category)) => {
                    list.push(category);
                    Some(list.len() - 1)
                }
                (None, None) => None,
            };
            if let Some(paths) = feed_paths(&view.account) {
                save_feed_prefs(&paths, &view.prefs);
            }
            self.pick_feed_category(picked, cx);
        }
        self.close_feed_edit(cx);
        self.close_kit_dialog_if_done(DialogKind::FeedCategory, window, cx);
    }

    fn feed_edit_body(&self, edit: &FeedEdit, cx: &mut Context<Self>) -> AnyElement {
        let query = edit.search.read(cx).value().trim().to_lowercase();
        let chats: Vec<(i64, String)> = self
            .session()
            .map(|session| {
                let title = |id: &i64| Some((*id, session.chats.get(id)?.title.clone()));
                // The chosen ones first, also when a chat left the list.
                edit.sources
                    .iter()
                    .filter_map(title)
                    .chain(
                        session
                            .ordered_chats()
                            .into_iter()
                            .filter(|chat| !edit.sources.contains(&chat.id.0))
                            .map(|chat| (chat.id.0, chat.title.clone())),
                    )
                    .filter(|(_, title)| title.to_lowercase().contains(&query))
                    .take(LISTED)
                    .collect()
            })
            .unwrap_or_default();
        let rows: Vec<_> = chats
            .into_iter()
            .map(|(id, title)| {
                self.peer_pick_row(
                    ("feed-source", id.unsigned_abs()),
                    id,
                    title,
                    edit.sources.contains(&id),
                    cx.listener(move |this, _: &bool, _, cx| this.toggle_feed_source(id, cx)),
                    cx,
                )
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(Input::new(&edit.name).aria_label(tr(keys::Q_EXTRAS_FEED_NAME)))
            .child(Input::new(&edit.search).aria_label(tr(keys::Q_EXTRAS_SECTION_SEARCH)))
            .child(card_note(
                &tr_with(
                    keys::Q_EXTRAS_FEED_PICK,
                    &[
                        ("max", &MAX_SOURCES.to_string()),
                        ("count", &edit.sources.len().to_string()),
                    ],
                ),
                cx,
            ))
            .children(rows)
            .into_any_element()
    }

    fn build_feed_edit_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::FeedCategory, |this, _, cx| {
                this.close_feed_edit(cx);
            });
        app.update(cx, |this, cx| {
            let Some(edit) = &this.message_ui.feed_edit else {
                return dialog.on_close(on_close);
            };
            let title = if edit.index.is_some() {
                keys::Q_EXTRAS_FEED_EDIT
            } else {
                keys::Q_EXTRAS_FEED_NEW
            };
            let body = this.feed_edit_body(edit, cx);
            let ready = this.feed_edit_result(cx).is_some();
            let footer = div()
                .flex()
                .items_center()
                .gap_2()
                .when(edit.index.is_some(), |row| {
                    row.child(
                        Button::new("feed-delete")
                            .label(tr(keys::BOX_DELETE))
                            .danger()
                            .ghost()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.finish_feed_edit(None, window, cx);
                            })),
                    )
                })
                .child(div().flex_1())
                .child(
                    Button::new("feed-cancel")
                        .label(tr(keys::CANCEL))
                        .ghost()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.close_feed_edit(cx);
                            this.close_kit_dialog_if_done(DialogKind::FeedCategory, window, cx);
                        })),
                )
                .child(
                    Button::new("feed-save")
                        .label(tr(keys::SETTINGS_SAVE))
                        .primary()
                        .disabled(!ready)
                        .on_click(cx.listener(|this, _, window, cx| {
                            if let Some(category) = this.feed_edit_result(cx) {
                                this.finish_feed_edit(Some(category), window, cx);
                            }
                        })),
                );
            dialog
                .overlay(true)
                .title(dialog_title(tr(title)))
                .content(one_shot_dialog_content(body))
                .footer(footer)
                .on_close(on_close)
        })
    }
}

crate::ui::shell::register_dialogs! {
    // Over the feed, which it returns to.
    FeedCategory => DialogSpec::new(
        5469,
        |app| app.message_ui.feed_edit.is_some(),
        QiroApp::build_feed_edit_dialog,
    )
    .per_window()
    .close(|app, _, cx| app.close_feed_edit(cx)),
}
