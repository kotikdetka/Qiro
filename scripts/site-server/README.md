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

Publish now: `systemctl start qirogram-site`. Log: `journalctl -u qirogram-site`.

The Flatpak repo (`/flatpak/`) is not served here: it needs `FLATPAK_GPG_KEY`,
which lives in the GitHub `publish` environment.
