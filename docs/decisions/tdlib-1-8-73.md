# TDLib 1.8.73 and Telegram Desktop 7.6

Pin moved from `d18edaa2992e9caf2968d44b5fb8bec52ebd1e66` (1.8.71) to
`ee3379b451a1abcbaec374481991b5edcb3e412f` (1.8.73). Telegram Desktop `dev`
(7.6.1 beta) was read for behavior.

## What changed in the pin

- `src/pins.rs`, `schema/td_api.tl`, `schema/README.md`, `docs/build.md`,
  `THIRD_PARTY.md`, `ROADMAP.md`.
- `native/patches/tdlib-qiro-takeout-contacts.patch`: regenerated, same hunks.

Schema diff (constructors, by name): **76 added, 0 removed, 10 changed**.

## Changed

| Constructor | Qiro |
|---|---|
| `searchGiftsForResale` | `gift_ids` (a vector, was one id), `query`, `reverse_order`. Sent as one id, an empty query and false, so the answers are as before. |
| `chat`, `supergroup`, `gift`, `botInfo`, `starTransactionTypeBotPaidMediaSale` | New fields only; ignored. |
| `sendMessageViewMetrics`, `speechRecognitionModels`, `updateNewShippingQuery`, `encryptedPassportElement` | Qiro does not use them. |

## Adopted from Telegram Desktop 7.6

- **Undo** after deleting messages, clearing a history, archiving, unpinning
  and restricting a member (`ui/undo.rs`, `connect/undo.rs`). A deletion is
  held for 5 seconds and only then sent, because Telegram cannot bring a
  deleted message back; the others are sent at once and reversed.
- **Date range when exporting all data**: it limits the chats only.
- **Microphone and camera keys in a call** (Ctrl+Shift+I, Ctrl+Shift+O), for
  calls and voice chats, and they can be changed in Settings.

## Not adopted

- News (`*newsfeed*`, 41 constructors): a feature of its own.
- Bot profile widgets, TON staking (TON rule), community administrators and
  bans, SIM binding, the "marked as spam" mark and hiding chats from the lists.
- From 7.6: shapes of video messages, an own AI key for agent bots, proxies
  and themes from the command line.

## Not verified

- Live Telegram on the new library: no account is used for checks.
- The macOS and Linux TDLib builds (CI builds them from the same pin).
