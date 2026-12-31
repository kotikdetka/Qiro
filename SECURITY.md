# Security

Qiro is an unofficial Telegram client. The whole app is in this repository; nothing in it reports to its author, and there is no Qiro server.

## Reporting a vulnerability

Write to [@fame_kotik](https://t.me/fame_kotik) on Telegram. Please don't open a public issue for a problem that puts people's accounts or messages at risk before it is fixed. Only the latest release gets fixes.

## Checking a download

**Built from this code.** For releases after 2026.1223.33, GitHub signs a record of the commit and the workflow that built each file. With the [GitHub CLI](https://cli.github.com):

```
gh attestation verify qiro-windows-x86_64-setup.exe -R kotikdetka/Qiro
```

**Signed by the project.** Every release file has a `.sig` next to it, made with the project's Ed25519 key. Qiro installs an update only when that signature is valid (`src/update_install/signature.rs`).

The programs carry no paid Microsoft or Apple certificate, so Windows and macOS warn on the first start.

## What is stored on your computer

| What | Where | Protection |
| --- | --- | --- |
| Messages, chats, your Telegram session | TDLib's database in the app data folder | encrypted with a random 32-byte key per account |
| That key, Windows | a file in the app data folder | sealed with DPAPI for your Windows user |
| That key, macOS | the Keychain | the system's |
| That key, Linux | the password store (GNOME Keyring, KWallet, KeePassXC) | the store's; with no store, or a locked one, and in Flatpak: a file only your user can read. Up to 2026.1223.33 it is always that file |
| Downloaded photos, videos and files | the app data folder, and Downloads for what you save | none, these are ordinary files |
| Copies of deleted and edited messages, only if you turn that on | `kept_history.bin` in the app data folder | encrypted with a random 32-byte key. That key is in `history-keys.json`, itself encrypted with each account's database key. The readable `kept_history.json` of older versions is encrypted and deleted on the first start |
| The last 4000 messages Qiro saw, for those copies, only while that is on | `seen_messages.bin` in the app data folder | the same |
| Settings | the app data folder | none |

Turn on a local passcode (Settings, Privacy) and the key itself is encrypted with it and removed from the places above: without the passcode the database cannot be opened.

What this does not protect against: a program that already runs as your user. It can read what Qiro can read, as with any desktop messenger.

## What Qiro connects to

| Where | When |
| --- | --- |
| Telegram | always, through TDLib, Telegram's own library. With "bypass blocking" on, through Telegram's web servers |
| GitHub | checks for updates (can be turned off), installs one, downloads an emoji set or a spelling dictionary you picked |
| qirogram.com | every few minutes: the whole list of Qiro badges, so it never learns whose profile you open. And when you download by a link: that link. With "Bypass blocking" on and Telegram's servers out of reach: your encrypted Telegram traffic, passed on and not logged |
| lrclib.net, lrcmux.dev | when you open the lyrics of a song: its title, artist and length. While the lyrics stay open, also those of the song that plays next |
| music.163.com (NetEase), genius.com | the same, only for a song those two do not know: its title and artist |
| The payment provider (Stripe, Smart Glocal) | when you pay a bot with a new card: the card goes to the provider, never to Telegram or to Qiro |
| cable.ua5v.com, cable.auth.com, or the server your phone names | while you sign in with a passkey from your phone |
| A proxy, a mini app or a web page | when you set one up or open it |

There is no analytics and no crash reporting. A crash log stays on your computer.

## What Qiro asks the system for

| Permission | Why |
| --- | --- |
| Camera, microphone | calls, voice and round video messages, scanning a sign-in QR code |
| Screen recording | sharing your screen in a call |
| Location | "Send location" in a chat |
| Bluetooth | a passkey from your phone |
| Notifications, start with the system | as they say; both can be turned off |

The Flatpak permissions are explained one by one in [docs/decisions/flatpak.md](docs/decisions/flatpak.md#permissions).
