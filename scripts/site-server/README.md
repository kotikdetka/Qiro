# qirogram.com

The web server pulls the site; nothing pushes to it, so GitHub holds no
server key. Every 30 minutes `qirogram-site.timer` runs `update.sh`: it takes
`site/` from `main`, writes the newest verified release's version and
checksums with `scripts/site-release-data.py`, and swaps the new copy in.

Installed as root (these files are copied by hand after a change here):

- `update.sh` and `gh` in `/opt/qirogram-site/`
- `qirogram-site.service` and `.timer` in `/etc/systemd/system/`, run as the
  system user `qirogram-site`
- `nginx.conf` as `/etc/nginx/sites-available/qirogram.com`; certbot adds HTTPS

Downloads by link (`/api/v1/downloads`, asked by `src/link_media.rs`), also
installed as root by hand; needs `python3-venv`, `ffmpeg` and `node`:

- `media/qiro_media.py` in `/opt/qiro-media/`
- `media/qiro-media.service` in `/etc/systemd/system/`, run as the system user
  `qiro-media`; it installs yt-dlp itself and updates it at its weekly restart
- check: `python -B media/test_qiro_media.py`; log: `journalctl -u qiro-media`

Qiro badges: the bot that sells them (Telegram Stars, @CryptoBot) and the
list the app reads (`/api/v1/badges`, `src/qiro_badge.rs`), also installed as
root by hand:

- `badges/qiro_badges.py`, `badges/shapes.png` and `badges/start.png` in `/opt/qiro-badges/`
- `badges/qiro-badges.service` in `/etc/systemd/system/`, run as the system
  user `qiro-badges`
- `/etc/qiro-badges.env`, root's, mode 0600: `BOT_TOKEN=` from @BotFather and
  `CRYPTO_TOKEN=` from @CryptoBot, Crypto Pay (empty: only Stars are taken);
  `badges/set-tokens.sh`, also in `/opt/qiro-badges/`, asks for both and
  starts the bot
- the owner (`OWNER` in the script) presses /start once, then gets every
  payment and every caption to approve; `/give id level`, `/remove id`,
  `/refund payment`. The data is `/var/lib/qiro-badges/badges.db`
- check: `python -B badges/test_qiro_badges.py` (needs aiogram); log:
  `journalctl -u qiro-badges`

Relay for networks that block Telegram (`/ws/kws<dc>`, used last by
`src/ws_bridge`): only `nginx.conf`, nothing else to install. It hands
WebSockets on to Telegram's web servers, cannot read them and logs nothing;
all of a user's media goes through the server, so watch its traffic. Check:
`cargo test --lib through_the_relay -- --ignored`.

Publish now: `systemctl start qirogram-site`. Log: `journalctl -u qirogram-site`.

The Flatpak repo (`/flatpak/`) is not served here: it needs `FLATPAK_GPG_KEY`,
which lives in the GitHub `publish` environment.
