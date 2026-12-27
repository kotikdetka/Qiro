# zbus 6.5.0 → 6.9.0

RUSTSEC-2026-0724 (2026-12-26): a D-Bus message with an unknown header field
makes `zbus` stop reading, which cuts the program off from the bus. It is a
local denial of service on Linux; nothing leaks. Fixed in 6.9.0.

- **zbus 6** (`ashpd` 0.14, `notify-rust`) moves to 6.9.0. The release was
  under two days old, so it was taken on purpose, past the 3-day cooldown.
  `zocket`, a new dependency by the same author, stays on 0.2.1, because 0.2.2
  is also younger than the cooldown.
- **zbus 5** (Qiro itself, `ksni`, `accesskit_unix`, GPUI) has no fixed release,
  so it is still affected. `deny.toml` lists the advisory with that reason.
  Drop the entry when these crates move to zbus 6.

`licenses/about.toml` also accepts GPL-3.0-or-later for `tinyasr` alone: it is
ported from mokaGram under Qiro's own license, and the same CI job failed on it.

Verified: `cargo deny` (licenses, advisories), `scripts/third-party-licenses.sh
--check` on an LF checkout (a CRLF one groups the texts differently), and
`cargo check --target x86_64-unknown-linux-gnu -p ashpd@0.14.3 -p notify-rust`.
The rest of the Linux build is left to CI.
