//! Which clips play with sound.

use super::*;

impl InlineVideos {
    /// Whether the clip plays with sound now (a round video played once
    /// with sound, not paused).
    pub(in crate::ui) fn is_sounding(&self, key: Key) -> bool {
        self.with(|state| {
            state
                .players
                .get(&key)
                .is_some_and(|slot| slot.audio.is_heard())
        })
        .unwrap_or(false)
    }

    /// The clips that play with sound now.
    pub(in crate::ui) fn sounding(&self) -> Vec<Key> {
        self.with(|state| {
            let heard = |(key, slot): (&Key, &Slot)| slot.audio.is_heard().then_some(*key);
            state.players.iter().filter_map(heard).collect()
        })
        .unwrap_or_default()
    }

    /// Whether the clip has its sound on and stands paused.
    pub(in crate::ui) fn is_sound_paused(&self, key: Key) -> bool {
        self.with(|state| {
            state
                .players
                .get(&key)
                .is_some_and(|slot| matches!(slot.audio, Audio::Sounding { paused: true }))
        })
        .unwrap_or(false)
    }

    /// Whether any clip plays with sound now.
    pub(in crate::ui) fn any_sounding(&self) -> bool {
        self.with(|state| state.players.values().any(|slot| slot.audio.is_heard()))
            .unwrap_or(false)
    }
}
