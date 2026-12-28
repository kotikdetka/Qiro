//! Folder tabs: the strip above the chat list and the column on its left
//! ("Tabs on the left", tdesktop `window/window_filters_menu.cpp`), with the
//! "Tabs appearance" choice (text, icons, both).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::chat_theme::{accent, accent_strong, bg_subtle, text_on_fill, unread_bg};
use super::chatlist_style::PREVIEW_EMOJI;
use super::emoji_sprites::{name_line, name_words};
use super::folder_glyphs::folder_glyph;
use super::folder_tabs_drag::{
    DragPlace, FolderTabDrag, folder_drop_area, folder_tab_drag, slot_tab,
};
use super::folder_tabs_fit::{FADE_WIDTH, FadeEdges, RevealKey, fade_edges, needs_reveal};
use super::pressable::PressableDiv;
use super::sticker_player::Part;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::folder_icons::{FolderTabsMode, FolderTabsView};
use qiro::folder_order::FolderTab;
use qiro::lang::{keys, tr, tr_with};
use qiro::state::FolderBadge;
use qiro::text::TextEntity;
use std::collections::HashMap;

/// Column width: mokaGram `windowFiltersWidth` (window.style:229).
pub(super) const RAIL_WIDTH: f32 = 72.;
/// Narrower column when only icons show.
pub(super) const RAIL_WIDTH_ICONS: f32 = 52.;
const RAIL_NAME_WIDTH: f32 = 54.;
/// Two lines of a name with emoji pictures.
const RAIL_NAME_HEIGHT: f32 = 32.;

/// What a slot selects. The order of the slots is the order of the tabs:
/// the folders with All at its position among them (Premium can move it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FolderSlotKind {
    All,
    Folder(i32),
}

pub(super) struct FolderSlot {
    pub kind: FolderSlotKind,
    pub name: String,
    /// The name's custom emoji.
    pub entities: Vec<TextEntity>,
    pub glyph: IconName,
    /// Unread chats in this folder (tdesktop `setUnreadCount`).
    pub badge: Option<FolderBadge>,
}

/// The slots for a folder list `(id, name, icon name)` with All at
/// `main_position` among the folders (clamped to the end).
pub(super) fn build_slots(
    folders: &[(i32, String, String)],
    main_position: usize,
) -> Vec<FolderSlot> {
    let mut slots: Vec<FolderSlot> = folders
        .iter()
        .map(|(id, name, icon)| FolderSlot {
            kind: FolderSlotKind::Folder(*id),
            name: name.clone(),
            entities: Vec::new(),
            glyph: folder_glyph(icon),
            badge: None,
        })
        .collect();
    slots.insert(
        main_position.min(slots.len()),
        FolderSlot {
            kind: FolderSlotKind::All,
            name: tr(keys::FILTERS_ALL_SHORT).into(),
            entities: Vec::new(),
            glyph: folder_glyph(tr(keys::FILTERS_ALL_SHORT)),
            badge: None,
        },
    );
    slots
}

/// Which slot is selected for the open folder tab. The archive is a page
/// of "All chats" (tdesktop `openFolder`).
pub(super) fn selected_slot(slots: &[FolderSlot], folder_tab: Option<i32>) -> usize {
    let wanted = folder_tab.map_or(FolderSlotKind::All, FolderSlotKind::Folder);
    slots.iter().position(|s| s.kind == wanted).unwrap_or(0)
}

/// The unread-chats counter on a folder tab: accent when something unmuted
/// is unread, muted gray when every counted chat is muted. On the solid
/// accent pill of the selected tab it inverts, or it would vanish into it.
fn folder_badge_pill(badge: FolderBadge, on_accent: bool) -> AnyElement {
    let (bg, fg) = match (on_accent, badge.muted) {
        (true, _) => (Hsla::from(text_on_fill()), Hsla::from(accent_strong())),
        (false, muted) => (Hsla::from(unread_bg(muted)), Hsla::from(text_on_fill())),
    };
    let label = if badge.count > 999 {
        format!("{}K", badge.count / 1000)
    } else {
        badge.count.to_string()
    };
    div()
        .id(("folder-badge", badge.count as usize))
        .flex_none()
        .h(px(16.))
        .min_w(px(16.))
        .px(px(4.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(bg)
        .text_color(fg)
        .text_size(px(10.))
        .font_semibold()
        .aria_label(tr_with(
            keys::Q_CHATLIST_UNREAD_CHATS_2,
            &[("count", &badge.count.to_string())],
        ))
        .child(label)
        .into_any_element()
}

/// One folder tab. The kit draws an icon tab as the icon alone and names
/// it by its label in the overflow menu, so icons-only tabs keep the folder
/// name as their label. Icon plus text puts the icon in the tab's prefix
/// instead.
fn folder_tab(
    slot: &FolderSlot,
    on_accent: bool,
    show_icon: bool,
    show_text: bool,
    (premium, dragged): (bool, Option<FolderTab>),
    images: &HashMap<i64, ImageSource>,
    weak: &WeakEntity<QiroApp>,
    cx: &App,
) -> Tab {
    // An icon-only tab draws no name.
    let drawn = (!show_icon || show_text)
        .then(|| name_line(&slot.name, &slot.entities, images, px(14.)))
        .flatten();
    let mut tab = match drawn {
        Some(name) => Tab::new().aria_label(slot.name.clone()).child(name),
        None => Tab::new().label(slot.name.clone()),
    };
    tab = match (show_icon, show_text) {
        (true, false) => tab.icon(slot.glyph).aria_label(slot.name.clone()),
        // The icon takes the label's colour: on the accent pill a muted
        // grey would not show.
        (true, true) => tab.prefix(Icon::new(slot.glyph).size(px(16.)).map(
            |icon| match on_accent {
                true => icon.text_color(text_on_fill()),
                false => icon.text_color(cx.theme().muted_foreground),
            },
        )),
        _ => tab,
    };
    if let Some(badge) = slot.badge {
        tab = tab.suffix(folder_badge_pill(badge, on_accent));
    }
    // Right-click: Edit / Mark as read / Remove (the All tab:
    // Mark all as read / Edit folders).
    let folder = slot_tab(slot.kind).folder_id();
    let menu_weak = weak.clone();
    tab = tab.on_mouse_down(MouseButton::Right, move |event, _, cx| {
        let position = event.position;
        let _ = menu_weak.update(cx, |this, cx| {
            this.open_folder_tab_menu(folder, position, cx)
        });
    });
    folder_tab_drag(
        tab,
        FolderTabDrag::new(DragPlace::Strip, slot.kind, &slot.name),
        dragged,
        premium,
        weak,
    )
}

/// The fade over an edge of the strip that hides tabs.
fn folder_tabs_fade(start: bool, color: Hsla) -> Div {
    let (from, to) = (color, color.opacity(0.));
    let (left, right) = if start { (from, to) } else { (to, from) };
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .w(px(FADE_WIDTH))
        .when(start, |this| this.left_0())
        .when(!start, |this| this.right_0())
        .bg(linear_gradient(
            90.,
            linear_color_stop(left, 0.),
            linear_color_stop(right, 1.),
        ))
}

impl QiroApp {
    pub(super) fn folder_slots(&self) -> Vec<FolderSlot> {
        let order = self.shown_folder_order();
        let folders: Vec<(i32, String, String)> = self
            .session()
            .map(|s| {
                let folders = &s.chat_list.chat_folders;
                order
                    .folder_ids
                    .iter()
                    .filter_map(|id| folders.iter().find(|f| f.id == *id))
                    .map(|f| (f.id, f.name.clone(), f.icon_name.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let mut slots = build_slots(&folders, order.main_position);
        if let Some(session) = self.session() {
            let include_muted = session.settings.badge_prefs.include_muted_folders;
            for slot in &mut slots {
                let pair = match slot.kind {
                    FolderSlotKind::All => session.shown_unread_totals(false).chats,
                    FolderSlotKind::Folder(id) => session.shown_folder_unread(id),
                };
                slot.badge = pair.and_then(|pair| pair.folder_badge(include_muted));
                if let FolderSlotKind::Folder(id) = slot.kind
                    && let Some(folder) = session.chat_list.chat_folders.iter().find(|f| f.id == id)
                {
                    slot.entities = folder.name_entities.clone();
                }
            }
        }
        slots
    }

    /// Whether the folders sit in a column left of the chat list. With no
    /// folders there is no column (tdesktop `ChatFilters::has`).
    pub(super) fn folder_rail_active(&self) -> bool {
        self.appearance.folder_tabs_view == FolderTabsView::Left
            && self
                .session()
                .is_some_and(|s| !s.chat_list.chat_folders.is_empty())
            && self.pane_mode() == super::app::PaneMode::Ready
            // Web K hides its folder column while the list is a drawer.
            && self.list_dock_by_width() == super::shell_layout::ListDock::Beside
    }

    /// Width the column takes from the chat-list column (0 when the tabs
    /// are on top).
    pub(super) fn folder_rail_width(&self) -> f32 {
        if !self.folder_rail_active() {
            return 0.;
        }
        let (icon, text) = self
            .appearance
            .folder_tabs_mode
            .resolved(self.appearance.folder_tabs_view);
        if icon && !text {
            RAIL_WIDTH_ICONS
        } else {
            RAIL_WIDTH
        }
    }

    fn select_folder_slot(&mut self, kind: FolderSlotKind, cx: &mut Context<Self>) {
        self.open_folder_tab(slot_tab(kind).folder_id(), cx);
    }

    /// kit Phase 3: folder tabs as a kit `TabBar` — `Main` plus the
    /// `updateChatFolders` folders. Selecting a folder filters the chat
    /// list to `chatListFolder` chats and fires a single-shot
    /// `loadChats(chatListFolder)` when live (`open_folder_tab`). Tabs show
    /// text, icons or both per the "Tabs appearance" setting.
    ///
    /// The tab bar is built in its own function: a debug build gives every by-value builder step its own
    /// stack slot (`TabBar` is 11 KB, `Button` 7 KB), and one function
    /// building all three took 315 KB of the main thread's stack
    /// (docs/decisions/main-thread-stack.md).
    pub(super) fn folder_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let slots = self.folder_slots();
        let selected = selected_slot(&slots, self.chat_list.view.folder());
        let scroll = self.folders.tabs_scroll.clone();
        let key = RevealKey {
            selected,
            tab_count: slots.len(),
            strip_width: f32::from(self.list_width()) as i32,
        };
        if needs_reveal(self.folders.tabs_revealed.get(), key) {
            self.folders.tabs_revealed.set(Some(key));
            scroll.scroll_to_item(selected);
        }
        let fades = fade_edges(
            f32::from(scroll.offset().x),
            f32::from(scroll.max_offset().x),
        );
        let fade_color = cx.theme().sidebar;
        // Over glass an opaque fade would be a block of the list's colour:
        // the strip only clips there.
        let glass = super::glass::look(cx).is_glass();
        let fades = match glass {
            true => FadeEdges::default(),
            false => fades,
        };
        let use_layered_underline =
            !super::chrome::list_parts::folder_tabs_pill(self.chrome_metrics())
                && super::anim_layer::current().is_some();
        if !use_layered_underline {
            self.folders.tabs_underline.reset();
        }
        // Qiro's strip is the tabs alone (no chevron, no gear: folders
        // are set up from a tab's right-click menu or Settings > Folders).
        // A fade marks an edge that hides tabs; wheel and trackpad scroll it.
        div()
            .id("folder-tabs-row")
            .role(gpui_kit::Role::Group)
            .flex()
            .items_center()
            .gap_0p5()
            .w_full()
            .min_w_0()
            .child(
                div()
                    .id("folder-tabs-strip")
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .on_scroll(cx.listener(|this, _, _, cx| this.notify_sidebar(cx)))
                    .map(|this| folder_drop_area(this, DragPlace::Strip, &cx.weak_entity()))
                    .child(self.folder_tab_bar(
                        &slots,
                        selected,
                        &scroll,
                        use_layered_underline,
                        cx,
                    ))
                    .when(use_layered_underline, |this| {
                        this.child(
                            self.folders
                                .tabs_underline
                                .painter(*cx.theme().tokens.primary),
                        )
                    })
                    .when(fades.start, |this| {
                        this.child(folder_tabs_fade(true, fade_color))
                    })
                    .when(fades.end, |this| {
                        this.child(folder_tabs_fade(false, fade_color))
                    })
                    .when(!glass, |this| {
                        // The fades read the last layout's overflow: once this
                        // layout knows it (first frame, resize), draw again.
                        let scroll = scroll.clone();
                        this.child(
                            canvas(
                                move |_, window, _| {
                                    let now = fade_edges(
                                        f32::from(scroll.offset().x),
                                        f32::from(scroll.max_offset().x),
                                    );
                                    if now != fades {
                                        window.request_animation_frame();
                                    }
                                },
                                |_, _, _, _| {},
                            )
                            .absolute()
                            .size_0(),
                        )
                    }),
            )
            .into_any_element()
    }

    fn folder_name_images(
        &self,
        slot: &FolderSlot,
        ink: Hsla,
        cx: &mut Context<Self>,
    ) -> HashMap<i64, ImageSource> {
        self.custom_emoji_images(&slot.entities, ink, PREVIEW_EMOJI, Part::Chrome, cx)
    }

    /// The kit `TabBar` of the folder strip.
    #[inline(never)]
    fn folder_tab_bar(
        &self,
        slots: &[FolderSlot],
        selected: usize,
        scroll: &ScrollHandle,
        use_layered_underline: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (show_icon, show_text) = self
            .appearance
            .folder_tabs_mode
            .resolved(self.appearance.folder_tabs_view);
        let weak = cx.weak_entity();
        let premium = self.session().is_some_and(|s| s.my_is_premium());
        let drag = (premium, self.folders.dragged_tab());
        // The selected tab sits on a solid accent pill in Floating unless
        // the pill is glass.
        let accent_pill = super::chrome::list_parts::folder_tabs_pill(self.chrome_metrics())
            && !super::glass::look(cx).is_glass();
        let tabs: Vec<Tab> = slots
            .iter()
            .enumerate()
            .map(|(ix, slot)| {
                let on_accent = accent_pill && ix == selected;
                let ink = match (on_accent, ix == selected) {
                    (true, _) => text_on_fill().into(),
                    (false, true) => accent().into(),
                    (false, false) => cx.theme().muted_foreground,
                };
                let images = self.folder_name_images(slot, ink, cx);
                folder_tab(
                    slot, on_accent, show_icon, show_text, drag, &images, &weak, cx,
                )
            })
            .collect();
        let kinds: Vec<FolderSlotKind> = slots.iter().map(|s| s.kind).collect();
        let tab_count = kinds.len();
        let bar = TabBar::new("folder-tabs")
            .children(tabs)
            .selected_index(selected);
        let underline = self.folders.tabs_underline.clone();
        super::chrome::list_parts::folder_tabs(bar, self.chrome_metrics())
            .with_size(self.control_size())
            .max_width(px(140.))
            .track_scroll(scroll)
            .w_full()
            .when(use_layered_underline, |bar| {
                bar.external_indicator(true)
                    .on_selected_bounds(move |ix, bounds, _window, cx| {
                        let animate =
                            !super::motion::interface_animations_off() && !cx.reduce_motion();
                        underline.record_selected(
                            ix,
                            bounds,
                            animate,
                            cx.background_executor().now(),
                        );
                    })
            })
            .on_click(move |ix, _window, cx| {
                if let Some(kind) = kinds.get(*ix).copied() {
                    let clicked = *ix;
                    let _ = weak.update(cx, |this, cx| {
                        this.folders.tabs_revealed.set(Some(RevealKey {
                            selected: clicked,
                            tab_count,
                            strip_width: f32::from(this.list_width()) as i32,
                        }));
                        this.select_folder_slot(kind, cx);
                    });
                }
            })
            .into_any_element()
    }

    /// The Left layout's column (tdesktop `FiltersMenu`): one item per
    /// slot, the folders' icon over its name, an accent bar on the active
    /// one, and the folder settings button at the foot.
    pub(super) fn folder_rail(&self, cx: &mut Context<Self>) -> AnyElement {
        let slots = self.folder_slots();
        let (show_icon, show_text) = self
            .appearance
            .folder_tabs_mode
            .resolved(self.appearance.folder_tabs_view);
        let selected = selected_slot(&slots, self.chat_list.view.folder());
        let width = self.folder_rail_width();
        let premium = self.session().is_some_and(|s| s.my_is_premium());
        let weak = cx.weak_entity();
        let mut list = div()
            .id("folder-rail-scroll")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll();
        for (ix, slot) in slots.iter().enumerate() {
            let active = ix == selected;
            let color = if active {
                Hsla::from(accent())
            } else {
                cx.theme().muted_foreground
            };
            let kind = slot.kind;
            let name = slot.name.clone();
            let images = self.folder_name_images(slot, color, cx);
            let drawn = name_words(&slot.name, &slot.entities, &images, px(11.));
            let folder = slot_tab(kind).folder_id();
            let item = div()
                .id(("folder-rail-item", ix))
                .relative()
                .flex()
                .flex_col()
                .flex_none()
                .items_center()
                .justify_center()
                .w_full()
                // mokaGram `windowFiltersButton*` minHeight: 62 / 44 text only / 54 icons only.
                .min_h(px(match (show_icon, show_text) {
                    (true, true) => 62.,
                    (false, true) => 44.,
                    _ => 54.,
                }))
                .py(px(8.))
                .gap(px(4.))
                .cursor_pointer()
                // mokaGram SideBarButton paints no hover fill, only the active pill.
                .focus_ring_visible(cx.theme())
                .role(Role::Tab)
                .aria_selected(active)
                .aria_label(name.clone())
                .tab_index(0)
                .on_click(cx.listener(move |this, _, _, cx| this.select_folder_slot(kind, cx)))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        this.open_folder_tab_menu(folder, event.position, cx);
                    }),
                )
                // mokaGram's side bar tab: the active one is a pill (lib_ui.patch
                // side_bar_button.cpp: inset 4/2, radius 16, sideBarBgActive).
                .when(active, |this| {
                    this.child(
                        div()
                            .absolute()
                            .left(px(4.))
                            .right(px(4.))
                            .top(px(2.))
                            .bottom(px(2.))
                            .rounded(px(16.))
                            .bg(bg_subtle()),
                    )
                })
                .when(show_icon, |this| {
                    this.child(Icon::new(slot.glyph).size(px(22.)).text_color(color))
                })
                .when(show_text, |this| {
                    this.child(
                        div()
                            .w(px(RAIL_NAME_WIDTH.min(width - 6.)))
                            .text_size(px(11.))
                            .line_height(px(13.))
                            .font_semibold()
                            .text_center()
                            .text_color(color)
                            .map(|this| match drawn {
                                Some(drawn) => this
                                    .max_h(px(RAIL_NAME_HEIGHT))
                                    .overflow_hidden()
                                    .child(drawn),
                                None => this.line_clamp(2).text_ellipsis().child(name),
                            }),
                    )
                })
                .when_some(slot.badge, |this, badge| {
                    this.child(
                        div()
                            .absolute()
                            .top(px(2.))
                            .right(px(6.))
                            .child(folder_badge_pill(badge, false)),
                    )
                });
            list = list.child(
                folder_tab_drag(
                    item,
                    FolderTabDrag::new(DragPlace::Rail, kind, &slot.name),
                    self.folders.dragged_tab(),
                    premium,
                    &weak,
                )
                .test_support(),
            );
        }
        div()
            .id("folder-rail")
            .map(|this| folder_drop_area(this, DragPlace::Rail, &weak))
            .flex()
            .flex_col()
            .flex_none()
            .w(px(width))
            .h_full()
            .min_h_0()
            .map(|this| {
                crate::ui::chrome::frames::rail_frame(
                    this,
                    &self.chrome(),
                    cx.theme(),
                    self.card_glass(cx).as_ref(),
                )
            })
            .role(Role::TabList)
            .aria_label(tr(keys::SETTINGS_SECTION_FILTERS))
            .child(list)
            .child(
                div().flex().flex_none().justify_center().py_2().child(
                    Button::new("folder-manage")
                        .icon(IconName::Settings)
                        .small()
                        .tooltip(tr(keys::Q_CHATLIST_CHAT_FOLDERS))
                        .accessibility_label(tr(keys::Q_CHATLIST_MANAGE_CHAT_FOLDERS))
                        .ghost()
                        .on_click(cx.listener(|this, _, _, cx| this.open_folder_manage(cx))),
                ),
            )
            .into_any_element()
    }

    /// "Tabs view" and "Tabs appearance" (tdesktop Settings > Folders).
    pub(super) fn folder_tabs_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        use crate::ui::settings_window::rows::group;
        use gpui_kit::component::radio::{Radio, RadioGroup};
        let view = self.appearance.folder_tabs_view;
        let mode = self.appearance.folder_tabs_mode;
        let views = [
            (FolderTabsView::Left, tr(keys::FILTERS_VERTICAL)),
            (FolderTabsView::Top, tr(keys::FILTERS_HORIZONTAL)),
        ];
        let view_group = div()
            .flex()
            .flex_col()
            .pl(px(22.))
            .pr(px(18.))
            .py(px(8.))
            .child(
                RadioGroup::vertical("folder-tabs-view")
                    .selected_index(views.iter().position(|(v, _)| *v == view))
                    .children(views.iter().map(|(v, label)| {
                        Radio::new(("folder-tabs-view", *v as usize)).label(*label)
                    }))
                    .on_click(cx.listener(move |this, &ix: &usize, _, cx| {
                        if let Some((v, _)) = views.get(ix) {
                            let v = *v;
                            this.set_appearance(cx, |a| a.folder_tabs_view = v);
                        }
                    })),
            );
        let mode_group =
            div()
                .flex()
                .flex_col()
                .pl(px(22.))
                .pr(px(18.))
                .py(px(8.))
                .child(
                    RadioGroup::vertical("folder-tabs-mode")
                        .selected_index(FolderTabsMode::ALL.iter().position(|m| *m == mode))
                        .children(FolderTabsMode::ALL.iter().map(|m| {
                            Radio::new(("folder-tabs-mode", *m as usize)).label(m.label())
                        }))
                        .on_click(cx.listener(|this, &ix: &usize, _, cx| {
                            if let Some(m) = FolderTabsMode::ALL.get(ix).copied() {
                                this.set_appearance(cx, |a| a.folder_tabs_mode = m);
                            }
                        })),
                );
        let view_group = group(
            Some(tr(keys::FILTERS_VIEW_SUBTITLE)),
            [view_group.into_any_element()],
        );
        let mode_group = group(
            Some(tr(keys::FILTERS_TABS_SUBTITLE)),
            [mode_group.into_any_element()],
        );
        div()
            .flex()
            .flex_col()
            .gap(px(crate::ui::settings_window::rows::CARD_GAP))
            .child(self.setting_spot(&["folders.tabs_view"], view_group, cx))
            .child(self.setting_spot(&["folders.tabs_appearance"], mode_group, cx))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{FolderSlotKind, build_slots, selected_slot};

    fn folders() -> Vec<(i32, String, String)> {
        vec![
            (4, "Work".into(), "Work".into()),
            (9, "News".into(), "Channels".into()),
        ]
    }

    #[test]
    fn slots_are_all_and_the_folders() {
        let slots = build_slots(&folders(), 0);
        let kinds: Vec<_> = slots.iter().map(|s| s.kind).collect();
        assert_eq!(
            kinds,
            vec![
                FolderSlotKind::All,
                FolderSlotKind::Folder(4),
                FolderSlotKind::Folder(9),
            ]
        );
        assert_eq!(slots[1].name, "Work");
    }

    #[test]
    fn selection_follows_the_folder() {
        let slots = build_slots(&folders(), 0);
        assert_eq!(selected_slot(&slots, None), 0);
        assert_eq!(selected_slot(&slots, Some(9)), 2);
        // A folder that vanished falls back to All.
        assert_eq!(selected_slot(&slots, Some(77)), 0);
    }

    #[test]
    fn all_sits_at_the_main_list_position() {
        let kinds = |position| -> Vec<_> {
            build_slots(&folders(), position)
                .iter()
                .map(|s| s.kind)
                .collect()
        };
        assert_eq!(
            kinds(1),
            vec![
                FolderSlotKind::Folder(4),
                FolderSlotKind::All,
                FolderSlotKind::Folder(9),
            ]
        );
        assert_eq!(kinds(9).get(2), Some(&FolderSlotKind::All));
        let slots = build_slots(&folders(), 2);
        assert_eq!(selected_slot(&slots, None), 2);
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "folder_tabs_tests.rs"]
mod indicator_tests;
