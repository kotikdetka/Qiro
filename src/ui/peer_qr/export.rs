//! Copy and share: the card on its backdrop and pattern as a PNG
//! (tdesktop `PeerQrImage`), drawn as one SVG and rendered off the UI
//! thread.
#![deny(clippy::indexing_slicing)]

use super::super::app::QiroApp;
use super::Export;
use super::background::frame_at;
use super::qr_path::{QrGrid, qr_body};
use base64::Engine as _;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::local_time::now_unix;
use qiro::peer_qr::appearance::Appearance;
use qiro::peer_qr::appearance::{GRADIENT_STEPS, gradient_stops};
use qiro::peer_qr::color::Rgb;
use qiro::peer_qr::gift_pattern::{GiftMetrics, SYMBOL_ALPHA, gift_models, gift_symbols};
use qiro::peer_qr::layout::{
    BOX_WIDTH, CARD_WIDTH, CardLayout, SHADOW_ALPHA, SHADOW_RADIUS, SHADOW_SHIFT, UsernameFit,
    card_layout,
};
use qiro::peer_qr::pattern::{
    Falloff, LAYER_BAND, Metrics, Rect, behind_card, drift_offset, pick_index, tiles,
};
use qiro::peer_qr::state::{QrToast, ShownLink};
use qiro::scratch::TempFile;
use std::fmt::Write as _;
use std::sync::Arc;

/// The saved image is four pixels per point.
const EXPORT_SCALE: f64 = 4.;
/// The backdrop around the card in the saved image.
const MARGIN: f64 = (BOX_WIDTH - CARD_WIDTH) / 2.;
/// The name's fonts, the UI's own first.
const FONT_FALLBACK: &str =
    "'SF Pro Display', 'Segoe UI', Inter, 'Noto Sans', 'DejaVu Sans', sans-serif";

/// Everything the picture is made of, read on the UI thread.
pub(super) struct Picture {
    link: String,
    ink: Rgb,
    center: Rgb,
    edge: Rgb,
    /// The card as the box shows it: with the name band for a peer.
    pub(super) card: CardLayout,
    name: Option<UsernameFit>,
    pub(super) font: String,
    /// Each name line's width in the box, so the saved line matches it
    /// whichever font the renderer finds.
    name_widths: Vec<f64>,
    pub(super) stills: Vec<Arc<RenderImage>>,
    pattern: Pattern,
    /// The moment of the box's animation the picture shows.
    pub(super) elapsed_ms: i64,
    /// What the box showed, to check the image against when it is done.
    appearance: Appearance,
    /// The profile screenshot's card, drawn in place of the code card.
    profile: Option<super::profile_card::ProfileFace>,
}

/// What is drawn behind the card.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Pattern {
    /// Every still is a picked emoji.
    Emoji,
    /// A gift's symbol, then its model, each when its still is made.
    Gift { symbol: bool, model: bool },
}

/// What of the picture is drawn: a GIF draws the pattern itself, between
/// the other two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    All,
    Backdrop,
    Card,
}

/// One emoji, model or symbol of the pattern, centered on `(x, y)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PictureTile {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) size: f64,
    /// Degrees, clockwise.
    pub(super) tilt: f64,
    /// Which of the picture's stills.
    pub(super) still: usize,
    pub(super) opacity: f64,
}

impl Picture {
    /// The pattern `elapsed_ms` into the box's animation.
    pub(super) fn tiles_at(&self, elapsed_ms: i64) -> Vec<PictureTile> {
        match self.pattern {
            Pattern::Emoji => picture_tiles(self.stills.len(), &self.card, elapsed_ms),
            Pattern::Gift { symbol, model } => gift_tiles(symbol, model, &self.card, elapsed_ms),
        }
    }
}

/// The saved image in points.
pub(super) fn picture_size(card: &CardLayout) -> (f64, f64) {
    (BOX_WIDTH, card.height + 2. * MARGIN)
}

fn hex(color: Rgb) -> String {
    format!("#{:06X}", color.to_hex())
}

/// A still as a PNG data URI.
pub(super) fn still_uri(still: &RenderImage) -> Option<String> {
    frame_uri(still, 0)
}

fn frame_uri(still: &RenderImage, frame: usize) -> Option<String> {
    let size = still.size(frame);
    let mut pixels = still.as_bytes(frame)?.to_vec();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let image = image::RgbaImage::from_raw(
        u32::try_from(size.width.0).ok()?,
        u32::try_from(size.height.0).ok()?,
        pixels,
    )?;
    let mut png = std::io::Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png.into_inner())
    ))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `part` of the picture as SVG, [`picture_size`] points.
fn picture_svg(picture: &Picture, part: Part) -> Option<String> {
    let card = &picture.card;
    let (width, height) = picture_size(card);
    let grid = match &picture.profile {
        Some(_) => None,
        None => Some(QrGrid::encode(&picture.link)?),
    };
    let radius = super::art::backdrop_radius();
    let (cx, cy) = (MARGIN + card.width / 2., MARGIN + card.height / 2.);
    let mut svg = String::new();
    let _ = write!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{width}" height="{height}" viewBox="0 0 {width} {height}"><defs><radialGradient id="b" gradientUnits="userSpaceOnUse" cx="{cx}" cy="{cy}" r="{radius}">"#
    );
    for (index, stop) in gradient_stops(picture.center, picture.edge)
        .iter()
        .enumerate()
    {
        let offset = index as f64 / GRADIENT_STEPS as f64;
        let _ = write!(
            svg,
            r#"<stop offset="{offset}" stop-color="{}"/>"#,
            hex(*stop)
        );
    }
    let _ = write!(
        svg,
        r#"</radialGradient><filter id="s" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="{}"/></filter></defs>"#,
        SHADOW_RADIUS / 2.
    );
    if part != Part::Card {
        let _ = write!(
            svg,
            r#"<rect width="{width}" height="{height}" fill="url(#b)"/>"#
        );
    }
    if part == Part::Backdrop {
        svg.push_str("</svg>");
        return Some(svg);
    }
    let uris: Vec<Option<String>> = picture
        .stills
        .iter()
        .map(|still| frame_uri(still, frame_at(still, picture.elapsed_ms)))
        .collect();
    let tiles = match part {
        Part::All => picture.tiles_at(picture.elapsed_ms),
        Part::Backdrop | Part::Card => Vec::new(),
    };
    for tile in &tiles {
        if let Some(Some(uri)) = uris.get(tile.still) {
            let half = tile.size / 2.;
            let opacity = if tile.opacity < 1. {
                format!(r#" opacity="{}""#, tile.opacity)
            } else {
                String::new()
            };
            let turn = if tile.tilt == 0. {
                String::new()
            } else {
                format!(
                    r#" transform="rotate({} {} {})""#,
                    tile.tilt, tile.x, tile.y
                )
            };
            let _ = write!(
                svg,
                r#"<image x="{}" y="{}" width="{size}" height="{size}"{opacity}{turn} xlink:href="{uri}"/>"#,
                tile.x - half,
                tile.y - half,
                size = tile.size,
            );
        }
    }
    let Some(grid) = grid else {
        if let Some(face) = &picture.profile {
            svg.push_str(&super::profile_card::profile_svg(
                face,
                MARGIN,
                MARGIN,
                &picture.font,
            ));
        }
        svg.push_str("</svg>");
        return Some(svg);
    };
    let _ = write!(
        svg,
        r#"<rect x="{MARGIN}" y="{}" width="{w}" height="{h}" rx="{r}" fill="black" fill-opacity="{SHADOW_ALPHA}" filter="url(#s)"/><rect x="{MARGIN}" y="{MARGIN}" width="{w}" height="{h}" rx="{r}" fill="white"/>"#,
        MARGIN + SHADOW_SHIFT,
        w = card.width,
        h = card.height,
        r = card.radius,
    );
    let _ = write!(
        svg,
        r#"<g transform="translate({} {}) scale({})">{}</g>"#,
        MARGIN + card.qr.x,
        MARGIN + card.qr.y,
        card.qr.width / grid.size as f64,
        qr_body(&grid, picture.ink.to_hex())
    );
    if let Some(name) = &picture.name {
        let line = name.size * super::card::LINE;
        let band_middle = MARGIN + card.band.y + card.band.height / 2.;
        let first = band_middle - line * (name.lines.len() as f64 - 1.) / 2.;
        for (index, text) in name.lines.iter().enumerate() {
            let _ = write!(
                svg,
                r#"<text x="{}" y="{}" font-family="{}" font-size="{}" font-weight="bold" fill="{}" text-anchor="middle" dominant-baseline="central"{}>{}</text>"#,
                BOX_WIDTH / 2.,
                first + line * index as f64,
                escape(&picture.font),
                name.size,
                hex(picture.ink),
                picture
                    .name_widths
                    .get(index)
                    .filter(|width| **width > 0.)
                    .map(|width| format!(
                        r#" textLength="{width}" lengthAdjust="spacingAndGlyphs""#
                    ))
                    .unwrap_or_default(),
                escape(text)
            );
        }
    }
    svg.push_str("</svg>");
    Some(svg)
}

/// `part` of the picture, `scale` pixels per point.
pub(super) fn render_rgba(
    renderer: &SvgRenderer,
    picture: &Picture,
    part: Part,
    scale: f64,
) -> Option<image::RgbaImage> {
    let (width, height) = picture_size(&picture.card);
    let svg = picture_svg(picture, part)?;
    let parsed = renderer.parse_svg(svg.as_bytes()).ok()?;
    let pixels = size(
        DevicePixels((width * scale).round() as i32),
        DevicePixels((height * scale).round() as i32),
    );
    let image = renderer
        .render_parsed(&parsed, SvgSize::ExactSize(pixels))
        .ok()?;
    let size = image.size(0);
    let mut bytes = image.as_bytes(0)?.to_vec();
    for pixel in bytes.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    image::RgbaImage::from_raw(
        u32::try_from(size.width.0).ok()?,
        u32::try_from(size.height.0).ok()?,
        bytes,
    )
}

/// The picture as PNG bytes.
pub(super) fn render_png(renderer: &SvgRenderer, picture: &Picture) -> Option<Vec<u8>> {
    let rgba = render_rgba(renderer, picture, Part::All, EXPORT_SCALE)?;
    let mut png = std::io::Cursor::new(Vec::new());
    rgba.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

/// The saved image's area and its card.
fn picture_area(card: &CardLayout) -> (Falloff, Rect) {
    let (width, height) = picture_size(card);
    let falloff = Falloff {
        area: Rect::new(0., 0., width, height),
        band: LAYER_BAND,
    };
    (falloff, Rect::new(MARGIN, MARGIN, card.width, card.height))
}

/// The pattern's middle, drifting like the box's.
fn drifted((x, y): (f64, f64), elapsed_ms: i64) -> (f64, f64) {
    let (dx, dy) = drift_offset(elapsed_ms);
    (x + dx, y + dy)
}

/// Where the pattern's emoji go in the saved image, none wholly behind the
/// card.
fn picture_tiles(count: usize, card: &CardLayout, elapsed_ms: i64) -> Vec<PictureTile> {
    if count == 0 {
        return Vec::new();
    }
    let (falloff, card_rect) = picture_area(card);
    let origin = drifted(card_rect.center(), elapsed_ms);
    let seconds = elapsed_ms as f64 / 1000.;
    tiles(&falloff, origin, &Metrics::LIVE, count, seconds)
        .into_iter()
        .filter(|tile| !behind_card(&card_rect, tile.x, tile.y, tile.size))
        .map(|tile| PictureTile {
            x: tile.x,
            y: tile.y,
            size: tile.size,
            tilt: tile.tilt,
            still: pick_index(tile.row, tile.column, count),
            opacity: 1.,
        })
        .collect()
}

/// A gift's pattern in the saved image, settled: the faint symbols, then
/// the models over them, none wholly behind the card. Each layer only when its
/// still is made.
fn gift_tiles(symbol: bool, model: bool, card: &CardLayout, elapsed_ms: i64) -> Vec<PictureTile> {
    let (falloff, card_rect) = picture_area(card);
    let origin = drifted(card_rect.center(), elapsed_ms);
    let mut out = Vec::new();
    let layers = [
        (
            symbol,
            gift_symbols(&falloff, origin, &GiftMetrics::LIVE),
            SYMBOL_ALPHA,
        ),
        (model, gift_models(&falloff, origin, &GiftMetrics::LIVE), 1.),
    ];
    for (index, (_, items, opacity)) in layers.into_iter().filter(|layer| layer.0).enumerate() {
        out.extend(
            items
                .into_iter()
                .filter(|item| !behind_card(&card_rect, item.x, item.y, item.size))
                .map(|item| PictureTile {
                    x: item.x,
                    y: item.y,
                    size: item.size,
                    tilt: item.tilt,
                    still: index,
                    opacity,
                }),
        );
    }
    out
}

/// What Copy puts on the clipboard on this platform. macOS writes only
/// the strings of an item with more than one entry, so it gets the image
/// alone, as tdesktop copies it; the X11 and Wayland clipboards take text
/// only, so they get the link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CopyKind {
    Image,
    ImageAndLink,
    Link,
}

const COPY_KIND: CopyKind = if cfg!(target_os = "macos") {
    CopyKind::Image
} else if cfg!(target_os = "windows") {
    CopyKind::ImageAndLink
} else {
    CopyKind::Link
};

/// Copy holds a picture here, so a profile screenshot offers it as a GIF too.
pub(super) const COPIES_PICTURES: bool = !matches!(COPY_KIND, CopyKind::Link);

/// The clipboard item for `kind` and the toast saying what it holds.
fn copy_item(kind: CopyKind, png: Vec<u8>, link: String) -> (ClipboardItem, QrToast) {
    let image = ClipboardEntry::Image(gpui_kit::Image::from_bytes(ImageFormat::Png, png));
    let entries = match kind {
        CopyKind::Image => vec![image],
        CopyKind::ImageAndLink => vec![image, ClipboardEntry::String(ClipboardString::new(link))],
        CopyKind::Link => return (ClipboardItem::new_string(link), QrToast::LinkCopied),
    };
    (ClipboardItem { entries }, QrToast::Copied)
}

/// The names' font, as the window draws them.
pub(super) fn picture_font(window: &Window) -> String {
    let family = window.text_style().font().family;
    if family.starts_with('.') {
        FONT_FALLBACK.to_string()
    } else {
        format!("'{family}', {FONT_FALLBACK}")
    }
}

impl QiroApp {
    /// The link copy and share may use, or the toast saying why not.
    pub(super) fn qr_shareable(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(ShownLink, Picture)> {
        let view = self.qr_view()?;
        let open = self.peer_qr.open.as_ref()?;
        if open.export.is_rendering() {
            return None;
        }
        let profile = self.qr_profile_face(&view, window, cx);
        // The profile screenshot is a picture of a person, with their link when
        // they have one; the code's checks are for a code.
        let shown = match (
            &profile,
            open.state.check_share(view.shown.clone(), now_unix()),
        ) {
            (Some(_), _) => ShownLink {
                link: view
                    .shown
                    .clone()
                    .map(|shown| shown.link)
                    .unwrap_or_default(),
                expires_at: 0,
                free_code: false,
            },
            (None, Ok(shown)) => shown,
            (None, Err(toast)) => {
                if let Some(toast) = toast {
                    self.show_qr_toast(toast, cx);
                }
                return None;
            }
        };
        let card = match &profile {
            Some(face) => face.layout(),
            None => card_layout(CARD_WIDTH, view.peer_box()),
        };
        let (stills, pattern) = match open.state.gift() {
            Some(gift) => {
                let symbol = self.qr_gift_symbol(gift).map(|(image, _)| image);
                let model = self
                    .qr_playing_model(gift)
                    .or_else(|| self.qr_gift_model(gift).map(|(image, _)| image));
                let pattern = Pattern::Gift {
                    symbol: symbol.is_some(),
                    model: model.is_some(),
                };
                (symbol.into_iter().chain(model).collect(), pattern)
            }
            None => {
                let stills = open
                    .state
                    .emoji()
                    .iter()
                    .filter_map(|pick| self.qr_pick_image(pick))
                    .map(|(image, _)| image)
                    .collect::<Vec<_>>();
                (stills, Pattern::Emoji)
            }
        };
        // A code's picture is the first frame, a screenshot what is shown.
        let elapsed_ms = if profile.is_some() && !cx.reduce_motion() {
            i64::try_from(open.opened.elapsed().as_millis()).unwrap_or(0)
        } else {
            0
        };
        let name = view
            .label
            .as_ref()
            .filter(|_| view.peer_box() && profile.is_none())
            .and_then(|label| super::card::fit(label, &card, window));
        let picture = Picture {
            link: shown.link.clone(),
            ink: view.colors.ink,
            center: view.appearance.center,
            edge: view.appearance.edge,
            card,
            name,
            font: String::new(),
            name_widths: Vec::new(),
            stills,
            pattern,
            elapsed_ms,
            appearance: view.appearance,
            profile,
        };
        Some((shown, picture))
    }

    /// The box still shows what was drawn: the same link in the same
    /// colors, not about to run out (tdesktop `ImageIsCurrent`,
    /// `RefuseImage`).
    fn qr_image_current(
        &mut self,
        link: &str,
        appearance: &Appearance,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(view) = self.qr_view() else {
            return false;
        };
        let Some(open) = self.peer_qr.open.as_ref() else {
            return false;
        };
        if open.face == super::QrFace::Profile {
            let same = view.appearance == *appearance;
            if !same {
                self.show_qr_toast(QrToast::Changed, cx);
            }
            return same;
        }
        match open.state.check_share(view.shown, now_unix()) {
            Ok(shown) => {
                let same = shown.link == link && view.appearance == *appearance;
                if !same {
                    // The box changed while the picture was made: say so
                    // rather than let the press go nowhere.
                    self.show_qr_toast(QrToast::Changed, cx);
                }
                same
            }
            Err(toast) => {
                if let Some(toast) = toast {
                    self.show_qr_toast(toast, cx);
                }
                false
            }
        }
    }

    /// Make something of `picture` off the UI
    /// thread, then hand the result to `done`, with whether the box still
    /// shows what was drawn.
    pub(super) fn qr_export<T: Send + 'static>(
        &mut self,
        mut picture: Picture,
        window: &mut Window,
        make: impl FnOnce(&SvgRenderer, &Picture) -> Option<T> + Send + 'static,
        done: impl FnOnce(&mut Self, Option<T>, bool, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        if let Some(name) = &picture.name {
            picture.name_widths = name
                .lines
                .iter()
                .map(|line| super::card::bold_width(line, name.size, window))
                .collect();
        }
        picture.font = picture_font(window);
        if self.peer_qr.open.is_none() {
            return;
        }
        let renderer = cx.svg_renderer();
        let link = picture.link.clone();
        let appearance = picture.appearance.clone();
        let rendering = self.run_off_ui_held(
            move || make(&renderer, &picture),
            move |this, result, cx| {
                // The render is held by the box that asked (`Export::Rendering`),
                // so a box closed or replaced since dropped it: this answer
                // is that box's.
                let same_box = this.peer_qr.open.is_some();
                if let Some(open) = this.peer_qr.open.as_mut() {
                    open.export = Export::Idle;
                }
                let current = same_box && this.qr_image_current(&link, &appearance, cx);
                done(this, result, current, cx);
                cx.notify();
            },
            cx,
        );
        if let Some(open) = self.peer_qr.open.as_mut() {
            open.export = Export::Rendering(rendering);
        }
        cx.notify();
    }

    /// Copy: the card image, and the link where the clipboard takes both;
    /// on X11 and Wayland, the link.
    pub(super) fn qr_copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((shown, picture)) = self.qr_shareable(window, cx) else {
            return;
        };
        let profile = picture.profile.is_some();
        // A profile without a username has no link to copy beside it.
        let kind = match COPY_KIND {
            CopyKind::ImageAndLink if shown.link.is_empty() => CopyKind::Image,
            kind => kind,
        };
        if kind == CopyKind::Link {
            if shown.link.is_empty() {
                self.show_qr_toast(QrToast::Unavailable, cx);
                return;
            }
            cx.write_to_clipboard(ClipboardItem::new_string(shown.link));
            self.show_qr_toast(QrToast::LinkCopied, cx);
            return;
        }
        self.qr_export(
            picture,
            window,
            render_png,
            move |this, png, current, cx| match png {
                Some(png) if current => {
                    let (item, toast) = copy_item(kind, png, shown.link);
                    let toast = match toast {
                        QrToast::Copied if profile => QrToast::PictureCopied,
                        toast => toast,
                    };
                    cx.write_to_clipboard(item);
                    this.show_qr_toast(toast, cx);
                }
                None if current => this.show_qr_toast(QrToast::Unavailable, cx),
                _ => {}
            },
            cx,
        );
    }

    /// Share: pick a chat; the link goes into its composer with the card
    /// image attached, unsent.
    pub(in crate::ui) fn qr_share(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((shown, picture)) = self.qr_shareable(window, cx) else {
            return;
        };
        // The chooser is the window's that pressed Share, not the main
        // window's the export finishes in.
        let from = self.asking_window().flatten();
        self.qr_export(
            picture,
            window,
            |renderer, picture| {
                let png = render_png(renderer, picture)?;
                qiro::composer::clipboard_image_attachment(&png, "png")
                    .map(|file| TempFile::new(file.path))
            },
            move |this, image, current, cx| {
                let open = this.peer_qr.open.as_mut().filter(|_| current);
                let Some(open) = open else {
                    if let Some(card) = image {
                        super::remove_card_file(card.claim(), cx);
                    }
                    return;
                };
                open.share = super::QrShare::Chooser {
                    window: from,
                    image: image.map(TempFile::claim),
                };
                this.as_asked_by(from, |this| {
                    this.in_asking_window(cx, |this, _| {
                        this.share.choosing =
                            Some(crate::ui::share_state::ShareChoice::Text(shown.link))
                    });
                });
                this.set_note(crate::ui::status_note::StatusNote::silent(tr(
                    keys::Q_MISC_CHOOSE_A_CHAT_TO_SHARE_2,
                )));
            },
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::TempFile;
    use super::{
        CARD_WIDTH, CopyKind, FONT_FALLBACK, MARGIN, Part, Pattern, Picture, QrToast, Rgb,
        UsernameFit, card_layout, copy_item, gift_tiles, picture_svg, picture_tiles,
    };
    use gpui_kit::ClipboardEntry;
    use qiro::peer_qr::appearance::Appearance;

    fn still() -> std::sync::Arc<gpui_kit::RenderImage> {
        std::sync::Arc::new(gpui_kit::RenderImage::new(smallvec::SmallVec::from_buf([
            image::Frame::new(image::RgbaImage::new(1, 1)),
        ])))
    }

    #[test]
    fn a_later_moment_moves_the_emoji() {
        let card = card_layout(CARD_WIDTH, true);
        assert_ne!(picture_tiles(1, &card, 0), picture_tiles(1, &card, 900));
        assert_ne!(
            gift_tiles(true, true, &card, 0),
            gift_tiles(true, true, &card, 900)
        );
    }

    #[test]
    fn the_picture_holds_the_code_the_name_and_the_pattern() {
        let card = card_layout(CARD_WIDTH, true);
        let picture = Picture {
            link: "https://t.me/qiro".into(),
            ink: Rgb::hex(0x22_3344),
            center: Rgb::hex(0x44_5566),
            edge: Rgb::hex(0x11_2233),
            card,
            name: Some(UsernameFit {
                size: 30.,
                lines: vec!["@QIRO".into()],
            }),
            font: FONT_FALLBACK.into(),
            name_widths: vec![120.],
            stills: vec![still()],
            pattern: Pattern::Emoji,
            elapsed_ms: 0,
            profile: None,
            appearance: Appearance {
                center: Rgb::hex(0x44_5566),
                edge: Rgb::hex(0x11_2233),
                emoji: Vec::new(),
                gift: None,
            },
        };
        let svg = picture_svg(&picture, Part::All).expect("svg");
        assert!(svg.contains("@QIRO"));
        assert!(svg.contains(r#"textLength="120""#));
        assert!(svg.contains("fill=\"#223344\""));
        assert!(svg.contains("radialGradient"));
        assert!(svg.contains("rotate("));
        // The GIF's layers together hold the same, each only its own.
        let backdrop = picture_svg(&picture, Part::Backdrop).expect("svg");
        assert!(backdrop.contains("url(#b)") && !backdrop.contains("@QIRO"));
        let card = picture_svg(&picture, Part::Card).expect("svg");
        assert!(card.contains("@QIRO") && !card.contains("url(#b)") && !card.contains("<image"));
    }

    #[test]
    fn a_gift_picture_puts_faint_symbols_under_the_models_off_the_card() {
        let card = card_layout(CARD_WIDTH, true);
        let tiles = gift_tiles(true, true, &card, 0);
        let symbols: Vec<_> = tiles.iter().filter(|tile| tile.still == 0).collect();
        let models: Vec<_> = tiles.iter().filter(|tile| tile.still == 1).collect();
        assert!(!symbols.is_empty() && !models.is_empty());
        assert!(symbols.iter().all(|tile| tile.opacity < 1.));
        assert!(models.iter().all(|tile| tile.opacity == 1.));
        let first_model = tiles.iter().position(|tile| tile.still == 1);
        assert!(first_model.is_some_and(|at| tiles.iter().skip(at).all(|tile| tile.still == 1)));
        let card_rect = super::Rect::new(MARGIN, MARGIN, card.width, card.height);
        assert!(
            tiles
                .iter()
                .all(|tile| !super::behind_card(&card_rect, tile.x, tile.y, tile.size))
        );
        let tiles = gift_tiles(true, false, &card, 0);
        assert!(tiles.iter().all(|tile| tile.still == 0));
    }

    /// Sweep r3-11, 19-005: a share render nobody claimed (its task was
    /// dropped with the box) leaves no card file; a claimed one stays.
    #[test]
    fn an_unclaimed_card_file_is_removed_and_a_claimed_one_stays() {
        let dir = std::env::temp_dir().join(format!("qiro-temp-card-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let dropped = dir.join("dropped.png");
        let kept = dir.join("kept.png");
        let _ = std::fs::write(&dropped, b"png");
        let _ = std::fs::write(&kept, b"png");
        drop(TempFile::new(dropped.clone()));
        let path = TempFile::new(kept.clone()).claim();
        assert!(!dropped.exists());
        assert_eq!(path, kept);
        assert!(kept.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn copy_holds_what_the_platform_clipboard_can_take() {
        let png = b"\x89PNG".to_vec();
        let link = "https://t.me/qiro".to_string();
        let (item, toast) = copy_item(CopyKind::Image, png.clone(), link.clone());
        assert_eq!(toast, QrToast::Copied);
        assert!(matches!(
            item.entries.as_slice(),
            [ClipboardEntry::Image(_)]
        ));
        let (item, toast) = copy_item(CopyKind::ImageAndLink, png.clone(), link.clone());
        assert_eq!(toast, QrToast::Copied);
        assert!(matches!(
            item.entries.as_slice(),
            [ClipboardEntry::Image(_), ClipboardEntry::String(text)] if text.text == link
        ));
        let (item, toast) = copy_item(CopyKind::Link, png, link.clone());
        assert_eq!(toast, QrToast::LinkCopied);
        assert_eq!(item.text(), Some(link));
    }
}
