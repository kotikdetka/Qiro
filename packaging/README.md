# Packaging

Where Qiro is distributed besides GitHub Releases, and how each channel is
set up. Why it is built this way: `docs/decisions/distribution-channels.md`.

| Folder | What it is |
|---|---|
| `homebrew-tap/` | The contents of the `kotikdetka/homebrew-tap` repository (cask `qiro-app`) |
| `chocolatey/` | `make-package.py`, which writes the Chocolatey package for a release |
| `windows/` | `qiro.iss`, the Inno Setup script for `qiro-windows-x86_64-setup.exe` |
| `aur/` | `make-pkgbuild.py`, which writes the Arch User Repository package `qiro-bin` for a release |
| `flatpak/` | The Flatpak manifest; CI builds it for every release and the site serves it as Qiro's own Flatpak repo |

## One-time setup

These publish to places outside this repository, so they are done once by
hand. After that every channel follows new releases by itself.

1. **Homebrew tap.** Create the public repository and push the folder:

       cp -R packaging/homebrew-tap /tmp/homebrew-tap && cd /tmp/homebrew-tap
       git init -b main && git add -A && git commit -m "Add the Qiro cask"
       gh repo create kotikdetka/homebrew-tap --public --source . --push

   Then `brew install --cask kotikdetka/tap/qiro-app` works. The `bump`
   workflow runs every three hours; run it by hand after a release to skip
   the wait.

2. **Flatpak.** Qiro has its own Flatpak repo on the site. Add the signing key, kept outside the repo, as the
   `FLATPAK_GPG_KEY` secret: `gh secret set FLATPAK_GPG_KEY -R kotikdetka/Qiro
   < ~/.config/qiro-release/flatpak-signing.asc`. See `flatpak/README.md`.

3. **Chocolatey.** Sign up at community.chocolatey.org, copy the API key
   from the account page and add it as the `CHOCO_API_KEY` secret of this
   repository. `chocolatey.yml` then pushes every stable release; run it by
   hand with `push` checked for the current one. Chocolatey's moderators
   review each version before it is listed.

4. **AUR.** Sign up at aur.archlinux.org and add the public key
   `~/.config/qiro-release/aur_ed25519.pub` under My Account > SSH Public
   Key. Add the private key as the `AUR_SSH_KEY` secret: `gh secret set
   AUR_SSH_KEY -R kotikdetka/Qiro < ~/.config/qiro-release/aur_ed25519`.
   Then run `aur.yml` by hand with `push` checked: the first push creates
   `qiro-bin`, and every stable release after that updates it.

Windows package managers: Chocolatey only, by the owner's decision of
3 November 2026. Qiro is not offered on winget or Scoop.
