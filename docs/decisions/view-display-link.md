# macOS frames: the view's CADisplayLink instead of CAMetalDisplayLink

gpui-pre 0.3.15 moved macOS windows from a `CAMetalDisplayLink` to the view's
`CADisplayLink` and added a draw right after a key press. The 2026-12-01
dependency round kept Qiro's own `CAMetalDisplayLink` until the switch was
measured (`docs/decisions/gpui-kit-0-12-0.md`). This is that measurement, and
the switch.

## What changed

- `gpui-pre-apple/src/display_link.rs` is upstream's 0.3.15 file, plus
  `DisplayLink::target_timestamp` for the video clock.
- `gpui-pre-apple/src/metal_renderer.rs` takes every frame's drawable from the
  layer and presents it at once, as upstream's does. The code that only a
  `CAMetalDisplayLink` needed is gone: the drawable it handed out
  (`DisplayLinkMode`, `set_frame_drawable`), the rule that a link frame never
  asks the layer (`drawables.rs`), the owed present after such a frame
  (`owes_present`), and the deferred teardown of a link dropped inside its own
  update (`invalidate_retired`, #1394). The layer may time out
  `nextDrawable` again, as upstream's does.
- `gpui-pre-macos/src/display_link.rs`: a window's link is the view's
  `CADisplayLink`, made on the first start and paused between bursts. It is
  never invalidated from inside its own callback, only when the window closes.
- Qiro's pacing stays: `link_pace` decides when the link runs (250 ms grace,
  bursts), the frame waker draws a lone change at once with the link paused
  (#1199's rule: a visible window whose link does not run gets a step), and
  spare drawables go 3 s after the last draw. Upstream's `DisplayLinkFrames`
  is not used.
- `gpui-pre-macos/src/window.rs`: while the link runs, a key press draws at
  once when GPUI wants a frame that this refresh has not had (`TickState`:
  `Fresh` at each tick, `Woken` when GPUI asks, `Presented` after a draw),
  instead of waiting for the next tick. Upstream's `draw_after_input`, on
  Qiro's state.
- The 30 fps cap in Low Power Mode lives in GPUI's window
  (`low_power_frame_interval`), so it applies unchanged.

## Measured

M1 Pro, macOS 27.2, release-profile demo builds (`--features demo-capture`),
2026-12-01. Builds: current main (`CAMetalDisplayLink`), the view link alone,
and the view link with the draw after a key press.

Key to screen: real `NSEvent` key presses into the focused composer of
`ready-chats` (alternately a letter and Backspace), timed from the key to the
drawable's `presentedTime`. A demo window never becomes key, so GPUI's
unfocused-window frame cap was lifted for these runs to measure a focused
window. Medians of 3 × 60 presses:

| Typing | CAMetalDisplayLink | view link | view link + draw after key |
| --- | --- | --- | --- |
| 4 keys/s | 47.1 ms | 29.0 ms | 24.9 ms |
| 8 keys/s | 45.8 ms | 29.1 ms | 27.6 ms |
| 20 keys/s | 45.8 ms | 29.1 ms | 25.9 ms |

90th percentiles: 49–50 ms, 33 ms, 29 ms. Glass off in the classic and
floating layouts gave the same numbers.

CPU, energy and memory (`scripts/idle-cpu-bench.sh` scenarios, 30 one-second
`top` samples after 20 s, plus `footprint`, alternating builds, two runs):
idle 0.06–0.11% on both, focused and unfocused; typing 4.6–5.1% → 4.0–4.3%;
ten updates a second 4.5–5.6% → 5.1%; stickers, GIF and the large chat list
within noise. The sticker and large-list scenes used about 15 MB less memory
(112 → 97 MB, 98 → 83 MB).

## Verified

- On screen (window capture, not the in-process render) in glass off/on ×
  classic/floating: each draws correctly, survives hide and unhide, and shows
  keys typed after it.
- macOS 14.8 VM (tart): 24 launches of 20–30 s, plain, typing with an update
  stream, glass with floating, and without the draw after a key press. None
  crashed. The `presentedTime` of a VM window without graphics is 0, so
  latency there is not measured.
- `cargo test -p gpui-pre-apple` (renderer and display link tests),
  `scripts/test-frame-idle.sh`.

Not checked on real hardware: ProMotion (120 Hz) panels, HDR displays, live
resize and moving a window between displays. The link follows the view's
screen by itself, so the display-change restart only matters for the frame
waker.
