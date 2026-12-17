# Chat history and bubbles

The message list on the right: bubbles, media tiles, inline video and round
video notes, voice messages, service messages.

## Sub-features

- Text and media bubbles, albums.
- Inline video tile autoplay and round video notes.
- Voice playback bar.

## How to get to it (user POV)

Open any chat from the chat list and scroll the history.

## Driving it with --screenshot-demo

| Kind | State on screen |
| --- | --- |
| `ready-media` | a chat with photo and media bubbles |
| `ready-video-inline` | autoplaying video tile and round video |
| `ready-video` / `ready-video-note` | video bubble / round note with Play/Pause |
| `ready-voice` | voice record bar and playback |
| `ready-voice-playing` | active voice note: waveform scrubber and player bar (`QIRO_DEMO_SEEK_HOVER=0.7` shows the hover tint and time; also works on `ready-audio`) |

End state: bubble widths and tails match the reference metrics, media frames
are drawn (not empty), the time footer sits inside the bubble.

## Gotchas

- Scroll with `w:x,y,0,-200,s;w:x,y,0,-200,m;w:x,y,0,0,e`; a single wheel
  event without phases may not move the list.
- `rg QIRO_DEMO_HISTORY_ANIM src` for the history animation switches.
- Message effects: `ready-message-effects`. A click on the badge of
  "Happy birthday!" (`450,153;p:400`) plays its effect again;
  `QIRO_DEMO_EFFECTS=arrive` with `p:350` shows an unread message arriving
  and playing its effect once. The demo's effect animation is a placeholder circle.
- A chat in its own window: `QIRO_DEMO_EFFECTS=window` (on
  `ready-message-effects`) and `QIRO_DEMO_USERPICS=window` (on
  `ready-group-video-userpics`) open the chat in a new window; capture it
  with `QIRO_DEMO_CAPTURE_WINDOWS=1` (`<png>.window1.png`). Add
  `QIRO_DEMO_BACKGROUND=1 QIRO_ASSUME_ACTIVE=1`: otherwise the main window
  comes to the front over the chat window, which then gets no frames. The
  effect arrives 1.8 s after launch; `QIRO_DEMO_CLICK=p:350` puts the
  window capture mid-effect.
- Messages arriving, reacted to and deleted in the open chat:
  `QIRO_DEMO_UPDATE_STREAM=4 QIRO_DEMO_STREAM_OPEN=1` with a pause step
  (`QIRO_DEMO_CLICK=p:7000`); `QIRO_TRACE_TICKS=1` prints row builds,
  splices and patches per second. `ready-group-commands` shows sender runs.
- Where a chat opens: `ready-unread-landing` opens demo chat A read up to the
  middle of 160 messages, with the "Unread messages" bar at the top. Scroll
  up, then click chat A in the list to go back to the bar (or to the latest
  once the bar is in view). `QIRO_DEMO_SEND_PENDING=1` keeps a sent text
  pending as TDLib does, so a send while scrolled up returns to the latest.
