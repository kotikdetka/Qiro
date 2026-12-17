//! The TON and Star glyphs of the revenue screens (tdesktop
//! `Ui::Earn::IconCurrencyColored` and the credits star), drawn as paths
//! so they need no image asset and follow the text color.

use gpui_kit::*;

/// tdesktop's Stars gold (`creditsBg1`).
pub(in crate::ui) const STAR_GOLD: u32 = 0xF7A21F;

/// The TON mark: a rounded downward triangle split by its axis.
fn paint_ton(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let side = f32::from(bounds.size.width.min(bounds.size.height));
    let at = |x: f32, y: f32| {
        point(
            bounds.origin.x + px(x * side),
            bounds.origin.y + px(y * side),
        )
    };
    let width = (side * 0.11).max(1.0);
    let mut outline = PathBuilder::stroke(px(width));
    outline.add_polygon(
        &[at(0.14, 0.2), at(0.86, 0.2), at(0.5, 0.88), at(0.14, 0.2)],
        true,
    );
    if let Ok(path) = outline.build() {
        window.paint_path(path, color);
    }
    let mut axis = PathBuilder::stroke(px(width));
    axis.add_polygon(&[at(0.5, 0.2), at(0.5, 0.88)], false);
    if let Ok(path) = axis.build() {
        window.paint_path(path, color);
    }
}

/// An inline TON glyph `size` pixels tall in `color`.
pub(in crate::ui) fn ton_icon(size: f32, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| paint_ton(bounds, color, window),
    )
    .size(px(size))
    .flex_none()
    .into_any_element()
}

/// A Stars amount: the gold Star `size` pixels tall before `text`, as
/// Telegram writes every Stars price, balance and reaction count.
pub(in crate::ui) fn stars_label(size: f32, text: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px((size * 0.25).max(2.)))
        .child(star_icon(size))
        .child(text)
}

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
pub(in crate::ui) fn star_icon(size: f32) -> AnyElement {
    img(star_image())
        .size(px(size))
        .flex_none()
        .object_fit(ObjectFit::Contain)
        .into_any_element()
}
