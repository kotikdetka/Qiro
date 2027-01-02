//! Named color tokens for the Qiro UI (Phase 0 of the kit-first UI cleanup).
//!
//! Phase 8: every token is a function of the current [`ThemeMode`] — the app
//! boots dark, and the View → Toggle Theme menu item flips both the kit
//! theme (`Theme::change`, so kit components re-theme) and this palette
//! together through [`set_theme_mode`], so the two can never disagree.
//! Dark values are the exact pre-migration GitHub-dark colors; light values
//! are their GitHub primer light counterparts. Deliberate palette moves
//! belong to the later delight-tuning phases, not to the mechanical wiring.
//!
//! [`text_on_fill`] is the one semantic exception: text painted on solid
//! colored fills (accent buttons, chips, badges, avatars, outgoing bubbles)
//! stays white in both modes, exactly like the official clients.
//!
//! App themes (`app_theme`): under a tdesktop or custom theme, the tokens that map
//! to one of its palette keys (`pick_key`) take the theme's colour; the
//! dark/light values below are Qiro Light and Qiro Dark (the defaults), and the tokens
//! no key covers (warnings, success fills, scrims).
//!
//! stories-high-contrast: the orthogonal [`high_contrast()`] flag re-roots
//! the palette for maximum contrast — pure-black surfaces, white
//! text/borders, dark semantic fills — while semantic hues keep their
//! dark values (designed for black backgrounds). The kit [`ThemeMode`]
//! stays Light/Dark (the kit has no HC variant); HC pairs with the dark
//! kit theme so kit components stay coherent with the black surfaces.
#![deny(clippy::indexing_slicing)]

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Hsla, Rgba, Window};
use qiro::app_theme::PaletteKey as K;
use std::time::Duration;
const fn hex(hex: u32) -> Rgba {
    Rgba {
        r: ((hex >> 16) & 0xff) as f32 / 255.0,
        g: ((hex >> 8) & 0xff) as f32 / 255.0,
        b: (hex & 0xff) as f32 / 255.0,
        a: 1.0,
    }
}

const fn hex_a(hex: u32) -> Rgba {
    Rgba {
        r: ((hex >> 24) & 0xff) as f32 / 255.0,
        g: ((hex >> 16) & 0xff) as f32 / 255.0,
        b: ((hex >> 8) & 0xff) as f32 / 255.0,
        a: (hex & 0xff) as f32 / 255.0,
    }
}

/// The palette mode: dark or light (dark is the boot mode; written only by
/// [`set_theme_mode`]), and the high-contrast flag, orthogonal to it. While
/// high contrast is on, every token resolves to its high-contrast value
/// (pure-black surfaces, white text/borders, dark semantic fills); semantic
/// hues keep their dark values, which were designed for black backgrounds.
/// Written only by [`set_high_contrast`].
///
/// The app has one palette for the process. Tests get one per thread: every
/// GPUI test builds a `QiroApp` on its own thread, and applying its
/// appearance (System mode is light on the test platform) used to switch
/// the palette under the unit tests running beside it.
#[cfg(not(test))]
mod palette_state {
    use std::sync::atomic::{AtomicBool, Ordering};

    static DARK: AtomicBool = AtomicBool::new(true);
    static HIGH_CONTRAST: AtomicBool = AtomicBool::new(false);

    pub(super) fn dark() -> bool {
        DARK.load(Ordering::Relaxed)
    }

    pub(super) fn set_dark(on: bool) {
        DARK.store(on, Ordering::Relaxed);
    }

    pub(super) fn high_contrast() -> bool {
        HIGH_CONTRAST.load(Ordering::Relaxed)
    }

    pub(super) fn set_high_contrast(on: bool) {
        HIGH_CONTRAST.store(on, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod palette_state {
    use std::cell::Cell;

    thread_local! {
        static DARK: Cell<bool> = const { Cell::new(true) };
        static HIGH_CONTRAST: Cell<bool> = const { Cell::new(false) };
    }

    pub(super) fn dark() -> bool {
        DARK.with(Cell::get)
    }

    pub(super) fn set_dark(on: bool) {
        DARK.with(|dark| dark.set(on));
    }

    pub(super) fn high_contrast() -> bool {
        HIGH_CONTRAST.with(Cell::get)
    }

    pub(super) fn set_high_contrast(on: bool) {
        HIGH_CONTRAST.with(|hc| hc.set(on));
    }
}

/// Tests: switch this thread's palette between light and dark.
#[cfg(test)]
pub(crate) fn set_dark_for_test(on: bool) {
    palette_state::set_dark(on);
}

#[inline]
fn dark() -> bool {
    palette_state::dark()
}

/// Whether surfaces are dark (dark mode or high contrast).
pub fn is_dark_palette() -> bool {
    dark() || high_contrast()
}

/// stories-high-contrast: whether the high-contrast palette is active.
#[inline]
pub fn high_contrast() -> bool {
    palette_state::high_contrast()
}

/// stories-high-contrast: flip the high-contrast palette. Independent of
/// the kit [`ThemeMode`] (which stays Light/Dark — the kit has no HC
/// variant); callers pair it with the dark kit theme so kit components
/// stay coherent with the black Qiro surfaces.
pub fn set_high_contrast(on: bool) {
    palette_state::set_high_contrast(on);
}

/// kit Phase 8: switch the whole app between light and dark. Drives the kit
/// theme (`Theme::change`, so kit components re-theme) and the Qiro token
/// palette in one call — callers never touch one without the other.
pub fn set_theme_mode(mode: ThemeMode, window: Option<&mut Window>, cx: &mut App) {
    palette_state::set_dark(mode.is_dark());
    Theme::change(mode, window, cx);
    Theme::update(cx, |theme| {
        theme.cursor_blink = theme.cursor_blink.with_idle_timeout(CARET_BLINK_TIMEOUT);
    });
}

/// The caret stops blinking this long after the last focus, edit or move
/// and stays visible: each blink wakes a frame, in a window that may sit
/// focused and idle for hours. GTK's `gtk-cursor-blink-timeout` is the same.
const CARET_BLINK_TIMEOUT: Duration = Duration::from_secs(10);

/// kit Phase 8: the app boots dark; screenshot demos can opt into the light
/// theme with `QIRO_DEMO_THEME=light` so both themes get captured.
pub fn startup_theme_mode() -> ThemeMode {
    if std::env::var("QIRO_DEMO_THEME").as_deref() == Ok("light") {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    }
}

/// Pick the dark/light hex value for the current mode. `hc_hex`
/// (`Some`) overrides both while high contrast is active; `None` keeps
/// the dark value in high-contrast mode (semantic hues are designed for
/// black backgrounds, so only surfaces/text/borders need overrides).
/// While a chat with an emoji theme builds its rows, tokens come out
/// recoloured by the theme (`chat_palette`).
#[inline]
fn pick(dark_hex: u32, light_hex: u32, hc_hex: Option<u32>) -> Rgba {
    if high_contrast() {
        return hex(hc_hex.unwrap_or(dark_hex));
    }
    super::chat_palette::recolor(hex(if dark() { dark_hex } else { light_hex }))
}

/// [`pick`] for `0xRRGGBBAA` values.
#[inline]
fn pick_a(dark_hex: u32, light_hex: u32, hc_hex: Option<u32>) -> Rgba {
    if high_contrast() {
        return hex_a(hc_hex.unwrap_or(dark_hex));
    }
    super::chat_palette::recolor(hex_a(if dark() { dark_hex } else { light_hex }))
}

/// [`pick`], or the applied app theme's colour for `key` when one is
/// installed (outside high contrast).
#[inline]
fn pick_key(key: K, dark_hex: u32, light_hex: u32, hc_hex: Option<u32>) -> Rgba {
    if high_contrast() {
        return hex(hc_hex.unwrap_or(dark_hex));
    }
    match super::app_theme::installed(key) {
        Some(rgba) => super::chat_palette::recolor(hex_a(rgba)),
        None => super::chat_palette::recolor(hex(if dark() { dark_hex } else { light_hex })),
    }
}

/// The base accent the palette is drawn around (what a chat theme's
/// colorizer moves away from): `accent_strong` without any theme.
pub(crate) fn base_accent_hex() -> u32 {
    if let Some(rgba) = super::app_theme::installed(K::WindowBgActive) {
        return rgba >> 8;
    }
    if dark() { 0x3e88f7 } else { 0x2f6fe8 }
}

// --- accent ---
#[inline]
pub fn accent() -> Rgba {
    pick_key(K::WindowActiveTextFg, 0x3e88f7, 0x2f6fe8, Some(0xffd60a))
}
#[inline]
pub fn accent_strong() -> Rgba {
    pick_key(K::WindowBgActive, 0x3e88f7, 0x2f6fe8, Some(0xb3d91))
}
#[inline]
pub fn accent_info() -> Rgba {
    pick_key(K::WindowActiveTextFg, 0x6cb7ff, 0x2f6fe8, Some(0xffd60a))
}
/// A link in message text (night `historyLinkInFg` / `historyLinkOutFg`):
/// the accent of an incoming bubble does not read on an outgoing one, where
/// a link is white like the text and underlined.
#[inline]
pub fn message_link() -> Rgba {
    if super::chat_palette::painting_outgoing() {
        if high_contrast() {
            hex(0xffd60a)
        } else {
            text_on_fill()
        }
    } else {
        accent_info()
    }
}
/// Outgoing bubbles without a chat theme's fill (night `msgOutBg`): a step
/// darker than the accent, so white text and links stay easy to read.
#[inline]
pub fn bg_bubble_outgoing() -> Rgba {
    pick_key(K::MsgOutBg, 0x2a64c8, 0x2f6fe8, Some(0x0b3d91))
}

// --- member tags ---
/// The owner's tag, text and pill (`rankOwnerFg`), the same on every theme.
#[inline]
pub fn rank_owner() -> Rgba {
    hex(0x956ac8)
}
/// An administrator's tag, text and pill (`rankAdminFg`).
#[inline]
pub fn rank_admin() -> Rgba {
    hex(0x49a355)
}

// --- music ---
/// A liked track's heart, the same on every theme.
#[inline]
pub fn music_heart() -> Rgba {
    hex(0xff4d6d)
}
/// SoundCloud's own orange, under its logo.
#[inline]
pub fn soundcloud_mark() -> Rgba {
    hex(0xff5500)
}
/// A gift's named rarity (tdesktop `UniqueGiftRarityBadgeColors`), the same
/// on every theme; `None` for a plain share, which takes the text colour.
pub fn gift_rarity(rarity: qiro::premium_hub::upgraded::Rarity) -> Option<Rgba> {
    use qiro::premium_hub::upgraded::Rarity;
    match rarity {
        Rarity::PerMille(_) => None,
        Rarity::Uncommon => Some(hex(0x40a920)),
        Rarity::Rare => Some(hex(0x11aabe)),
        Rarity::Epic => Some(hex(0x955cdb)),
        Rarity::Legendary => Some(hex(0xbf7600)),
    }
}

// --- text ---
/// Text on solid colored fills: white in both modes (official-client behavior).
#[inline]
pub fn text_on_fill() -> Rgba {
    // Inside an outgoing bubble of a themed chat: the theme's bubble text.
    super::chat_palette::on_fill_text().unwrap_or_else(|| {
        match super::app_theme::installed(K::WindowFgActive) {
            Some(rgba) if !high_contrast() => hex_a(rgba),
            _ => hex(0xffffff),
        }
    })
}
#[inline]
pub fn text_bright() -> Rgba {
    pick_key(K::WindowBoldFg, 0xffffff, 0x111113, Some(0xffffff))
}
#[inline]
pub fn text_primary() -> Rgba {
    pick_key(K::WindowFg, 0xffffff, 0x1c1c1e, Some(0xffffff))
}
/// [`qiro::theme_colorize::readable`] at AA for the last pair asked:
/// `text_muted` runs for many rows a frame and the palette rarely changes.
fn readable_cached(fg: u32, bg: u32) -> u32 {
    thread_local! {
        static LAST: std::cell::Cell<Option<(u32, u32, u32)>> = const { std::cell::Cell::new(None) };
    }
    LAST.with(|last| match last.get() {
        Some((f, b, out)) if f == fg && b == bg => out,
        _ => {
            let out = qiro::theme_colorize::readable(fg, bg, qiro::theme_colorize::WCAG_AA);
            last.set(Some((fg, bg, out)));
            out
        }
    })
}

#[inline]
pub fn text_muted() -> Rgba {
    // An applied palette's gray is held to WCAG AA on its window
    // background (Day's #999999 on white is 2.8:1); Qiro's own grays
    // already pass.
    if !high_contrast()
        && let (Some(fg), Some(bg)) = (
            super::app_theme::installed(K::WindowSubTextFg),
            super::app_theme::installed(K::WindowBg),
        )
    {
        let rgb = readable_cached(fg >> 8, bg >> 8);
        return super::chat_palette::recolor(hex_a((rgb << 8) | (fg & 0xff)));
    }
    pick_key(K::WindowSubTextFg, 0x98989e, 0x6c6c72, Some(0xd9d9d9))
}
#[inline]
pub fn text_faint() -> Rgba {
    pick_key(K::PlaceholderFg, 0x787878, 0x8e8e93, Some(0xd9d9d9))
}
/// A chat's name in the list (`dialogsNameFg`): a touch softer than titles.
#[inline]
pub fn list_name() -> Rgba {
    pick_key(K::WindowBoldFg, 0xf5f5f5, 0x111113, Some(0xffffff))
}
/// The list's preview line (`dialogsTextFg`).
#[inline]
pub fn list_preview() -> Rgba {
    list_grey(0x929292)
}
/// The list's time (`dialogsDateFg`).
#[inline]
pub fn list_date() -> Rgba {
    list_grey(0x979797)
}
/// Qiro's own dark palette gives the list its own greys; an applied theme
/// has one secondary text colour.
fn list_grey(dark_hex: u32) -> Rgba {
    if super::app_theme::installed(K::WindowSubTextFg).is_some() {
        return text_muted();
    }
    pick(dark_hex, 0x6c6c72, Some(0xd9d9d9))
}
/// A quiet icon under the pointer (`menuIconFgOver`); at rest it is
/// `text_faint`.
#[inline]
pub fn icon_over() -> Rgba {
    pick_key(K::WindowFg, 0xdcdcdc, 0x3c3c43, Some(0xffffff))
}
#[inline]
pub fn text_menu() -> Rgba {
    pick_key(K::WindowFg, 0xffffff, 0x1c1c1e, Some(0xffffff))
}

// --- danger ---
#[inline]
pub fn danger() -> Rgba {
    pick_key(K::AttentionButtonFg, 0xeb5545, 0xd92d20, None)
}
#[inline]
pub fn danger_soft() -> Rgba {
    pick_key(K::BoxTextFgError, 0xeb5545, 0xd1242c, None)
}
#[inline]
pub fn danger_bright() -> Rgba {
    pick_key(K::BoxTextFgError, 0xeb5545, 0xcf222e, None)
}
#[inline]
pub fn danger_pale() -> Rgba {
    pick_key(K::BoxTextFgError, 0xeb5545, 0xa40e26, None)
}
#[inline]
pub fn danger_dark() -> Rgba {
    pick(0xd44a3a, 0x8c1d18, None)
}
// --- window buttons (macOS traffic lights, the same in every theme) ---
#[inline]
pub fn window_dot_close() -> Rgba {
    pick(0xff5f57, 0xff5f57, None)
}
#[inline]
pub fn window_dot_minimize() -> Rgba {
    pick(0xfebc2e, 0xfebc2e, None)
}
#[inline]
pub fn window_dot_zoom() -> Rgba {
    pick(0x28c840, 0x28c840, None)
}
// --- bot keyboard buttons with a style: tinted plates under white text ---
/// Under a message (`msgBotKbPrimaryBg`), over the wallpaper.
#[inline]
pub fn inline_kb_primary() -> Rgba {
    pick_a(0x378eaeb3, 0x378eaeb3, None)
}
#[inline]
pub fn inline_kb_success() -> Rgba {
    pick_a(0x489d38b3, 0x489d38b3, None)
}
#[inline]
pub fn inline_kb_danger() -> Rgba {
    pick_a(0xc9543eb3, 0xc9543eb3, None)
}
/// Under the message field (`botKbPrimaryBg`).
#[inline]
pub fn reply_kb_primary() -> Rgba {
    pick_a(0x298acfcc, 0x298acfcc, None)
}
#[inline]
pub fn reply_kb_success() -> Rgba {
    pick_a(0x61c752cc, 0x61c752cc, None)
}
#[inline]
pub fn reply_kb_danger() -> Rgba {
    pick_a(0xe05356cc, 0xe05356cc, None)
}
#[inline]
pub fn danger_bg() -> Rgba {
    pick(0x3d1f1f, 0xffebe9, Some(0x2a0d0d))
}
#[inline]
pub fn danger_bg_deep() -> Rgba {
    pick(0x3a1414, 0xffebe9, Some(0x2a0d0d))
}

// --- success ---
#[inline]
pub fn success() -> Rgba {
    pick(0x34c27a, 0x1a7f37, None)
}
#[inline]
pub fn success_bg() -> Rgba {
    pick(0x238636, 0x1f883d, Some(0xd2b16))
}

// --- the Qiro badge: the same in every theme, like a brand's mark ---
#[inline]
pub fn qiro_badge_grey() -> Rgba {
    hex(0x8a8e98)
}
#[inline]
pub fn qiro_badge_blue() -> Rgba {
    hex(0x3390ec)
}
#[inline]
pub fn qiro_badge_violet() -> Rgba {
    hex(0x7a5cf0)
}
#[inline]
pub fn qiro_badge_gold() -> Rgba {
    hex(0xe0912a)
}

// --- icon tiles of a box's rows: the lit top, then the colour ---
#[inline]
pub fn tile_violet() -> (Rgba, Rgba) {
    (hex(0xa9a7f2), hex(0x615fe9))
}
#[inline]
pub fn tile_teal() -> (Rgba, Rgba) {
    (hex(0x7ee2de), hex(0x13cbc3))
}
#[inline]
pub fn tile_red() -> (Rgba, Rgba) {
    (hex(0xff9b95), hex(0xff483d))
}

// --- warning ---
#[inline]
pub fn warning() -> Rgba {
    pick(0xf2a93b, 0x9a6700, None)
}
#[inline]
pub fn warning_bright() -> Rgba {
    pick(0xf0b429, 0x9a6700, None)
}
#[inline]
pub fn warning_text() -> Rgba {
    pick(0xffd479, 0x9a6700, None)
}
#[inline]
pub fn warning_orange() -> Rgba {
    // Former `ORANGE`: poll-restriction labels. Dark value is the exact
    // pre-migration 0xf0883e; light reuses the primer dark-amber text value.
    pick(0xf0883e, 0x9a6700, None)
}
#[inline]
pub fn warning_bg() -> Rgba {
    pick(0x2a2318, 0xfff8c5, Some(0x2e230a))
}
// --- surfaces ---
#[inline]
pub fn bg_deep() -> Rgba {
    pick_key(K::WindowBg, 0x1c1c1d, 0xf4f5f7, Some(0x0))
}
#[inline]
pub fn bg_canvas() -> Rgba {
    pick_key(K::FilterInputInactiveBg, 0x1c1c1d, 0xffffff, Some(0x0))
}
/// The open chat's header in Qiro Dark: mokaGram night's top bar, #212121
/// (measured on mokaGram). `None` elsewhere: the header keeps the sidebar
/// fill.
#[inline]
pub fn chat_header_bg() -> Option<Rgba> {
    (dark() && !high_contrast() && super::app_theme::installed(K::WindowBg).is_none())
        .then(|| super::chat_palette::recolor(hex(0x212121)))
}
/// The bars under it (pinned, translate, ...): a step darker than the
/// header in a dark theme, as `topBarBg.darker(135)` (#212121 to #181818),
/// so the header's round corners show; the header's own fill in a light one.
#[inline]
pub fn header_bars_bg(header: Rgba) -> Rgba {
    if !dark() {
        return header;
    }
    Rgba {
        r: header.r / 1.35,
        g: header.g / 1.35,
        b: header.b / 1.35,
        a: header.a,
    }
}
#[inline]
pub fn bg_subtle() -> Rgba {
    pick_key(K::WindowBgOver, 0x303030, 0xe4e6ea, Some(0x0))
}
#[inline]
pub fn bg_black() -> Rgba {
    // Deliberate black chips stay black in both modes.
    hex(0x000000)
}
/// A code block's editor surface, as VS Code's Dark+ / Light+ draw it:
/// one step off the bubble in either bubble color, so the block reads as an
/// editor pane. The syntax palette (`code_highlight::palette`) sits on it.
#[inline]
pub fn code_bg() -> Rgba {
    if high_contrast() {
        hex(0x000000)
    } else if dark() {
        hex(0x1e1e1e)
    } else {
        hex(0xf6f8fa)
    }
}
/// Plain code, punctuation and operators on [`code_bg`].
#[inline]
pub fn code_text() -> Rgba {
    if high_contrast() {
        hex(0xffffff)
    } else if dark() {
        hex(0xd4d4d4)
    } else {
        hex(0x1f2328)
    }
}
#[inline]
pub fn bg_bubble_incoming() -> Rgba {
    pick_key(K::MsgInBg, 0x2c2c2e, 0xeceef1, Some(0x1a1a1a))
}
/// A selected incoming bubble (Qiro night `msgInBgSelected`; light:
/// tdesktop day). Selection recolours the bubble, never the row.
#[inline]
pub fn bg_bubble_incoming_selected() -> Rgba {
    pick(0x2f6fd1, 0xc2dcf2, Some(0x2f6fd1))
}
/// A selected outgoing bubble (`msgOutBgSelected`): its own `fill`, whatever
/// the theme, in a clearly deeper shade. A light fill carries dark text, so
/// it goes down less.
pub fn bg_bubble_outgoing_selected(fill: Rgba) -> Rgba {
    let light = super::chrome::luminance(fill.into()) > 0.4;
    let keep = if light { 0.78 } else { 0.55 };
    Rgba {
        r: fill.r * keep,
        g: fill.g * keep,
        b: fill.b * keep,
        a: fill.a,
    }
}
/// Selected text. On an outgoing bubble (`on_outgoing`) the accent would sink
/// into the fill, so the fill goes deeper there, as in the selected bubble.
pub fn bg_text_selected(on_outgoing: bool) -> Hsla {
    if on_outgoing {
        gpui_kit::black().opacity(0.38)
    } else {
        Hsla::from(accent()).opacity(0.35)
    }
}
/// The fill of an unread counter or dot (`dialogsUnreadBg`, grey for muted
/// chats): deeper than the accent, so the white number reads.
#[inline]
pub fn unread_bg(muted: bool) -> Rgba {
    if muted {
        return bg_badge_muted();
    }
    pick_key(K::WindowBgActive, 0x0b67f1, 0x2f6fe8, Some(0xb3d91))
}
#[inline]
pub fn bg_badge_muted() -> Rgba {
    // Mid-gray badge fill with white text works in both modes.
    pick_key(K::DialogsUnreadBgMuted, 0x545454, 0x8e8e93, Some(0x6e7681))
}
// 0x444c56 doubles as a muted fill and (once) a spoiler-mask text color.
#[inline]
pub fn fill_muted() -> Rgba {
    pick(0x48484a, 0xc7cad0, Some(0x444c56))
}

// --- borders ---
#[inline]
pub fn border() -> Rgba {
    pick_key(K::InputBorderFg, 0x3d3d3d, 0xd5d8dd, Some(0xffffff))
}

// --- scrims (modal dims) ---
#[inline]
pub fn scrim() -> Rgba {
    pick_a(0x00000099, 0x00000066, None)
}

/// A user's name color for `accent_color_id`: the seven built-ins (red,
/// orange, violet, green, cyan, blue, pink) tuned per mode for legibility,
/// or the server palette's colors for ids 7+ (`updateAccentColors`), else
/// the id folded onto the built-ins.
pub fn peer_name_color(accent_color_id: i32) -> gpui_kit::Hsla {
    let dark = dark() || high_contrast();
    hex(qiro::telegram::name_accent::name_color_rgb(
        accent_color_id,
        dark,
    ))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bars_under_a_dark_header_are_a_step_darker() {
        let (got, want) = (header_bars_bg(hex(0x212121)), hex(0x181818));
        for (got, want) in [(got.r, want.r), (got.g, want.g), (got.b, want.b)] {
            assert!((got - want).abs() < 1. / 255.);
        }
    }

    #[test]
    fn a_selected_own_bubble_stands_out_on_any_fill() {
        use super::super::chrome::luminance;
        for fill in [0x3e88f7, 0x2b5278, 0xe3f2fd, 0xeeffde] {
            let fill = hex(fill);
            let (rest, picked) = (
                luminance(fill.into()),
                luminance(bg_bubble_outgoing_selected(fill).into()),
            );
            assert!(
                qiro::layout_style::contrast_ratio(rest, picked) > 1.3,
                "{fill:?}"
            );
        }
    }

    /// stories-high-contrast: the palette contract — surfaces go pure
    /// black, text/borders go white, semantic hues keep their dark
    /// values (designed for black backgrounds), and flipping the flag
    /// back restores the dark/light tokens. A test thread's palette boots
    /// dark and nothing else on this thread changes it, so the restore
    /// check is deterministic.
    #[test]
    fn high_contrast_roots_palette() {
        set_high_contrast(true);
        assert_eq!(bg_canvas(), hex(0x000000));
        assert_eq!(bg_deep(), hex(0x000000));
        assert_eq!(bg_subtle(), hex(0x000000));
        assert_eq!(text_primary(), hex(0xffffff));
        assert_eq!(text_bright(), hex(0xffffff));
        assert_eq!(border(), hex(0xffffff));
        // Links go yellow for maximum pop on black…
        assert_eq!(accent(), hex(0xffd60a));
        // …while fills keep dark values white text stays legible on.
        assert_eq!(accent_strong(), hex(0x0b3d91));
        assert_eq!(danger(), hex(0xeb5545));
        assert_eq!(success(), hex(0x34c27a));
        set_high_contrast(false);
        assert_eq!(bg_canvas(), hex(0x1c1c1d));
        assert_eq!(text_primary(), hex(0xffffff));
        assert_eq!(accent(), hex(0x3e88f7));
    }
}
