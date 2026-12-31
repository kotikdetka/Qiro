# Security pass, December 2026

- **Received files carry the system's internet mark** (`src/internet_mark.rs`:
  `Zone.Identifier` on Windows, `com.apple.quarantine` on macOS), as in
  Telegram Desktop. Every copy the user saves is marked, and so is a file in
  Qiro's own data folder when it is opened or shown in its folder. On Windows
  the file's time is put back afterwards: TDLib downloads a cached file again
  when its time changed.
- **Release builds do not read `.env` files**: the embedded Telegram
  credentials come right after the process environment.
- **Settings files are owner-only on Unix** (`write_bytes_atomic`).
- **Kept messages are encrypted** (`src/history_vault.rs`): the copies of
  deleted and edited ones and the latest ones seen. Both files hold every
  account's chats, so one random key seals them, and it is stored wrapped by
  each account's database key. They are therefore as safe as the chats
  themselves, local passcode included, and any one account opens them. Until
  the first account connects nothing is read or written. The readable files of
  earlier versions are sealed then, and the old one is deleted; what the disk
  itself still holds of it is not wiped. When the last account logs out, the
  key goes too.
- **A mini app without a random IPC token does not open.**
- **Workflow actions are pinned to commits**, with the tag in a comment, which
  `scripts/deps-watch.py` reads. `ci.yml` only gets read access.
- The site asks browsers for HTTPS only (HSTS, `scripts/site-server/nginx.conf`;
  the server's own copy is installed by hand).
