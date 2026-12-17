//! Connect driver: the music disc on a story (tdesktop
//! `media_stories_music.cpp`): "Add to Saved Messages" and "Add to Profile"
//! for the story's track.
use super::*;
use crate::telegram::envelope::AudioContent;
use crate::telegram::requests::{StoryReplyTarget, StoryTrack, send_story_music_to_saved};

impl<S: JsonSender> ConnectDriver<S> {
    /// The cached story's music, if it has some on the server.
    fn story_music(&self, chat_id: ChatId, story_id: i32) -> Option<AudioContent> {
        self.session
            .stories
            .stories
            .get(&(chat_id.0, story_id))
            .and_then(|story| story.music.clone())
            .filter(|music| music.file_id.0 > 0)
    }

    /// The disc's menu opened: ask once whether the track is in your
    /// profile music, so the menu offers "Add to Profile" only when not.
    pub fn check_story_music(&mut self, chat_id: ChatId, story_id: i32) {
        if let Some(music) = self.story_music(chat_id, story_id) {
            let _ = self.check_profile_audio(music.file_id);
        }
    }

    /// "Add to Saved Messages": the track goes to your Saved Messages as an
    /// audio message replying to the story.
    pub fn send_story_music_to_saved(
        &mut self,
        chat_id: ChatId,
        story_id: i32,
    ) -> Result<RequestId, ConnectSendError> {
        let (Some(me), Some(music)) =
            (self.session.my_user_id, self.story_music(chat_id, story_id))
        else {
            return Err(ConnectSendError::InvalidRequest);
        };
        if !self.chats_path_active() {
            return Err(ConnectSendError::InvalidRequest);
        }
        let me = ChatId(me);
        let extra = self.session.request(RequestPurpose::SendMessage, Some(me));
        let json = send_story_music_to_saved(
            extra,
            me,
            StoryReplyTarget {
                poster_chat_id: chat_id,
                story_id,
            },
            StoryTrack {
                file_id: music.file_id.0,
                duration: music.duration,
                title: &music.title,
                performer: &music.performer,
            },
        );
        self.send_json_request(extra, &json)
    }

    /// "Add to Profile": the track joins your profile music.
    pub fn save_story_music_to_profile(
        &mut self,
        chat_id: ChatId,
        story_id: i32,
    ) -> Result<RequestId, ConnectSendError> {
        let music = self
            .story_music(chat_id, story_id)
            .ok_or(ConnectSendError::InvalidRequest)?;
        self.save_audio_to_profile(
            music.file_id,
            music.duration,
            &music.title,
            &music.performer,
            &music.file_name,
        )
    }
}
