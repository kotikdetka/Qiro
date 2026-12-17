# gpui-kit 0.12.0

gpui-kit, gpui-base and gpui-component go from `=0.11.0` to `=0.12.0`, and
every gpui-pre crate goes from `=0.3.14` to `=0.3.15` (issue #1526). All eight
vendored crates were re-vendored: gpui-pre, gpui-pre-apple, gpui-pre-macos,
gpui-pre-linux, gpui-pre-wgpu, gpui-pre-windows, gpui-base and gpui-component.
0.12 puts upstream GPUI behind a `gpui-pre` feature that is on by default, and
Qiro turns the kit's defaults off, so `gpui-pre` is now named in Qiro's
feature list. The lockfile takes accesskit 0.25.2 on the gpui-pre side. The
vendored gpui-kit skills move to the v0.12.0 tag.

## What tdesktop does

Nothing relevant. This is Qiro's own dependency policy
(`docs/dependency-updates.md`).

## What changed

### Vendored crates

Each crate gets two commits: "Vendor the unmodified gpui-pre 0.3.15 registry
copy of …" (or "Vendor the unmodified gpui-base 0.12.0 registry copy" and the
same for gpui-component), then "Reapply Qiro's patch to …", a three-way apply
of Qiro's diff against the old registry copy. Each crate's `QIRO-CHANGES.md`
names its pristine commit and has a 0.3.15 (or 0.12.0) note. A later commit,
"Fit Qiro's vendored patches to 0.3.15 and 0.12.0 APIs", holds the fixes
the carry needed to compile.

| Crate | What had to change |
|---|---|
| gpui-pre | Upstream caches taffy layouts between frames (keyed measured layouts, dropped on a scale change), hashes element paths with a `PathHash` type, keeps bounds-tree nodes as min/max corners (`NodeBounds`), and prepaints deferred draws inside their content mask. Qiro's `insert_span` and `insert_band` convert their bounds to the corner form like `insert` does. |
| gpui-pre-apple, -macos | Upstream replaced its `CAMetalDisplayLink` frame source with the view's `CADisplayLink` on macOS 14 and later, and draws a frame right after a key press (`draw_after_input`). Qiro keeps its on-demand `CAMetalDisplayLink` (see below): `display_link.rs`, `metal_renderer.rs` and the macOS `window.rs` are Qiro's 0.3.14 files, whose only upstream changes in 0.3.15 were that switch. |
| gpui-pre-wgpu | Subpixel sprites now share the monochrome sprite layout and vertex shader upstream. Qiro's rounded mask rides along: `shaders_subpixel.wgsl` keeps only its fragment shader, which reads the mask from the mono sprite. The WebGL instance-data flag is now `uses_texture_instance_data`. |
| gpui-pre-windows | Upstream reports a cloaked window (another virtual desktop, a hidden tab) as not presentable and dropped its NVIDIA and AMD driver probes. Qiro takes both. The new window message is `WM_USER + 14`, since Qiro's `DESTROY_AFTER_DEVICE_LOST` holds `WM_USER + 11`. Qiro's idle frame parking still parks and wakes by "shown" (visible, not minimized), so a cloaked window's frame demand is not dropped. **Experimental: compile-checked only.** |
| gpui-pre-linux | Applied unchanged. **Compile-checked only.** |
| gpui-base | Upstream places rows by walking down from the first visible row with spacer rows between lines, and added ghost lines, a gutter on either side, `hit_test`, `row_bounds`, decoration font spans (#4155), a `DisplayMap` version and spell checking. Qiro's engine takes the walk: a line's height is still every row's (`LineLayout::size`), laid out or not, and rows sit at `line_top + row_top(row)`. The decoration font spans wrap together with Qiro's formatting spans (`effective_fonts`, the formatting change winning where both cover a byte). `benches/` and its dev-dependencies are removed. |
| gpui-component | A destructive menu item (upstream's new `PopupMenuItem::danger`) takes the danger colors through Qiro's glass highlight; the hover popover keeps Qiro's window-aware `popover_style`; the message scroller runs upstream's uniform item height hint next to Qiro's jump button distance; the tab bar keeps upstream's context menu and Qiro's glass selection, bar radius and indicator jump. |

Every Qiro patch survived: the menu patches (submenu aim, `DismissLayer::menu`
support, right-press switch), backdrop glass and lens, rounded content masks,
the `CAMetalDisplayLink`, idle frames on X11 and Windows, colour emoji on
Linux, and the gpui-base text engine (bidi rows, formatting spans,
`row_wrap.rs`, `LineWindow`).

Patch parts dropped because upstream now does the same: Qiro's own subpixel
sprite struct, varying and vertex shader in `shaders_subpixel.wgsl` (upstream
shares the mono sprite's), and upstream's `FontSpan::font` helper, which only
upstream's wrapper used.

### Kept: `CAMetalDisplayLink` on macOS

Superseded the next day: Qiro moved to the view's `CADisplayLink` after an
A/B comparison (`docs/decisions/view-display-link.md`).

Upstream's reason for the switch is in its `display_link.rs`: a
`CADisplayLink` only paces frames, and the renderer presents each drawable
at once instead of queuing it for a timestamp several refreshes ahead, which
cuts input-to-photon latency. Qiro keeps its link because it stops while the
window has nothing to draw (`docs/decisions/codex-idle-cpu.md`), it is what the
display-link stall fixes and the macOS 14 crash fix were built and tested on,
and this round was to carry every Qiro patch. Whether to adopt upstream's
`CADisplayLink` with its draw-after-input path is an owner question; it would
need the idle stop carried to it and a fresh latency and idle-CPU comparison.

### API changes in Qiro

- `Dialog::title` takes an element that lives for `'static`; `dialog_title`
  returned an `impl IntoElement` that captured its argument's type.
- Nothing else in Qiro code broke: Qiro neither builds nor matches
  `PopupMenuItem` variants by field, and does not name `InputMode::Extras`.
- `ContentMask { bounds }` in the kit's table becomes `ContentMask::rect`, since
  Qiro's mask carries a rounded shape.
- `Platform` gained `text_scale_factor` and `on_text_scale_factor_change`
  (the desktop's text size, read on Linux from the XDG portal). Qiro's
  interface-zoom wrapper (`src/ui/interface_zoom/mod.rs`) forwards both;
  its `forwards_every_trait_method` test caught the gap. Qiro does not
  read the factor yet.

### Button focus ring

0.12 moves focus to a dialog's first control when it opens (`Root`,
`schedule_initial_focus`). Kit buttons draw their ring whenever they hold
focus, so a dialog opened with a click came up with a ring on its first
button: the mute dialog showed one around "1 hour". Qiro's patch to
`button.rs` draws the ring only while `Window::last_input_was_keyboard()`,
the same test GPUI's `focus_visible` uses. A Tab or any key press shows it
again; a click does not. The initial focus itself stays, so Tab and Enter
start from the first control.

### Kit 0.12 features Qiro now uses

- **`PopupMenuItem::danger`** (#4228): the chat list's selection Delete and the
  AI tone menu's Delete/Remove were element items painted red by hand. They are
  labelled items again: the label and icon take the theme's danger color, and
  so does the hover and keyboard highlight, which the hand-drawn rows never
  had.
- **Dialogs named by their titles** (#4186): the kit names a dialog after a
  plain-text title. Qiro wrapped every title in a heading element, which left
  the dialog itself unnamed. `dialog_title` now passes the text; the dozen
  dialogs that compose their own header keep a labelled heading
  (`dialog_heading`). `dialog_name_tests.rs` opens the notifications box and
  reads its dialog node's name.
- **`LiveRegion`** (#4094): the status toast's text is a live region, polite
  for confirmations and assertive for failures. Before, the toast had a Status
  or Alert role, which GPUI does not turn into an announcement, so a screen
  reader met a toast only by browsing to it.
- **`PopupMenuItem::accessibility_label`** (#4152): the six element items Qiro
  draws (resale filters, Send As senders, the auto-delete row, the live
  stream's Delete and Remove Stars, the Fragment note) are named by the text
  they show.

These reach Qiro without code changes, through the vendored crates: popup
menus are numbered for screen readers and named after their submenu item;
disabled menu items are marked disabled; Shift+F10 opens a context menu;
dialogs focus their first control on open and give focus back on close only
when nothing else took it; long menu labels truncate with an ellipsis; the
input keeps its accessibility text to the caret's surroundings in large
drafts; and the hover popover is compact and scrolls.

### Looked at, not used

- **Kit `SpellChecker`** (#4156): it cannot replace Qiro's spell check
  without losing behavior. The kit asks `misspelled_words` synchronously on
  the main thread for each text revision it paints. Qiro shifts the old
  underlines with each edit and re-checks on a background task after a
  pause that depends on what was typed (`spellcheck_ui.rs`), because the
  platform engines (NSSpellChecker, Windows `ISpellChecker`) answer across
  threads with bounded waits (`ui-thread-decodes-spell.md`). Qiro's
  right-click menu is the native menu with suggestions, Add to Dictionary,
  Remove from Dictionary and Ignore over a persisted app word list; the
  kit's is the kit menu with suggestions and Learn Spelling. Qiro's
  underlines already go through the kit's text decorations, so they look
  the same.
- **Chart `accessibility_label`** (#4159): Qiro's statistics plots sit in a
  frame that is already a focusable group named after the chart, with arrow
  keys walking the points and a readout under the plot. A labelled chart
  inside it would be read twice.
- **`TabBar::context_menu`** (#4138): the folder tabs' right-click menu is
  Qiro's own menu (shared with the folder rail), not a kit popup menu.
- **`MessageScrollerState::with_uniform_item_height`**: history rows differ in
  height.
- **Line decorations, gutter side and order, spacer rows, editor hit
  testing, `ReplaceNext`/`ReplaceAll`, `SettingSection`, `Popover::boundary`,
  slider value mappings, `Kbd::label`, Wry 0.57**: components or editor
  features Qiro does not use.

Follow-ups worth doing later: a live region for the statistics chart's
keyboard readout (it needs a plain-text form of the tooltip body), and live
regions for the media viewer's and live stream's failure overlays, which hold
buttons and would need their text split out.

## How verified

macOS 27.2 on Apple silicon, 2026-12-01 (US Central):

- `qiro-tools/gate.sh`: GATE OK (core 9047 passed, UI 4256 passed). It
  includes `cargo clippy --features demo-capture --all-targets -D warnings`,
  the no-default-features clippy, fmt and the license list check.
- `cargo test -p gpui-pre-apple --lib --locked -- metal_renderer::tests`: 13
  passed.
- Every AGENTS.md check script, `check-file-size.sh`, `check-hotspots.sh`
  and `cargo deny check licenses bans`: clean.
- `dialog_name_tests.rs` passes, and fails (the dialog node has no name)
  with the old heading title.
- Linux: `cargo clippy --features demo-capture --all-targets -D warnings`
  cross-checked from macOS for `x86_64-unknown-linux-gnu`, Qiro included,
  clean. Windows: the vendored crates cross-check clean for
  `x86_64-pc-windows-msvc`. Qiro's own crate stops on clippy errors in
  Windows-only Qiro files this change does not touch (`winreg.rs`,
  `capture_access.rs`, `local_path.rs` and others). Nothing ran on Linux or
  Windows. **The Linux and Windows items above are compile-only, and the
  Windows cloak handling is experimental.**
- Screenshot demos, light and dark, at 1200x800: a build of `origin/main`
  (4791f6b12) and of this branch, captured back to back. The views compared
  are the chat list, an open chat with the composer, a context menu with a
  submenu, the selection menu with Delete, Settings, the mute dialog, the
  glass demo and the error toast.
  - Pixel-identical: chat list, open chat, context submenu and error toast.
    The toast's LiveRegion draws exactly what the old text did.
  - Selection menu: Delete takes the danger hover fill (red tint) where the
    hand-drawn row had the neutral one. This is the intended change.
  - Glass demo: only the clock labels differ. The showcase stamps its
    messages relative to the current time.
  - Settings, light: 29 pixels of glyph edge on the "What's new" link.
    Dark is identical.
  - Mute dialog: before the button ring fix it showed a focus ring on
    "1 hour"; after the fix it is pixel-identical. With Shift+Tab then Tab,
    the ring shows on "1 hour" again.

## Measurements

Memory: `footprint -p` 8 s after each demo opened, debug demo-capture
builds, base and new alternated three times (ABAB), 2026-12-01.

| Demo | origin/main | This branch |
|---|---|---|
| `ready-glass` | 72 MB, 72, 72 | 74 MB, 74, 74 |
| `ready-chats-composer` | 56 MB, 56, 56 | 57 MB, 56, 56 |

The glass demo's 2 MB rise is in the app allocator's region ("App-Specific
Tag 1", 7.0 MB to 8.4 MB). The rest of the table is flat, with
`__DATA_CONST` down 0.25 MB. The likely cause is upstream's taffy layout
cache, which keeps measured layouts between frames, but that is not proven.
The chat view barely moves. Frame time and launch time were not measured.
