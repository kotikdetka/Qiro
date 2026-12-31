//! Text that names an amount of Telegram Stars: every star sign in it is
//! drawn as Telegram's own golden star. The font's sign is a plain grey one.

use gpui::{
    AnyElement, App, AvailableSpace, Image, ImageFormat, ImageSource, IntoElement, ObjectFit,
    ParentElement, Pixels, Point, SharedString, Styled, StyledImage, StyledText, TextAlign, TextLayout,
    Window, canvas, div, img, point, px, size,
};

/// Telegram's own Stars star (tdesktop `settings/star.svg`, coloured as in
/// `CreditsIconSvg`: `creditsBg1`→`creditsBg2` gradient, `creditsStroke`
/// 3px outline, view box widened by the stroke).
const STAR_SVG: &str = concat!(
    "<svg width='90' height='87' viewBox='-3 -3 90 87' xmlns='http://www.w3.org/2000/svg'>",
    "<defs><linearGradient id='g' x1='0' x2='1' y1='1' y2='0'>",
    "<stop offset='0' stop-color='#ffb222'/><stop offset='1' stop-color='#ffd951'/>",
    "</linearGradient></defs>",
    "<g stroke='#da8735' stroke-width='3' fill='url(#g)' fill-rule='evenodd' transform='translate(-190 -73)'>",
    "<path d='M217.584175 95.7198452l10.102137-20.1302773C228.851735 73.2672578 231.669488 72.3342655 233.979937 73.5056713 234.886993 73.9655512 235.620771 74.7092927 236.070698 75.6248193l9.540513 19.41335C246.390574 96.6240434 247.914247 97.7068442 249.661599 97.9165844L269.640156 100.314675C272.352386 100.640233 274.288515 103.114133 273.96462 105.840286 273.831224 106.963049 273.321003 108.006556 272.518147 108.798619l-15.7911 15.578821C256.089452 125.006464 255.780497 125.898568 255.89167 126.789576L258.515919 147.821772C258.891602 150.832711 256.767771 153.579675 253.772209 153.957287 252.636962 154.100393 251.485656 153.881854 250.480518 153.332463L233.796907 144.21349C232.589892 143.553757 231.136827 143.534799 229.913183 144.162822l-17.2854 8.871545C210.195073 154.282929 207.215982 153.312865 205.973797 150.867667 205.509027 149.952785 205.337643 148.915649 205.483212 147.898872L206.864713 138.249309C207.540411 133.529666 210.458736 129.435705 214.68762 127.274973L233.885915 117.465678C234.398537 117.203755 234.602854 116.57373 234.342269 116.058476 234.140381 115.659283 233.708181 115.433429 233.267119 115.496635l-23.479483 3.364749C206.198378 119.375746 202.558336 118.361996 199.744254 116.064306L191.92377 109.678904C189.692048 107.856709 189.352516 104.561073 191.165405 102.317895 192.008458 101.274743 193.218498 100.597614 194.544752 100.426837L214.594132 97.8451554C215.880032 97.679575 217.000319 96.8832795 217.584175 95.7198452z'/>",
    "</g></svg>"
);

/// The star image, made once.
fn star_image() -> ImageSource {
    static STAR: std::sync::OnceLock<std::sync::Arc<Image>> = std::sync::OnceLock::new();
    ImageSource::Image(
        STAR.get_or_init(|| {
            std::sync::Arc::new(Image::from_bytes(
                ImageFormat::Svg,
                STAR_SVG.as_bytes().to_vec(),
            ))
        })
        .clone(),
    )
}

/// An inline Telegram Stars star `size` pixels tall.
pub fn star_icon(size: f32) -> AnyElement {
    img(star_image())
        .size(px(size))
        .flex_none()
        .object_fit(ObjectFit::Contain)
        .into_any_element()
}

/// What stands in the text where a star is drawn: a space one em wide. It is
/// as many bytes as either star sign, so ranges into the text stay right.
const GAP: &str = "\u{2003}";

/// `text` with a [`GAP`] for every star sign, and where those are.
pub fn split_stars(text: &str) -> (String, Vec<usize>) {
    let stars = text
        .char_indices()
        .filter(|(_, sign)| matches!(sign, '\u{2605}' | '\u{2B50}'))
        .map(|(ix, _)| ix)
        .collect();
    (text.replace(['\u{2605}', '\u{2B50}'], GAP), stars)
}

/// `text` with the space between an amount and its star unbreakable, so a
/// row never begins with the star of the row above.
fn with_amounts_whole(text: &str) -> String {
    let mut whole = String::with_capacity(text.len());
    let mut signs = text.chars().peekable();
    while let Some(sign) = signs.next() {
        let parts_amount = sign == ' '
            && whole.ends_with(|before: char| before.is_ascii_digit())
            && matches!(signs.peek(), Some('\u{2605}' | '\u{2B50}'));
        whole.push(if parts_amount { '\u{A0}' } else { sign });
    }
    whole
}

/// `text` that wraps, aligns and truncates as any other, its star signs
/// drawn as Telegram's star.
pub fn star_text(text: impl Into<SharedString>) -> AnyElement {
    let text = text.into();
    let (shown, stars) = split_stars(&with_amounts_whole(&text));
    if stars.is_empty() {
        return text.into_any_element();
    }
    let styled = StyledText::new(shown.clone());
    let layout = styled.layout().clone();
    div()
        .relative()
        .child(styled)
        .child(star_layer(layout, shown.into(), stars))
        .into_any_element()
}

/// The stars over a paragraph from [`split_stars`]: a child after it, in the
/// same relative box.
pub fn star_layer(layout: TextLayout, text: SharedString, stars: Vec<usize>) -> impl IntoElement {
    canvas(
        move |_, window, cx| {
            stars
                .iter()
                .filter_map(|&at| placed_star(&layout, &text, at, window, cx))
                .collect::<Vec<_>>()
        },
        |_, stars, window, cx| {
            for mut star in stars {
                star.paint(window, cx);
            }
        },
    )
    .absolute()
    .size_0()
}

/// Where a sign's row really is, from the places before and after it: for
/// the first sign of a wrapped row the place before it is the end of the
/// row above.
fn place_in_row(start: Point<Pixels>, end: Point<Pixels>, left: Pixels) -> Point<Pixels> {
    if end.y > start.y {
        point(left, end.y)
    } else {
        start
    }
}

fn placed_star(
    layout: &TextLayout,
    text: &str,
    at: usize,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let start = place_in_row(
        layout.position_for_index(at)?,
        layout.position_for_index(at + GAP.len())?,
        layout.bounds().left(),
    );
    let style = window.text_style();
    let em = style.font_size.to_pixels(window.rem_size());
    // The layout answers as if every row began at the left edge.
    let row_end = || {
        text.char_indices()
            .map(|(ix, _)| ix)
            .chain([text.len()])
            .filter_map(|ix| layout.position_for_index(ix))
            .filter(|place| place.y == start.y)
            .fold(start.x, |end, place| end.max(place.x))
    };
    let shift: Pixels = match style.text_align {
        TextAlign::Left => px(0.),
        TextAlign::Center => (layout.bounds().right() - row_end()) / 2.,
        TextAlign::Right => layout.bounds().right() - row_end(),
    };
    // The rest of the em parts the star from the number after it.
    let side = em * 0.88;
    let origin = point(
        start.x + shift,
        start.y + (layout.line_height() - side) / 2.,
    );
    let mut star = star_icon(side.into());
    star.prepaint_as_root(origin, size(side, side).map(AvailableSpace::from), window, cx);
    Some(star)
}

#[cfg(test)]
mod tests {
    use super::{place_in_row, split_stars, with_amounts_whole};
    use gpui::{point, px};

    #[test]
    fn a_star_that_begins_a_row_is_drawn_on_that_row() {
        let (above, below) = (point(px(180.), px(10.)), point(px(24.), px(30.)));
        assert_eq!(place_in_row(above, below, px(10.)), point(px(10.), px(30.)));
        let after = point(px(194.), px(10.));
        assert_eq!(place_in_row(above, after, px(10.)), above);
    }

    #[test]
    fn an_amount_and_its_star_share_a_row() {
        assert_eq!(
            with_amounts_whole("Pay 50 \u{2B50} (17 \u{2605} left) or \u{2B50}"),
            "Pay 50\u{A0}\u{2B50} (17\u{A0}\u{2605} left) or \u{2B50}"
        );
    }

    #[test]
    fn a_star_sign_gives_its_place_without_moving_the_text() {
        let text = "Pay \u{2B50} 50 of \u{2605}100";
        let (shown, stars) = split_stars(text);
        assert_eq!(shown.len(), text.len());
        assert_eq!(stars, vec![4, 14]);
        assert!(!shown.contains(['\u{2605}', '\u{2B50}']));
        assert_eq!(split_stars("no signs"), ("no signs".into(), vec![]));
    }
}
