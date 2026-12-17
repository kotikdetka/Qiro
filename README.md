# Qiro: a fast Telegram client for macOS, Windows and Linux

[![CI](https://github.com/kotikdetka/Qiro/actions/workflows/ci.yml/badge.svg)](https://github.com/kotikdetka/Qiro/actions/workflows/ci.yml)
![Rust 1.100](https://img.shields.io/badge/rust-1.100-orange)
![TDLib 1.8.69](https://img.shields.io/badge/TDLib-1.8.69-blue)
![License: proprietary](https://img.shields.io/badge/license-proprietary-red)

Qiro is a free, open-source Telegram desktop client written from scratch in Rust. You sign in with your normal Telegram account and get your real chats, groups, channels and calls. It talks to Telegram through [TDLib](https://core.telegram.org/tdlib), Telegram's own client library, and draws its whole interface on the GPU with [GPUI](https://www.gpui.rs), the UI framework from the Zed editor. There's no browser engine or web view inside.

On the same Mac, Qiro used about a third of Telegram Desktop's memory and put its window on screen about four times faster on a warm launch ([numbers below](#how-it-compares-with-telegram-desktop)).

**Website and install:** [kotikdetka.github.io/Qiro](https://kotikdetka.github.io/Qiro/)

If you like Qiro, starring the repository helps more people find it. At 50 stars it can be listed in awesome-rust, and at 75 in Homebrew's main cask list, so `brew install` works without the tap.

> [!WARNING]
> Qiro is an independent project. It isn't affiliated with, endorsed by, or sponsored by Telegram (Telegram FZ-LLC or Telegram Messenger Inc.). "Telegram" is a trademark of its owner, and Qiro uses the name only to say which service it works with.
>
> Qiro is early, experimental software. It is made and tested day to day on a Mac; the Windows and Linux builds pass automated tests but have had little use on real computers so far. Use it at your own risk. It comes with no warranty, as the [license](LICENSE) states, and the maintainers are not responsible for lost data, account restrictions or bans, missed messages, or any other damage. Keep an official Telegram app installed.

<p align="center"><img src="docs/screenshots/demo.gif" width="880" alt="A tour of Qiro's screens in the dark theme: chats, reactions, the music island, albums, profiles, pickers, privacy and appearance settings"/></p>

<table>
  <tr>
    <td><img src="docs/screenshots/qiro-chat-wallpaper.webp" alt="Qiro showing a chat over a wallpaper in the floating layout"/></td>
    <td><img src="docs/screenshots/qiro-reactions.webp" alt="Qiro's reaction strip above a message's context menu"/></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/qiro-profile.webp" alt="A group profile opened as a rounded card over the chat"/></td>
    <td><img src="docs/screenshots/qiro-add-members.webp" alt="The Add Members picker with avatars, last-seen lines and a pill search field"/></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/qiro-privacy.webp" alt="Privacy and Security settings as filled cards"/></td>
    <td><img src="docs/screenshots/qiro-appearance.webp" alt="Appearance settings: themes, auto-night mode, name colour and chat wallpapers"/></td>
  </tr>
</table>

Captured from Qiro's offline screenshot demos: the real app's screens with made-up chats, no Telegram account.

## Install

On a Mac (macOS 14 or later, Apple Silicon), paste this into Terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/kotikdetka/Qiro/main/scripts/macos-install.sh | bash
```

On Windows (10 or later, x64), paste this into PowerShell:

```powershell
irm https://raw.githubusercontent.com/kotikdetka/Qiro/main/scripts/windows-install.ps1 | iex
```

On Linux (x86_64 or arm64, glibc), paste this into a terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/kotikdetka/Qiro/main/scripts/linux-web-install.sh | bash
```

Each script downloads the latest release from [GitHub Releases](https://github.com/kotikdetka/Qiro/releases) and checks it against the release's SHA-256 checksums. If the file doesn't match, the script stops and installs nothing. None of them needs administrator rights. Run the same command again to update.

Qiro for Mac is signed with a Developer ID and notarized by Apple, so it opens without a warning however you download it. A Mac copy installed before 3 November 2026 can't update to the notarized version by itself: install it once with the command above, and updates work as usual after that. The Windows build isn't signed with a paid certificate yet, so a zip downloaded in a browser asks once on first launch: click More info, then Run anyway. Files the script downloads aren't marked for that check, so they open without a warning. The [website](https://kotikdetka.github.io/Qiro/#install) walks through it step by step.

Prefer a package manager? On a Mac, `brew install --cask kotikdetka/tap/qiro-app`. On Linux, `flatpak install --user https://kotikdetka.github.io/Qiro/flatpak/qiro.flatpakref` installs from Qiro's own Flatpak repository.

## Features

- **Messages:** bold, italic, code, spoilers, quotes and links. Replies and quote-replies, forwarding, scheduled and silent messages, cloud drafts, search inside a chat, reactions and polls.
- **Media:** photos, videos, albums, GIFs and stickers. Voice and video messages recorded in the app, with transcription. A fullscreen media viewer, an audio player bar, link previews and a downloads list.
- **HDR photos:** a photo sent as a file is shown in high dynamic range, with an HDR tag in the chat and the viewer. On a Mac with an XDR or HDR screen this covers iPhone HEIC with a gain map, and AVIF or HEIC in PQ or HLG. On Windows with HDR turned on, it covers Ultra HDR and gain-map JPEG from Android phones, and HDR JPEG XL.
- **Calls:** one-to-one audio and video calls with screen sharing, and group voice chats.
- **Groups and channels:** admin tools, invite links, join requests, forum topics, comments, and statistics with growth charts. Bots with keyboards, inline results and games.
- **Privacy and accounts:** secret chats, a local passcode lock, active-session management and two-step verification. Sign in with a phone code, a QR code or a password, and switch between several accounts.
- **Your setup:** light and dark themes with automatic night mode, accent colors, chat wallpapers, text size, and bubble or plain message layouts. `tg://` and `t.me` links, a tray menu and unread badges.

[STATUS.md](STATUS.md) lists every feature one by one, and the [progress dashboard](https://kotikdetka.github.io/Qiro-dashboard) charts it over time.

## How it compares with Telegram Desktop

Both apps ran on the same Mac, signed in to the same Telegram account, each with its own local cache.

| Measurement | Qiro compared with Telegram Desktop |
| --- | --- |
| Memory a minute after launch | About a third as much |
| Memory after opening five chats | About 40% as much |
| Window on screen, warm launch | About 4× faster |
| Window on screen, cold launch | About 2× faster |

The machine was an Apple M1 Pro with 16 GB running macOS 27.0.1.

- **Memory:** physical footprint from macOS `footprint`, which includes GPU memory. Each comparison uses the median of three runs per app. Measured on 8 October 2026 against Telegram Desktop 7.2.9.
- **Launch:** the time until the window is on screen. A cold launch empties the file cache first. Measured on 18 October 2026 against Telegram Desktop 7.3.1.

Windows and Linux haven't been measured yet.

## Privacy

Qiro runs on your computer and keeps its data there. The local database is encrypted with a key held in the macOS keychain, Windows DPAPI, or a private file on Linux. Qiro has no server of its own and no analytics. Besides Telegram, it only contacts GitHub to check for updates, and you can turn that off in Settings.

## Build from source

[docs/build.md](docs/build.md) covers each platform and the packaging scripts. The short version:

```bash
cargo test --no-default-features
cargo run --features ui          # live connect with your Telegram credentials + tdjson
cargo run --no-default-features -- --connect-smoke   # headless WaitPhoneNumber gate
```

Without credentials, `cargo run --features ui` opens a synthetic demo chat. To sign in to a real account from your own build, get an API ID and hash from [my.telegram.org](https://my.telegram.org) and build TDLib with `scripts/build-tdlib.sh`. Then set `TELEGRAM_API_ID` and `TELEGRAM_API_HASH` in the environment or in a gitignored `qiro.local.env` file, and point `QIRO_TDJSON_PATH` at the library. [docs/credentials.md](docs/credentials.md) has the details. Don't reuse another app's API ID: Telegram's [API terms](https://core.telegram.org/api/terms) require every app to have its own. Release packages already include Qiro's own.

On Linux, building the UI also needs the GTK 3 and ALSA development packages (`libgtk-3-dev` and `libasound2-dev` on Debian and Ubuntu).

Toolchain: Rust 1.100.1, pinned in `rust-toolchain.toml` (also the minimum supported version). UI: gpui-kit 0.12.0. TDLib: 1.8.71 (master `d18edaa2`).

## Questions

**Is Qiro an official Telegram app?** No. It's an independent open-source client that uses the public Telegram API under Telegram's [API Terms of Service](https://core.telegram.org/api/terms).

**Can my account get banned for using it?** Qiro follows Telegram's rules for third-party apps as closely as it can, but Telegram decides what it allows and nobody can promise anything. Keep an official app installed.

**Is it free?** Qiro is free to use. Its code is not free to reuse: see [LICENSE](LICENSE).

**Which systems does it run on?** macOS 14 or later on Apple Silicon, Windows 10 or later on x64, and Linux on x86_64 or arm64 with glibc, a Vulkan driver and GTK 3.

## License

Qiro's license is in [LICENSE](LICENSE); the earlier code it is built on stays under the MIT License (see [THIRD_PARTY.md](THIRD_PARTY.md)). The packages also contain third-party components under their own licenses, among them TDLib (BSL-1.0), OpenSSL (Apache-2.0), FFmpeg (LGPL-2.1 or later, Linux and Windows only), Telegram's tgcalls call engine (LGPL-3.0) and the ThorVG sticker renderer (MIT). [THIRD_PARTY.md](THIRD_PARTY.md) lists every component. The license texts are in [licenses/](licenses), and the licenses of the Rust crates are in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md). In the app, Settings → Appearance → About Qiro → Open-source licenses opens the same list.

## Contributing

Pull requests are welcome. Before you open one, run the checks from the Linux CI job:

```bash
cargo fmt --all -- --check
cargo clippy --no-default-features --all-targets -- -D warnings
cargo test --no-default-features
```

Feature PRs don't edit `STATUS.md` or `DECISIONS.md`. List the checklist items you finished in `parity-fragments/<slice-id>.txt` and write your notes in `docs/decisions/<slice-id>.md`; the merge pipeline updates [STATUS.md](STATUS.md) after the merge. Older decisions, pins and blockers are archived in [DECISIONS.md](DECISIONS.md). Never commit API credentials.
