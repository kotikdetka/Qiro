# Music on stories and AI summaries of posts

Two Telegram features from the late-November 2026 releases that TDLib
1.8.71 already supports. Both follow Telegram Desktop 7.4.7.

## AI summaries of long posts

TDLib marks a message it can summarize with `message.summary_language_code`.
`summarizeMessage(chat_id, message_id, translate_to_language_code, tone)`
returns the summary as `formattedText`.

What Qiro does, after tdesktop (`HistoryView::TranscribeButton` with
`summarize`, `HistoryView::SummaryHeader`, `Api::Transcribes::toggleSummary`):

- A round summary button is the first of the bubble's corner buttons on
  such a message (not in a secret chat, not while it is being sent).
- The first press asks TDLib; the button spins until the answer lands.
  The summary then stands in the bubble in place of the text, under an
  "AI summary / Click to see original text" strip drawn like a reply
  quote. The button (now "Show Original") or the strip flips back to the
  original; flipping never asks again.
- The summary is asked in the chat's translation language when the chat
  is translated, and asked again when that language changes
  (tdesktop `checkSummaryToTranslate`).
- `SUMMARY_FLOOD_PREMIUM` means the free summaries are used up: the
  button opens Telegram Premium. Any other error lets the button ask again.
- An edit of the text forgets the summary.

State: `MessageSummary` per message (`Asking { request }`, `Shown`,
`Hidden`, `Failed`, `PremiumRequired`) in `src/state/session_summary.rs`.
The answer is matched by its `RequestId`; an answer to a replaced request
lands nowhere. A request that is gone with no answer fails, so the button
asks again.

## Music on stories

`story.music` is an `audio`; `postStory.music` takes an `inputAudio` of up
to 60 seconds; `editStoryMusic` changes it on a posted story.

### Viewer

tdesktop (`Media::Stories::MusicDisc`, `media_stories_music.cpp`) does not
play `story.music` separately: the sound is already in the story's video
(see posting). It shows a round disc with the album cover at the media's
corner, with the track's name as its tooltip. A click opens a menu:

- the name ("Performer – Title"); a click copies it,
- "Add to Saved Messages": the track goes to Saved Messages as an audio
  message replying to the story,
- "Add to Profile", only when the track is not in your profile music yet
  (`isProfileAudio` is asked when the menu opens).

The story holds still while the menu is open. Qiro places the disc inside
the media's bottom-right corner rather than outside it, because the
neighbouring story previews sit beside the frame.

### Posting

tdesktop mixes the music into the story before it posts it
(`media_stories_post.cpp`, `Media::Encode` with a `MusicTrack`), so every
client hears it, and sends the track as `postStory.music` for the disc.
Qiro does the same with ffmpeg (`src/story_music.rs`):

- A photo with music becomes a 720x1280 H.264 video as long as the music
  (at most a minute): the photo fitted inside the frame over a blurred,
  filled copy of itself.
- A video keeps its picture (`-c:v copy`) and length; the music is mixed
  under its own sound, or becomes its sound when it has none.
- The track is cut to the story's length as AAC for `postStory.music`.

The composer has a Music row for new stories (not for edits or reposts):
"Choose an audio file", the picked track's name, "Remove Audio". Reading
the file's tags and length runs off the UI thread
(`StoryMusicSlot::Reading` holds that work). After the eligibility check
passes, the composer enters `ComposerStage::Mixing { target, _job }` while
ffmpeg runs; closing the composer drops the work. The mixed files then
post as before.

### Left for later

- Choosing which part of the track plays (tdesktop's trim timeline); Qiro
  takes the start.
- Changing the music of a posted story (`editStoryMusic`) from the edit
  composer.
- The disc spinning while the story plays.
- Searching music with the `audio_search_bot_username` bot.

## Platforms

The summary UI and the viewer disc are plain GPUI and the same everywhere.
Mixing needs an ffmpeg with an H.264 encoder for photo stories
(`video_encoder::h264_job` picks libx264, VideoToolbox or Media
Foundation); video stories copy the picture and need only AAC. It was
checked on macOS. On Linux and Windows it is experimental: the bundled
LGPL ffmpeg on Linux has no H.264 encoder, so a photo story with music
there needs a system ffmpeg, and the error says so.
