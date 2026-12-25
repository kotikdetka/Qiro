//! Qiro's «Скриншот профиля» (`peer_qr_box.cpp` `ProfileExportCard`):
//! your photo as a square cover with the name and @username over a dark
//! veil, and the bio under it. The box around it is the QR box's; this is
//! what goes where the code card would be, on screen and in the picture.
#![deny(clippy::indexing_slicing)]

use super::super::app::QiroApp;
use super::card::hsla;
use super::view_model::QrView;
use gpui_kit::component::theme::ActiveTheme;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::ids::FileId;
use qiro::local_path::sandboxed_display_path;
use qiro::peer_qr::color::{Rgb, Rgba};
use qiro::peer_qr::layout::{CARD_WIDTH, CardLayout, SHADOW_ALPHA, SHADOW_RADIUS, SHADOW_SHIFT};
use qiro::peer_qr::pattern::Rect;
use qiro::peer_qr::state::{QrPeer, QrSubject};
use qiro::state::UserFullInfoData;
use std::path::PathBuf;
use std::sync::Arc;

/// `kSpace24`: the text's side margin.
pub(super) const INSET: f64 = 24.;
/// `kSpace16`: above and below the bio.
const GAP: f64 = 16.;
/// `kSpace4`: between the name and the @username.
const SMALL_GAP: f64 = 4.;
/// The avatar on a card without a photo.
pub(super) const AVATAR: f64 = 96.;
/// `kTrackTitle` 22/30 bold, `kTrackArtist` 15/22, `kCompactArtist` 14/20.
pub(super) const NAME_SIZE: f64 = 22.;
pub(super) const NAME_LINE: f64 = 30.;
pub(super) const HANDLE_SIZE: f64 = 15.;
pub(super) const HANDLE_LINE: f64 = 22.;
pub(super) const BIO_SIZE: f64 = 14.;
pub(super) const BIO_LINE: f64 = 20.;
/// The name's bottom above the cover's bottom.
const NAME_LIFT: f64 = 10.;
/// The marks by the name: a large custom emoji (24 × 1.12).
const MARK: f64 = 27.;
/// The verifying bot's icon stands this much left of the name's margin.
const MARK_OUTSET: f64 = 3.;
/// Between that icon and the name.
const ICON_GAP: f64 = 6.;
/// Between the name and the emoji status.
const STATUS_GAP: f64 = 3.;
/// How far the veil fades in above the name.
const FEATHER: f64 = 44.;
/// `BoxParts::CardRadius`.
pub(super) const RADIUS: f64 = 22.;
/// The veil's alpha at the cover's bottom (234 of 255).
pub(super) const VEIL_ALPHA: f32 = 0.92;
/// Where the veil reaches full strength, as a share of its height: the
/// fade rises fast, as Qiro's curve does.
pub(super) const VEIL_FULL_AT: f32 = 0.6;
/// The @username over a photo (215 of 255).
const HANDLE_ALPHA: f32 = 0.84;

/// A custom emoji on the name's line, cut to what it draws.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Mark {
    still: Arc<RenderImage>,
    width: f64,
}

impl Mark {
    fn new(still: Arc<RenderImage>) -> Self {
        let size = still.size(0);
        let (width, height) = (f64::from(size.width.0), f64::from(size.height.0));
        Self {
            still,
            width: MARK * width / height.max(1.),
        }
    }
}

/// What the profile card shows, read from the session for one frame.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ProfileFace {
    /// Your name, cut with "…" to the card's width.
    pub(super) name: String,
    pub(super) name_width: f64,
    /// The verifying bot's icon, before the name.
    pub(super) icon: Option<Mark>,
    /// The emoji status, after the name.
    pub(super) status: Option<Mark>,
    pub(super) handle: Option<(String, f64)>,
    /// The bio's rows as the card wraps them, each with its width.
    pub(super) bio: Vec<(String, f64)>,
    pub(super) photo: Option<PathBuf>,
    pub(super) initials: String,
    /// The circle behind the initials, top to bottom.
    pub(super) circle: (u32, u32),
    /// The box's center color, which tints the veil and the bio footer.
    pub(super) backdrop: Rgb,
    /// The card itself (`windowBg`).
    pub(super) surface: Rgb,
    /// The cover without a photo (`windowBgOver`) and the text on it.
    pub(super) empty: Rgb,
    pub(super) title: Rgb,
    pub(super) subtitle: Rgb,
}

impl ProfileFace {
    pub(super) fn height(&self) -> f64 {
        if self.bio.is_empty() {
            CARD_WIDTH
        } else {
            CARD_WIDTH + GAP + self.bio.len() as f64 * BIO_LINE + GAP
        }
    }

    /// The card's geometry for the box and the picture: no code on it.
    pub(super) fn layout(&self) -> CardLayout {
        let none = Rect::new(0., 0., 0., 0.);
        CardLayout {
            width: CARD_WIDTH,
            height: self.height(),
            qr: none,
            logo: none,
            band: none,
            radius: RADIUS,
        }
    }

    pub(super) fn name_top(&self) -> f64 {
        let handle = if self.handle.is_some() {
            SMALL_GAP + HANDLE_LINE
        } else {
            0.
        };
        CARD_WIDTH - NAME_LIFT - NAME_LINE - handle
    }

    /// Where the name starts: at the margin, or past the icon.
    pub(super) fn name_left(&self) -> f64 {
        name_left(self.icon.as_ref())
    }

    /// The marks by the name, each with its left edge.
    fn marks(&self) -> impl Iterator<Item = (&Mark, f64)> {
        let icon = self.icon.as_ref().map(|icon| (icon, INSET - MARK_OUTSET));
        let after = self.name_left() + self.name_width + STATUS_GAP;
        let status = self.status.as_ref().map(|status| (status, after));
        icon.into_iter().chain(status)
    }

    fn mark_top(&self) -> f64 {
        self.name_top() + (NAME_LINE - MARK) / 2.
    }

    pub(super) fn handle_top(&self) -> f64 {
        self.name_top() + NAME_LINE + SMALL_GAP
    }

    pub(super) fn veil_top(&self) -> f64 {
        (self.name_top() - FEATHER).max(0.)
    }

    pub(super) fn bio_top(&self) -> f64 {
        CARD_WIDTH + GAP
    }

    pub(super) fn avatar_top(&self) -> f64 {
        ((self.name_top() - AVATAR) / 2.).floor()
    }

    fn light(&self) -> bool {
        hsla(self.backdrop).l >= 0.5
    }

    /// The dark veil under the name: the backdrop's hue, deep.
    pub(super) fn veil(&self) -> Rgb {
        tone(self.backdrop, 0.64, 0.13)
    }

    /// Under the bio: the backdrop's hue, light or deep as it is.
    pub(super) fn footer(&self) -> Rgb {
        tone(self.backdrop, 0.58, if self.light() { 0.84 } else { 0.24 })
    }

    pub(super) fn bio_ink(&self) -> Rgb {
        if self.light() {
            Rgb {
                r: 37,
                g: 31,
                b: 35,
            }
        } else {
            Rgb {
                r: 239,
                g: 233,
                b: 237,
            }
        }
    }

    pub(super) fn name_ink(&self) -> Rgb {
        if self.photo.is_some() {
            Rgb::WHITE
        } else {
            self.title
        }
    }

    pub(super) fn handle_ink(&self) -> Rgba {
        if self.photo.is_some() {
            Rgba::new(Rgb::WHITE, HANDLE_ALPHA)
        } else {
            Rgba::new(self.subtitle, 1.)
        }
    }
}

fn name_left(icon: Option<&Mark>) -> f64 {
    icon.map_or(INSET, |icon| {
        INSET - MARK_OUTSET + icon.width.ceil() + ICON_GAP
    })
}

/// `color` at `lightness`, its saturation held to `max_saturation`.
fn tone(color: Rgb, max_saturation: f32, lightness: f32) -> Rgb {
    let base = hsla(color);
    to_rgb(Hsla {
        h: base.h,
        s: base.s.min(max_saturation),
        l: lightness,
        a: 1.,
    })
}

fn to_rgb(color: Hsla) -> Rgb {
    let color: gpui_kit::Rgba = color.into();
    let channel = |value: f32| (value.clamp(0., 1.) * 255.).round() as u8;
    Rgb {
        r: channel(color.r),
        g: channel(color.g),
        b: channel(color.b),
    }
}

/// `text` at `size` and `weight`, measured with the window's font.
fn text_width(text: &str, size: f64, weight: FontWeight, window: &Window) -> f64 {
    let mut font = window.text_style().font();
    font.weight = weight;
    let run = TextRun {
        len: text.len(),
        font,
        color: gpui_kit::white(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window.text_system().shape_line(
        SharedString::from(text.to_string()),
        px(size as f32),
        &[run],
        None,
    );
    f64::from(f32::from(line.width))
}

/// `text` cut with "…" until it fits in `width`, and its width.
fn elided(text: &str, size: f64, weight: FontWeight, width: f64, window: &Window) -> (String, f64) {
    let full = text_width(text, size, weight, window);
    if full <= width {
        return (text.to_string(), full);
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let cut = format!("{}…", chars.iter().collect::<String>().trim_end());
        let cut_width = text_width(&cut, size, weight, window);
        if cut_width <= width {
            return (cut, cut_width);
        }
    }
    ("…".to_string(), text_width("…", size, weight, window))
}

/// `text` wrapped at `width` the way the window lays it out, one entry a
/// row, with each row's width.
fn wrapped_rows(text: &str, width: f64, window: &Window) -> Vec<(String, f64)> {
    let run = TextRun {
        len: text.len(),
        font: window.text_style().font(),
        color: gpui_kit::white(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let Ok(lines) = window.text_system().shape_text(
        SharedString::from(text.to_string()),
        px(BIO_SIZE as f32),
        &[run],
        Some(px(width as f32)),
        None,
    ) else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for line in &lines {
        let unwrapped = &line.unwrapped_layout;
        let breaks = line.wrap_boundaries.iter().filter_map(|wrap| {
            Some(
                unwrapped
                    .runs
                    .get(wrap.run_ix)?
                    .glyphs
                    .get(wrap.glyph_ix)?
                    .index,
            )
        });
        let mut start = 0;
        for end in breaks.chain([line.len()]) {
            let row = line.text.get(start..end).unwrap_or_default().trim_end();
            let left = unwrapped.x_for_index(start);
            let right = unwrapped.x_for_index(start + row.len());
            rows.push((row.to_string(), f64::from(f32::from(right - left))));
            start = end;
        }
    }
    rows
}

/// The photo a profile shows at its largest: the one you set for the
/// person, theirs, or their public one.
fn largest_photo(info: &UserFullInfoData) -> Option<FileId> {
    let extras = &info.extras;
    [&extras.personal_photo, &extras.photo, &extras.public_photo]
        .into_iter()
        .flatten()
        .map(|photo| photo.full_file_id)
        .find(|id| id.0 != 0)
}

impl QiroApp {
    /// Whose profile card the open box shows.
    pub(super) fn qr_profile_user(&self) -> Option<i64> {
        let open = self.peer_qr.open.as_ref()?;
        match open.state.subject {
            QrSubject::Peer(QrPeer::User(user_id)) if open.face == super::QrFace::Profile => {
                Some(user_id)
            }
            _ => None,
        }
    }

    /// The sharpest photo of `user_id` that is on disk.
    fn qr_profile_photo(&self, user_id: i64) -> Option<PathBuf> {
        let session = self.session()?;
        let info = session.user_full_info(user_id);
        let on_disk = |id: i32| session.media.files.get(&id)?.usable_path();
        info.and_then(largest_photo)
            .and_then(|id| on_disk(id.0))
            .or_else(|| on_disk(info?.photo_file_id?))
            .or_else(|| session.user_photo_path(user_id))
            .and_then(|path| sandboxed_display_path(path, &self.media_display_roots()))
    }

    /// The card's largest photo, when it still has to be downloaded.
    pub(super) fn qr_missing_photo(&self) -> Option<FileId> {
        let session = self.session()?;
        let photo = largest_photo(session.user_full_info(self.qr_profile_user()?)?)?;
        (session.should_download(photo) && !session.media.downloads.is_stalled_auto(photo.0))
            .then_some(photo)
    }

    /// The custom emoji before and after the name on `user_id`'s card.
    pub(super) fn qr_mark_ids(&self, user_id: i64) -> [Option<i64>; 2] {
        let Some(session) = self.session() else {
            return [None, None];
        };
        let status = session
            .user(user_id)
            .filter(|user| user.is_premium && session.premium_badges_shown())
            .map(|user| user.emoji_status_id)
            .filter(|id| *id != 0);
        [session.user_bot_verification_icon(user_id), status]
    }

    /// The colour of the name and of the marks that take it.
    pub(super) fn qr_mark_ink(&self, user_id: i64, cx: &App) -> Rgb {
        if self.qr_profile_photo(user_id).is_some() {
            Rgb::WHITE
        } else {
            to_rgb(cx.theme().foreground)
        }
    }

    /// The open box's profile card, when it shows one.
    pub(super) fn qr_profile_face(
        &self,
        view: &QrView,
        window: &Window,
        cx: &App,
    ) -> Option<ProfileFace> {
        let user_id = self.qr_profile_user()?;
        let session = self.session()?;
        let user = session.user(user_id)?;
        let info = session.user_full_info(user_id);
        let photo = self.qr_profile_photo(user_id);
        let ink = self.qr_mark_ink(user_id, cx);
        let [icon, status] = self
            .qr_mark_ids(user_id)
            .map(|id| self.qr_mark(id?, ink).map(Mark::new));
        let status_width = status.as_ref().map_or(0., |mark| STATUS_GAP + mark.width);
        let name_room = (CARD_WIDTH - INSET - name_left(icon.as_ref()) - status_width).max(1.);
        let text_width = CARD_WIDTH - 2. * INSET;
        let display = user.display_name();
        let (name, name_width) = elided(&display, NAME_SIZE, FontWeight::BOLD, name_room, window);
        let handle = (!user.username.is_empty()).then(|| {
            elided(
                &format!("@{}", user.username),
                HANDLE_SIZE,
                FontWeight::NORMAL,
                text_width,
                window,
            )
        });
        let bio = info
            .map(|info| info.bio.trim())
            .filter(|bio| !bio.is_empty())
            .map(|bio| wrapped_rows(bio, text_width, window))
            .unwrap_or_default();
        let theme = cx.theme();
        Some(ProfileFace {
            name,
            name_width,
            icon,
            status,
            handle,
            bio,
            photo,
            initials: crate::ui::message_text::avatar_initials(&display),
            circle: crate::ui::message_text::initials_gradient(&display),
            backdrop: view.appearance.center,
            surface: to_rgb(theme.background),
            empty: to_rgb(theme.secondary),
            title: to_rgb(theme.foreground),
            subtitle: to_rgb(theme.muted_foreground),
        })
    }
}

/// The card on screen, `scale` times its size at rest; the caller places it.
pub(super) fn profile_card(face: &ProfileFace, scale: f64) -> Stateful<Div> {
    let at = |value: f64| px((value * scale) as f32);
    let shadow = BoxShadow {
        color: gpui_kit::black().opacity(SHADOW_ALPHA),
        offset: point(px(0.), at(SHADOW_SHIFT)),
        blur_radius: at(SHADOW_RADIUS),
        spread_radius: px(0.),
        inset: false,
    };
    let base = if face.bio.is_empty() {
        face.surface
    } else {
        face.footer()
    };
    // GPUI does not clip children to the card's corners, so the cover rounds itself.
    let corners = |el: Div| {
        if face.bio.is_empty() {
            el.rounded(at(RADIUS))
        } else {
            el.rounded_t(at(RADIUS))
        }
    };
    let cover = match &face.photo {
        Some(path) => div()
            .absolute()
            .top_0()
            .left_0()
            .size(at(CARD_WIDTH))
            .child(
                img(path.clone())
                    .size(at(CARD_WIDTH))
                    .when(face.bio.is_empty(), |el| el.rounded(at(RADIUS)))
                    .when(!face.bio.is_empty(), |el| el.rounded_t(at(RADIUS)))
                    .object_fit(ObjectFit::Cover),
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top(at(face.veil_top()))
                    .w(at(CARD_WIDTH))
                    .h(at(CARD_WIDTH - face.veil_top()))
                    .when(face.bio.is_empty(), |el| el.rounded_b(at(RADIUS)))
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(hsla(face.veil()).opacity(0.), 0.),
                        linear_color_stop(hsla(face.veil()).opacity(VEIL_ALPHA), VEIL_FULL_AT),
                    )),
            ),
        None => corners(div())
            .absolute()
            .top_0()
            .left_0()
            .size(at(CARD_WIDTH))
            .bg(hsla(face.empty))
            .child(
                div()
                    .absolute()
                    .left(at(((CARD_WIDTH - AVATAR) / 2.).floor()))
                    .top(at(face.avatar_top()))
                    .child(crate::ui::chat_row::chat_avatar(
                        &face.name,
                        None,
                        (AVATAR * scale) as f32,
                    )),
            ),
    };
    let text = |top: f64, size: f64, line: f64| {
        div()
            .absolute()
            .left(at(INSET))
            .top(at(top))
            .w(at(CARD_WIDTH - 2. * INSET))
            .h(at(line))
            .flex()
            .items_center()
            .whitespace_nowrap()
            .overflow_hidden()
            .text_size(at(size))
            .line_height(at(line))
    };
    let handle_ink = face.handle_ink();
    div()
        .id("profile-screenshot-card")
        .debug_selector(|| "profile-screenshot-card".into())
        .relative()
        .w(at(CARD_WIDTH))
        .h(at(face.height()))
        .rounded(at(RADIUS))
        .overflow_hidden()
        .bg(hsla(base))
        .shadow(vec![shadow])
        .child(cover)
        .children(face.marks().map(|(mark, left)| {
            img(mark.still.clone())
                .absolute()
                .left(at(left))
                .top(at(face.mark_top()))
                .w(at(mark.width))
                .h(at(MARK))
        }))
        .child(
            text(face.name_top(), NAME_SIZE, NAME_LINE)
                .left(at(face.name_left()))
                .w(at(CARD_WIDTH - face.name_left()))
                .font_weight(FontWeight::BOLD)
                .text_color(hsla(face.name_ink()))
                .child(face.name.clone()),
        )
        .children(face.handle.as_ref().map(|(handle, _)| {
            text(face.handle_top(), HANDLE_SIZE, HANDLE_LINE)
                .text_color(hsla(handle_ink.rgb).opacity(handle_ink.alpha))
                .child(handle.clone())
        }))
        .children(face.bio.iter().enumerate().map(|(index, (row, _))| {
            text(face.bio_top() + index as f64 * BIO_LINE, BIO_SIZE, BIO_LINE)
                .text_color(hsla(face.bio_ink()))
                .child(row.clone())
        }))
}

fn hex(color: Rgb) -> String {
    format!("#{:06X}", color.to_hex())
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The photo as a PNG data URI, read and re-encoded so the renderer takes
/// any format the photo came in.
fn photo_uri(path: &std::path::Path) -> Option<String> {
    use base64::Engine as _;
    let image = image::open(path).ok()?.to_rgba8();
    let mut png = std::io::Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png.into_inner())
    ))
}

/// One line of text at `(x, middle)`, stretched to the width the box
/// measured so the picture matches the box whichever font it finds.
fn svg_text(
    x: f64,
    middle: f64,
    text: &str,
    width: f64,
    style: &str,
    fill: Rgba,
    font: &str,
) -> String {
    let opacity = if fill.alpha < 1. {
        format!(r#" fill-opacity="{}""#, fill.alpha)
    } else {
        String::new()
    };
    let length = if width > 0. {
        format!(r#" textLength="{width}" lengthAdjust="spacingAndGlyphs""#)
    } else {
        String::new()
    };
    format!(
        r#"<text x="{x}" y="{middle}" font-family="{}" {style} fill="{}"{opacity} dominant-baseline="central"{length}>{}</text>"#,
        escape(font),
        hex(fill.rgb),
        escape(text)
    )
}

/// The card for the saved picture, its top left at `(left, top)`: what
/// [`profile_card`] shows, as SVG.
pub(super) fn profile_svg(face: &ProfileFace, left: f64, top: f64, font: &str) -> String {
    let (w, h) = (CARD_WIDTH, face.height());
    let base = if face.bio.is_empty() {
        face.surface
    } else {
        face.footer()
    };
    let mut svg = format!(
        r#"<defs><clipPath id="pc"><rect x="{left}" y="{top}" width="{w}" height="{h}" rx="{RADIUS}"/></clipPath><linearGradient id="pv" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{veil}" stop-opacity="0"/><stop offset="{VEIL_FULL_AT}" stop-color="{veil}" stop-opacity="{VEIL_ALPHA}"/><stop offset="1" stop-color="{veil}" stop-opacity="{VEIL_ALPHA}"/></linearGradient></defs><rect x="{left}" y="{}" width="{w}" height="{h}" rx="{RADIUS}" fill="black" fill-opacity="{SHADOW_ALPHA}" filter="url(#s)"/><g clip-path="url(#pc)"><rect x="{left}" y="{top}" width="{w}" height="{h}" fill="{}"/>"#,
        top + SHADOW_SHIFT,
        hex(base),
        veil = hex(face.veil()),
    );
    let photo = face.photo.as_deref().and_then(photo_uri);
    match &photo {
        Some(uri) => {
            let veil_top = face.veil_top();
            svg.push_str(&format!(
                r#"<image x="{left}" y="{top}" width="{w}" height="{w}" preserveAspectRatio="xMidYMid slice" xlink:href="{uri}"/><rect x="{left}" y="{}" width="{w}" height="{}" fill="url(#pv)"/>"#,
                top + veil_top,
                w - veil_top,
            ));
        }
        None => {
            let (from, till) = face.circle;
            let radius = AVATAR / 2.;
            let (cx, cy) = (left + w / 2., top + face.avatar_top() + radius);
            svg.push_str(&format!(
                r##"<rect x="{left}" y="{top}" width="{w}" height="{w}" fill="{}"/><linearGradient id="pa" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient><circle cx="{cx}" cy="{cy}" r="{radius}" fill="url(#pa)"/><text x="{cx}" y="{cy}" font-family="{}" font-size="{}" font-weight="600" fill="#FFFFFF" text-anchor="middle" dominant-baseline="central">{}</text>"##,
                hex(face.empty),
                hex(Rgb::hex(from)),
                hex(Rgb::hex(till)),
                escape(font),
                AVATAR * 0.4,
                escape(&face.initials),
            ));
        }
    }
    // The ink follows the photo the picture could read, not the box's.
    let (name_ink, handle_ink) = if photo.is_some() {
        (Rgb::WHITE, Rgba::new(Rgb::WHITE, HANDLE_ALPHA))
    } else {
        (face.title, Rgba::new(face.subtitle, 1.))
    };
    for (mark, x) in face.marks() {
        if let Some(uri) = super::export::still_uri(&mark.still) {
            svg.push_str(&format!(
                r#"<image x="{}" y="{}" width="{}" height="{MARK}" xlink:href="{uri}"/>"#,
                left + x,
                top + face.mark_top(),
                mark.width,
            ));
        }
    }
    svg.push_str(&svg_text(
        left + face.name_left(),
        top + face.name_top() + NAME_LINE / 2.,
        &face.name,
        face.name_width,
        &format!(r#"font-size="{NAME_SIZE}" font-weight="bold""#),
        Rgba::new(name_ink, 1.),
        font,
    ));
    if let Some((handle, width)) = &face.handle {
        svg.push_str(&svg_text(
            left + INSET,
            top + face.handle_top() + HANDLE_LINE / 2.,
            handle,
            *width,
            &format!(r#"font-size="{HANDLE_SIZE}""#),
            handle_ink,
            font,
        ));
    }
    svg.push_str("</g>");
    for (index, (row, width)) in face.bio.iter().enumerate() {
        svg.push_str(&svg_text(
            left + INSET,
            top + face.bio_top() + index as f64 * BIO_LINE + BIO_LINE / 2.,
            row,
            *width,
            &format!(r#"font-size="{BIO_SIZE}""#),
            Rgba::new(face.bio_ink(), 1.),
            font,
        ));
    }
    svg
}

#[cfg(test)]
mod tests {
    use super::{Mark, ProfileFace, profile_svg};
    use qiro::peer_qr::color::Rgb;

    fn face(bio: usize) -> ProfileFace {
        ProfileFace {
            name: "Ann <Lee>".into(),
            name_width: 100.,
            icon: None,
            status: None,
            handle: Some(("@ann".into(), 40.)),
            bio: (0..bio).map(|row| (format!("row {row}"), 80.)).collect(),
            photo: None,
            initials: "AL".into(),
            circle: (0x10_1010, 0x20_2020),
            backdrop: Rgb::hex(0x22_3344),
            surface: Rgb::hex(0x10_1010),
            empty: Rgb::hex(0x20_2020),
            title: Rgb::WHITE,
            subtitle: Rgb::hex(0x99_9999),
        }
    }

    #[test]
    fn the_card_grows_by_the_bio_and_keeps_the_name_above_the_cover_bottom() {
        let plain = face(0);
        assert_eq!(plain.height(), 288.);
        let with_bio = face(2);
        assert_eq!(with_bio.height(), 288. + 16. + 40. + 16.);
        // Name 30 and @username 4 + 22, 10 above the cover's bottom.
        assert_eq!(plain.name_top(), 288. - 10. - 30. - 26.);
        assert_eq!(plain.handle_top(), plain.name_top() + 34.);
    }

    #[test]
    fn the_name_stands_between_the_icon_and_the_status() {
        let mark = |width: u32| {
            Mark::new(std::sync::Arc::new(gpui_kit::RenderImage::new(
                smallvec::SmallVec::from_buf([image::Frame::new(image::RgbaImage::new(
                    width, 100,
                ))]),
            )))
        };
        let mut face = face(0);
        assert_eq!(face.name_left(), 24.);
        face.icon = Some(mark(100));
        face.status = Some(mark(50));
        assert_eq!(face.name_left(), 21. + 27. + 6.);
        let lefts: Vec<f64> = face.marks().map(|(_, left)| left).collect();
        assert_eq!(lefts, [21., 54. + 100. + 3.]);
        let svg = profile_svg(&face, 0., 0., "Inter");
        assert_eq!(svg.matches("<image").count(), 2);
    }

    #[test]
    fn the_picture_holds_the_name_handle_and_bio_escaped() {
        let svg = profile_svg(&face(2), 51., 51., "Inter");
        assert!(svg.contains("Ann &lt;Lee&gt;"));
        assert!(svg.contains("@ann"));
        assert!(svg.contains("row 1"));
        assert!(svg.contains(r#"textLength="100""#));
        assert!(svg.contains("<circle"));
    }
}
