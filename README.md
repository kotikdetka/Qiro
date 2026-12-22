<div align="center">

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/hero-dark.svg"><img src="docs/readme/hero-light.svg" width="100%" alt="Qiro, a fast, good-looking Telegram client for Windows, macOS and Linux"></picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/bar-l-dark.svg"><img src="docs/readme/bar-l-light.svg" width="17.533%" alt=""></picture><a href="https://github.com/kotikdetka/Qiro/releases/latest"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/bar-1-dark.svg"><img src="docs/readme/bar-1-light.svg" width="16.856%" alt="Releases"></picture></a><a href="https://github.com/mokagram/mokagram"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/bar-2-dark.svg"><img src="docs/readme/bar-2-light.svg" width="18.540%" alt="mokaGram"></picture></a><a href="LICENSE"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/bar-3-dark.svg"><img src="docs/readme/bar-3-light.svg" width="16.263%" alt="GPL-3.0"></picture></a><a href="docs/build.md"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/bar-4-dark.svg"><img src="docs/readme/bar-4-light.svg" width="13.273%" alt="Build"></picture></a><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/bar-r-dark.svg"><img src="docs/readme/bar-r-light.svg" width="17.533%" alt=""></picture>

<a href="https://github.com/kotikdetka/Qiro/releases/latest"><picture><source media="(prefers-color-scheme: dark)" srcset="https://img.shields.io/github/v/release/kotikdetka/Qiro?style=for-the-badge&label=version&labelColor=282828&color=484848"><img src="https://img.shields.io/github/v/release/kotikdetka/Qiro?style=for-the-badge&label=version&labelColor=ebebed&color=3a3a3c" alt="Version"></picture></a>&nbsp;<a href="https://github.com/kotikdetka/Qiro/releases"><picture><source media="(prefers-color-scheme: dark)" srcset="https://img.shields.io/github/downloads/kotikdetka/Qiro/total?style=for-the-badge&labelColor=282828&color=484848"><img src="https://img.shields.io/github/downloads/kotikdetka/Qiro/total?style=for-the-badge&labelColor=ebebed&color=3a3a3c" alt="Downloads"></picture></a>&nbsp;<a href="https://github.com/kotikdetka/Qiro/stargazers"><picture><source media="(prefers-color-scheme: dark)" srcset="https://img.shields.io/github/stars/kotikdetka/Qiro?style=for-the-badge&labelColor=282828&color=484848"><img src="https://img.shields.io/github/stars/kotikdetka/Qiro?style=for-the-badge&labelColor=ebebed&color=3a3a3c" alt="Stars"></picture></a>&nbsp;<a href="https://github.com/kotikdetka/Qiro/actions/workflows/ci.yml"><picture><source media="(prefers-color-scheme: dark)" srcset="https://img.shields.io/github/actions/workflow/status/kotikdetka/Qiro/ci.yml?style=for-the-badge&label=CI&labelColor=282828&color=484848"><img src="https://img.shields.io/github/actions/workflow/status/kotikdetka/Qiro/ci.yml?style=for-the-badge&label=CI&labelColor=ebebed&color=3a3a3c" alt="CI"></picture></a>

Основано на mokaGram, автор @ecronx (https://t.me/ecronx). https://github.com/mokagram/mokagram

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/about-dark.svg"><img src="docs/readme/about-light.svg" width="100%" alt="Why Qiro: native and light, designed with care, your real Telegram, private by default"></picture>

</div>

<details>
<summary><b>More about Qiro</b></summary>

- **Native and light.** Qiro talks to Telegram through [TDLib](https://core.telegram.org/tdlib), Telegram's own client library, and draws its whole interface with [GPUI](https://www.gpui.rs), the GPU framework from the Zed editor. It opens fast and stays smooth.
- **Designed with care.** Rounded cards and pill buttons, centred dialogs, gentle animations, readable type, Apple-style emoji, and code blocks coloured like VS Code. One set of rules, [DESIGN.md](DESIGN.md), covers every screen.
- **Your real Telegram.** Sign in with your usual account: all your chats, groups, channels, bots, mini apps and calls are there.
- **Private by default.** Your data stays on your computer, encrypted. Qiro has no server of its own and collects no analytics.

</details>

> [!WARNING]
> Qiro is an independent project. It isn't affiliated with, endorsed by or sponsored by Telegram (Telegram FZ-LLC or Telegram Messenger Inc.). "Telegram" is a trademark of its owner; Qiro uses the name only to say which service it works with.
>
> Qiro is early software. Use it at your own risk: it comes with no warranty, as the [license](LICENSE) states, and the maintainers are not responsible for lost data, account restrictions or any other damage. Keep an official Telegram app installed.

<div align="center" id="screenshots">

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/hdr-screens-dark.svg"><img src="docs/readme/hdr-screens-light.svg" width="100%" alt="Screenshots"></picture>

<img src="docs/screenshots/demo.gif" width="100%" alt="A tour of Qiro's screens in the dark theme: chats, reactions, the music island, albums, profiles, pickers, privacy and appearance settings"/>

<a href="docs/screenshots/qiro-chat-wallpaper.webp"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/shot-1-dark.svg"><img src="docs/readme/shot-1-light.svg" width="49%" alt="A chat over a wallpaper in the floating layout"></picture></a>&nbsp;<a href="docs/screenshots/qiro-reactions.webp"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/shot-2-dark.svg"><img src="docs/readme/shot-2-light.svg" width="49%" alt="The reaction strip above a message's menu"></picture></a>

<a href="docs/screenshots/qiro-code.webp"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/shot-3-dark.svg"><img src="docs/readme/shot-3-light.svg" width="49%" alt="Code blocks in Rust, Python and diff coloured like VS Code"></picture></a>&nbsp;<a href="docs/screenshots/qiro-voice.webp"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/shot-4-dark.svg"><img src="docs/readme/shot-4-light.svg" width="49%" alt="A playing voice message with its waveform, speed and transcription"></picture></a>

<a href="docs/screenshots/qiro-profile.webp"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/shot-5-dark.svg"><img src="docs/readme/shot-5-light.svg" width="49%" alt="A group profile opened as a rounded card over the chat"></picture></a>&nbsp;<a href="docs/screenshots/qiro-add-members.webp"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/shot-6-dark.svg"><img src="docs/readme/shot-6-light.svg" width="49%" alt="The Add Members picker with avatars and last-seen lines"></picture></a>

<a href="docs/screenshots/qiro-privacy.webp"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/shot-7-dark.svg"><img src="docs/readme/shot-7-light.svg" width="49%" alt="Privacy and Security settings as filled cards"></picture></a>&nbsp;<a href="docs/screenshots/qiro-appearance.webp"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/shot-8-dark.svg"><img src="docs/readme/shot-8-light.svg" width="49%" alt="Appearance settings: themes, night mode, name colour and wallpapers"></picture></a>

<sub>Captured from Qiro's offline screenshot demos: the real app's screens with made-up chats, no Telegram account.</sub>

</div>

<div align="center" id="features">

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/hdr-features-dark.svg"><img src="docs/readme/hdr-features-light.svg" width="100%" alt="Features"></picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/feat-1-dark.svg"><img src="docs/readme/feat-1-light.svg" width="49%" alt="Messages: Bold, italic, code, spoilers, quotes and links. Replies, forwarding, scheduled and silent messages, cloud drafts, reactions, polls and search in a chat."></picture>&nbsp;<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/feat-2-dark.svg"><img src="docs/readme/feat-2-light.svg" width="49%" alt="Media: Photos, videos, albums, GIFs and stickers. A fullscreen viewer, link previews, downloads, and HDR photos on HDR screens."></picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/feat-3-dark.svg"><img src="docs/readme/feat-3-light.svg" width="49%" alt="Voice and music: Voice and video messages with transcription, playback speed, and a music island at the top of the chat."></picture>&nbsp;<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/feat-4-dark.svg"><img src="docs/readme/feat-4-light.svg" width="49%" alt="Calls: One-to-one audio and video calls with screen sharing, and group voice chats."></picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/feat-5-dark.svg"><img src="docs/readme/feat-5-light.svg" width="49%" alt="Groups and channels: Admin tools, invite links, join requests, forum topics, comments and statistics."></picture>&nbsp;<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/feat-6-dark.svg"><img src="docs/readme/feat-6-light.svg" width="49%" alt="Bots and mini apps: Keyboards, inline results, games, and mini apps in their own window that opens right away."></picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/feat-7-dark.svg"><img src="docs/readme/feat-7-light.svg" width="49%" alt="Privacy: Secret chats, a passcode lock, active sessions and two-step verification. Several accounts at once."></picture>&nbsp;<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/feat-8-dark.svg"><img src="docs/readme/feat-8-light.svg" width="49%" alt="Your look: Light and dark themes, automatic night mode, accent colours, wallpapers, text size, and bubble or plain layouts."></picture>

[STATUS.md](STATUS.md) lists every feature one by one.

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/wave-dark.svg"><img src="docs/readme/wave-light.svg" width="100%" alt=""></picture>

</div>

<div align="center" id="install">

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/install-dark.svg"><img src="docs/readme/install-light.svg" width="100%" alt="Install Qiro: Windows 10 or later x64, macOS 14 or later on Apple Silicon, Linux x86_64 or arm64"></picture>

<a href="https://github.com/kotikdetka/Qiro/releases/latest"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/btn-download-dark.svg"><img src="docs/readme/btn-download-light.svg" width="auto" alt="Download Qiro"></picture></a>&nbsp;&nbsp;<a href="https://github.com/kotikdetka/Qiro/releases"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/btn-releases-dark.svg"><img src="docs/readme/btn-releases-light.svg" width="auto" alt="All releases"></picture></a>

</div>

One command installs or updates it.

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

<div align="center" id="privacy">

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/hdr-privacy-dark.svg"><img src="docs/readme/hdr-privacy-light.svg" width="100%" alt="Privacy"></picture>

</div>

Qiro runs on your computer and keeps its data there. The local database is encrypted with a key held in Windows DPAPI, the macOS keychain, or a private file on Linux. Besides Telegram, Qiro only contacts GitHub to check for updates, and you can turn that off in Settings.

<div align="center" id="build-from-source">

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/hdr-build-dark.svg"><img src="docs/readme/hdr-build-light.svg" width="100%" alt="Build from source"></picture>

</div>

<details>
<summary><b>Build and run</b></summary>

[docs/build.md](docs/build.md) covers each platform. The short version:

```bash
cargo test --no-default-features
cargo run --features ui          # the app; a demo chat without credentials
```

To sign in from your own build, get an API ID and hash at [my.telegram.org](https://my.telegram.org), set `TELEGRAM_API_ID` and `TELEGRAM_API_HASH` in the environment or in a gitignored `qiro.local.env`, and point `QIRO_TDJSON_PATH` at TDLib ([docs/credentials.md](docs/credentials.md)). Telegram's [API terms](https://core.telegram.org/api/terms) require every app to use its own API ID.

On Linux the UI also needs the GTK 3 and ALSA development packages (`libgtk-3-dev`, `libasound2-dev`). The toolchain is pinned in `rust-toolchain.toml`.

</details>

<details>
<summary><b>Contributing</b></summary>

Before you open a pull request, run the checks from the CI job:

```bash
cargo fmt --all -- --check
cargo clippy --no-default-features --all-targets -- -D warnings
cargo test --no-default-features
```

The state, safety and layout rules every change follows are in [AGENTS.md](AGENTS.md). Never commit API credentials.

</details>

<div align="center" id="questions">

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/hdr-faq-dark.svg"><img src="docs/readme/hdr-faq-light.svg" width="100%" alt="Questions"></picture>

</div>

<details>
<summary><b>Is Qiro an official Telegram app?</b></summary>

No. It's an independent client that uses the public Telegram API under Telegram's [API Terms of Service](https://core.telegram.org/api/terms).

</details>

<details>
<summary><b>Can my account get banned?</b></summary>

Qiro follows Telegram's rules for third-party apps as closely as it can, but Telegram decides what it allows. Keep an official app installed.

</details>

<details>
<summary><b>Is it free?</b></summary>

Yes, and its code is open: GNU GPL, version 3 or later, see [LICENSE](LICENSE). A modified version you pass on has to stay under the same license, with its source and the credits kept.

</details>

<div align="center" id="license">

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/hdr-credits-dark.svg"><img src="docs/readme/hdr-credits-light.svg" width="100%" alt="Credits and license"></picture>

<a href="https://github.com/mokagram/mokagram"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/cred-1-dark.svg"><img src="docs/readme/cred-1-light.svg" width="49%" alt="mokaGram: the look, icons and code Qiro is based on"></picture></a>&nbsp;<a href="https://github.com/telegramdesktop/tdesktop"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/cred-2-dark.svg"><img src="docs/readme/cred-2-light.svg" width="49%" alt="Telegram Desktop: ported code and assets, GPL-3.0"></picture></a>

<a href="https://github.com/tdlib/td"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/cred-3-dark.svg"><img src="docs/readme/cred-3-light.svg" width="49%" alt="TDLib: Telegram's own client library"></picture></a>&nbsp;<a href="https://www.gpui.rs"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/cred-4-dark.svg"><img src="docs/readme/cred-4-light.svg" width="49%" alt="GPUI: the GPU framework from the Zed editor"></picture></a>

</div>

<details>
<summary><b>License and bundled components</b></summary>

Qiro is free software under the GNU GPL, version 3 or later: see [LICENSE](LICENSE). The earlier code it builds on stays under the MIT License, credited in [THIRD_PARTY.md](THIRD_PARTY.md), which also lists the bundled components and their licenses: TDLib (BSL-1.0), OpenSSL (Apache-2.0), FFmpeg (LGPL-2.1+), tgcalls (LGPL-3.0), ThorVG (MIT) and more. License texts are in [licenses/](licenses), and the Rust crates' licenses are in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

The README's card layout follows [MawGram](https://github.com/mawwki/MawGram)'s; the cards are drawn by [scripts/readme-art.py](scripts/readme-art.py).

</details>

<div align="center">

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/wave-dark.svg"><img src="docs/readme/wave-light.svg" width="100%" alt=""></picture>

<a href="LICENSE"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/btn-license-dark.svg"><img src="docs/readme/btn-license-light.svg" width="auto" alt="GNU GPL-3.0"></picture></a>&nbsp;&nbsp;<a href="https://github.com/kotikdetka/Qiro/issues"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/btn-bug-dark.svg"><img src="docs/readme/btn-bug-light.svg" width="auto" alt="Report a bug"></picture></a>&nbsp;&nbsp;<a href="https://github.com/kotikdetka"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/btn-author-dark.svg"><img src="docs/readme/btn-author-light.svg" width="auto" alt="github.com/kotikdetka"></picture></a>

</div>
