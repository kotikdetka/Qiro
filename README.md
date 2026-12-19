<div align="center">

<img src="assets/icons/qiro-1024-macos.png" width="128" alt="Qiro icon"/>

# Qiro

**A fast, good-looking Telegram client for Windows, macOS and Linux.**
Written in Rust and drawn on the GPU: no browser engine inside.

[![CI](https://github.com/kotikdetka/Qiro/actions/workflows/ci.yml/badge.svg)](https://github.com/kotikdetka/Qiro/actions/workflows/ci.yml)
![Rust](https://img.shields.io/badge/rust-1.100-orange?logo=rust)
![TDLib](https://img.shields.io/badge/TDLib-1.8.71-229ED9?logo=telegram)
![Platforms](https://img.shields.io/badge/platforms-Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-555)
![License](https://img.shields.io/badge/license-Qiro-red)

[Install](#install) · [Features](#features) · [Screenshots](#screenshots) · [Build](#build-from-source) · [FAQ](#questions)

<br/>

<img src="docs/screenshots/demo.gif" width="880" alt="A tour of Qiro's screens in the dark theme: chats, reactions, the music island, albums, profiles, pickers, privacy and appearance settings"/>

</div>

## Why Qiro

- **Native and light.** Qiro talks to Telegram through [TDLib](https://core.telegram.org/tdlib), Telegram's own client library, and draws its whole interface with [GPUI](https://www.gpui.rs), the GPU framework from the Zed editor. It opens fast and stays smooth.
- **Designed with care.** Rounded cards and pill buttons, centred dialogs, gentle animations, readable type, Apple-style emoji, and code blocks coloured like VS Code. One set of rules, [DESIGN.md](DESIGN.md), covers every screen.
- **Your real Telegram.** Sign in with your usual account: all your chats, groups, channels, bots, mini apps and calls are there.
- **Private by default.** Your data stays on your computer, encrypted. Qiro has no server of its own and collects no analytics.

> [!WARNING]
> Qiro is an independent project. It isn't affiliated with, endorsed by or sponsored by Telegram (Telegram FZ-LLC or Telegram Messenger Inc.). "Telegram" is a trademark of its owner; Qiro uses the name only to say which service it works with.
>
> Qiro is early software. Use it at your own risk: it comes with no warranty, as the [license](LICENSE) states, and the maintainers are not responsible for lost data, account restrictions or any other damage. Keep an official Telegram app installed.

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/qiro-chat-wallpaper.webp" alt="A chat over a wallpaper in the floating layout"/><p align="center"><sub>Chats over wallpapers</sub></p></td>
    <td width="50%"><img src="docs/screenshots/qiro-reactions.webp" alt="The reaction strip above a message's menu"/><p align="center"><sub>Reactions and message menu</sub></p></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/qiro-code.webp" alt="Code blocks in Rust, Python and diff coloured like VS Code"/><p align="center"><sub>Code coloured like VS Code</sub></p></td>
    <td><img src="docs/screenshots/qiro-voice.webp" alt="A playing voice message with its waveform, speed and transcription"/><p align="center"><sub>Voice messages with transcription</sub></p></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/qiro-profile.webp" alt="A group profile opened as a rounded card over the chat"/><p align="center"><sub>Profiles as cards</sub></p></td>
    <td><img src="docs/screenshots/qiro-add-members.webp" alt="The Add Members picker with avatars and last-seen lines"/><p align="center"><sub>Pickers with avatars</sub></p></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/qiro-privacy.webp" alt="Privacy and Security settings as filled cards"/><p align="center"><sub>Privacy and security</sub></p></td>
    <td><img src="docs/screenshots/qiro-appearance.webp" alt="Appearance settings: themes, night mode, name colour and wallpapers"/><p align="center"><sub>Themes and appearance</sub></p></td>
  </tr>
</table>

<p align="center"><sub>Captured from Qiro's offline screenshot demos: the real app's screens with made-up chats, no Telegram account.</sub></p>

## Features

| | |
| --- | --- |
| 💬 **Messages** | Bold, italic, code, spoilers, quotes and links. Replies, forwarding, scheduled and silent messages, cloud drafts, reactions, polls and search in a chat. |
| 🖼️ **Media** | Photos, videos, albums, GIFs and stickers. A fullscreen viewer, link previews, downloads, and HDR photos on HDR screens. |
| 🎧 **Voice and music** | Voice and video messages with transcription, playback speed, and a music island at the top of the chat. |
| 📞 **Calls** | One-to-one audio and video calls with screen sharing, and group voice chats. |
| 👥 **Groups and channels** | Admin tools, invite links, join requests, forum topics, comments and statistics. |
| 🤖 **Bots and mini apps** | Keyboards, inline results, games, and mini apps in their own window that opens right away. |
| 🔒 **Privacy** | Secret chats, a passcode lock, active sessions and two-step verification. Several accounts at once. |
| 🎨 **Your look** | Light and dark themes, automatic night mode, accent colours, wallpapers, text size, and bubble or plain layouts. |

[STATUS.md](STATUS.md) lists every feature one by one.

## Install

Releases are published on the [Releases page](https://github.com/kotikdetka/Qiro/releases). Once a release is out, one command installs or updates it.

**Windows** (10 or later, x64), in PowerShell:

```powershell
irm https://raw.githubusercontent.com/kotikdetka/Qiro/main/scripts/windows-install.ps1 | iex
```

**macOS** (14 or later, Apple Silicon), in Terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/kotikdetka/Qiro/main/scripts/macos-install.sh | bash
```

**Linux** (x86_64 or arm64, glibc), in a terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/kotikdetka/Qiro/main/scripts/linux-web-install.sh | bash
```

Each script downloads the latest release and checks it against the release's SHA-256 checksums: if the file doesn't match, nothing is installed. None of them needs administrator rights.

## Privacy

Qiro runs on your computer and keeps its data there. The local database is encrypted with a key held in Windows DPAPI, the macOS keychain, or a private file on Linux. Besides Telegram, Qiro only contacts GitHub to check for updates, and you can turn that off in Settings.

## Build from source

[docs/build.md](docs/build.md) covers each platform. The short version:

```bash
cargo test --no-default-features
cargo run --features ui          # the app; a demo chat without credentials
```

To sign in from your own build, get an API ID and hash at [my.telegram.org](https://my.telegram.org), set `TELEGRAM_API_ID` and `TELEGRAM_API_HASH` in the environment or in a gitignored `qiro.local.env`, and point `QIRO_TDJSON_PATH` at TDLib ([docs/credentials.md](docs/credentials.md)). Telegram's [API terms](https://core.telegram.org/api/terms) require every app to use its own API ID.

On Linux the UI also needs the GTK 3 and ALSA development packages (`libgtk-3-dev`, `libasound2-dev`). The toolchain is pinned in `rust-toolchain.toml`.

## Questions

**Is Qiro an official Telegram app?**
No. It's an independent client that uses the public Telegram API under Telegram's [API Terms of Service](https://core.telegram.org/api/terms).

**Can my account get banned?**
Qiro follows Telegram's rules for third-party apps as closely as it can, but Telegram decides what it allows. Keep an official app installed.

**Is it free?**
Qiro is free to use. Its code is not free to reuse: see [LICENSE](LICENSE).

## License

Qiro is free software under the GNU GPL, version 3 or later: see [LICENSE](LICENSE). The earlier code it builds on stays under the MIT License, credited in [THIRD_PARTY.md](THIRD_PARTY.md), which also lists the bundled components and their licenses: TDLib (BSL-1.0), OpenSSL (Apache-2.0), FFmpeg (LGPL-2.1+), tgcalls (LGPL-3.0), ThorVG (MIT) and more. License texts are in [licenses/](licenses), and the Rust crates' licenses are in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

## Contributing

Before you open a pull request, run the checks from the CI job:

```bash
cargo fmt --all -- --check
cargo clippy --no-default-features --all-targets -- -D warnings
cargo test --no-default-features
```

The state, safety and layout rules every change follows are in [AGENTS.md](AGENTS.md). Never commit API credentials.
