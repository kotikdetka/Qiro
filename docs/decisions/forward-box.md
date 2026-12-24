# Forward box

## What Telegram Desktop does

`ShowForwardMessagesBox` (window/window_peer_menu.cpp) opens a `PeerListBox`
over the window: a search field, the folder strip, Saved Messages first and
then the chat list, one row per chat with its userpic, name and status line
(presence, "bot", member count). Choosing a chat puts a round check on its
userpic. Once a chat is chosen, a comment field slides in under the list and
the box gets Send and Cancel. A right click on Send opens the send menu:
show or hide sender names and captions, send without sound, schedule.

## What Qiro does now

- The forward box is a kit dialog (`DialogKind::ForwardBox`,
  `src/ui/forward_box.rs`); its stage is `ForwardStage::Picking`. "Share
  link" and "Reply in Another Chat" use the same frame, rows and pills.
- Rows are `peerListBoxItem`: 56 px, a 42 px userpic, name and status in 13.
  A chosen chat gets a check on the userpic's corner. The folder strip sits
  under the search field; typing searches every chat.
- A click with nothing ticked takes the chat at once
  (`pick_share_destination`): Saved Messages by sending, any other chat by
  opening it with the forward bar. A right click ticks; once something is
  ticked a click ticks too, and the comment and Send slide in. Enter in the
  search does what a click on the first row does, Ctrl+Enter sends.
- A right click on Send opens the send variants: sender names, captions,
  without sound, schedule (a step inside the box).
- After sending nothing is said: the green bar over the field is gone. A
  failed forward still reports itself.
- The forward bar (`forward_bar`) is a pill 40 tall and as wide as its lines.
  A click on it opens "Forward Message" (`DialogKind::ForwardOptions`,
  `src/ui/forward_options.rs`) in the middle of the window.
- That box draws the real bubbles as they will arrive
  (`conversation/forward_bubbles.rs`): copies of the messages, sent by the
  user, now. They carry negative ids, so nothing the history keeps by message
  id is shared with them, and no chat, so they are asked for nothing. The
  pointer only scrolls over them. Cancel puts the options back, Save and
  Enter keep them.

## Names in lists

`bidi_line::name_line` draws a right-to-left name from the left edge of its
box, next to the userpic, instead of resting it against the far end. Chat
header, search results, members, contacts, accounts, admins, folders,
statistics, story viewers, mention suggestions and the other name rows use
it; message previews keep `one_line_plain`, which rests right-to-left text at
the end as tdesktop does. Demo: `ready-rtl-names`.

"Reply in Another Chat" is the same kind of box (`reply_elsewhere_box.rs`):
the author first, then the chat list, one click takes the reply there. Agents
in the granted scope can still use it (`GRANTED_DIALOGS`); its rows are
tagged by chat, so only granted chats show.

## Differences from tdesktop

- The reply's part of `EditDraftOptions` is its own box
  (`src/ui/reply_options_ui.rs`, `codex-reply-elsewhere.md`).
- Links of forwarded messages have no preview tab in the box.
- A story is shared from the viewer's own dark panel, a chat per click.

## Verified

- `--screenshot-demo ready-forward-box`, with `QIRO_DEMO_FORWARD_BOX` unset,
  `empty`, `bar` and `options`, light and dark.
- Unit tests: what a click and Enter do (`forward_tests.rs`), the bubbles'
  origin (`forward_bubbles.rs`), Saved Messages first, row status lines.
- Not verified against a live account.
