//! The media previews of a bot: a page of its profile with the pictures and
//! clips of its mini app, by language for the bot's owner (Telegram
//! Desktop's `info_profile_bot_media_previews`).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::image_budget;
use super::profile_stories::{TILE_GAP, chip, moved_to};
use super::status_note::StatusNote;
use gpui_kit::TestSupportExt;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::connect::{ConnectDriver, ConnectSendError, LiveSender};
use qiro::ids::{ChatId, FileId, MessageId};
use qiro::lang::{keys, tr, tr_with, trn};
use qiro::local_path::sandboxed_display_path;
use qiro::media_viewer::{MediaViewerItem, MediaViewerKind};
use qiro::state::{
    BotPreview, BotPreviews, InfoPanelTarget, PreviewsMode, PreviewsStage, story_thumbs,
};
use qiro::telegram::envelope::StoryContentView;
use std::path::PathBuf;

/// The proportions of a story tile, shared with the previews.
const TILE_RATIO: f32 = 1. / 1.46;
/// The frame a tile's picture is decoded for (three across a profile).
const TILE_SIZE: (f32, f32) = (150., 219.);

/// A preview being dragged to another place.
#[derive(Debug, Clone)]
struct PreviewDrag {
    file: FileId,
    picture: Option<PathBuf>,
}

impl Render for PreviewDrag {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(TILE_SIZE.0 / 2.))
            .aspect_ratio(TILE_RATIO)
            .rounded(px(8.))
            .clip_rounded()
            .bg(cx.theme().secondary)
            .shadow_md()
            .opacity(0.9)
            .children(self.picture.as_ref().map(|path| {
                img(image_budget::sized_media(
                    path,
                    (px(TILE_SIZE.0), px(TILE_SIZE.1)),
                    None,
                    image_budget::Fit::Cover,
                ))
                .size_full()
                .object_fit(ObjectFit::Cover)
            }))
    }
}

/// The dark plate of a video's length or a pin, over the picture.
pub(super) fn tile_badge() -> Div {
    div()
        .absolute()
        .rounded(px(4.))
        .bg(gpui_kit::black().opacity(0.45))
        .text_color(gpui_kit::white())
        .text_size(px(11.))
        .line_height(px(16.))
}

/// A video's length, `None` for a picture.
fn length(content: &StoryContentView) -> Option<String> {
    match content {
        StoryContentView::Video { duration_secs, .. } => Some(qiro::story_cover::time_label(
            i64::from(*duration_secs) * 1000,
        )),
        _ => None,
    }
}

/// The viewer's items for the previews: they belong to no message.
fn viewer_items(bot: i64, items: &[BotPreview]) -> Vec<MediaViewerItem> {
    items
        .iter()
        .map(|item| {
            let (thumbs, ..) = story_thumbs(&item.content);
            let video = matches!(item.content, StoryContentView::Video { .. });
            let (kind, display, size) = if video {
                (MediaViewerKind::Video, thumbs, None)
            } else {
                let largest = match &item.content {
                    StoryContentView::Photo { sizes } => {
                        sizes.iter().find(|size| size.file_id == item.file)
                    }
                    _ => None,
                };
                let mut display = vec![item.file];
                display.extend(thumbs.into_iter().filter(|id| *id != item.file));
                (
                    MediaViewerKind::Photo,
                    display,
                    largest.map(|size| (size.width, size.height)),
                )
            };
            MediaViewerItem {
                group: None,
                file_name: None,
                chat_id: ChatId(bot),
                message_id: MessageId(i64::from(item.file.0)),
                kind,
                download_file_id: display.first().copied().unwrap_or(item.file),
                display_file_ids: display,
                play_file_id: video.then_some(item.file),
                duration_secs: match &item.content {
                    StoryContentView::Video { duration_secs, .. } => Some(*duration_secs),
                    _ => None,
                },
                mime_type: video.then(|| "video/mp4".to_string()),
                start_timestamp: None,
                caption: String::new(),
                caption_entities: Vec::new(),
                duration_label: length(&item.content),
                quality_options: Vec::new(),
                natural_size: size,
            }
        })
        .collect()
}

fn text_line(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .w_full()
        .text_center()
        .text_size(px(13.))
        .line_height(px(18.))
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

fn title_line(text: &'static str) -> Div {
    div()
        .w_full()
        .text_center()
        .text_size(px(17.))
        .line_height(px(22.))
        .font_semibold()
        .child(text)
}

impl QiroApp {
    /// One picture of a grid as a rounded tile, with a video's length.
    pub(super) fn media_tile(
        &self,
        content: Option<&StoryContentView>,
        cx: &mut Context<Self>,
    ) -> Div {
        let picture = content.and_then(|content| {
            let (_, width, height) = story_thumbs(content);
            let path = self.media_tile_path(content)?;
            Some(
                img(image_budget::sized_media(
                    &path,
                    (px(TILE_SIZE.0), px(TILE_SIZE.1)),
                    Some((width, height)),
                    image_budget::Fit::Cover,
                ))
                .size_full()
                .rounded(px(8.))
                .object_fit(ObjectFit::Cover),
            )
        });
        div()
            .relative()
            .w_full()
            .aspect_ratio(TILE_RATIO)
            .rounded(px(8.))
            .bg(cx.theme().secondary)
            .children(picture)
            .children(content.and_then(length).map(|length| {
                tile_badge()
                    .bottom(px(3.))
                    .right(px(3.))
                    .px(px(6.))
                    .child(length)
            }))
    }

    /// The best thumbnail on disk.
    pub(super) fn media_tile_path(&self, content: &StoryContentView) -> Option<PathBuf> {
        let session = self.session()?;
        let roots = self.media_display_roots();
        story_thumbs(content).0.iter().find_map(|thumb| {
            let file = session.media.files.get(&thumb.0)?;
            sandboxed_display_path(file.usable_path()?, &roots)
        })
    }

    /// "Preview" on a bot's profile.
    pub(super) fn bot_previews_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(InfoPanelTarget::User(bot)) = self.shown_info_target() else {
            return None;
        };
        self.session()?.has_bot_previews(bot).then(|| {
            super::pressable::profile_row(
                "info-bot-previews",
                IconName::Image,
                tr(keys::BOT_MEDIA_PREVIEWS),
                false,
                cx,
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_info_panel_target(InfoPanelTarget::BotPreviews(bot), window, cx);
            }))
            .test_support()
            .into_any_element()
        })
    }

    fn open_previews(&self, bot: i64) -> Option<&BotPreviews> {
        self.session()?.bots.previews.of(bot)
    }

    /// The previews on the open page, for a change of what a press does.
    fn with_previews(
        &mut self,
        bot: i64,
        change: impl FnOnce(&mut BotPreviews),
        cx: &mut Context<Self>,
    ) {
        if let Some(open) = self
            .session_mut()
            .and_then(|session| session.bots.previews.open.as_mut())
            .filter(|open| open.of.bot_user_id == bot)
        {
            change(open);
        }
        cx.notify();
    }

    fn send_previews(
        &mut self,
        send: impl FnOnce(&mut ConnectDriver<LiveSender>) -> Result<(), ConnectSendError>,
        cx: &mut Context<Self>,
    ) {
        let sent = self
            .live
            .as_mut()
            .is_some_and(|live| send(&mut live.driver).is_ok());
        if !sent {
            self.set_note(StatusNote::error(tr(keys::BOT_MEDIA_PREVIEWS_SAVE_FAILED)));
        }
        cx.notify();
    }

    /// The page: the languages, the grid and what can be done with it.
    pub(super) fn bot_previews_page(&self, bot: i64, cx: &mut Context<Self>) -> AnyElement {
        let Some(open) = self.open_previews(bot) else {
            return super::scroll_load::waiting_block("info-previews-waiting").into_any_element();
        };
        let mut grid = div().grid().grid_cols(3).gap(px(TILE_GAP));
        for item in &open.items {
            grid = grid.child(self.preview_tile(open, item, cx));
        }
        div()
            .flex()
            .flex_col()
            .w_full()
            .px_2()
            .children(match open.selected() {
                [] => self.preview_languages(open, cx),
                files => Some(self.preview_selection_bar(open, files, cx)),
            })
            .when(!open.items.is_empty(), |page| page.child(grid))
            .child(self.previews_footer(open, cx))
            .into_any_element()
    }

    /// Default, the languages with a list of their own, and "+ Add
    /// Language"; only for the owner, once there is a translation.
    fn preview_languages(&self, open: &BotPreviews, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !open.editable || open.languages.is_empty() {
            return None;
        }
        let bot = open.of.bot_user_id;
        let mut row = div()
            .id("bot-previews-languages")
            .flex()
            .gap(px(4.))
            .overflow_x_scroll()
            .pt(px(8.))
            .pb(px(10.))
            .role(Role::TabList);
        for code in std::iter::once(String::new()).chain(open.languages.iter().cloned()) {
            let name = if code.is_empty() {
                tr(keys::BOT_LANGUAGES_DEFAULT).to_string()
            } else {
                qiro::translate::language_native_name(&code)
            };
            row = row.child(
                chip(
                    SharedString::from(format!("bot-previews-language-{code}")),
                    name,
                    code == open.of.language,
                    cx,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.show_previews_language(bot, &code, cx);
                }))
                .test_support(),
            );
        }
        Some(
            row.child(
                chip(
                    "bot-previews-language-add",
                    format!("+ {}", tr(keys::BOT_LANGUAGES_ADD)),
                    false,
                    cx,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_bot_language_chooser(window, cx);
                })),
            )
            .into_any_element(),
        )
    }

    fn show_previews_language(&mut self, bot: i64, code: &str, cx: &mut Context<Self>) {
        if self.live.is_some() {
            self.send_previews(|driver| driver.show_bot_previews_language(code), cx);
        } else {
            self.with_previews(
                bot,
                |open| {
                    open.switch_language(code);
                },
                cx,
            );
        }
    }

    /// The language picked in the chooser: its (still empty) list opens.
    pub(super) fn add_previews_language(&mut self, code: &str, cx: &mut Context<Self>) {
        if let Some(InfoPanelTarget::BotPreviews(bot)) = self.shown_info_target() {
            self.show_previews_language(bot, code, cx);
        }
    }

    /// How many are marked, Delete, and a way out.
    fn preview_selection_bar(
        &self,
        open: &BotPreviews,
        files: &[FileId],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let bot = open.of.bot_user_id;
        let count = i32::try_from(files.len()).unwrap_or(i32::MAX);
        let files = files.to_vec();
        div()
            .flex()
            .items_center()
            .gap_1()
            .pb(px(8.))
            .child(
                Button::new("bot-previews-unselect")
                    .icon(IconName::X)
                    .ghost()
                    .rounded_full()
                    .accessibility_label(tr(keys::CANCEL))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.with_previews(bot, |open| open.mode = PreviewsMode::Opens, cx);
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .font_semibold()
                    .child(trn(keys::BOT_MEDIA_PREVIEWS_COUNT, count)),
            )
            .child(
                Button::new("bot-previews-delete")
                    .icon(IconName::Trash)
                    .ghost()
                    .rounded_full()
                    .disabled(!open.can_delete())
                    .accessibility_label(tr(keys::BOX_DELETE))
                    .on_click(cx.listener(move |_, _, window, cx| {
                        ask_delete(&cx.entity(), files.clone(), false, window, cx);
                    })),
            )
            .into_any_element()
    }

    /// One preview: a press opens or marks it, a drag moves it.
    fn preview_tile(
        &self,
        open: &BotPreviews,
        item: &BotPreview,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let bot = open.of.bot_user_id;
        let file = item.file;
        let marked = open.selected().contains(&file);
        let selecting = !open.selected().is_empty();
        let ring = cx.theme().primary;
        let tile = self
            .media_tile(Some(&item.content), cx)
            .id(("bot-preview", u64::from(file.0.unsigned_abs())))
            .role(Role::Button)
            .aria_label(tr(keys::BOT_MEDIA_PREVIEWS))
            .tab_index(0)
            .hover(|style| style.opacity(0.9));
        if open.reordering() {
            let drag = PreviewDrag {
                file,
                picture: self.media_tile_path(&item.content),
            };
            return tile
                .cursor_grab()
                .on_drag(drag, |drag, _, _, cx| cx.new(|_| drag.clone()))
                .drag_over::<PreviewDrag>(|style, _, _, _| style.opacity(0.5))
                .on_drop(cx.listener(move |this, drag: &PreviewDrag, _, cx| {
                    this.drop_preview(bot, drag.file, file, cx);
                }))
                .test_support()
                .into_any_element();
        }
        let tile = tile
            .cursor_pointer()
            .when(selecting, |tile| {
                tile.child(
                    div()
                        .absolute()
                        .top(px(6.))
                        .right(px(6.))
                        .size(px(20.))
                        .rounded_full()
                        .border_2()
                        .border_color(gpui_kit::white())
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(gpui_kit::white())
                        .when(marked, |mark| {
                            mark.bg(ring)
                                .child(Icon::new(IconName::Check).size(px(12.)))
                        }),
                )
            })
            .on_click(cx.listener(move |this, _, _, cx| this.press_preview(bot, file, cx)));
        if !open.can_change() {
            return tile.test_support().into_any_element();
        }
        let app = cx.weak_entity();
        let several = open.items.len() > 1;
        // The menu stays on the tile, so its probe is outside of it.
        div()
            .id(("bot-preview-menu", u64::from(file.0.unsigned_abs())))
            .child(tile.test_support())
            .context_menu(move |menu, _, _| tile_menu(menu, &app, bot, file, several))
            .into_any_element()
    }

    fn press_preview(&mut self, bot: i64, file: FileId, cx: &mut Context<Self>) {
        let Some(open) = self.open_previews(bot) else {
            return;
        };
        if open.selected().is_empty() {
            let index = open.items.iter().position(|item| item.file == file);
            let items = viewer_items(bot, &open.items);
            if let Some(index) = index {
                self.open_loose_viewer(items, index, cx);
            }
        } else if open.stage == PreviewsStage::Ready {
            self.with_previews(bot, |open| open.toggle_selected(file), cx);
        }
    }

    /// A drop moves the preview at once and saves the order.
    fn drop_preview(&mut self, bot: i64, moved: FileId, over: FileId, cx: &mut Context<Self>) {
        let order = self
            .open_previews(bot)
            .filter(|open| open.reordering())
            .and_then(|open| moved_to(&open.files(), moved, over));
        let Some(order) = order else {
            return;
        };
        self.with_previews(bot, |open| open.set_order(&order), cx);
        self.send_previews(|driver| driver.save_bot_previews_order(), cx);
    }

    /// What is under the grid: the state of the list, then what it is for
    /// and what can be added.
    fn previews_footer(&self, open: &BotPreviews, cx: &mut Context<Self>) -> AnyElement {
        let bot = open.of.bot_user_id;
        let empty = open.items.is_empty();
        let column = || {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.))
                .px(px(24.))
                .pb(px(16.))
                .pt(px(if empty { 56. } else { 16. }))
        };
        match &open.stage {
            PreviewsStage::Stale | PreviewsStage::Loading { .. } if empty => {
                return super::scroll_load::waiting_block("info-previews-waiting")
                    .into_any_element();
            }
            PreviewsStage::Failed => {
                return column()
                    .child(text_line(tr(keys::BOT_MEDIA_PREVIEWS_LOAD_FAILED), cx))
                    .child(
                        Button::new("bot-previews-retry")
                            .label(tr(keys::BOT_DOWNLOAD_RETRY))
                            .primary()
                            .rounded_full()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.send_previews(|driver| driver.reload_bot_previews(), cx);
                            })),
                    )
                    .into_any_element();
            }
            PreviewsStage::Uploading { .. } => {
                return column()
                    .child(gpui_kit::component::spinner::Spinner::new())
                    .child(text_line(tr(keys::BOT_MEDIA_PREVIEWS_UPLOADING), cx))
                    .into_any_element();
            }
            PreviewsStage::Deleting { .. } => {
                return column()
                    .child(text_line(tr(keys::BOT_MEDIA_PREVIEWS_SAVING), cx))
                    .into_any_element();
            }
            _ => {}
        }
        if open.reordering() {
            let saving = open.stage != PreviewsStage::Ready;
            return column()
                .child(text_line(
                    tr(if saving {
                        keys::BOT_MEDIA_PREVIEWS_SAVING
                    } else {
                        keys::BOT_MEDIA_PREVIEWS_REORDER_HINT
                    }),
                    cx,
                ))
                .child(
                    Button::new("bot-previews-done")
                        .label(tr(keys::BOX_DONE))
                        .primary()
                        .rounded_full()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.with_previews(bot, |open| open.mode = PreviewsMode::Opens, cx);
                        })),
                )
                .into_any_element();
        }
        if !open.selected().is_empty() {
            return div().into_any_element();
        }
        if !open.editable {
            return if empty {
                column()
                    .child(title_line(tr(keys::BOT_MEDIA_PREVIEWS_EMPTY)))
                    .into_any_element()
            } else {
                div().into_any_element()
            };
        }
        let limit = self
            .session()
            .map_or(0, |session| session.bots.previews.limit);
        let general = open.general();
        let footer = if empty && general {
            column()
                .child(title_line(tr(keys::BOT_MEDIA_PREVIEWS_EMPTY)))
                .child(text_line(
                    trn(
                        keys::BOT_MEDIA_PREVIEWS_INTRO,
                        i32::try_from(limit).unwrap_or(i32::MAX),
                    ),
                    cx,
                ))
        } else if general {
            column().child(text_line(tr(keys::BOT_MEDIA_PREVIEWS_GENERAL_ABOUT), cx))
        } else {
            column().child(text_line(
                tr_with(
                    keys::BOT_MEDIA_PREVIEWS_LANGUAGE_ABOUT,
                    &[(
                        "language",
                        &qiro::translate::language_native_name(&open.of.language),
                    )],
                ),
                cx,
            ))
        };
        footer
            .when(open.can_add(limit), |footer| {
                footer.child(
                    div().pt(px(8.)).child(
                        Button::new("bot-previews-add")
                            .label(tr(keys::BOT_MEDIA_PREVIEWS_ADD))
                            .primary()
                            .rounded_full()
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.pick_preview(bot, None, cx)),
                            ),
                    ),
                )
            })
            .when(general && !empty, |footer| {
                footer.child(
                    Button::new("bot-previews-add-language")
                        .label(tr(keys::BOT_LANGUAGES_ADD))
                        .link()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_bot_language_chooser(window, cx);
                        })),
                )
            })
            .when(!general && empty, |footer| {
                footer.child(
                    Button::new("bot-previews-delete-language")
                        .label(tr(keys::BOT_MEDIA_PREVIEWS_DELETE_LANGUAGE))
                        .link()
                        .on_click(cx.listener(|_, _, window, cx| {
                            ask_delete(&cx.entity(), Vec::new(), true, window, cx);
                        })),
                )
            })
            .into_any_element()
    }

    /// The page's ⋮ in the header of the modal or the side column.
    pub(super) fn bot_previews_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(InfoPanelTarget::BotPreviews(bot)) = self.shown_info_target() else {
            return None;
        };
        let open = self.open_previews(bot)?;
        let translation = !open.general();
        let files = open.files();
        let count = files.len();
        if !open.can_change() || (count == 0 && !translation) {
            return None;
        }
        let limit = self.session()?.bots.previews.limit;
        let can_add = open.can_add(limit);
        let app = cx.weak_entity();
        Some(
            Button::new("bot-previews-more")
                .accessibility_label(tr(keys::PROFILE_ACTION_SHORT_MORE))
                .icon(IconName::EllipsisVertical)
                .ghost()
                .rounded_full()
                .dropdown_menu(move |mut menu, _, _| {
                    if can_add {
                        let app = app.clone();
                        menu = menu.item(
                            PopupMenuItem::new(tr(keys::BOT_MEDIA_PREVIEWS_ADD))
                                .icon(IconName::Plus)
                                .on_click(move |_, _, cx| {
                                    let _ =
                                        app.update(cx, |this, cx| this.pick_preview(bot, None, cx));
                                }),
                        );
                    }
                    if count > 1 {
                        menu = menu.item(reorder_item(&app, bot));
                    }
                    if count > 0 {
                        let app = app.clone();
                        menu = menu.item(
                            PopupMenuItem::new(tr(keys::CONTEXT_SELECT_MSG))
                                .icon(IconName::CircleCheck)
                                .on_click(move |_, _, cx| {
                                    let _ = app.update(cx, |this, cx| {
                                        this.with_previews(bot, BotPreviews::select_all, cx);
                                    });
                                }),
                        );
                    }
                    if translation {
                        let (app, files) = (app.clone(), files.clone());
                        menu = menu.item(
                            PopupMenuItem::new(tr(keys::BOT_MEDIA_PREVIEWS_DELETE_LANGUAGE))
                                .icon(IconName::Trash)
                                .danger()
                                .on_click(move |_, window, cx| {
                                    if let Some(app) = app.upgrade() {
                                        ask_delete(&app, files.clone(), true, window, cx);
                                    }
                                }),
                        );
                    }
                    menu
                })
                .into_any_element(),
        )
    }

    /// Picks a photo or video to publish, in the place of `replaces`.
    fn pick_preview(&mut self, bot: i64, replaces: Option<FileId>, cx: &mut Context<Self>) {
        let Some(language) = self.open_previews(bot).map(|open| open.of.language.clone()) else {
            return;
        };
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(tr(keys::ATTACH_PHOTO_OR_VIDEO).into()),
        });
        self.spawn_screen(cx, async move |this, cx| {
            let Ok(Ok(Some(paths))) = picker.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                // The page may show another bot or language by now.
                let same = this
                    .open_previews(bot)
                    .is_some_and(|open| open.of.language == language);
                if same {
                    this.publish_preview(&path.to_string_lossy(), replaces, cx);
                }
            });
        })
        .detach();
    }

    fn publish_preview(&mut self, path: &str, replaces: Option<FileId>, cx: &mut Context<Self>) {
        let sent = self
            .live
            .as_mut()
            .is_some_and(|live| live.driver.publish_bot_preview(path, replaces).is_ok());
        if !sent {
            self.set_note(StatusNote::error(tr(
                keys::BOT_MEDIA_PREVIEWS_UPLOAD_FAILED,
            )));
        }
        cx.notify();
    }
}

fn reorder_item(app: &WeakEntity<QiroApp>, bot: i64) -> PopupMenuItem {
    let app = app.clone();
    PopupMenuItem::new(tr(keys::GIFT_COLLECTION_REORDER))
        .icon(Icon::empty().path("icons/reorder.svg"))
        .on_click(move |_, _, cx| {
            let _ = app.update(cx, |this, cx| {
                this.with_previews(bot, |open| open.mode = PreviewsMode::Reordering, cx);
            });
        })
}

/// A right click on a preview of your own bot.
fn tile_menu(
    menu: PopupMenu,
    app: &WeakEntity<QiroApp>,
    bot: i64,
    file: FileId,
    several: bool,
) -> PopupMenu {
    let (edit, select, delete) = (app.clone(), app.clone(), app.clone());
    let menu = menu
        .item(
            PopupMenuItem::new(tr(keys::CONTEXT_EDIT_MSG))
                .icon(IconName::Pencil)
                .on_click(move |_, _, cx| {
                    let _ = edit.update(cx, |this, cx| this.pick_preview(bot, Some(file), cx));
                }),
        )
        .item(
            PopupMenuItem::new(tr(keys::CONTEXT_SELECT_MSG))
                .icon(IconName::CircleCheck)
                .on_click(move |_, _, cx| {
                    let _ = select.update(cx, |this, cx| {
                        this.with_previews(bot, |open| open.toggle_selected(file), cx);
                    });
                }),
        );
    let menu = if several {
        menu.item(reorder_item(app, bot))
    } else {
        menu
    };
    menu.item(
        PopupMenuItem::new(tr(keys::BOX_DELETE))
            .icon(IconName::Trash)
            .danger()
            .on_click(move |_, window, cx| {
                if let Some(app) = delete.upgrade() {
                    ask_delete(&app, vec![file], false, window, cx);
                }
            }),
    )
}

/// "Delete these 3 previews?", or the whole translation.
fn ask_delete(
    app: &Entity<QiroApp>,
    files: Vec<FileId>,
    translation: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let app = app.downgrade();
    let text = if translation {
        tr(keys::BOT_MEDIA_PREVIEWS_DELETE_LANGUAGE_SURE).to_string()
    } else {
        trn(
            keys::BOT_MEDIA_PREVIEWS_DELETE_MANY,
            i32::try_from(files.len()).unwrap_or(i32::MAX),
        )
    };
    window.open_alert_dialog(cx, move |alert, _, _| {
        let (app, files) = (app.clone(), files.clone());
        alert
            .description(text.clone())
            .ok_text(tr(keys::BOX_DELETE))
            .ok_variant(ButtonVariant::Danger)
            .cancel_text(tr(keys::CANCEL))
            .show_cancel(true)
            .on_ok(move |_, _, cx| {
                let _ = app.update(cx, |this, cx| {
                    this.send_previews(|driver| driver.delete_bot_previews(&files), cx);
                });
                true
            })
    });
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "bot_previews_tests.rs"]
mod tests;
