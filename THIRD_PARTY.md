# Third-party notices

Qiro is licensed under the GNU GPL, version 3 or later (`LICENSE`). This file lists the third-party components
that Qiro compiles in or ships next to its executable, with their licenses.
The license texts are in `licenses/` and, for Rust crates and
the MIT-licensed parts of the source, in `THIRD_PARTY_LICENSES.md`. Every package (macOS app, Linux tarball, Windows zip)
includes these files; in the app, Settings → Appearance → About Qiro → Open-source licenses
opens this file. How each item was checked is recorded in
`docs/decisions/codex-legal-compliance.md`. This is a maintained inventory, not
legal advice.

## mokaGram

mokaGram is licensed under the GNU GPL, version 3 (`licenses/GPL-3.0.txt`).

Ported from its `Telegram/SourceFiles/mokagram/` (each file keeps its notice):

| In Qiro | From | How |
|---|---|---|
| `third_party/tinyasr/` | `mokagram/`'s on-device speech recognizer | The recognizer rewritten in Rust; `models/en-ru-uk.tzf` and `models/silero_vad.onnx` are unchanged copies of mokaGram's model files. |
| `src/lyrics/more.rs` | the lyrics search | Asking NetEase and Genius for a song's text, rewritten in Rust. |
| `src/lyrics/align.rs`, `src/lyrics/heard.rs` | the lyrics recognizer | Matching known words to what was heard, and lines made of heard words, rewritten in Rust. |
| `src/ui/music/comments.rs` | the player's SoundCloud comments | Rewritten in Rust for GPUI. |
| `src/ui/vanish/black_hole.rs` | `effects/mokagram_black_hole.cpp` | Stages and sizes; the messages' dust is pulled instead of a bent snapshot. |
| `src/channel_feed.rs`, `src/ui/extras/feed.rs` | `feed/mokagram_feed.cpp` | The feed's sources, categories and limits, rewritten in Rust for GPUI. |
| `src/link_media.rs`, `src/ui/extras/link_box.rs` | `mokagram/saveinator` | The idea of the box and its choices, rewritten in Rust for GPUI; the downloads come from Qiro's own service (`scripts/site-server/media`), which runs yt-dlp (Unlicense) and does not ship with the app. |

## Telegram Desktop

Parts of Qiro are carried over from Telegram Desktop
(https://github.com/telegramdesktop/tdesktop), Copyright (c) The Telegram
Desktop Authors, licensed under the GNU GPL, version 3 or later
(`licenses/GPL-3.0.txt`), as found in mokaGram, a Telegram Desktop fork. Ported so far:

| Part in Qiro | From Telegram Desktop | What changed |
|---|---|---|
| `assets/premium/star.obj`, `star_texture.svg`, `flecks.png` | `Telegram/Resources/art/premium/` | Unchanged. |
| `src/ui/premium_ui/star_model.rs` | `ui/effects/premium_3d_mesh.cpp`, `premium_star_renderer.cpp`, `shaders/premium_star.{vert,frag}` | Rewritten in Rust; the shaders run in software instead of on the GPU. |
| `src/ui/premium_ui/star_motion.rs` | `ui/effects/premium_star.cpp`, `premium_star_particles.cpp` | Rewritten in Rust. |
| `src/ui/premium_ui/stars_cover.rs` | `ui/effects/premium_top_bar.cpp` (3D star colours and sizes) | Rewritten in Rust for GPUI. |
| `src/ui/sticker_outline.rs` | `chat_helpers/stickers_lottie.cpp` (`PaintStickerThumbnailPath`) | The silhouette of a sticker that is still loading, rewritten in Rust. |
| `src/ui/tag_shape.rs` | `history/view/reactions/history_view_reactions.cpp` (the shape of a Saved Messages tag) | Rewritten in Rust as one outline. |
| `src/ui/gift_confetti.rs` | `ui/effects/fireworks_animation.cpp` | Rewritten in Rust with fixed 16 ms steps; plays when a received gift comes on screen. |
| `lang/ru/telegram.strings` | The official Russian language pack (translations.telegram.org) | Only the keys Qiro uses. |
| `assets/icons/moka/*.svg`, `src/moka_icons.rs` | `Telegram/Resources/icons/**` and `Telegram/lib_ui/icons/**` (the stock masks mokaGram's default icon theme uses), chosen by mokaGram's `icon-themes/map.tsv` | Each @3x mask turned into a white PNG with the mask as its alpha, inside an SVG; each canvas cut to its middle 20 px (the filled profile icons too). Served in place of the Lucide icon of the same name, only where the mask means the same thing (131 icons; the rest stay Lucide). |
| `src/peer_qr/motion.rs`, `src/ui/peer_qr/code_view.rs` | `ui/controls/peer_qr_surface.cpp` | Rewritten in Rust for GPUI: the plane, the bloom, the dust and the wave. No tilt, sway or dragging. |
| `src/peer_qr/pattern.rs` (`behind_card`) | `ui/effects/peer_qr_emoji_field.cpp` (`PeerQrCardCull`) | Rewritten in Rust: which background tiles the card hides. |
| `src/ui/photo_editor_bar.rs`, `src/ui/story_editor/{bars,tools,photo,canvas}.rs`, `assets/icons/editor/*.svg`, `assets/animations/photo_editor_*.tgs` | `editor/photo_editor_controls.cpp`, `editor/color_picker.cpp`, `editor/editor.style`, `Telegram/Resources/icons/photo_editor/`, `Telegram/Resources/animations/photo_editor/` | The bars, brushes and shapes of the photo editor, rewritten in Rust for GPUI; icons turned into SVG, animations unchanged. |
| `PageWheel` in `third_party/gpui-pre/src/wheel_glide.rs` | `info/profile/tabs/info_profile_tabs_strip.cpp` (`wheelScrollsTabs`) | Rewritten in Rust for every sideways strip. |
| `src/ui/gift_send_list.rs`, `src/ui/gift_send_page.rs` | `boxes/star_gift_box.cpp`, `ui/effects/credits.style`, `info/peer_gifts/info_peer_gifts_common.cpp` | The two pages of "Send a gift", rewritten in Rust for GPUI. |
| `src/ui/{profile_gift_box,gift_box_plain,gift_box_pages,gift_box_menu}.rs` | `settings/settings_credits_graphics.cpp`, `boxes/star_gift_box.cpp`, `boxes/transfer_gift_box.cpp` | The gift box, its star particles and its menu, rewritten in Rust. |
| `src/ui/{edit_peer_parts,bot_edit_dialog,bot_usernames_box}.rs`, `src/ui/group_edit_box/` | `boxes/peers/edit_peer_info_box.cpp`, `boxes/username_box.cpp` | Layout and order of the rows, rewritten in Rust. |
| `src/ui/record_button.rs`, `src/ui/record_lock.rs`, `src/ui/record_press.rs` | `history/view/controls/history_view_voice_record_bar.cpp`, `history/view/controls/history_view_voice_record_button.cpp`, `ui/paint/blobs.cpp` | The record button with its waves, the lock and how a held press works, rewritten in Rust for GPUI. |
| `src/ui/date_time_row.rs`, `src/ui/schedule_box.rs` | `ui/boxes/choose_date_time.cpp`, `history/view/history_view_schedule_box.cpp` | Rewritten in Rust for GPUI. |
| `src/ui/notification_settings/exceptions.rs` | `settings/sections/settings_notifications_type.cpp` (`ExceptionsController`) | Rewritten in Rust for GPUI. |
| `src/ui/gift_traits_ui.rs`, `src/ui/gift_value_ui.rs`, `src/ui/profile_gift_box.rs`, `src/ui/gift_resale_ui.rs` | `boxes/star_gift_box.cpp`, `boxes/star_gift_preview_box.cpp`, `boxes/star_gift_resale_box.cpp`, `boxes/star_gift_cover_box.cpp` | Rewritten in Rust for GPUI. |
| `src/ui/oauth_box.rs` | `boxes/url_auth_box.cpp`, `boxes/url_auth_box_content.cpp` | Rewritten in Rust for GPUI. No account switcher. |
| `third_party/gpui-component/src/star_text.rs` | `Telegram/Resources/icons/settings/star.svg` | The golden star, unchanged shape. |
| `src/ui/{profile_stories,profile_albums,own_profile}.rs`, `src/ui/story_albums/` | `info/stories/info_stories_inner_widget.cpp`, `info/stories/info_stories_albums.cpp`, `info/stories/info_stories_widget.cpp` | Rewritten in Rust for GPUI. |
| `src/ui/premium_ui/promo_particles.rs` | `ui/effects/premium_promo_particles.cpp`, `ui/effects/drifting_particles.cpp` | Rewritten in Rust for GPUI. |
| `src/ui/premium_ui/preview_stage.rs`, `src/ui/premium_ui/preview.rs` | `boxes/premium_preview_box.cpp` | Rewritten in Rust for GPUI. |
| `src/gift_market/offer.rs`, `src/ui/gift_offers.rs` | `history/view/media/history_view_theme_document.cpp`, `boxes/transfer_gift_box.cpp`, `boxes/star_gift_box.cpp` (offers to buy a gift) | Rewritten in Rust for GPUI. |
| `src/ui/gift_extras.rs`, `src/ui/gift_collections.rs` | `info/peer_gifts/info_peer_gifts_widget.cpp`, `boxes/gift_premium_box.cpp`, `boxes/star_gift_box.cpp`, `settings/settings_credits_graphics.cpp` | Rewritten in Rust for GPUI. |
| `src/checklist.rs`, `src/ui/checklist_box.rs` | `boxes/edit_todo_list_box.cpp` | Rewritten in Rust for GPUI. |
| Date of birth suggestions (`src/connect/peer_edits.rs`, `src/state/session_offers.rs`) | `boxes/peers/edit_contact_box.cpp` | Rewritten in Rust for GPUI. |
| `src/ui/message_menu_ui/rate_transcription.rs` | `menu/menu_item_rate_transcribe.cpp` | Rewritten in Rust for GPUI. |
| `src/ui/group_panels/main_tab.rs` | `info/profile/tabs/info_profile_tabs_host.cpp` | Rewritten in Rust for GPUI. |
| Reporting and deleting reactions (`src/ui/`) | `info/profile/info_profile_actions.cpp`, `boxes/moderate_messages_box.cpp` | Rewritten in Rust for GPUI. |
| Connected bot confirmation (`src/state/account_notices.rs`) | `dialogs/suggestions/suggestion_unreviewed_auth.cpp`, `dialogs/ui/dialogs_top_bar_suggestion_content.cpp` | Rewritten in Rust for GPUI. |
| Deleting messages by dates (`src/ui/`) | `ui/boxes/calendar_box.cpp`, `boxes/delete_messages_box.cpp` | Rewritten in Rust for GPUI. |
| `src/ui/bot_previews.rs` | `info/profile/info_profile_bot_media_previews.cpp` | Rewritten in Rust for GPUI. No cancelling of an upload and no cover from a frame. |
| `src/ui/search_ui/sponsored_chats.rs`, `src/ui/sponsored_about.rs` | `api/api_peer_search.cpp`, `menu/menu_sponsored.cpp`, `dialogs/dialogs_inner_widget.cpp` | Rewritten in Rust for GPUI. |
| `assets/icons/premium/*.svg` | `Telegram/Resources/icons/premium/`, `Telegram/Resources/icons/settings/star.svg` | Unchanged shapes, one colour; the sparkle was drawn for Qiro. |
| `src/ui/message_actions/chat_peek.rs`, `src/ui/conversation/peek_rows.rs` | `history/view/history_view_chat_preview.cpp`, `window/window_chat_preview.cpp`, `ui/chat/chat.style` | The mini chat a long press opens: its sizes, delay and behaviour, rewritten in Rust. |
| `src/story_sibling_layout.rs` | `media/stories/media_stories_controller.cpp`, `media_stories_view.style` | The layout arithmetic, rewritten in Rust. |
| `crates/webview-host/src/shell/icons.css` | `Telegram/Resources/icons/menu/` | The mini app menu's masks as embedded PNGs. |
| `assets/animations/profile_muting.tgs`, `profile_unmuting.tgs` | `Telegram/Resources/animations/profile/` of mokaGram / Telegram Desktop | Unchanged; the bell on a profile's Mute tile (`src/ui/profile_panels/mute_bell.rs`). |
| `assets/animations/collectible_username.tgs`, `collectible_phone.tgs` | `Telegram/Resources/animations/` | Unchanged; the icon of the collectible username and phone box (`src/ui/collectible_info_ui.rs`). |
| `src/ui/wallet_card_view.rs`, `wallet_card_paint.rs` | `wallet/wallet_card_view.cpp`, `wallet_card_view_motion.cpp`, `wallet_card_gradient.cpp`, `wallet_content.cpp`, `wallet.style` | Rewritten in Rust for GPUI. No blur behind the card. |
| `src/ui/month_calendar.rs`, `src/ui/drum.rs` | `ui/boxes/calendar_box.cpp`, `ui/widgets/vertical_drum_picker.cpp` | Sizes and layout, rewritten in Rust for GPUI. |
| `src/ui/shared_media_profile.rs` (the gift ring), `src/ui/profile_cover/` | `info/profile/info_profile_top_bar.cpp`, `ui/top_background_gradient.cpp`, `ui/widgets/glare_tooltip.cpp` | The places, the glow and the glare, rewritten in Rust. |
| `src/ui/gift_backdrop.rs`, `src/ui/profile_gift_box.rs` | `boxes/star_gift_cover_box.cpp`, `ui/top_background_gradient.cpp`, `info/peer_gifts/info_peer_gifts_common.cpp` | The pattern's places, the gradient, the number ribbon and the box's sizes, rewritten in Rust for GPUI. |
| `src/ui/premium_ui/status_page.rs`, `feature_icons.rs` | `settings/sections/settings_premium.cpp`, `ui/effects/premium_top_bar.cpp` | The page opened from someone's emoji status and the coloured feature tiles, rewritten in Rust for GPUI. |
| `assets/icons/telegram/premium_*.png`, `business_*.png` | `Telegram/Resources/icons/settings/premium/` | Each mask turned into a white PNG with the mask as its alpha. |
| `src/album.rs` (`tile_picture_size`) | `ui/grouped_layout.cpp` (`GetImageScaleSizeForGeometry`) | Rewritten in Rust. |
| `assets/icons/moka/document-fill.svg`, `input-forward.svg`, `input-reply-settings.svg`, `input-reply-quote.svg`, `input-edit.svg`, `input-link-settings.svg`, `show-in-chat.svg`, `name-show.svg`, `caption-hide.svg`, `caption-show.svg` | `Telegram/Resources/icons/history_file_document@3x.png`, `icons/chat/`, `icons/menu/` | Each mask turned into a white PNG with the mask as its alpha. |
| `assets/icons/moka/views-fill.svg`, `inline-*.svg` | `Telegram/Resources/icons/history_views@3x.png`, `inline_button_*@3x.png` | Each mask turned into a white PNG with the mask as its alpha. |
| `assets/icons/moka/chatlist-mention.svg`, `chatlist-reaction.svg` | `Telegram/Resources/icons/dialogs/dialogs_chatlist_{mention,reaction}.svg` | Unchanged but for the title. |
| `assets/icons/moka/verified-star.svg`, `verified-check.svg` | `Telegram/Resources/icons/profile_verified_star@3x.png`, `profile_verified_check@3x.png` | Each mask turned into a white PNG with the mask as its alpha. |
| `assets/icons/moka/ticks-sent.svg`, `ticks-read.svg` | `Telegram/Resources/icons/history_sent@3x.png`, `history_received@3x.png` | The two delivery marks redrawn as strokes along the masks. |
| `assets/icons/moka/call-*.svg` | `Telegram/Resources/icons/calls/`, `icons/info/info_add_member@3x.png` | Each mask turned into a white PNG with the mask as its alpha. |
| `src/ui/group_call_controls.rs`, `group_call_bar.rs`, `group_call_panel.rs`, `group_call_members_view.rs`, `call_panel_button.rs` | `calls/group/calls_group_panel.cpp`, `calls_group_members_row.cpp`, `calls/calls_top_bar.cpp`, `ui/controls/call_mute_button.cpp`, `calls/calls.style` | The voice chat window, its bar and the call buttons: colours, sizes and states, rewritten in Rust for GPUI. |
| `src/ui/message_text/rich_received.rs`, `rich_button.rs`, `rich_media.rs`, `src/ui/message_payments.rs` | `iv/markdown/`, `history/history_item_reply_markup.cpp`, `ui/chat/chat.style` | Rich bot messages and the inline keyboard: sizes and layout, rewritten in Rust for GPUI. |
| `src/ui/conversation/forward_bubbles.rs`, `src/ui/forward_options.rs`, `forward_box.rs` | `history/view/controls/history_view_draft_options.cpp`, `history_view_forward_panel.cpp`, `window/window_peer_menu.cpp` | The forward bar, its options box and the chat chooser, rewritten in Rust for GPUI. |
| `src/ui/composer_ui/suggest_panel.rs` | `chat_helpers/field_autocomplete.cpp`, `chat_helpers.style` | The `@`, `/` and `#` lists' sizes and layout, rewritten in Rust for GPUI. |
| `src/ui/music/` | mokaGram's `mokagram/music/` | The player's pages, sizes and layout, rewritten in Rust for GPUI. |
| `assets/icons/moka/ton-gem.svg` | `Telegram/Resources/icons/chat/mini_ton_bold.svg` | Unchanged but for the title. |
| `assets/icons/moka/record-mic.svg` | `Telegram/Resources/icons/voice_lock/input_mic_s.png` | The mask as white with alpha. |
| `assets/icons/moka/record-round.svg` | `Telegram/Resources/icons/voice_lock/input_round_s.png` | The mask as white with alpha. |
| `assets/icons/moka/record-bin.svg` | `Telegram/Resources/icons/voice_lock/recorded_delete.png` | The mask as white with alpha. |
| `assets/icons/moka/record-arrow.svg` | `Telegram/Resources/icons/voice_lock/voice_arrow.png` | The mask as white with alpha. |
| `assets/icons/moka/record-once-fill.svg` | `Telegram/Resources/icons/voice_lock/audio_once_bg.png` | The mask as white with alpha. |
| `assets/icons/moka/record-once-number.svg` | `Telegram/Resources/icons/voice_lock/audio_once_number.png` | The mask as white with alpha. |
| `assets/icons/moka/record-once.svg` | `Telegram/Resources/icons/chat/audio_once.png` | The mask as white with alpha. |
| `src/event_log_lines.rs`, `src/event_log_lines/`, `src/ui/event_log_text.rs` | `history/admin_log/history_admin_log_item.cpp` | Rewritten in Rust for GPUI. A deleted media message shows its label and caption. |
| Star subscription payment form (`src/ui/`) | `boxes/send_credits_box.cpp` | Rewritten in Rust for GPUI. |
| `src/ui/premium_ui/inactive_chats.rs` | `boxes/premium_limits_box.cpp` | Rewritten in Rust for GPUI. |
| `src/chatlist_suggestions.rs`, `src/ui/suggestions_block.rs` | `dialogs/suggestions/`, `dialogs/ui/dialogs_top_bar_suggestion_content.cpp` | Rewritten in Rust for GPUI. |
| `src/ui/web_app_tab.rs`, `src/ui/search_ui/tab_results.rs` | `dialogs/ui/dialogs_suggestions.cpp` | Rewritten in Rust for GPUI. |
| `src/deep_link_types/settings_rows.rs` | `core/deep_links/deep_links_settings.cpp` | The table of settings links, rewritten in Rust. |
| `src/state/join_steps.rs`, `src/ui/web_app_ui/join_steps.rs` | `inline_bots/bot_attach_web_view.cpp` | Rewritten in Rust for GPUI. |
| Videos converted before sending (`src/state/`, `src/ui/`) | `history/view/history_view_scheduled_section.cpp` | Rewritten in Rust for GPUI. |
| `src/message_shot.rs`, `src/ui/message_shot/`, `assets/shot/frame.jpg` | The fork's message screenshot (`quote/`) | The screenshot of messages: its box and how the picture is put together, rewritten in Rust for GPUI; the frame unchanged. |
| `src/video_ads.rs`, `src/ui/media_viewer/video_ads.rs` | `media/view/media_view_playback_sponsored.cpp` | Rewritten in Rust for GPUI. |

## Rust crates (compiled into the `qiro` binary)

`THIRD_PARTY_LICENSES.md` holds the license text of every crate in `Cargo.lock`
that is compiled into the shipped binary (default features; macOS arm64, Linux
x86_64/arm64, Windows x86_64). `scripts/third-party-licenses.sh` regenerates it
with cargo-about, and CI's `licenses` job fails when it is stale or when a crate
uses a license that `deny.toml` does not allow.

Notes on specific crates:

| Crate(s) | License | Notes |
|---|---|---|
| gpui-kit, gpui-component, gpui-pre (GPUI) and related crates | Apache-2.0 | crates.io 0.8.1 / gpui-pre 0.3.10 |
| gpui-base 0.7.3 | Apache-2.0 | Patched copy in `third_party/gpui-base`; the changes are listed in `third_party/gpui-base/QIRO-CHANGES.md` and marked in each changed file. |
| gpui-pre 0.3.10 | Apache-2.0 | Patched copy in `third_party/gpui-pre`; the changes are listed in `third_party/gpui-pre/QIRO-CHANGES.md` and marked in each changed file. |
| gpui-pre-apple 0.3.10 | Apache-2.0 | Patched copy in `third_party/gpui-pre-apple`; the changes are listed in `third_party/gpui-pre-apple/QIRO-CHANGES.md` and marked in each changed file. |
| gpui-pre-macos 0.3.10 | Apache-2.0 | Patched copy in `third_party/gpui-pre-macos`; the changes are listed in `third_party/gpui-pre-macos/QIRO-CHANGES.md` and marked in each changed file. |
| gpui-pre-linux 0.3.10 | Apache-2.0 | Patched copy in `third_party/gpui-pre-linux`; the changes are listed in `third_party/gpui-pre-linux/QIRO-CHANGES.md` and marked in each changed file. |
| gpui-pre-wgpu 0.3.10 | Apache-2.0 | Patched copy in `third_party/gpui-pre-wgpu`; the changes are listed in `third_party/gpui-pre-wgpu/QIRO-CHANGES.md` and marked in each changed file. |
| gpui-pre-windows 0.3.10 | Apache-2.0 | Patched copy in `third_party/gpui-pre-windows`; the changes are listed in `third_party/gpui-pre-windows/QIRO-CHANGES.md` and marked in each changed file. |
| opus-decoder 0.1.1 | MIT OR Apache-2.0 | Patched copy in `third_party/opus-decoder`; the changes are listed in `third_party/opus-decoder/QIRO-CHANGES.md` and marked in each changed file. The crates.io package has no license file; `LICENSE-MIT` and `LICENSE-APACHE` there are the upstream repository's, at the 0.1.1 release commit. |
| blocking 1.7.0 | Apache-2.0 OR MIT | Patched copy in `third_party/blocking`; the change is listed in `third_party/blocking/QIRO-CHANGES.md` and marked `QIRO`. |
| gpui-kit-assets 0.8.1 | Apache-2.0; bundled Lucide icons ISC, some derived from Feather (MIT) | The icon license is in `licenses/lucide-ISC.txt` (copied from the crate's `LICENSE-LUCIDE`). |
| spellbook, symphonia (via rodio), dwrote, option-ext | MPL-2.0 | Unmodified crates.io releases. MPL-2.0 is file-level copyleft; the source of these files is on crates.io and in each project's repository (links in `THIRD_PARTY_LICENSES.md`). |
| webpki-roots | CDLA-Permissive-2.0 | Mozilla CA certificate data. |
| ICU4X crates (icu_*, zerovec, yoke, ...) | Unicode-3.0 | |
| rusty-opus, ogg, cpal | BSD-3-Clause, BSD-3-Clause, Apache-2.0 | In-process voice-note recording. No libopus. |
| ciborium, p256, aes, cbc, hmac, hkdf, sha2 (RustCrypto); core-foundation-sys (macOS) | Apache-2.0 (ciborium); MIT OR Apache-2.0 (the rest) | Passkeys on a USB security key (CTAP2 over HID, `src/webauthn/`). No OpenSSL, no libfido2. |
| nnnoiseless | BSD-3-Clause | Call noise suppression (an RNNoise port) on the microphone frames Qiro hands to the call library. |

No crate in the shipped graph is licensed only under GPL, AGPL or LGPL. Crates
that offer a GPL license only as one option (for example `self_cell`,
"Apache-2.0 OR GPL-2.0-only") are used under the permissive option.

## Native libraries shipped with the packages

| Component | License | Shipped in | Notes |
|---|---|---|---|
| TDLib 1.8.73 (`libtdjson`, `tdjson.dll`) | BSL-1.0 (`licenses/tdlib-BSL-1.0.txt`) | all | Pinned upstream commit with one local patch, `native/patches/tdlib-qiro-takeout-contacts.patch` (scoped contacts and message-range takeout requests). Built by `scripts/build-tdlib.sh` / `scripts/build-tdlib-windows.ps1`. The schema is vendored in `schema/td_api.tl`. |
| OpenSSL 3 (`libssl`, `libcrypto`) | Apache-2.0 (`licenses/openssl-Apache-2.0.txt`) | all | Needed by TDLib and the call library. macOS: shared libraries copied from the build machine's Homebrew `openssl@3`; Linux: shared libraries from the build host's distribution packages; Windows: vcpkg `openssl:x64-windows-static`, linked statically into `tdjson.dll` and `qiro_calls.dll`. Unmodified. |
| zlib | Zlib (`licenses/zlib.txt`) | Windows | vcpkg `zlib:x64-windows-static`, linked statically into `tdjson.dll` and `qiro_calls.dll`; MSYS2's static zlib, linked into the FFmpeg DLLs and programs. macOS and Linux use the system zlib. |
| FFmpeg n9.1 (libavcodec, libavformat, libavutil, libavfilter, libavdevice, libswscale, libswresample, and the `ffmpeg` and `ffprobe` programs) | LGPL-2.1-or-later (`licenses/ffmpeg/`) | all (macOS: only the libraries the call library links) | Unmodified, commit 74e4393595cf2b5857f0da925c4e0dd74ea306e5. Built by `scripts/build-ffmpeg.sh` as shared libraries plus the `ffmpeg` and `ffprobe` programs, with a fixed list of codecs, formats and filters: no `--enable-gpl`, no `--enable-nonfree`, no x264 or other GPL library, and only zlib (Windows, statically), PulseAudio and ALSA (Linux, system libraries, for microphones) and Media Foundation (Windows, the system's H.264 encoder) as external code (`--disable-autodetect`). The programs are the ones Qiro runs for the video editor, photo downscale, round videos and the camera preview; `docs/decisions/sweep-ffmpeg-tools-bundled.md` has the details. `licenses/ffmpeg/FFMPEG-SOURCE.txt` records the source and the exact configure line. Qiro loads FFmpeg through its own MIT shim `qirovideo` (`native/qirovideo`), so the FFmpeg libraries can be replaced. On Windows the FFmpeg DLLs statically include the MinGW-w64 runtime: libgcc (GCC Runtime Library Exception) and winpthreads (MIT and BSD-3-Clause, `licenses/winpthreads.txt`). macOS plays video with AVFoundation; its app ships only the FFmpeg libraries the call library links, from the same build, in `Contents/Frameworks`. Patent note: H.264/HEVC decoding may be patent-encumbered in some countries, as in every FFmpeg-based player. |
| AppImage type-2 runtime 20251108 (static: musl, libfuse, squashfuse, zstd, zlib, mimalloc) | MIT; its parts: LGPL-2.1 (libfuse), BSD, MIT and zlib licenses | Linux, AppImage only | Unmodified, downloaded by `scripts/linux-appimage.sh` with a pinned SHA-256 and put in front of the package's image. Source and build scripts: https://github.com/AppImage/type2-runtime/tree/20251108. |
| libqiro_calls (calls): tgcalls 1c236c09, with tg_owt 07fb35bc, Opus v1.5.2, libvpx v1.14.1, OpenH264 v2.6.0, mozjpeg v4.1.5 and rnnoise d8ea2b0 | tgcalls: LGPL-3.0 (`licenses/GPL-3.0.txt` and `licenses/qiro-calls/licenses/tgcalls/`); the other parts: BSD, MIT, Apache-2.0 and IJG/zlib-style licenses (`licenses/qiro-calls/licenses/`) | Linux, macOS, Windows | Telegram's call library, the one Telegram Desktop ships, built from source by `scripts/build-tgcalls.sh` at the commits Telegram Desktop pins, with Qiro's C API (`native/qiro-calls`, MIT) and Qiro's patches (`native/qiro-calls/patches`). Not linked into the Qiro binary: `crates/qiro-calls-sys` loads it at runtime, so it can be replaced. It links FFmpeg dynamically and OpenSSL dynamically on Linux and macOS (the copies above); on Windows OpenSSL 3 and zlib from vcpkg are linked in statically. `licenses/qiro-calls/SOURCES.txt` in each package names the exact source of every part. |
| ThorVG v1.1.4 (animated stickers), with RapidJSON | MIT (`licenses/thorvg/` in the packages, staged from `third_party/thorvg/LICENSE` and `third_party/thorvg/src/modules/lottie/rapidjson/LICENSE`) | all | Compiled into the Qiro binary by `build.rs` from `third_party/thorvg`: the subset `scripts/vendor-thorvg.sh` copies from the v1.1.4 tag (commit 47658a80842f3b3182aded036190edf459beabe7), with the changes in `third_party/thorvg/QIRO-CHANGES.md`. Source: https://github.com/thorvg/thorvg |
| Message widget runtime: widget-sandbox v0.6.5 with the fixes Telegram Desktop pins after it (QuickJS sandbox, validator, WidgetHost, the WidgetJS bundles with linkedom 0.18.13, parse5 8.0.1 and css-tree 3.2.1 inside), QuickJS-ng (TelegramMessenger fork), twidget (TwidgetCore) with its litehtml fork and gumbo-parser | widget-sandbox: no license file published upstream, shipped with the owner's clearance (see `docs/decisions/message-widgets.md`); QuickJS-ng: MIT; twidget and litehtml: BSD-3-Clause; gumbo-parser: Apache-2.0; linkedom: ISC; parse5 and css-tree: MIT. Texts: `licenses/message-widgets.txt` | all | Compiled into the Qiro binary by `build.rs` (ui feature) from `third_party/widgets`: the portable subset `scripts/vendor-widgets.sh` copies (commits in `third_party/widgets/VERSION`), with `native/patches/twidget-qiro.patch` and the notes in `third_party/widgets/QIRO-CHANGES.md`. Qiro's glue (`native/widget`, `src/ui/widget_runtime`) is MIT. Sources: https://github.com/TelegramMessenger/widget-sandbox, https://github.com/TelegramMessenger/quickjs, https://github.com/TelegramMessenger/twidget |
| Microsoft Visual C++ runtime (static) | Microsoft Visual Studio license terms (`licenses/msvc-runtime.txt`) | Windows | Linked statically (`/MT`, Rust `+crt-static`) into `qiro.exe` (ThorVG included) and `tdjson.dll`; no `vcruntime140*.dll` / `msvcp140*.dll` ship. Not covered by Qiro's license. |
| qiro-qr-scanner (macOS helper) | MIT | macOS | Qiro's own code, `native/qr-scanner.m`. |
| qirovideo shim | MIT | Linux, Windows | Qiro's own code, `native/qirovideo`. |
| tg-ws-proxy (Flowseal), ported parts | MIT (`licenses/tg-ws-proxy-MIT.txt`) | all | The "Bypass blocking" proxy mode, `src/ws_bridge`: rewritten in Rust after its Python code. Source: https://github.com/Flowseal/tg-ws-proxy |

Not shipped: on Linux (and on macOS when ImageIO can't read a file), Qiro
opens HEIC and AVIF pictures with the system's libheif (LGPL-3.0) if it is
installed, loading it at run time (`src/ui/image_decode/libheif.rs`). Qiro
neither links nor distributes it. Windows uses the system's WIC codecs.

Every GitHub release also carries the corresponding source of the LGPL
components above as `qiro-source-*` archives (FFmpeg as Qiro builds it and
tgcalls at the commit libqiro_calls is built from), with
the exact commits and a written offer in `LGPL-SOURCES.txt`
(`scripts/release-lgpl-sources.sh`).

## Data and assets

| Item | License | Notes |
|---|---|---|
| Emoji list `assets/emoji/emoji-17.tsv` (compiled in) | Unicode-3.0 (`assets/emoji/LICENSE.txt`, shipped as `licenses/unicode-emoji/LICENSE.txt`) | Derived from Unicode 17.0 `emoji-test.txt`. |
| English spellcheck word list `assets/spellcheck/en.txt` (compiled in) | CC BY-SA 4.0 (`licenses/spellcheck-wordlist.txt`) | Adapted from FrequencyWords by Hermit Dave (`content/2018/en/en_50k.txt`). The adapted list is also CC BY-SA 4.0; this applies to the word list only. |
| Emoji set previews `assets/emoji/sets/emoji-set-noto-preview.png` (compiled in) and the downloadable Noto pack | Apache-2.0 (Noto Emoji, googlefonts/noto-emoji); flags from region-flags, public domain | Four faces per set for Settings → "Choose emoji set". The full pack is not shipped; it is downloaded on request from the `emoji-sets-v1` release and built by `scripts/build-noto-emoji-set.py` (`docs/decisions/emoji-set-style.md`). The pack's `LICENSE.txt` has the full Apache-2.0 text, the OFL 1.1 text of the project's fonts, the region-flags notice and what Qiro changed. |
| Emoji set preview `assets/emoji/sets/emoji-set-twemoji-preview.png` (compiled in) and the downloadable Twemoji pack | CC-BY 4.0 (Twemoji by Twitter, Inc. and contributors, jdecked/twemoji) | Attributed in the "Choose emoji set" box and in the pack's `LICENSE.txt`, which has the full CC-BY 4.0 text and says the art was resized and packed into sprite sheets. Downloaded on request like the Noto pack. |
| three.js 0.170.0 (website only, loaded from jsDelivr by `site/laptop.js`) | MIT (mrdoob/three.js) | Draws the 3D laptop on the product page. Not used in the app. |
| Built-in US keyboard map `third_party/gpui-pre-linux/src/linux/wayland/default_keymap.xkb` (compiled in, Linux) | xkeyboard-config's MIT/X11-style notices (`licenses/xkeyboard-config-COPYING.txt`, the 2.41 `COPYING`) | Compiled by libxkbcommon from xkeyboard-config 2.41 (https://gitlab.freedesktop.org/xkeyboard-config/xkeyboard-config). Used on Wayland only when the compositor sends no usable keymap and the system has none. |
| Heart icons `assets/icons/moka/heart-fill.svg`, `heart-line.svg` | MIT (Ionicons, ionic-team/ionicons) | A liked track. |
| SoundCloud logo `assets/icons/moka/soundcloud.svg` | CC0-1.0 (simple-icons); the mark belongs to SoundCloud | Shown beside the SoundCloud account. |
| App and tray icons (`assets/icons/`) | Qiro project | Qiro's own design, a "Q" with a qiro feather (`docs/decisions/codex-app-icon.md`). It is not the Telegram logo. |
| Call tones | Qiro project | Synthesized in code (`src/ui/call_tones.rs`); no audio files and none of Telegram's GPL sounds. |
| Adwaita Sans (`assets/fonts/adwaita-sans/`, a build of Inter) | SIL Open Font License 1.1 (`assets/fonts/adwaita-sans/LICENSE-Adwaita-Sans.txt`) | The interface font on Windows, compiled into the binary. macOS and Linux use the operating system's fonts. |

## Source not used

No source was copied from Paper Plane, Coop or Mezon (GPL). ZapFast was not
forked.
