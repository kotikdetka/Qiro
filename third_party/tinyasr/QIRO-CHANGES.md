# Changes made by the Qiro project

This directory is tinyasr 0.1.0 as mokaGram carries it
(`Telegram/ThirdParty/tinyasr`, GPL-3.0-or-later), with its models
unpacked in `models/`: `en-ru-uk.tzf` (speech in English, Russian and
Ukrainian) and `silero_vad.onnx` (where there is speech). `src/speech.rs`
uses both.

## Changes

- Left out: the C interface (`ffi.rs`, `tinyasr.h`), the runtime for builds
  without std (`no_std_runtime.rs`) and the packed copies of the models.
- `src/file.rs`: `Transcription::music_parallel` in place of
  `next_music_parallel`. A song's windows are taken one by one by all threads,
  with progress, the words so far, a way to stop, and the window to go on from after a stop.
- `src/lib.rs`, `src/model.rs`: `Models::for_songs` lowers the score of
  «nothing said» and raises that of Latin letters, for a song's words only.
- `src/file.rs`: `music_language` probes the three thirds of a song at once.
