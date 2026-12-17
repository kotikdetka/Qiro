//! Music on stories (`story.music`, `postStory.music`): the track a story is
//! posted with, and "Add to Saved Messages" from the viewer's music disc
//! (tdesktop `media_stories_music.cpp`).

use super::stories::input_message_reply_to_story;
use super::{StoryReplyTarget, message_send_options, message_topic_value};
use crate::composer::SendOptions;
use crate::ids::{ChatId, RequestId};
use serde_json::{Value, json};

/// The longest music a story takes (`postStory`: "The music can be up to
/// 60 seconds long").
pub const STORY_MUSIC_MAX_SECS: i32 = 60;

/// A local music file to attach to a story, already cut to
/// [`STORY_MUSIC_MAX_SECS`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoryMusicInput {
    pub path: String,
    pub duration: i32,
    pub title: String,
    pub performer: String,
}

/// `postStory.music`: an `inputAudio` for the local file, null for none.
pub fn input_story_music(music: Option<&StoryMusicInput>) -> Value {
    let Some(music) = music else {
        return Value::Null;
    };
    json!({
        "@type": "inputAudio",
        "audio": { "@type": "inputFileLocal", "path": music.path },
        "album_cover_thumbnail": Value::Null,
        "duration": music.duration.clamp(0, STORY_MUSIC_MAX_SECS),
        "title": music.title,
        "performer": music.performer,
    })
}

/// The story's track as it is on the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoryTrack<'a> {
    pub file_id: i32,
    pub duration: i32,
    pub title: &'a str,
    pub performer: &'a str,
}

/// "Add to Saved Messages" on the music disc: the story's track goes to
/// your Saved Messages as an audio message replying to the story, as
/// tdesktop sends it (`Api::SendExistingDocument` with the story reply).
pub fn send_story_music_to_saved(
    extra: RequestId,
    me: ChatId,
    story: StoryReplyTarget,
    track: StoryTrack<'_>,
) -> String {
    json!({
        "@type": "sendMessage",
        "@extra": extra.as_extra(),
        "chat_id": me.0,
        "topic_id": message_topic_value(None),
        "reply_to": input_message_reply_to_story(story.poster_chat_id, story.story_id),
        "options": message_send_options(&SendOptions::default()),
        "input_message_content": {
            "@type": "inputMessageAudio",
            "audio": {
                "@type": "inputAudio",
                "audio": { "@type": "inputFileId", "id": track.file_id },
                "album_cover_thumbnail": Value::Null,
                "duration": track.duration,
                "title": track.title,
                "performer": track.performer,
            },
            "caption": { "@type": "formattedText", "text": "", "entities": [] },
        },
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn music_goes_out_as_a_local_input_audio_capped_at_a_minute() {
        let music = StoryMusicInput {
            path: "/tmp/song.m4a".into(),
            duration: 75,
            title: "Song".into(),
            performer: "Band".into(),
        };
        let value = input_story_music(Some(&music));
        assert_eq!(value["@type"], "inputAudio");
        assert_eq!(value["audio"]["path"], "/tmp/song.m4a");
        assert_eq!(value["duration"], 60);
        assert_eq!(value["title"], "Song");
        assert!(input_story_music(None).is_null());
    }

    #[test]
    fn the_track_goes_to_saved_messages_replying_to_the_story() {
        let json = send_story_music_to_saved(
            RequestId(3),
            ChatId(7),
            StoryReplyTarget {
                poster_chat_id: ChatId(-100),
                story_id: 5,
            },
            StoryTrack {
                file_id: 9,
                duration: 30,
                title: "Song",
                performer: "Band",
            },
        );
        let value: Value = serde_json::from_str(&json).unwrap_or_default();
        assert_eq!(value["chat_id"], 7);
        assert_eq!(value["reply_to"]["@type"], "inputMessageReplyToStory");
        assert_eq!(value["reply_to"]["story_poster_chat_id"], -100);
        assert_eq!(value["reply_to"]["story_id"], 5);
        assert_eq!(value["input_message_content"]["audio"]["audio"]["id"], 9);
    }
}
