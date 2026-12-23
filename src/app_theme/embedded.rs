//! The built-in themes: Qiro's own light and dark palettes (the
//! defaults), and Telegram Desktop's four embedded themes
//! (`window_themes_embedded.cpp` `EmbeddedThemes`, `DefaultAccentColors`)
//! with their palettes for the keys Qiro uses (resolved from
//! `lib_ui/ui/colors.palette` and the bundled `day-blue`, `night` and
//! `night-green` `.tdesktop-theme` files) and the accent colorizer
//! (`ColorizerFrom`).
//!
//! Qiro Light and Qiro Dark are drawn by Qiro's own token pairs and the
//! kit's default colours, exactly as before themes existed. Their palette
//! here only describes them: the preview tiles, and the starting point of
//! "Create new theme".

use super::keys::PaletteKey;
use super::palette::{Palette, ThemeBackground};
use crate::lang::{keys, tr};
use crate::theme_colorize::Colorizer;

/// One of the built-in themes. After Qiro's two, the names are tdesktop's:
/// "Classic" is its default palette, "Day" is `day-blue`, "Tinted" is
/// `night` and "Night" is `night-green`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BuiltinTheme {
    QiroLight,
    QiroDark,
    Classic,
    Day,
    Tinted,
    Night,
}

impl BuiltinTheme {
    /// Qiro's two first, then tdesktop's settings order.
    pub const ALL: [BuiltinTheme; 6] = [
        BuiltinTheme::QiroLight,
        BuiltinTheme::QiroDark,
        BuiltinTheme::Classic,
        BuiltinTheme::Day,
        BuiltinTheme::Tinted,
        BuiltinTheme::Night,
    ];

    pub fn name(self) -> &'static str {
        match self {
            BuiltinTheme::QiroLight => tr(keys::Q_MISC_THEME_QIRO_LIGHT),
            BuiltinTheme::QiroDark => tr(keys::Q_MISC_THEME_QIRO_DARK),
            BuiltinTheme::Classic => tr(keys::Q_MISC_THEME_CLASSIC),
            BuiltinTheme::Day => tr(keys::Q_MISC_THEME_DAY),
            BuiltinTheme::Tinted => tr(keys::Q_MISC_THEME_TINTED),
            BuiltinTheme::Night => tr(keys::Q_MISC_THEME_NIGHT),
        }
    }

    /// The id stored in the appearance prefs.
    pub fn id(self) -> &'static str {
        match self {
            BuiltinTheme::QiroLight => "qiro_light",
            BuiltinTheme::QiroDark => "qiro_dark",
            BuiltinTheme::Classic => "classic",
            BuiltinTheme::Day => "day",
            BuiltinTheme::Tinted => "tinted",
            BuiltinTheme::Night => "night",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.id() == id)
    }

    pub fn is_dark(self) -> bool {
        matches!(
            self,
            BuiltinTheme::QiroDark | BuiltinTheme::Tinted | BuiltinTheme::Night
        )
    }

    /// Qiro's own palettes: drawn by its token pairs, not by a palette.
    pub fn is_qiro(self) -> bool {
        matches!(self, BuiltinTheme::QiroLight | BuiltinTheme::QiroDark)
    }

    /// The colour the palette is drawn around (`EmbeddedScheme::accentColor`).
    pub fn accent(self) -> u32 {
        match self {
            BuiltinTheme::QiroLight => 0x2f6fe8,
            BuiltinTheme::QiroDark => 0x3e88f7,
            BuiltinTheme::Classic | BuiltinTheme::Day => 0x40a7e3,
            BuiltinTheme::Tinted => 0x5288c1,
            BuiltinTheme::Night => 0x3fc1b0,
        }
    }

    /// The accent circles after the theme's own (`DefaultAccentColors`;
    /// Qiro's own presets for its two themes).
    pub fn accent_choices(self) -> &'static [u32] {
        match self {
            BuiltinTheme::QiroLight | BuiltinTheme::QiroDark => &[
                0x6a6cff, 0x34c27a, 0x9b7bff, 0xff6fa8, 0xf2a93b, 0x3fc6d0, 0xff5f57,
            ],
            BuiltinTheme::Classic | BuiltinTheme::Day => &[
                0x45bce7, 0x52b440, 0xd46c99, 0xdf8a49, 0x9978c8, 0xc55245, 0x687b98, 0xdea922,
            ],
            BuiltinTheme::Tinted => &[
                0x58bfe8, 0x466f42, 0xaa6084, 0xa46d3c, 0x917bbd, 0xab5149, 0x697b97, 0x9b834b,
            ],
            BuiltinTheme::Night => &[
                0x60a8e7, 0x4e9c57, 0xca7896, 0xcc925c, 0xa58ed2, 0xd27570, 0x7b8799, 0xcbac67,
            ],
        }
    }

    /// The colours of the theme's preview tile (`EmbeddedScheme`):
    /// background, outgoing bubble, incoming bubble.
    pub fn preview(self) -> [u32; 3] {
        match self {
            BuiltinTheme::QiroLight => [0xeef0f3, 0x2f6fe8, 0xffffff],
            BuiltinTheme::QiroDark => [0x000000, 0x2a64c8, 0x2c2c2e],
            BuiltinTheme::Classic => [0x9bd494, 0xeaffdc, 0xffffff],
            BuiltinTheme::Day => [0x7ec4ea, 0xd7f0ff, 0xffffff],
            BuiltinTheme::Tinted => [0x485761, 0x5ca7d4, 0x6b808d],
            BuiltinTheme::Night => [0x485761, 0x6b808d, 0x6b808d],
        }
    }

    /// The theme's chat background: none for Qiro Light (the window shows
    /// through), black for Qiro Dark, the default Telegram wallpaper's colours for
    /// Classic (`WallPaper::ConstructDefault`, without its pattern), and
    /// the one-pixel `background.png` of the others.
    pub fn background(self) -> Option<ThemeBackground> {
        Some(match self {
            BuiltinTheme::QiroLight => return None,
            // mokaGram night: the chat and the gaps between panels are black.
            BuiltinTheme::QiroDark => ThemeBackground::Solid(0x000000),
            BuiltinTheme::Classic => {
                ThemeBackground::Gradient(vec![0xdbddbb, 0x6ba587, 0xd5d88d, 0x88b884])
            }
            BuiltinTheme::Day => ThemeBackground::Solid(0x74b4e0),
            BuiltinTheme::Tinted => ThemeBackground::Solid(0x0e1621),
            BuiltinTheme::Night => ThemeBackground::Solid(0x18191d),
        })
    }

    /// The theme's own palette, before any accent.
    pub fn palette(self) -> Palette {
        let colors = match self {
            BuiltinTheme::QiroLight => QIRO_LIGHT,
            BuiltinTheme::QiroDark => QIRO_DARK,
            BuiltinTheme::Classic => CLASSIC,
            BuiltinTheme::Day => DAY,
            BuiltinTheme::Tinted => TINTED,
            BuiltinTheme::Night => NIGHT,
        };
        Palette::from_colors(colors, self.background())
    }

    /// The palette recoloured to `accent` (0xRRGGBB) the way tdesktop
    /// colorizes an embedded theme; `None` or the theme's own accent keep
    /// it as it is. Qiro's accent only re-points the primary fills (the
    /// kit's primary colours), as it always has.
    pub fn palette_with_accent(self, accent: Option<u32>) -> Palette {
        let mut palette = self.palette();
        match accent {
            Some(accent) if self.is_qiro() => {
                for key in [PaletteKey::WindowBgActive, PaletteKey::ActiveButtonBg] {
                    palette.set(key, (accent << 8) | 0xff);
                }
                palette
            }
            Some(accent) if accent != self.accent() => palette.colorized(&Colorizer::from_accent(
                self.accent(),
                accent,
                self.is_dark(),
            )),
            _ => palette,
        }
    }
}

// In `PaletteKey::ALL` order (0xRRGGBBAA). Qiro's two: its token pairs
// (`ui/chat_theme.rs`) for the token each key stands for.
const QIRO_LIGHT: [u32; PaletteKey::COUNT] = [
    0xf4f5f7ff, 0x1c1c1eff, 0x111113ff, 0x6c6c72ff, 0xe4e6eaff, 0xd9dce1ff, 0x2f6fe8ff, 0xffffffff,
    0x2f6fe8ff, 0x2f6fe8ff, 0x2a63d1ff, 0xffffffff, 0xd92d20ff, 0xcf222eff, 0xffffffff, 0xd5d8ddff,
    0xd5d8ddff, 0x8e8e93ff, 0xffffffff, 0xc7cad0ff, 0x00000053, 0xf4f5f7ff, 0xffffffff, 0x8e8e93ff,
    0xeceef1ff, 0x2f6fe8ff, 0xffffffff,
];

// Qiro's dark palette, mokaGram night: black chat (`background`), panels
// and boxes #1c1c1d, menus and incoming bubbles #2c2c2e, field/hover
// #3a3a3c, title #1a1a1a, accent #3e88f7, outgoing bubbles #2a64c8;
// neutral grays, no blue cast.
const QIRO_DARK: [u32; PaletteKey::COUNT] = [
    0x1c1c1dff, 0xffffffff, 0xffffffff, 0x98989eff, 0x3a3a3cff, 0x48484aff, 0x3e88f7ff, 0xffffffff,
    0x3e88f7ff, 0x3e88f7ff, 0x2b62b4ff, 0xffffffff, 0xeb5545ff, 0xdc3d3dff, 0x2c2c2eff, 0x3d3d3dff,
    0x3d3d3dff, 0x787878ff, 0x1c1c1dff, 0x626262ff, 0xffffff53, 0x1a1a1aff, 0x1c1c1dff, 0x545454ff,
    0x2c2c2eff, 0x2a64c8ff, 0xffffffff,
];

// Generated from tdesktop's palettes.
const CLASSIC: [u32; PaletteKey::COUNT] = [
    0xffffffff, 0x000000ff, 0x222222ff, 0x999999ff, 0xf1f1f1ff, 0xe5e5e5ff, 0x40a7e3ff, 0xffffffff,
    0x168acdff, 0x40a7e3ff, 0x39a5dbff, 0xffffffff, 0xd14e4eff, 0xd84d4dff, 0xffffffff, 0xf1f1f1ff,
    0xe0e0e0ff, 0x999999ff, 0xf1f1f1ff, 0xb3b3b3ff, 0x00000053, 0xf1f1f1ff, 0xffffffff, 0xbbbbbbff,
    0xffffffff, 0xeffddeff, 0x45a32dff,
];

const DAY: [u32; PaletteKey::COUNT] = [
    0xffffffff, 0x000000ff, 0x222222ff, 0x999999ff, 0xf1f1f1ff, 0xe5e5e5ff, 0x40a7e3ff, 0xffffffff,
    0x168acdff, 0x40a7e3ff, 0x39a5dbff, 0xffffffff, 0xd14e4eff, 0xd84d4dff, 0xffffffff, 0xf1f1f1ff,
    0xe0e0e0ff, 0x999999ff, 0xf1f1f1ff, 0xb3b3b3ff, 0x00000053, 0xf1f1f1ff, 0xffffffff, 0xbbbbbbff,
    0xffffffff, 0xdef1fdff, 0x168acdff,
];

const TINTED: [u32; PaletteKey::COUNT] = [
    0x17212bff, 0xf5f5f5ff, 0xe9e8e8ff, 0x708499ff, 0x232e3cff, 0x24303dff, 0x5288c1ff, 0xffffffff,
    0x6ab3f3ff, 0x2f6ea5ff, 0x3476abff, 0xffffffff, 0xec3942ff, 0xdc3d3dff, 0x17212bff, 0x232f39ff,
    0x313c49ff, 0x6d7883ff, 0x242f3dff, 0x4f6276ff, 0xffffff53, 0x242f3dff, 0x17212bff, 0x3e546aff,
    0x182533ff, 0x2b5278ff, 0x90caffff,
];

const NIGHT: [u32; PaletteKey::COUNT] = [
    0x282e33ff, 0xf5f5f5ff, 0xe9e8e8ff, 0x82868aff, 0x313b43ff, 0x3f4850ff, 0x3fc1b0ff, 0xffffffff,
    0x4be1c3ff, 0x2da192ff, 0x32a898ff, 0xffffffff, 0xf57474ff, 0xd84d4dff, 0x282e33ff, 0x42484dff,
    0x6f6f6fff, 0x818991ff, 0x3d444bff, 0x6c6c6cff, 0xffffff53, 0x3a4047ff, 0x282e33ff, 0x495159ff,
    0x33393fff, 0x2a2f33ff, 0x60e5cbff,
];
