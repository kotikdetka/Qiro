//! The active emoji set's sprites (parity:emoji-set-style): which emoji
//! of a text the set draws, and the picture of each.
//!
//! The atlas lives on the UI thread (one per thread, so GPUI tests stay
//! apart). A sheet is decoded the first time one of its emoji is asked
//! for, on the background executor; until then that emoji keeps its
//! system glyph, and once the sheet is in every window redraws. A decoded
//! sheet is kept as one small image per emoji, so only what is painted
//! goes to the GPU atlas.
#![deny(clippy::indexing_slicing)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use super::elided_row::{Piece, elided_row};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::emoji_sets_style::catalog::EmojiSetId;
use qiro::emoji_sets_style::pack::{Cell, SpritePack, sheet_path};
use qiro::text::{TextEntity, TextEntityKind};
use smallvec::SmallVec;

/// Reads of an unreadable sheet before it stays on the system glyphs, and
/// the wait before the first retry (it doubles: 1, 2, 4, 8 and 16 s, so a
/// disk that stalls for half a minute still gets its sheet).
const READ_ATTEMPTS: u32 = 6;
const RETRY_AFTER: Duration = Duration::from_secs(1);

/// One sheet of the atlas. `Loading` holds the decode (and its retries
/// after a failed read), so dropping the atlas, which a set change does,
/// cancels it.
enum Sheet {
    Missing,
    Loading {
        _decode: Task<()>,
    },
    Ready(Rc<Vec<Option<Arc<RenderImage>>>>),
    /// Every read failed: this sheet's emoji keep the system glyph until
    /// the set is installed again.
    Failed,
}

struct Atlas {
    id: EmojiSetId,
    dir: PathBuf,
    pack: Arc<SpritePack>,
    sheets: RefCell<Vec<Sheet>>,
    /// Wakes the app when a sheet lands.
    app: AsyncApp,
}

thread_local! {
    static ACTIVE: RefCell<Option<Rc<Atlas>>> = const { RefCell::new(None) };
}

fn active() -> Option<Rc<Atlas>> {
    ACTIVE.with(|a| a.try_borrow().ok().and_then(|a| a.clone()))
}

/// The set in use (the system font when none is installed).
pub(super) fn active_set() -> EmojiSetId {
    active().map_or(EmojiSetId::System, |a| a.id)
}

/// Draw emoji from `pack` (unpacked in `dir`), or with the system font for
/// `None`. Pictures of the previous set leave the GPU atlas.
pub(super) fn install(set: Option<(EmojiSetId, PathBuf, Arc<SpritePack>)>, cx: &App) {
    let next = set.map(|(id, dir, pack)| {
        let sheets = (0..pack.sheets).map(|_| Sheet::Missing).collect();
        Rc::new(Atlas {
            id,
            dir,
            pack,
            sheets: RefCell::new(sheets),
            app: cx.to_async(),
        })
    });
    let previous = ACTIVE.with(|a| {
        a.try_borrow_mut()
            .ok()
            .and_then(|mut slot| std::mem::replace(&mut *slot, next))
    });
    if let Some(previous) = previous {
        let sheets = previous
            .sheets
            .try_borrow_mut()
            .map(|mut sheets| std::mem::take(&mut *sheets))
            .unwrap_or_default();
        let images: Vec<Arc<RenderImage>> = sheets
            .into_iter()
            .filter_map(|sheet| match sheet {
                Sheet::Ready(cells) => Some(cells),
                _ => None,
            })
            .flat_map(|cells| cells.iter().flatten().cloned().collect::<Vec<_>>())
            .collect();
        super::image_budget::retire_all(images);
    }
}

/// Start decoding `sheet` if nothing has yet.
fn request(atlas: &Rc<Atlas>, sheet: u16) {
    let missing = atlas
        .sheets
        .try_borrow()
        .is_ok_and(|sheets| matches!(sheets.get(usize::from(sheet)), Some(Sheet::Missing)));
    if !missing {
        return;
    }
    let path = sheet_path(&atlas.dir, sheet);
    let pack = atlas.pack.clone();
    let owner = Rc::downgrade(atlas);
    let decode = atlas.app.spawn(async move |cx| {
        let mut decoded = None;
        for attempt in 0..READ_ATTEMPTS {
            if attempt > 0 {
                // A read that failed once (disk busy, a partial write) is
                // tried again after a growing wait.
                cx.background_executor()
                    .timer(RETRY_AFTER * 2u32.pow(attempt - 1))
                    .await;
            }
            let (path, pack) = (path.clone(), pack.clone());
            decoded = cx
                .background_spawn(async move { decode_sheet(&path, &pack) })
                .await;
            if decoded.is_some() {
                break;
            }
        }
        // The task is dropped with its atlas, so the set is still this one.
        let Some(atlas) = owner.upgrade() else {
            return;
        };
        if let Ok(mut sheets) = atlas.sheets.try_borrow_mut()
            && let Some(slot) = sheets.get_mut(usize::from(sheet))
        {
            *slot = match decoded {
                Some(cells) => Sheet::Ready(Rc::new(cells)),
                None => Sheet::Failed,
            };
        }
        cx.update(|cx| cx.refresh_windows());
    });
    if let Ok(mut sheets) = atlas.sheets.try_borrow_mut()
        && let Some(slot) = sheets.get_mut(usize::from(sheet))
    {
        *slot = Sheet::Loading { _decode: decode };
    }
}

/// One image per cell of a sheet (empty cells are `None`), BGRA as GPUI
/// draws them.
fn decode_sheet(
    path: &std::path::Path,
    pack: &SpritePack,
) -> Option<Vec<Option<Arc<RenderImage>>>> {
    let bytes = std::fs::read(path).ok()?;
    let sheet = image::load_from_memory_with_format(&bytes, image::ImageFormat::WebP)
        .ok()?
        .to_rgba8();
    let edge = pack.cell;
    let count = pack.columns.saturating_mul(pack.rows);
    let mut cells = Vec::with_capacity(count as usize);
    for index in 0..count {
        let (x, y) = pack.cell_origin(u16::try_from(index).ok()?);
        if x.saturating_add(edge) > sheet.width() || y.saturating_add(edge) > sheet.height() {
            cells.push(None);
            continue;
        }
        let mut cell = image::imageops::crop_imm(&sheet, x, y, edge, edge).to_image();
        if cell.pixels().all(|p| p.0[3] == 0) {
            cells.push(None);
            continue;
        }
        for pixel in cell.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        cells.push(Some(Arc::new(RenderImage::new(SmallVec::from_buf([
            image::Frame::new(cell),
        ])))));
    }
    Some(cells)
}

fn image_of(atlas: &Rc<Atlas>, cell: Cell) -> Option<Arc<RenderImage>> {
    let sheets = atlas.sheets.try_borrow().ok()?;
    let found = match sheets.get(usize::from(cell.sheet)) {
        Some(Sheet::Ready(cells)) => return cells.get(usize::from(cell.index)).cloned().flatten(),
        Some(Sheet::Missing) => true,
        _ => false,
    };
    drop(sheets);
    if found {
        request(atlas, cell.sheet);
    }
    None
}

/// The picture of one emoji (a grapheme) in the active set, if it draws it
/// and its sheet is decoded.
pub(super) fn sprite(emoji: &str) -> Option<Arc<RenderImage>> {
    let atlas = active()?;
    let cell = qiro::emoji_sets_style::split::grapheme_cell(&atlas.pack, emoji)?;
    image_of(&atlas, cell)
}

/// A stretch of text: plain characters, or one emoji's picture.
pub(super) struct SpritePiece {
    pub(super) range: Range<usize>,
    pub(super) image: Option<Arc<RenderImage>>,
}

/// `text` cut at the emoji the active set draws. `None` when the system
/// font draws everything (no set, or no such emoji): callers keep their
/// usual text path, so the default costs nothing.
pub(super) fn pieces(text: &str) -> Option<Vec<SpritePiece>> {
    let atlas = active()?;
    let pieces = qiro::emoji_sets_style::split::pieces(&atlas.pack, text)?;
    let mut out: Vec<SpritePiece> = Vec::with_capacity(pieces.len());
    for piece in pieces {
        let image = piece.cell.and_then(|cell| image_of(&atlas, cell));
        // An emoji whose sheet is still decoding reads as text for now.
        match out.last_mut() {
            Some(last) if image.is_none() && last.image.is_none() => {
                last.range.end = piece.range.end
            }
            _ => out.push(SpritePiece {
                range: piece.range,
                image,
            }),
        }
    }
    out.iter().any(|p| p.image.is_some()).then_some(out)
}

/// The emoji of `text` the active set draws, and their pictures.
fn pictures(text: &str) -> Vec<(Range<usize>, Arc<RenderImage>)> {
    pieces(text)
        .into_iter()
        .flatten()
        .filter_map(|piece| Some((piece.range, piece.image?)))
        .collect()
}

/// All text and every text field draw the emoji of the active set, as
/// messages do.
pub(super) fn install_in_text(cx: &mut App) {
    cx.set_global(EmojiPictures(pictures));
    cx.set_global(gpui_kit::component::input::InlineEmoji {
        find: |text| pictures(text).into_iter().map(|(range, _)| range).collect(),
        draw: |token| {
            let height = token.line_height();
            let text = token.token().text();
            div()
                .h(height)
                .px(EMOJI_GAP)
                .flex()
                .items_center()
                .when(token.is_selected(), |el| {
                    el.bg(Hsla::from(super::chat_theme::accent_info()).opacity(0.3))
                })
                .child(
                    glyph(text, (height * 0.9).round())
                        .unwrap_or_else(|| div().child(text.clone()).into_any_element()),
                )
                .into_any_element()
        },
    });
}

/// Air on each side of an emoji in a line, so that neighbours never touch
/// (tdesktop `emojiPadding`).
pub(super) const EMOJI_GAP: Pixels = px(1.);

/// The edge of an emoji picture next to text of `font` size (a glyph's
/// box is a little larger than the font size).
pub(super) fn edge_for(font: Pixels) -> Pixels {
    font * 1.15
}

/// One emoji as a picture `size` wide, when the active set draws it.
pub(super) fn glyph(emoji: &str, size: Pixels) -> Option<AnyElement> {
    let image = sprite(emoji)?;
    Some(
        img(ImageSource::Render(image))
            .size(size)
            .flex_none()
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
    )
}

/// One emoji sized like text of `font`: the active set's picture, else the
/// system glyph. Every lone emoji on screen goes through this (or
/// [`one_line`] / [`words`] inside text), so the chosen set shows everywhere.
pub(super) fn drawn(emoji: &str, font: Pixels) -> AnyElement {
    glyph(emoji, edge_for(font)).unwrap_or_else(|| {
        div()
            .flex_none()
            .text_size(font)
            .child(emoji.to_string())
            .into_any_element()
    })
}

/// Wrapping plain text whose emoji are the active set's pictures. `None`
/// when there is nothing to draw, or for right-to-left text.
pub(super) fn words(text: &str, font: Pixels, end: bool) -> Option<Div> {
    if qiro::text::has_rtl_text(text) {
        return None;
    }
    pieces(text)?;
    let edge = edge_for(font);
    Some(
        div()
            .min_w_0()
            .flex()
            .flex_col()
            .children(text.split('\n').map(|line| {
                let row = div()
                    .min_h(font)
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .when(end, |row| row.justify_end());
                match pieces(line) {
                    None => row.child(div().min_w_0().child(line.to_string())),
                    Some(pieces) => {
                        let pieces = pieces
                            .into_iter()
                            .map(|piece| (piece.range, piece.image.map(ImageSource::Render)));
                        row.children(wrapping_pieces(line, pieces, edge, |word| {
                            div().min_w_0().child(word)
                        }))
                    }
                }
            })),
    )
}

/// A country's flag: the active set's picture, else the system glyph.
/// Windows has no flag glyphs (it writes "us"), so there it draws nothing.
pub(super) fn flag(flag: &str) -> Option<AnyElement> {
    glyph(flag, px(18.)).or_else(|| {
        (!cfg!(windows) && !flag.is_empty())
            .then(|| div().flex_none().child(flag.to_string()).into_any_element())
    })
}

/// A one-line label whose emoji are the active set's pictures: the text
/// stretches flow in a row that ends in an ellipsis. `None`
/// when there is nothing to draw (the caller keeps its own text), or for
/// right-to-left text, which keeps the bidirectional line.
pub(super) fn one_line(text: &str, font: Pixels) -> Option<AnyElement> {
    let shown = qiro::display_text::filtered(text);
    let text = shown.as_ref();
    if qiro::text::has_rtl_text(text) {
        return None;
    }
    let pieces = pieces(text)?;
    let edge = edge_for(font);
    let line = pieces
        .into_iter()
        .map(|piece| match piece.image {
            Some(image) => Piece::Picture(inline_picture(ImageSource::Render(image), edge)),
            None => Piece::Text(div().child(text.get(piece.range).unwrap_or_default().to_string())),
        })
        .collect();
    Some(elided_row(line).into_any_element())
}

/// A stretch of a name and, for an emoji, its picture.
type NamePiece = (Range<usize>, Option<ImageSource>);

/// `name` cut at its emoji: the custom ones `images` holds, and the active
/// set's in the rest. `None` when there is nothing to draw, or for
/// right-to-left text.
fn name_pieces(
    name: &str,
    entities: &[TextEntity],
    images: &HashMap<i64, ImageSource>,
) -> Option<Vec<NamePiece>> {
    if qiro::text::has_rtl_text(name) {
        return None;
    }
    let plain = |range: Range<usize>, out: &mut Vec<NamePiece>| {
        let text = name.get(range.clone()).unwrap_or_default();
        match pieces(text) {
            Some(found) => out.extend(found.into_iter().map(|piece| {
                let place = range.start + piece.range.start..range.start + piece.range.end;
                (place, piece.image.map(ImageSource::Render))
            })),
            None if text.is_empty() => {}
            None => out.push((range, None)),
        }
    };
    let mut out = Vec::new();
    let mut at = 0;
    for entity in entities {
        let TextEntityKind::CustomEmoji { custom_emoji_id } = entity.kind else {
            continue;
        };
        let Some(image) = images.get(&custom_emoji_id) else {
            continue;
        };
        if entity.utf8_start < at || name.get(entity.utf8_start..entity.utf8_end).is_none() {
            continue;
        }
        plain(at..entity.utf8_start, &mut out);
        out.push((entity.utf8_start..entity.utf8_end, Some(image.clone())));
        at = entity.utf8_end;
    }
    plain(at..name.len(), &mut out);
    out.iter().any(|(_, image)| image.is_some()).then_some(out)
}

/// An emoji's picture inside a line of text.
fn inline_picture(image: ImageSource, edge: Pixels) -> AnyElement {
    img(image)
        .size(edge)
        .mx(EMOJI_GAP)
        .flex_none()
        .object_fit(ObjectFit::Contain)
        .into_any_element()
}

/// A name on one line with its emoji as pictures, ending in an ellipsis.
/// `None`: draw the plain name.
pub(super) fn name_line(
    name: &str,
    entities: &[TextEntity],
    images: &HashMap<i64, ImageSource>,
    font: Pixels,
) -> Option<Div> {
    let edge = edge_for(font);
    let line = name_pieces(name, entities, images)?
        .into_iter()
        .map(|(range, image)| match image {
            Some(image) => Piece::Picture(inline_picture(image, edge)),
            None => Piece::Text(div().child(name.get(range).unwrap_or_default().to_string())),
        })
        .collect();
    Some(elided_row(line))
}

/// [`name_line`], centred and wrapping between words.
pub(super) fn name_words(
    name: &str,
    entities: &[TextEntity],
    images: &HashMap<i64, ImageSource>,
    font: Pixels,
) -> Option<Div> {
    let edge = edge_for(font);
    let pieces = name_pieces(name, entities, images)?;
    Some(
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_center()
            .children(wrapping_pieces(name, pieces, edge, |word| {
                div().max_w_full().truncate().child(word)
            })),
    )
}

/// How much of `text`, which follows a picture, stays on the picture's row:
/// the punctuation right after it.
fn stuck_to_picture(text: &str) -> usize {
    text.find(|sign: char| sign.is_alphanumeric() || sign.is_whitespace())
        .unwrap_or(text.len())
}

/// The words and pictures of `text` as children of a wrapping row. A row
/// never begins with the punctuation of the picture before it.
fn wrapping_pieces(
    text: &str,
    pieces: impl IntoIterator<Item = (Range<usize>, Option<ImageSource>)>,
    edge: Pixels,
    word: impl Fn(String) -> Div,
) -> Vec<AnyElement> {
    let mut row = Vec::new();
    let mut picture: Option<AnyElement> = None;
    for (range, image) in pieces {
        match image {
            Some(image) => row.extend(picture.replace(inline_picture(image, edge))),
            None => {
                let mut stretch = text.get(range).unwrap_or_default();
                if let Some(picture) = picture.take() {
                    let (stuck, rest) = stretch.split_at(stuck_to_picture(stretch));
                    stretch = rest;
                    row.push(if stuck.is_empty() {
                        picture
                    } else {
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .child(picture)
                            .child(stuck.to_string())
                            .into_any_element()
                    });
                }
                row.extend(
                    stretch
                        .split_inclusive(' ')
                        .map(|part| word(part.to_string()).into_any_element()),
                );
            }
        }
    }
    row.extend(picture);
    row
}

#[cfg(test)]
mod name_tests {
    use super::{TextEntity, TextEntityKind, name_pieces, stuck_to_picture};
    use gpui_kit::ImageSource;
    use std::collections::HashMap;

    #[test]
    fn punctuation_stays_with_the_picture_before_it() {
        assert_eq!(stuck_to_picture("). Next"), 2);
        assert_eq!(stuck_to_picture("!"), 1);
        assert_eq!(stuck_to_picture(" next"), 0);
        assert_eq!(stuck_to_picture("next"), 0);
    }

    #[test]
    fn a_name_is_cut_at_the_custom_emoji_that_have_pictures() {
        let emoji = |start, end, id| TextEntity {
            utf8_start: start,
            utf8_end: end,
            kind: TextEntityKind::CustomEmoji {
                custom_emoji_id: id,
            },
        };
        let name = "a \u{2b50} \u{2b50}";
        let entities = [emoji(2, 5, 1), emoji(6, 9, 2)];
        let images = HashMap::from([(1, ImageSource::from("one.webp"))]);
        let cut: Vec<_> = name_pieces(name, &entities, &images)
            .into_iter()
            .flatten()
            .map(|(range, image)| (range, image.is_some()))
            .collect();
        // The emoji whose picture has not come keeps its character.
        assert_eq!(cut, [(0..2, false), (2..5, true), (5..9, false)]);
        assert!(name_pieces(name, &entities, &HashMap::new()).is_none());
        // Entities outside the name are left out.
        assert!(name_pieces("a", &[emoji(0, 9, 1)], &images).is_none());
    }
}
