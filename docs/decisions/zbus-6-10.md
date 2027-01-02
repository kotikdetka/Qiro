# zbus 5.19.0 → 5.19.2 and 6.9.0 → 6.10.0

RUSTSEC-2026-0740 (`zbus`) and RUSTSEC-2026-0741 (`zvariant`), both 2026-12-29:
one D-Bus message can use up gigabytes of memory, cut the program off from the
bus or cause a panic. Local, Linux only; nothing leaks.

- **zbus 5** (Qiro itself, `ksni`, `accesskit_unix`, GPUI) moves to 5.19.2 and
  `zvariant` to 5.15.2. This also fixes RUSTSEC-2026-0724, so its entry in
  `deny.toml` is gone.
- **zbus 6** (`ashpd` 0.14, `notify-rust`) moves to 6.10.0.
- The fixes were under two days old, so they were taken on purpose, past the
  3-day cooldown. Only the oldest versions that work were taken: `zbus_macros`
  stays on 6.10.0, `zbus_utils` on 6.2.1, `zruntime` on 0.3.0 (over three days
  old) and `zocket` on 0.2.1.

Verified 2026-12-31: `cargo check` passes on Windows and for Linux (types only,
with a stub C compiler; nothing was linked or run on Linux).

## 2027-01-02: zbus 5.19.3

RUSTSEC-2026-0752: a deadlock can stop a D-Bus service from answering calls
(Linux only). `zbus` 5 moves from 5.19.2 to 5.19.3, the oldest fixed version,
taken on purpose 32 hours after it came out. `zbus` 6 (`ashpd`, `notify-rust`)
moves from 6.10.0 to 6.12.0, its oldest fixed version, 35 hours old, with the
`zbus_macros`, `zbus_utils`, `zocket` and `zruntime` it asks for. Nothing else in
the lock moves.
