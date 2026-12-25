//! How the interface's text is drawn before any setting applies: Telegram
//! Desktop's look on Windows, where the kit's own defaults (Segoe UI, coloured
//! subpixel edges) made the same sizes look larger and dirtier.
#![deny(clippy::indexing_slicing)]

use gpui_kit::{App, TextRenderingMode};

/// The bundled interface font; the system's own elsewhere. The file calls
/// itself "Adwaita Sans", but DirectWrite names a font with an optical size
/// axis after its default size too, and finds it only by this name.
/// `concat!` marks it for check-lang.py as a name, not interface text.
#[cfg(windows)]
#[allow(clippy::useless_concat)]
const FAMILY: &str = concat!("Adwaita Sans Text");

/// Call once, right after the kit starts and before the appearance applies:
/// `interface_font` takes the family set here as the default.
pub fn install(cx: &mut App) {
    cx.set_text_rendering_mode(TextRenderingMode::Grayscale);
    super::emoji_sprites::install_in_fields(cx);
    #[cfg(windows)]
    {
        use gpui_kit::component::Theme;
        use std::borrow::Cow;
        let fonts = vec![
            Cow::Borrowed(
                include_bytes!("../../assets/fonts/adwaita-sans/AdwaitaSans-Regular.ttf")
                    .as_slice(),
            ),
            Cow::Borrowed(
                include_bytes!("../../assets/fonts/adwaita-sans/AdwaitaSans-Italic.ttf").as_slice(),
            ),
        ];
        match cx.text_system().add_fonts(fonts) {
            // A family the system does not find is drawn in Segoe UI without a
            // word, so say it here.
            Ok(())
                if !cx
                    .text_system()
                    .all_font_names()
                    .iter()
                    .any(|name| name == FAMILY) =>
            {
                eprintln!("[qiro] interface font not found as {FAMILY:?}");
            }
            Ok(()) => Theme::update(cx, |theme| theme.font_family = FAMILY.into()),
            Err(error) => eprintln!("[qiro] interface font not loaded: {error:#}"),
        }
    }
}
