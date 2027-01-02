//! The send card's previews: each photo and video message drawn the way it
//! will be sent (tdesktop's album preview in the send box), with its
//! controls on a dark pill that reads over any picture (⋮ with everything a
//! picture does, ✕ beside it), and the files as rows with a thumbnail, name
//! and size.
#![deny(clippy::indexing_slicing)]

use super::layout::{MESSAGE_GAP, TrayLayout, album_tiles, lone_picture, lone_plate};
use super::options::timer_label;
use super::spoiler::hidden_picture;
use crate::ui::app::QiroApp;
use crate::ui::composer_sends::TrayItem;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::menu::{DropdownMenu, PopupMenu, PopupMenuItem};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use gpui_kit::{black, white};
use qiro::album::{AlbumRect, layout_bounds};
use qiro::composer::{AttachmentKind, ComposerAttachment, is_gif_path, session_allows_cover};
use qiro::lang::{keys, tr, tr_with};
use qiro::telegram::requests::SelfDestructSend;

/// Rounding of a plate and of a mosaic's outer corners.
const TILE_RADIUS: f32 = 6.;
/// What stands over a picture: the controls, the length, the timer
/// (Telegram Desktop `roundedBg`, `#00000056`).
const OVER_PICTURE: f32 = 86. / 255.;
/// The corners a mosaic's tiles share with each other.
const INNER_RADIUS: f32 = 2.;
/// A file row's thumbnail.
const FILE_THUMB: f32 = 40.;

/// One thing a tile's controls do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TileAction {
    Edit(EditKind),
    /// tdesktop "Hide with spoiler", with whether it is hidden now.
    Spoiler {
        hidden: bool,
    },
    /// The cover of a video, with whether one is chosen.
    Cover {
        chosen: bool,
    },
    /// The self-destruct timer, with the one in effect.
    Timer(Option<SelfDestructSend>),
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EditKind {
    Photo,
    Video,
}

impl QiroApp {
    #[inline(never)]
    pub(super) fn send_card_media(
        &self,
        layout: &TrayLayout,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if layout.media.is_empty() {
            return None;
        }
        // One message under another, each as wide as the previews.
        let mut stack = div()
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(MESSAGE_GAP as f32));
        for message in &layout.media {
            let mut drawn: Vec<(usize, AlbumRect, (i32, i32))> = Vec::with_capacity(message.len());
            if let [index] = message.as_slice() {
                let grows = self
                    .pending_attachments()
                    .get(*index)
                    .is_some_and(|attachment| attachment.kind != AttachmentKind::Photo);
                let picture = lone_picture(self.send_card_tile_size(*index), grows);
                drawn.push((*index, lone_plate(picture), picture));
            } else {
                let sizes: Vec<(i32, i32)> = message
                    .iter()
                    .map(|index| self.send_card_tile_size(*index).unwrap_or((4, 3)))
                    .collect();
                for ((tile, index), size) in
                    album_tiles(&sizes).into_iter().zip(message).zip(&sizes)
                {
                    let picture = qiro::album::tile_picture_size(*size, (tile.width, tile.height));
                    drawn.push((*index, tile, picture));
                }
            }
            let tiles: Vec<AlbumRect> = drawn.iter().map(|(_, tile, _)| *tile).collect();
            let (width, height) = layout_bounds(&tiles);
            let first = message.first().copied().unwrap_or_default();
            let mut block = div()
                .debug_selector(move || format!("send-card-message-{first}"))
                .relative()
                .flex_none()
                .w(px(width as f32))
                .h(px(height as f32));
            for (index, tile, picture) in drawn {
                let corners = TileCorners::of(&tile, (width, height));
                block = block.child(self.send_card_tile(index, &tile, picture, corners, cx));
            }
            stack = stack.child(block);
        }
        let stars = self.pending_send().paid_stars;
        Some(
            stack
                .when(self.tray_paid_price_set(), |stack| {
                    stack.child(price_tag(stars))
                })
                .into_any_element(),
        )
    }

    /// The picture size a tile is laid out by: the photo's or the video's
    /// first frame; `None` while it is read.
    fn send_card_tile_size(&self, index: usize) -> Option<(i32, i32)> {
        let attachment = self.pending_attachments().get(index)?;
        let size = match attachment.kind {
            AttachmentKind::VideoNote => Some((1, 1)),
            AttachmentKind::Video => self
                .composer_sends
                .reads
                .previews
                .done(&attachment.path)
                .and_then(|preview| preview.frame.as_ref())
                .map(|frame| (frame.width, frame.height)),
            _ => self.tray_photo_size(attachment),
        };
        size.map(|(width, height)| {
            (
                i32::try_from(width).unwrap_or(i32::MAX),
                i32::try_from(height).unwrap_or(i32::MAX),
            )
        })
    }

    #[inline(never)]
    fn send_card_tile(
        &self,
        index: usize,
        tile: &AlbumRect,
        (dw, dh): (i32, i32),
        corners: TileCorners,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(attachment) = self.pending_attachments().get(index) else {
            return div().into_any_element();
        };
        let round = attachment.kind == AttachmentKind::VideoNote;
        let edit = self
            .send_card_tile_actions(attachment)
            .into_iter()
            .find_map(|action| match action {
                TileAction::Edit(kind) => Some(kind),
                _ => None,
            })
            .zip(self.tray_item(index));
        let reads = &self.composer_sends.reads;
        let preview = reads.previews.done(&attachment.path);
        let reading = reads.media.is_reading(&attachment.path)
            || reads.sound.is_reading(&attachment.path)
            || reads.previews.is_reading(&attachment.path);
        let picture = match attachment.kind {
            AttachmentKind::Photo if !qiro::composer::photo_needs_jpeg(attachment.photo_file()) => {
                Some(attachment.photo_file().to_path_buf())
            }
            // A chosen cover is what the chat will show, so the tile shows it.
            AttachmentKind::Video | AttachmentKind::VideoNote => {
                attachment.extras.cover.clone().or_else(|| {
                    preview
                        .and_then(|preview| preview.frame.as_ref())
                        .map(|frame| frame.path.clone())
                })
            }
            _ => None,
        };
        let badge = if attachment.sends_as_animation(
            self.pending_attachments().len(),
            self.composer_group_media_effective(),
        ) {
            Some(tr(keys::Q_OPS_GIF).to_string())
        } else {
            let duration = preview
                .and_then(|preview| preview.duration)
                .map(qiro::voice::format_voice_duration);
            match (attachment.extras.cover.is_some(), duration) {
                (true, Some(duration)) => Some(format!("{} · {duration}", tr(keys::Q_OPS_COVER))),
                (true, None) => Some(tr(keys::Q_OPS_COVER).to_string()),
                (false, duration) => duration,
            }
        };
        let fills = (dw, dh) == (tile.width, tile.height);
        let (left, top) = ((tile.width - dw) / 2, (tile.height - dh) / 2);
        // Media for a price is hidden whole (tdesktop `hasPrice()`).
        let hidden = attachment.spoiler || self.tray_paid_price_set();
        let timer = self
            .self_destruct_picker_visible()
            .then(|| self.pending_send().self_destruct)
            .flatten();
        let theme = cx.theme();
        let (muted_bg, muted_fg) = (theme.muted, theme.muted_foreground);
        let icon = match attachment.kind {
            AttachmentKind::Photo => IconName::Image,
            _ => IconName::Film,
        };
        div()
            .id(("send-card-tile", index as u64))
            .debug_selector(move || format!("send-card-tile-{index}"))
            // A click on the picture edits it (tdesktop `SingleMediaPreview`).
            .when_some(edit, |this, (kind, item)| {
                this.cursor_pointer()
                    .role(gpui_kit::Role::Button)
                    .aria_label(kind.label())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.edit_send_card_item(&item, kind, window, cx)
                    }))
            })
            .absolute()
            .left(px(tile.x as f32))
            .top(px(tile.y as f32))
            .w(px(tile.width as f32))
            .h(px(tile.height as f32))
            .overflow_hidden()
            .map(|this| corners.round(this))
            // A round video stands on the box itself.
            .when(!round, |this| this.bg(muted_bg))
            .map(|this| match picture {
                Some(path) => this.child(
                    div()
                        .absolute()
                        .left(px(left as f32))
                        .top(px(top as f32))
                        .w(px(dw as f32))
                        .h(px(dh as f32))
                        .overflow_hidden()
                        .clip_rounded()
                        .when(fills, |this| corners.round(this))
                        .when(round, |this| this.rounded_full())
                        .map(|this| {
                            if hidden {
                                this.child(hidden_picture(path))
                            } else {
                                this.child(img(path).size_full().object_fit(ObjectFit::Cover))
                            }
                        }),
                ),
                None => this.child(
                    div()
                        .absolute()
                        .left(px(left as f32))
                        .top(px(top as f32))
                        .w(px(dw as f32))
                        .h(px(dh as f32))
                        .when(round, |this| this.rounded_full().bg(muted_bg))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(crate::ui::pressable::row_icon(icon).text_color(muted_fg)),
                ),
            })
            .when_some(
                timer.filter(|_| dw > 2 * TIMER_BADGE && dh > 2 * TIMER_BADGE),
                |this, timer| {
                    this.child(
                        timer_badge(timer)
                            .left(px((left + 4) as f32))
                            .top(px((top + 4) as f32)),
                    )
                },
            )
            .when(reading, |this| {
                this.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .p_1p5()
                                .rounded_full()
                                .bg(black().opacity(0.5))
                                .child(Spinner::new().color(white())),
                        ),
                )
            })
            .when_some(badge.filter(|_| !round), |this, badge| {
                this.child(
                    div()
                        .absolute()
                        .bottom(px(8.))
                        .left(px(8.))
                        .px_1p5()
                        .rounded_full()
                        .bg(black().opacity(OVER_PICTURE))
                        .text_xs()
                        .font_medium()
                        .text_color(white())
                        .child(badge),
                )
            })
            .child(self.send_card_tile_controls(index, attachment, cx))
            .into_any_element()
    }

    /// The tile's controls on one dark pill.
    #[inline(never)]
    fn send_card_tile_controls(
        &self,
        index: usize,
        attachment: &ComposerAttachment,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let actions = self.send_card_tile_actions(attachment);
        let Some(item) = self.tray_item(index) else {
            return div().into_any_element();
        };
        // The pill takes its own presses and hover: none reaches the tile
        // or the box under it.
        let pill = div()
            .occlude()
            .absolute()
            // Qiro `sendBoxAlbumGroup*`: a 48×26 pill, 5 from the
            // top-right corner.
            .top(px(5.))
            .right(px(5.))
            .flex()
            .items_center()
            .p(px(1.))
            .rounded_full()
            .bg(black().opacity(OVER_PICTURE));
        // Qiro: everything a tile does sits behind ⋮, Remove beside it.
        let menu_actions: Vec<TileAction> = actions
            .iter()
            .copied()
            .filter(|action| !matches!(action, TileAction::Remove))
            .collect();
        let owner = cx.entity().downgrade();
        let menu_item = item.clone();
        let remove = actions
            .iter()
            .any(|action| matches!(action, TileAction::Remove))
            .then(|| self.send_card_remove_button(&item, index, attachment, cx));
        // The edit is still being saved.
        let rendering = attachment.extras.photo_render().is_some();
        pill.when(!menu_actions.is_empty(), |pill| {
            pill.child(
                on_media(Button::new(("send-card-more", index as u64)), cx)
                    .map(|button| {
                        if rendering {
                            button
                                .icon(Spinner::new().color(white()))
                                .debug_selector(move || {
                                    format!("composer-attach-rendering-{index}")
                                })
                        } else {
                            button
                                .icon(IconName::EllipsisVertical)
                                .debug_selector(move || format!("send-card-more-{index}"))
                        }
                    })
                    .tooltip(tr(keys::Q_CHAT_MORE))
                    .dropdown_menu(move |popup, window, cx| {
                        tile_menu(
                            popup,
                            menu_item.clone(),
                            &menu_actions,
                            owner.clone(),
                            window,
                            cx,
                        )
                    }),
            )
        })
        .children(remove)
        .into_any_element()
    }

    /// What a tile's controls offer, in the order they show.
    pub(super) fn send_card_tile_actions(
        &self,
        attachment: &ComposerAttachment,
    ) -> Vec<TileAction> {
        let edit = match attachment.kind {
            AttachmentKind::Photo => Some(EditKind::Photo),
            // A `.gif` file is an animation already: nothing to edit.
            AttachmentKind::Video if !is_gif_path(&attachment.path) => Some(EditKind::Video),
            _ => None,
        };
        let media = matches!(
            attachment.kind,
            AttachmentKind::Photo | AttachmentKind::Video
        );
        // Paid media is blurred by Telegram itself (tdesktop `hasPrice()`).
        let spoiler = media && !self.tray_paid_price_set();
        // A video that goes out as a GIF has no cover.
        let cover = attachment.kind == AttachmentKind::Video
            && edit.is_some()
            && !attachment.sends_as_animation(
                self.pending_attachments().len(),
                self.composer_group_media_effective(),
            )
            && self.session().is_some_and(|session| {
                session
                    .open_chat_id()
                    .is_some_and(|chat| session_allows_cover(session, chat))
            });
        let mut actions = Vec::with_capacity(4);
        actions.extend(edit.map(TileAction::Edit));
        if spoiler {
            actions.push(TileAction::Spoiler {
                hidden: attachment.spoiler,
            });
        }
        if cover {
            actions.push(TileAction::Cover {
                chosen: attachment.extras.cover.is_some(),
            });
        }
        if self.self_destruct_picker_visible() {
            actions.push(TileAction::Timer(self.pending_send().self_destruct));
        }
        actions.push(TileAction::Remove);
        actions
    }

    fn send_card_remove_button(
        &self,
        item: &TrayItem,
        index: usize,
        attachment: &ComposerAttachment,
        cx: &mut Context<Self>,
    ) -> Button {
        let item = item.clone();
        on_media(Button::new(("send-card-remove", index as u64)), cx)
            .icon(IconName::X)
            .tooltip(tr(keys::BOX_REMOVE))
            .accessibility_label(tr_with(
                keys::Q_CHAT_REMOVE_ATTACHMENT,
                &[("name", &attachment.file_name)],
            ))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.act_on_tile(&item, |this, index| this.remove_attachment(index, cx))
            }))
    }

    /// Where the entry `item` was drawn for is in the open tray now, if it
    /// still is there: another window of the chat may have removed or added
    /// a file between the frame and the click, which shifts every index.
    /// The entry is found by its identity, so the same file attached twice
    /// is two different tiles.
    fn tray_index_of(&self, item: &TrayItem) -> Option<usize> {
        if self.send_slot().as_ref() != Some(&item.slot) {
            return None;
        }
        self.composer_sends.tray_index_of(item)
    }

    /// Run a tile's action on the file it was drawn for; nothing happens
    /// when that file has left the tray.
    fn act_on_tile(&mut self, item: &TrayItem, act: impl FnOnce(&mut Self, usize)) {
        if let Some(index) = self.tray_index_of(item) {
            act(self, index);
        }
    }

    fn edit_send_card_item(
        &mut self,
        item: &TrayItem,
        kind: EditKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.tray_index_of(item) else {
            return;
        };
        match kind {
            EditKind::Photo => self.open_photo_editor(index, cx),
            EditKind::Video => self.open_tray_video_editor(index, window, cx),
        }
    }

    #[inline(never)]
    pub(super) fn send_card_files(
        &self,
        layout: &TrayLayout,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if layout.files.is_empty() {
            return None;
        }
        let rows: Vec<AnyElement> = layout
            .files
            .iter()
            .filter_map(|index| self.send_card_file_row(*index, cx))
            .collect();
        Some(
            div()
                .id("send-card-files")
                .flex()
                .flex_col()
                .gap_1()
                .w_full()
                .children(rows)
                .into_any_element(),
        )
    }

    fn send_card_file_row(&self, index: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let attachment = self.pending_attachments().get(index)?;
        let item = self.tray_item(index)?;
        // An image sent as a file still previews as the picture; one the
        // card can't read shows the thumbnail made for sending.
        let picture = attachment
            .extras
            .file_thumbnail
            .as_ref()
            .map(|thumb| thumb.path.clone())
            .or_else(|| {
                (qiro::composer::direct_media_kind_for(&attachment.path)
                    == Some(AttachmentKind::Photo))
                .then(|| attachment.path.clone())
            });
        let reading = self
            .composer_sends
            .reads
            .thumbnails
            .is_reading(&attachment.path)
            || self.composer_sends.reads.media.is_reading(&attachment.path);
        let meta = self.send_card_file_meta(attachment);
        let theme = cx.theme();
        let (disc, muted) = (theme.primary, theme.muted_foreground);
        Some(
            div()
                .id(("send-card-file", index as u64))
                .flex()
                .items_center()
                .gap_3()
                .p_1()
                .child(
                    div()
                        .flex_none()
                        .size(px(FILE_THUMB))
                        .rounded_md()
                        .clip_rounded()
                        .flex()
                        .items_center()
                        .justify_center()
                        // The disc of the file it will be in the chat.
                        .when(picture.is_none(), |this| this.rounded_full().bg(disc))
                        .map(|this| match picture {
                            Some(path) => {
                                this.child(img(path).size_full().object_fit(ObjectFit::Cover))
                            }
                            None => this.child(
                                crate::ui::message_media::document_glyph().text_color(white()),
                            ),
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_sm()
                                .font_medium()
                                .truncate()
                                .child(attachment.file_name.clone()),
                        )
                        .child(div().text_xs().text_color(muted).truncate().child(meta)),
                )
                .when(reading, |row| {
                    row.child(Spinner::new().xsmall().color(muted))
                })
                .child(
                    Button::new(("send-card-file-remove", index as u64))
                        .icon(IconName::X)
                        .ghost()
                        .xsmall()
                        .tooltip(tr(keys::BOX_REMOVE))
                        .accessibility_label(tr_with(
                            keys::Q_CHAT_REMOVE_ATTACHMENT,
                            &[("name", &attachment.file_name)],
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.act_on_tile(&item, |this, index| this.remove_attachment(index, cx))
                        })),
                )
                .into_any_element(),
        )
    }

    /// "1,2 MB", as the sent file will say.
    fn send_card_file_meta(&self, attachment: &ComposerAttachment) -> String {
        self.composer_sends
            .reads
            .file_sizes
            .done(&attachment.path)
            .copied()
            .flatten()
            .and_then(|bytes| i64::try_from(bytes).ok())
            .map(qiro::telegram::envelope::format_size_text)
            .unwrap_or_default()
    }
}

/// A mosaic rounds only its outer corners, as the sent album does.
#[derive(Clone, Copy)]
struct TileCorners {
    tl: bool,
    tr: bool,
    br: bool,
    bl: bool,
}

impl TileCorners {
    fn of(tile: &AlbumRect, (width, height): (i32, i32)) -> Self {
        let (left, top) = (tile.x == 0, tile.y == 0);
        let right = tile.x + tile.width >= width;
        let bottom = tile.y + tile.height >= height;
        Self {
            tl: left && top,
            tr: right && top,
            br: right && bottom,
            bl: left && bottom,
        }
    }

    fn round<E: Styled>(self, element: E) -> E {
        let radius = |outer: bool| px(if outer { TILE_RADIUS } else { INNER_RADIUS });
        element
            .rounded_tl(radius(self.tl))
            .rounded_tr(radius(self.tr))
            .rounded_br(radius(self.br))
            .rounded_bl(radius(self.bl))
    }
}

/// A control over a picture: white on the pill, whatever the theme.
fn on_media(button: Button, cx: &App) -> Button {
    let style = ButtonCustomVariant::new(cx)
        .color(transparent_black())
        .foreground(white())
        .hover(white().opacity(0.2))
        .active(white().opacity(0.3));
    button.custom(style).small().rounded_full()
}

/// The side of the smallest timer badge: a picture under twice that shows
/// none.
const TIMER_BADGE: i32 = 20;

/// The self-destruct timer over the picture's corner: "30s", or a 1 in a
/// dashed ring for one view (`PaintMediaTtlBadge`).
fn timer_badge(timer: SelfDestructSend) -> Div {
    let badge = div()
        .absolute()
        .h(px(TIMER_BADGE as f32))
        .min_w(px(TIMER_BADGE as f32))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(black().opacity(OVER_PICTURE))
        .text_size(px(13.))
        .text_color(white());
    match timer {
        SelfDestructSend::Immediately => badge
            .child(
                Icon::new(IconName::CircleDashed)
                    .absolute()
                    .size(px(16.))
                    .text_color(white()),
            )
            .child(div().text_size(px(9.)).font_semibold().child("1")),
        SelfDestructSend::Timer(seconds) => badge
            .px(px(8.))
            .child(qiro::media_viewer::seconds_tiny(i64::from(seconds))),
    }
}

/// "Unlock for 50 Stars" in the middle of the hidden media (`paidTagLabel`,
/// 16 and 6 around it).
fn price_tag(stars: i64) -> impl IntoElement {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .debug_selector(|| "send-card-price-tag".to_string())
                .px(px(16.))
                .py(px(6.))
                .rounded_full()
                .bg(black().opacity(OVER_PICTURE))
                .text_size(px(14.))
                .font_semibold()
                .text_color(white())
                .child(crate::ui::earn::star_text(tr_with(
                    keys::Q_OPS_UNLOCK_FOR_STARS,
                    &[("stars", &stars.to_string())],
                ))),
        )
}

impl EditKind {
    fn label(self) -> &'static str {
        match self {
            EditKind::Photo => tr(keys::Q_MISC_EDIT_PHOTO),
            EditKind::Video => tr(keys::Q_OPS_EDIT_VIDEO),
        }
    }
}

fn spoiler_label(hidden: bool) -> &'static str {
    if hidden {
        tr(keys::Q_CHAT_REMOVE_SPOILER)
    } else {
        tr(keys::Q_CHAT_HIDE_WITH_SPOILER)
    }
}

/// Everything a tile does, in one menu.
fn tile_menu(
    mut menu: PopupMenu,
    item: TrayItem,
    actions: &[TileAction],
    owner: WeakEntity<QiroApp>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    for action in actions {
        let owner = owner.clone();
        let item = item.clone();
        menu = match *action {
            TileAction::Edit(kind) => menu.item(
                PopupMenuItem::new(kind.label())
                    .icon(IconName::Pencil)
                    .on_click(move |_, window, cx| {
                        let _ = owner.update(cx, |this, cx| {
                            this.edit_send_card_item(&item, kind, window, cx)
                        });
                    }),
            ),
            TileAction::Spoiler { hidden } => menu.item(
                PopupMenuItem::new(spoiler_label(hidden))
                    .icon(if hidden {
                        IconName::Eye
                    } else {
                        IconName::EyeOff
                    })
                    .on_click(move |_, _, cx| {
                        let _ = owner.update(cx, |this, cx| {
                            this.act_on_tile(&item, |this, index| {
                                this.toggle_attachment_spoiler(index, cx)
                            })
                        });
                    }),
            ),
            TileAction::Cover { chosen } => cover_items(menu, item, chosen, owner),
            TileAction::Timer(current) => menu.submenu_with_icon(
                Some(IconName::Timer.into()),
                tr(keys::TTL_PERIOD_MENU),
                window,
                cx,
                move |menu, _, _| timer_items(menu, current, owner.clone()),
            ),
            TileAction::Remove => menu.separator().item(
                PopupMenuItem::new(tr(keys::BOX_REMOVE))
                    .icon(IconName::X)
                    .on_click(move |_, _, cx| {
                        let _ = owner.update(cx, |this, cx| {
                            this.act_on_tile(&item, |this, index| this.remove_attachment(index, cx))
                        });
                    }),
            ),
        };
    }
    menu
}

/// "Edit Cover", and "Clear Cover" for a video that has one.
fn cover_items(
    menu: PopupMenu,
    item: TrayItem,
    chosen: bool,
    owner: WeakEntity<QiroApp>,
) -> PopupMenu {
    let edit = owner.clone();
    let edit_item = item.clone();
    let menu = menu.item(
        PopupMenuItem::new(tr(keys::Q_OPS_EDIT_COVER))
            .icon(IconName::Image)
            .on_click(move |_, _, cx| {
                let _ = edit.update(cx, |this, cx| {
                    this.act_on_tile(&edit_item, |this, index| {
                        this.pick_attachment_cover(index, cx)
                    })
                });
            }),
    );
    if !chosen {
        return menu;
    }
    menu.item(
        PopupMenuItem::new(tr(keys::Q_OPS_CLEAR_COVER))
            .icon(IconName::X)
            .on_click(move |_, _, cx| {
                let _ = owner.update(cx, |this, cx| {
                    this.act_on_tile(&item, |this, index| this.clear_attachment_cover(index, cx))
                });
            }),
    )
}

/// The timer's values and what they mean (`FillMediaTtlMenu`).
fn timer_items(
    menu: PopupMenu,
    current: Option<SelfDestructSend>,
    owner: WeakEntity<QiroApp>,
) -> PopupMenu {
    QiroApp::SELF_DESTRUCT_CHOICES
        .into_iter()
        .fold(menu, |menu, choice| {
            let owner = owner.clone();
            menu.item(
                PopupMenuItem::new(timer_label(choice))
                    .checked(choice == current)
                    .on_click(move |_, _, cx| {
                        let _ = owner.update(cx, |this, cx| {
                            this.set_composer_self_destruct(choice, cx);
                        });
                    }),
            )
        })
        .separator()
        .label(tr(keys::TTL_PERIOD_HINT))
}
