//! The sidebar header row: main menu, optional lock and proxy buttons, and
//! the Chats / Contacts / Calls tabs, fitted to any sidebar width.
//!
//! The side buttons never shrink. The tabs take the rest of the row and drop
//! to icon-only (with tooltips) when the labelled strip would not fit. The
//! decision is a pure function of the sidebar width and the visible buttons,
//! so it is recomputed on every render.

use super::*;
use crate::ui::chat_list_state::SidebarTab;
use gpui_kit::assets::IconName;
use qiro::density::DensityMetrics;

/// Gap between header children (`gap_1`).
const HEADER_GAP: f32 = 4.;
/// Estimated width of one label character in the tab strip (`text_sm`, at
/// either density: Small tabs keep it).
const TAB_CHAR_WIDTH: f32 = 7.;

/// Width the labelled tab strip needs for these (translated) labels. Tabs grow
/// from their natural width, so the estimate is the sum over all of them; language
/// packs with longer words push the icon-only breakpoint up.
pub(super) fn labelled_tabs_width(labels: &[&str], m: &DensityMetrics) -> f32 {
    labels
        .iter()
        .map(|label| label.chars().count() as f32 * TAB_CHAR_WIDTH + m.tab_padding)
        .sum()
}

/// Whether the tab strip must show icons instead of labels. The sidebar's
/// insets and the header's icon buttons come from the density.
fn tabs_icon_only(
    sidebar_width: f32,
    side_buttons: usize,
    labelled_width: f32,
    m: &DensityMetrics,
) -> bool {
    let side = side_buttons as f32 * (m.icon_button + HEADER_GAP);
    sidebar_width - 2. * m.sidebar_inset_x - side < labelled_width
}

impl QiroApp {
    /// The header row above the chat list.
    pub(super) fn sidebar_header(&self, mode: PaneMode, cx: &mut Context<Self>) -> AnyElement {
        let ready = mode == PaneMode::Ready;
        let lock = ready && self.account.passcode.enabled;
        let proxy = self.proxy_shield_button(cx);
        let side_buttons = usize::from(ready) + usize::from(lock) + usize::from(proxy.is_some());
        let m = self.density();
        let labelled_width = labelled_tabs_width(
            &[
                tr(keys::RECENT_CHATS),
                tr(keys::MENU_CONTACTS),
                tr(keys::MENU_CALLS),
            ],
            m,
        );
        let icon_only = tabs_icon_only(
            f32::from(self.list_width()),
            side_buttons,
            labelled_width,
            m,
        );
        div()
            .flex()
            .items_center()
            .gap_1()
            .w_full()
            .min_w_0()
            .when(ready, |this| {
                this.child(div().flex_none().child(self.main_navigation_menu(cx)))
            })
            .when(lock, |this| {
                this.child(div().flex_none().child(self.lock_button(cx)))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .truncate()
                    .child(self.list_tabs(icon_only, cx)),
            )
            .children(proxy.map(|button| div().flex_none().child(button)))
            .into_any_element()
    }

    /// The chats tab's top row: main menu, lock, search field (with the
    /// stories stack) and proxy.
    pub(super) fn sidebar_search_row(
        &self,
        story_stack: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lock = self.account.passcode.enabled;
        let proxy = self.proxy_shield_button(cx);
        div()
            .flex()
            .items_center()
            .gap(px(self.density().sidebar_gap))
            .w_full()
            .min_w_0()
            .child(
                self.menu_seat(div().flex_none().flex().justify_center())
                    .child(self.main_navigation_menu(cx)),
            )
            .when(lock, |this| {
                this.child(div().flex_none().child(self.lock_button(cx)))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(self.sidebar_search_field(story_stack, cx)),
            )
            .children(proxy.map(|button| div().flex_none().child(button)))
            .into_any_element()
    }

    /// Contacts or Calls, opened from the main menu: a back arrow to the
    /// chats and the section's title. Other modes keep the plain "Chats"
    /// title.
    fn list_tabs(&self, _icon_only: bool, cx: &mut Context<Self>) -> AnyElement {
        if self.pane_mode() == PaneMode::Ready && self.chat_list.tab != SidebarTab::Chats {
            let title = match self.chat_list.tab {
                SidebarTab::Contacts => tr(keys::MENU_CONTACTS),
                _ => tr(keys::MENU_CALLS),
            };
            return div()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    Button::new("list-back-to-chats")
                        .ghost()
                        .icon(IconName::ArrowLeft)
                        .accessibility_label(tr(keys::RECENT_CHATS))
                        .on_click(cx.listener(|this, _, _, cx| this.open_chats_tab(cx))),
                )
                .child(div().font_semibold().truncate().child(title))
                .into_any_element();
        }
        div()
            .font_semibold()
            .child(tr(keys::RECENT_CHATS))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{labelled_tabs_width, tabs_icon_only};
    use qiro::density::{COMPACT, DensityMetrics, STANDARD};
    use qiro::settings::{MAX_SIDEBAR_WIDTH, MIN_SIDEBAR_WIDTH};

    const S: &DensityMetrics = &STANDARD;
    const C: &DensityMetrics = &COMPACT;

    /// "Chats", "Contacts", "Calls".
    fn english(m: &DensityMetrics) -> f32 {
        labelled_tabs_width(&["Chats", "Contacts", "Calls"], m)
    }

    #[test]
    fn english_labels_need_228_or_216_in_small_tabs() {
        assert_eq!(english(S), 228.);
        assert_eq!(english(C), 216.);
    }

    #[test]
    fn minimum_width_with_every_side_button_uses_icons() {
        for m in [S, C] {
            assert!(tabs_icon_only(MIN_SIDEBAR_WIDTH, 3, english(m), m));
            assert!(tabs_icon_only(MIN_SIDEBAR_WIDTH, 1, english(m), m));
        }
    }

    #[test]
    fn wide_sidebar_keeps_labels_even_with_every_side_button() {
        for m in [S, C] {
            assert!(!tabs_icon_only(MAX_SIDEBAR_WIDTH, 3, english(m), m));
        }
    }

    #[test]
    fn one_button_breakpoint_is_pinned() {
        // 14 padding + 36 for the menu button + 228 of labels.
        assert!(tabs_icon_only(240., 1, english(S), S));
        assert!(tabs_icon_only(277., 1, english(S), S));
        assert!(!tabs_icon_only(278., 1, english(S), S));
        // 16 padding + 28 for the Small menu button + 216 of Small tabs.
        assert!(tabs_icon_only(259., 1, english(C), C));
        assert!(!tabs_icon_only(260., 1, english(C), C));
    }

    #[test]
    fn longer_translations_push_the_breakpoint_up() {
        let german = labelled_tabs_width(&["Unterhaltungen", "Kontakte", "Anrufliste"], S);
        assert!(german > english(S));
        assert!(!tabs_icon_only(278., 1, english(S), S));
        assert!(tabs_icon_only(278., 1, german, S));
        assert!(!tabs_icon_only(278. + (german - english(S)), 1, german, S));
    }

    #[test]
    fn more_side_buttons_never_make_labels_fit_again() {
        for m in [S, C] {
            let mut width = MIN_SIDEBAR_WIDTH;
            while width <= MAX_SIDEBAR_WIDTH {
                for buttons in 0..3 {
                    if tabs_icon_only(width, buttons, english(m), m) {
                        assert!(
                            tabs_icon_only(width, buttons + 1, english(m), m),
                            "{width} {buttons}"
                        );
                    }
                }
                width += 1.;
            }
        }
    }

    #[test]
    fn widening_never_hides_labels_again() {
        for m in [S, C] {
            let mut was_labelled = false;
            let mut width = MIN_SIDEBAR_WIDTH;
            while width <= MAX_SIDEBAR_WIDTH {
                let labelled = !tabs_icon_only(width, 3, english(m), m);
                assert!(labelled || !was_labelled, "{width}");
                was_labelled = labelled;
                width += 1.;
            }
        }
    }
}
