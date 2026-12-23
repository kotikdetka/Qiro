//! Appearance › Layout: the picker between Classic and Floating, shared by
//! the Settings card and the onboarding card. The selection is
//! `QiroApp::layout_choice`, and a click writes the pref through
//! `set_appearance`, so the two cards and the pref cannot disagree
//! (docs/decisions/floating-layout.md).

use super::*;
use crate::ui::chrome::miniature::miniature;
use crate::ui::settings_window::rows::{ROW_CAPTION_SIZE, ROW_TITLE_SIZE};
use gpui_kit::component::radio::{Radio, RadioGroup};
use qiro::layout_style::{CLASSIC, ChromeMetrics, FLOATING, LayoutStyle};
use qiro::settings::WallpaperSource;

/// The two options, in the order they are shown.
const OPTIONS: [LayoutStyle; 2] = [LayoutStyle::Classic, LayoutStyle::Floating];

/// The preview's size in a tile: Settings' tiles, and the onboarding
/// card's larger ones, which carry the card.
const PREVIEW: gpui_kit::Size<Pixels> = gpui_kit::Size {
    width: px(160.),
    height: px(100.),
};
pub(in crate::ui) const ONBOARDING_PREVIEW: gpui_kit::Size<Pixels> = gpui_kit::Size {
    width: px(232.),
    height: px(145.),
};

/// Room for two lines of a tile's description.
const ABOUT_LINES: Pixels = px(32.);

/// A tile's padding around the radio, the preview and the text.
const TILE_PAD: Pixels = px(10.);

fn option_text(style: LayoutStyle) -> (&'static str, &'static str, &'static ChromeMetrics) {
    match style {
        LayoutStyle::Classic => (
            tr(keys::Q_PREFS_LAYOUT_CLASSIC),
            tr(keys::Q_PREFS_LAYOUT_CLASSIC_ABOUT),
            &CLASSIC,
        ),
        LayoutStyle::Floating => (
            tr(keys::Q_PREFS_LAYOUT_FLOATING),
            tr(keys::Q_PREFS_LAYOUT_FLOATING_ABOUT),
            &FLOATING,
        ),
    }
}

/// The test selector of an option's tile.
pub(in crate::ui) fn tile_selector(style: LayoutStyle) -> &'static str {
    match style {
        LayoutStyle::Classic => "layout-option-classic",
        LayoutStyle::Floating => "layout-option-floating",
    }
}

impl QiroApp {
    /// The two tiles, each a radio, a `preview`-sized drawing, its name
    /// and one line about it inside one outlined tile, as a radio group:
    /// Tab reaches it, the arrows move the choice.
    pub(in crate::ui) fn layout_picker(
        &self,
        preview: gpui_kit::Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let chosen = self.layout_choice();
        let theme = cx.theme().clone();
        let radios = OPTIONS.map(|style| {
            let (name, about, metrics) = option_text(style);
            let selected = style == chosen;
            // DESIGN.md: a choice is a filled card, the chosen one tinted
            // with the accent, never a ring.
            let fill = if selected {
                theme.primary.opacity(0.16)
            } else {
                theme.secondary
            };
            Radio::new(tile_selector(style))
                .accessibility_label(name)
                // The tile: the radio leads inside it, beside the preview.
                .p(TILE_PAD)
                .rounded(px(22.))
                .bg(fill)
                .child(
                    div()
                        .debug_selector(move || tile_selector(style).into())
                        .flex()
                        .flex_col()
                        .gap_1()
                        .w(preview.width)
                        .child(
                            div()
                                .rounded(px(14.))
                                .clip_rounded()
                                .child(miniature(metrics, preview, &theme)),
                        )
                        .child(
                            div()
                                .pt_1()
                                .text_size(ROW_TITLE_SIZE)
                                .font_medium()
                                .child(name),
                        )
                        .child(
                            div()
                                // Two lines either way, so the tiles match.
                                .min_h(ABOUT_LINES)
                                .text_size(ROW_CAPTION_SIZE)
                                .text_color(theme.muted_foreground)
                                .child(about),
                        ),
                )
        });
        let selected = OPTIONS.iter().position(|style| *style == chosen);
        RadioGroup::horizontal("appearance-layout")
            // A centred parent would shrink the group to one tile's width.
            .w_full()
            .selected_index(selected)
            .children(radios)
            .on_click(cx.listener(|this, &ix, _, cx| {
                let Some(style) = OPTIONS.get(ix).copied() else {
                    return;
                };
                this.set_appearance(cx, |appearance| appearance.layout = style);
            }))
            .into_any_element()
    }

    /// Floating over a flat background is cards on one colour: with
    /// Floating chosen and no wallpaper set, one quiet row offers the
    /// account's Telegram wallpaper. Derived, no state of its own:
    /// accepting sets the wallpaper and the row's condition is gone;
    /// declining is not pressing it. `onboarding` adds that the wallpaper
    /// arrives after sign-in.
    pub(in crate::ui) fn layout_wallpaper_offer(
        &self,
        onboarding: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let wanted = self.layout_choice() == LayoutStyle::Floating
            && self.appearance.wallpaper == WallpaperSource::Theme
            // A plain colour gives the glass nothing to show, as no
            // wallpaper does.
            && matches!(
                self.theme_wallpaper(),
                None | Some(super::super::wallpaper::Wallpaper::Solid(_))
            );
        if !wanted {
            return None;
        }
        // A pattern for an account that never changed its background (or
        // before sign-in, when none is known); its own wallpaper otherwise.
        let dark = cx.theme().is_dark();
        let label = match self.account_telegram_wallpaper(dark) {
            None | Some(super::super::wallpaper::Wallpaper::Pattern { .. }) => {
                keys::Q_PREFS_LAYOUT_WALLPAPER_USE_PATTERN
            }
            Some(_) => keys::Q_PREFS_LAYOUT_WALLPAPER_USE_YOURS,
        };
        let muted = cx.theme().muted_foreground;
        // Settings: the note beside its button. Onboarding: one centred
        // block under the tiles, the note over the button.
        let hint = div()
            .flex()
            .flex_col()
            .min_w_0()
            .text_size(ROW_CAPTION_SIZE)
            .text_color(muted)
            .map(|hint| match onboarding {
                true => hint.items_center().text_center(),
                false => hint.flex_1().gap_0p5(),
            })
            .child(tr(keys::Q_PREFS_LAYOUT_WALLPAPER_HINT))
            .when(onboarding, |hint| {
                hint.child(tr(keys::Q_FIRST_RUN_STYLE_WALLPAPER_LATER))
            });
        Some(
            div()
                .debug_selector(|| "layout-wallpaper-offer".into())
                .w_full()
                .flex()
                .items_center()
                .map(|row| match onboarding {
                    true => row.flex_col().gap_2(),
                    false => row.gap_3(),
                })
                .child(hint)
                .child(
                    Button::new("layout-wallpaper-use")
                        .secondary()
                        .small()
                        .label(tr(label))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_appearance(cx, |appearance| {
                                appearance.wallpaper = WallpaperSource::Telegram;
                            });
                        })),
                )
                .into_any_element(),
        )
    }

    /// The Settings card's Layout row.
    pub(in crate::ui) fn appearance_layout_section(&self, cx: &mut Context<Self>) -> AnyElement {
        let picker = self.layout_picker(PREVIEW, cx);
        let section = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(crate::ui::settings_window::rows::section_heading(
                tr(keys::Q_PREFS_LAYOUT),
                cx,
            ))
            .child(
                crate::ui::settings_window::rows::card(cx)
                    .gap_2()
                    .pl(px(26.))
                    .pr(px(22.))
                    .py(px(12.))
                    .child(picker)
                    .children(self.layout_wallpaper_offer(false, cx)),
            );
        self.setting_spot(&["appearance.layout"], section, cx)
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "layout_tests.rs"]
mod tests;
