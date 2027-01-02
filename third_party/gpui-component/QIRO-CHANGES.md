# Changes made by the Qiro project

This directory is gpui-component 0.12.0 from crates.io (Apache-2.0,
`LICENSE-APACHE`), used through `[patch.crates-io]` in Qiro's `Cargo.toml`.
The commit "Vendor the unmodified gpui-component 0.12.0 registry copy" added the unmodified registry copy (without `.cargo-ok`,
`.cargo_vcs_info.json`, `Cargo.lock` and `Cargo.toml.orig`), so
`git diff <that commit> -- third_party/gpui-component` shows every change.
(First vendored at 0.7.3 in `255bf944`; carried to 0.8.0 in
`docs/decisions/gpui-kit-0-8-0.md`, to 0.8.1 in `docs/decisions/gpui-kit-0-8-1.md`
to 0.10.0 in `docs/decisions/gpui-kit-0-10-0.md`, to 0.11.0 in
`docs/decisions/gpui-kit-0-11-0.md`, where the patch applied unchanged, and to 0.12.0 in `docs/decisions/gpui-kit-0-12-0.md`.)

0.12.0 note: upstream's destructive menu item (`PopupMenuItem::danger`) takes
its danger colors through Qiro's glass highlight
(`popover_glass::highlight_item`); the hover popover keeps Qiro's
window-aware `popover_style`; the message scroller runs upstream's uniform
item height hint next to Qiro's jump button distance; the tab bar keeps
upstream's context menu and Qiro's glass selection and bar radius, with both
new tests. `table/state.rs` builds its mask with `ContentMask::rect`, since
Qiro's `ContentMask` carries a rounded shape.

`src/tab/tab_bar.rs`: the sliding indicator sprang (280 ms) whenever the
selected tab's left or width changed, so a badge appearing in a tab restarted
the spring and kept the window redrawing every frame. The animation parameters
now carry a jump counter that is part of the spring key. A change of the
selected tab keeps the key and springs as before; a bounds-only change
(selection unchanged) bumps the counter, and a fresh spring adopts its first
value immediately, so the indicator jumps. Subpixel bounds jitter within
0.5 px is ignored in both `update_anim_params` and `on_prepaint` so fractional-
DPI scaling or scroll snapping does not bump `jumps` or schedule extra frames.
The indicator carries a `tab-indicator` debug selector under `test` /
`test-support`. `TabBar::external_indicator` and `TabBar::on_selected_bounds`
let Qiro paint a sliding underline on `Sidebar`'s `AnimationLayer` instead of
re-rendering cached sidebar rows on every spring frame.
Background: `docs/decisions/folder-tabs-no-badge-spring.md`.

0.8.0's "sliding indicator appears after the first frame" (#3574) is a
different fix: it records where render placed the indicator
(`TabIndicatorBounds::placed`) and asks for one more frame when the selected
tab was measured elsewhere. It still retargets the same spring when only the
selected tab's bounds change, so a badge would still spring the indicator.
The patch is kept and works with it: the extra frame is the one that bumps
the jump counter. `TabVariant::Folder` (#3415) draws no sliding indicator.

`src/message_scroller.rs`: `MessageScrollerState::top_anchor` exposes the
list's top row and its pixel offset, so Qiro can remember where a chat was
left and return to it (`docs/decisions/sweep-scroll-restore.md`). Re-apply
when re-vendoring. It gates on the list's follow state, not on
`is_scrolled_up`, so a position set by `scroll_to_offset` reads correctly
before the next layout. 0.8.0's `logical_scroll_top` (#3485) reads the same
position but not the follow state. Qiro's `scroll_to_item_offset` setter was
dropped at 0.10.0, whose `scroll_to_offset` (#3922) does the same.

`src/theme/{mod,mono_font}.rs`: `installed_font_names` is public, and
`prefetch_installed_font_names` fills the same once-per-process list on a
background task. Qiro starts the prefetch when the platform exists, so theme
init finds the list ready and the font picker reads the same list instead of
listing the fonts a second time on the main thread (commit `cfdb6d7e`,
`docs/decisions/launch-time-fonts.md`).

`src/theme/{system_font,mono_font}.rs`: theme init no longer reads the
installed list when the default fonts load under their own names. The list
takes about 130 ms to build on macOS, and theme init waited about 28 ms for
the prefetch on a warm launch. `resolve_default_font` lists the families only
when `.SystemUIFont` resolved to another family (`substitute` takes the list
as a closure), and the monospace default is kept when GPUI loads it as
itself. Only the web reads the list first, because it starts with no font
and resolving one would panic there (`docs/decisions/launch-warm-waits.md`).

`src/highlighter/{mod,syntect_backend}.rs`: `highlighter::capture_names` is
public with the `syntect` feature (without `tree-sitter`). It returns the
highlight names of a text for a language, so Qiro colors message code blocks
from its own theme tokens and runs the parse on a background thread
(`docs/decisions/code-syntax-highlight.md`). Re-apply when re-vendoring.

`src/message_scroller.rs`: `MessageScrollerState::distance_to_edges` passes
`ListState::estimated_distance_to_edges` through, so Qiro's history asks for
the next page while three screens are left (`docs/decisions/history-preload.md`).
Re-apply when re-vendoring.

`src/message_scroller.rs`: `MessageScrollerState::estimated_row_heights`
passes `ListState::estimated_item_heights` through, so channel ads go between
posts at least two screens apart (`docs/decisions/sponsored-placement.md`).
Re-apply when re-vendoring.

`src/message_scroller.rs`: `MessageScroller::with_jump_button_shown_after`
keeps the jump-to-latest button hidden until the viewport is more than that
distance above the last row (tdesktop `historyToDownShownAfter`, 480px), and
`jump_button_always` shows it wherever the list is scrolled, for a history
whose loaded window stops short of the latest message. Background:
`docs/decisions/unread-open-landing.md`.

`src/dialog/dialog.rs`: `Dialog::wrap_surface` wraps the dialog's surface
(everything above the backdrop) in an element the caller passes. The base
dialog lays the surface out in place but prepaints and paints it in a
deferred pass after the rest of the window, so an element that sets
something up for its subtree while it draws has to sit inside the surface.
Qiro puts its bounded image cache there, so pictures in dialogs leave
memory once off screen (`docs/decisions/dialog-images-bounded-cache.md`).
Re-apply when re-vendoring.

`src/message_scroller.rs`: `MessageScroller::wrap_jump_button` wraps the
built-in jump-to-latest button, while it is drawn, in an element the caller
passes. Qiro marks the button as covering the rows' animations
(`anim_layer::occluder`) with its own bounds, only while it shows
(`docs/decisions/codex-history-anim-layer.md`). Re-apply when re-vendoring.

`src/message_scroller.rs`: the built-in jump-to-latest button calls
`block_mouse_except_scroll`. It floats over the rows, and a GPUI hitbox with
the default behavior leaves the hitboxes behind it hovered, so one click on
the button also clicked the row content under it (a clip or photo opened the
media viewer). The wheel over the button still scrolls the list. Background:
`docs/decisions/jump-click-through.md`. Re-apply when re-vendoring.

`src/message_scroller.rs`: `MessageScrollerState::scroll_by` passes
`ListState::scroll_by` through. Qiro's history lands a jumped-to message in
the middle of the view and the "Unread messages" bar at its top by measuring
where the paint put them and scrolling by the difference
(`docs/decisions/unread-open-landing.md`). Re-apply when re-vendoring.

`src/root.rs`, `src/window_ext.rs`: `WindowState::last_dialog_id`,
`WindowState::close_dialog_by_id` (with `close_dialog_at` split out of
`close_dialog_internal`) and `WindowExt::{last_dialog_id, close_dialog_by_id}`.
Qiro's `QuitGate` must close only its own "Stop and quit?" alert, never a box
that opened on top of it (`src/ui/export_quit.rs`). Closing a dialog by id
moves focus only when it was the newest; otherwise it hands its saved focus
handle to the dialog above. Re-apply when re-vendoring.

`src/theme/mod.rs`, `src/title_bar.rs`, `src/dialog/dialog.rs`: the title-bar
height is a theme value, `Theme::title_bar_height` (default
`TITLE_BAR_HEIGHT`, not serialized), changed with
`Theme::set_title_bar_height`. `TitleBar` draws at that height and a dialog's
backdrop leaves the band above it alone (`dismiss_below_y`). The setter also
moves `sheet.margin_top` and `notification.margins.top` by the same amount,
so sheets and notifications keep their distance from a shorter bar; it is a
plain `&mut self` setter, so callers change it through `Theme::global_mut`
and refresh the windows themselves. Qiro's Compact mode sets a 26px bar from
`DensityMetrics::title_bar` in `apply_appearance`
(`docs/decisions/compact-mode-density.md`). Write the height only through the
setter: the field is public, and writing it directly leaves the sheet and
notification margins behind. Re-apply when re-vendoring.

`src/menu/submenu_aim.rs` (new), `src/menu/{mod,menu_item,popup_menu}.rs`:
menu aim, Telegram Desktop's rule for reaching a submenu diagonally (lib_ui
`PopupMenu::SubmenuAim`, `insideSubmenuAim`, 300 ms rest). `SubmenuAim` is
the pure decision, public as `menu::{SubmenuAim, AimGeometry, AimPointer,
SUBMENU_AIM_REST}` because Qiro's hand-built menus use it too
(`src/ui/menu_aim.rs`). In `PopupMenu`, an item takes the selection on a
pointer move (`item_pointer_moved`) instead of on hover, and only when the
aim lets it: while the pointer crosses rows inside the triangle from where
it left the submenu's row to the submenu's near edge, the submenu stays,
the crossed rows are not lit (`MenuItemElement::lit_by_pointer`) and the
row under the pointer takes the selection once the pointer rests for 300 ms
(a `Task` held by the waiting stage; the clock is the executor's, so tests
advance it). The corridor takes the submenu's side from the measured
bounds, so it does not depend on `update_submenu_menu_anchor`. Re-apply
when re-vendoring: upstream has no hover intent for submenus.

`src/popover_glass.rs` (new), `src/styled.rs`, `src/notification.rs`: glass
effects (`docs/decisions/glass-effects.md`). `PopoverGlass` is a global
holding one function from `PopoverGlassSurface::{Popover, Toast}` to an
optional `LensStyle`; Qiro installs it. While it answers `Some`,
`popover_style` (popovers, menus, selects, comboboxes, the date picker,
input completions) and the notification card draw that glass through
gpui-pre's `Styled::backdrop_glass` instead of their fill, edge ring and
shadow; while it answers `None`, or with no global, they draw exactly as
before. `src/tab/tab_bar.rs` asks it too, with
`PopoverGlassSurface::TabSelection { travel }` (how far the sliding
indicator still has to go, in tab widths), for the segmented variant's
selection pill of a bar built with `TabBar::glass_selection()`. Re-apply
when re-vendoring.

`src/popover_shape.rs` (new), `src/styled.rs`: the Floating layout
(`docs/decisions/floating-layout.md`). `PopoverShapeHook` is a global
holding one function to an optional `PopoverShape` (corner radius and
shadow); Qiro installs it. While it answers `Some`, `popover_style` draws
that radius and shadow instead of the theme radius and the ring-and-shadow
edge, and clips the content to its rounded shape (`clip_rounded`); while it
answers `None`, or with no global, popovers draw exactly as before. Glass
popovers take the radius and the clip. With `enter: MenuEnter::Pop`, `dropdown_popup`
(`src/popover.rs`) enters with Web K's pop, a scale from .8 and a fade over
200ms on `cubic-bezier(.4, 0, .2, 1)`, drawn through a snapshot
(`with_snapshot_animation`); with the app's snapshot switch off
(`App::snapshot_switch`) or a glass popover
it keeps the fade and slide. Re-apply when re-vendoring.
The shape may also carry a `fill` (in place of the theme's popover colour)
and an `edge` (a 1px border colour); the app sets both for dark menus,
which would otherwise merge with near-black cards.
The hook takes the window the popover is in (`fn(&Window, &App)`), so each
window answers with its own layout: `popover_style`, `dropdown_popup` and
`searchable_list::menu_popup` take a `&Window` for it, and the callers that
build those (`combobox`, `select`, `date_picker`, `input::list_popup`,
`input::popovers`, `plot::tooltip`, `touch_selection::edit_menu`,
`popup_menu`) pass theirs. `popover_style_shaped` draws a given shape for a
caller that already knows it. The pop's capture margin is the shape's
shadow reach (`popover_shape::shadow_reach`: three blurs plus the offset
and spread), so the shadow is never clipped during the pop.
The shape also carries `dialog_radius`: `src/dialog/dialog.rs` rounds the
dialog surface with it instead of the theme's `radius_lg` while the hook
answers `Some` (Floating's dialogs take its card radius). Likewise
`section_radius`: `src/group_box.rs` rounds its surface with it instead of
the theme's `radius` (Floating's settings groups).

## Rounded content masks

Changed by the Qiro project in 2026
(`docs/decisions/rounded-content-masks.md`): gpui-pre's `ContentMask` gained
a rounded part, so the masks built here are made with `ContentMask::rect`
instead of a struct literal. Nothing else changes.

## Concentric highlights and glass highlights

Changed by the Qiro project in 2026 (`docs/decisions/concentric-highlights.md`).
`popover_shape::concentric_radius(outer, inset)` is the radius of a shape
set `inset` inside a rounded container; `popover_frame` reads the radius and
edge width `popover_style` gives a popover in a window, and
`popover_row_radius(padding, ..)` the radius of a row `padding` inside it.
`PopupMenu` rows (`popup_menu.rs`, padding `MENU_PADDING`) and the rows of
the select and combobox lists (`searchable_list/item.rs`, padding
`DROPDOWN_LIST_PADDING`) take it, in place of the theme radius (which left
the highlight's corners off the popover's own). `PopoverGlassSurface` gained
`Highlight`: `popover_glass::highlight` lights a row as glass where the app
answers with a lens, and with the accent fill otherwise; menu items
(`menu/menu_item.rs`) and select rows use it. `TabBar::glass_selection`
now also covers the Pill variant, whose selected label keeps the theme's text
colour over the glass (`Tab::glass_selection`). A Pill tab with a prefix or
suffix pads its whole content (`tab.rs`, `pill_parts`), so the icon and the
counter sit inside the capsule with the label instead of on its rounded
ends. Re-apply when re-vendoring.

## Concentric segmented bars

Changed by the Qiro project in 2026 (`docs/decisions/concentric-highlights.md`,
"Segmented bars"). `TabVariant::segment_inset` is how far a segmented bar's
pill sits inside it on every side (it also sets the bar's side padding);
`inner_radius(size, bar_radius)` is `concentric_radius(bar_radius, inset)`
instead of the bar radius less a fixed 2 or 3 px. `TabBar::bar_radius`
rounds the bar with the app's radius instead of the theme's and hands it to
its tabs (`Tab::bar_radius`), so the sliding selection and the hover follow.
Re-apply when re-vendoring.

`src/message_scroller.rs`: `MessageScrollerState::hold_offset`, `scroll_to_offset`
through gpui-pre's `ListState::keep_scroll_top`, so Qiro's view hold (rows
changing around the reader) keeps a mouse wheel glide going instead of
stopping it (`docs/decisions/smooth-wheel-scroll.md`). Re-apply when
re-vendoring.

## Button focus ring on keyboard focus only

Changed by the Qiro project in 2026 (`docs/decisions/gpui-kit-0-12-0.md`,
"Button focus ring"). `src/button/button.rs`: a focused button draws its ring
only while `Window::last_input_was_keyboard()`. Since 0.12 a dialog moves
focus to its first control when it opens (`root.rs`,
`schedule_initial_focus`), so a dialog opened with a click showed a ring on
its first button; a Tab or any key press brings the ring back. Re-apply when
re-vendoring.

## Material 3 radio

Changed by the Qiro project in 2026 (DESIGN.md, settings like Qiro).
`src/radio.rs`: the indicator is a 2 px ring (muted foreground, primary when
checked) with a primary inner dot instead of a filled circle with a check
mark, so unchecked options stay visible on dark cards. Re-apply when
re-vendoring.

## Tonal outline buttons

Changed by the Qiro project in 2026 (DESIGN.md, Qiro's PillLight).
`src/button/button.rs`: a default `.outline()` button is a borderless pill
filled with the foreground at 8% (12% hovered, 16% pressed) instead of the
input border and background, which vanished on dark cards. Re-apply when
re-vendoring.

## color_picker.rs: saturation/brightness square

The popover is a saturation/brightness square (click or drag to pick), a hue
strip, the featured colors and the hex field, in place of the Palette/HSLA
tabs. `render_slider_tab_panel` and `render_slider_track_gradient` are gone;
`render_palette_panel` stays for its focus test.

- `input/textarea.rs`: `Textarea::focus_bordered(bool)` passes through to `Input::focus_bordered`, so the sidebar search can drop its focus ring.

## Qiro fields and boxes

Changed by the Qiro project in 2026 (DESIGN.md, Qiro `defaultInputField`
and boxes). `src/input/input.rs`: a field is rounded 16 (0 when the theme
squares corners), has a 1.5 px edge that is transparent at rest and the
`ring` colour when focused (no outer focus ring), and insets Medium/Large
single-line text by 16. `src/dialog/dialog.rs`: when the app installs a
popover shape, the dialog surface draws no border. Re-apply when re-vendoring.

- `description_list.rs`: `radius()` and `cell_padding()` options, so a receipt table can take mokaGram's 22 px corners and 13/10 cell margins (`giveawayGiftCodeTable`).
- `dialog/dialog.rs`: `ANIMATION_DURATION` 200 ms, tdesktop `boxDuration`.
- `switch.rs`: mokaGram's M3 switch (`mokagram_box_parts.cpp` `PaintSwitch`): track clear with a 1.6 px outline when off, filled when on; thumb 10 off, 18 on, its colour muted → white; colours follow the thumb's spring.
- `switch_row.rs`, `switch.rs`: `.switch_row()` makes a whole row flip the one enabled switch in it; a press on the switch itself stays with the switch, so it does not flip twice.
- `dialog/dialog.rs`: `Dialog::full_window()` covers the window edge to edge at any depth (photo and video editors).
- `button/button.rs`: Medium and Large radii are at least 16 (mokaGram `DefaultButtonRadius`, lib_ui `buttons.cpp`), so an icon button of 32 or less is a circle.
- `dialog/footer_pills.rs`, `button/button.rs`, `dialog/dialog.rs`: labelled Medium/Large buttons in a dialog footer are pills 44 high that share the row; outline and ghost become tonal, the default one primary. An explicit instance style still wins.
- `button/button_icon.rs`, `button/button.rs`: `Button::icon_size`; an icon with its own size keeps it, an icon-only button draws 24 (Small 18), a labelled one 16 (XSmall 12).
- `menu/popup_menu.rs`: item icons are 20 in a 24 box, 12 from the label; a separator is a 14 px gap with no line; `large()` is gone.
- `menu/context_menu.rs`: a dismissed menu is noted in `gpui_base::PopupsClosed`, so the app can fade its last frame out.
- `../gpui-base/src/popover.rs`: a hover-opened popover stays while the pointer is on the trigger or the content and closes 300 ms after it leaves.
- `dialog/alert_dialog.rs`, `dialog/dialog.rs`: an alert is 320 wide and its buttons are the app's confirm pills (34 high, semibold 14, coloured text); `Dialog::is_bare` tells the app a question from a page.
- `dialog/dialog.rs`: 10 px under the title, so the first row does not touch the header.
- `tab/tab.rs`, `tab/tab_bar.rs`: the selected segment of a segmented bar is a pill in the accent colour.
- `time/date_picker.rs`: the trigger is a filled borderless field like `Input` and shows `%d.%m.%Y`; `input/input.rs` constants are `pub(crate)` for it.
- `radio.rs`: vertical groups space their rows by `gap_4`.
- `dialog/dialog.rs`: `Dialog::on_backdrop_press` tells a press outside the dialog from its close button, so the app can close everything under it too.
- `message_scroller.rs`: a history shorter than the viewport rests at the bottom and grows up (`ListState::rest_at_end`).
- `dialog/dialog.rs`: `Dialog::beside` centres the dialog together with a surface to its right (the send box and its emoji panel).
- `input/token.rs`, `input/input.rs`: `InlineEmoji`, a global that draws the app's emoji set inside every `Input` and `Textarea` as derived tokens (id `inline-emoji`); the field's text is unchanged.
- `menu/popup_menu.rs`: a separator is a gap of 6 between the rows, with no line; a menu draws its rows in the normal weight even when it opens from a bold header.
- `input/input.rs`: `one_line_padding`: a `Textarea` with a fixed height that has room for one line holds the text in the middle of that height, not 8 px from the top.
- `menu/dropdown_menu.rs`: a trigger sized as a share of its parent (`w_full`, `h_full`) sizes the popover's container too, so it fills a flex row instead of shrinking to its icon.
- `star_text.rs`: a star that begins a wrapped row is drawn on that row, not at the end of the one above; an amount and the star after it stay together.
- `dialog/dialog.rs`: `Dialog::own_width()` reads the width set with `.w()`, so a narrow box stays narrow inside a wider parent.
- `dialog/dialog.rs`: the title area clips 8 px higher, so a round button taller than the title's line is not cut.
