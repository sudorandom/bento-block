//! Cozy 4-track lo-fi chiptune BGM switcher and tactile SFX mixer (18157 Hz mono).

use agb::fixnum::num;
use agb::sound::mixer::{ChannelId, Frequency, Mixer, MixerController, SoundChannel, SoundData};
use block_core::BGM_TRACK_COUNT;

use crate::assets;

fn track_data(track: u8) -> SoundData {
    match track % BGM_TRACK_COUNT {
        0 => assets::BGM_SUNBEAM,
        1 => assets::BGM_MATCHA,
        2 => assets::BGM_MOONLIT,
        _ => assets::BGM_PEBBLE,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    Move,
    Switch,
    Place,
    Invalid,
    Clear1,
    ClearMulti,
    AllClear,
    GameOver,
}

pub struct AudioPlayer<'gba> {
    mixer: Mixer<'gba>,
    bgm_channel: Option<ChannelId>,
    pub current_track: u8,
    pub bgm_muted: bool,
    pub sfx_muted: bool,
}

impl<'gba> AudioPlayer<'gba> {
    pub fn new(
        controller: &'gba mut MixerController,
        track: u8,
        bgm_muted: bool,
        sfx_muted: bool,
    ) -> Self {
        let mixer = controller.mixer(Frequency::Hz18157);
        let mut player = Self {
            mixer,
            bgm_channel: None,
            current_track: track % BGM_TRACK_COUNT,
            bgm_muted,
            sfx_muted,
        };
        if !bgm_muted {
            player.start_current_track();
        }
        player
    }

    fn stop_bgm_channel(&mut self) {
        if let Some(id) = self.bgm_channel.take() {
            if let Some(ch) = self.mixer.channel(&id) {
                ch.stop();
            }
        }
    }

    fn start_current_track(&mut self) {
        if self.bgm_muted {
            return;
        }
        self.stop_bgm_channel();
        let mut ch = SoundChannel::new_high_priority(track_data(self.current_track));
        // WAVs are normalized to 0.90 peak for full 8-bit PCM resolution, then scaled softly here.
        ch.should_loop().volume(num!(0.38));
        self.bgm_channel = self.mixer.play_sound(ch);
    }

    /// Temporarily silences BGM (e.g. during the Game Over cadence) without changing mute settings.
    pub fn pause_bgm(&mut self) {
        self.stop_bgm_channel();
    }

    /// Resumes the selected BGM track if not muted (e.g. leaving Game Over).
    pub fn resume_bgm(&mut self) {
        if !self.bgm_muted && self.bgm_channel.is_none() {
            self.start_current_track();
        }
    }

    /// Switches to a specific track (`0..BGM_TRACK_COUNT`) and unmutes BGM.
    pub fn select_track(&mut self, track: u8) {
        let next = track % BGM_TRACK_COUNT;
        let changed = next != self.current_track || self.bgm_muted || self.bgm_channel.is_none();
        self.current_track = next;
        self.bgm_muted = false;
        if changed {
            self.start_current_track();
        }
    }

    /// Mutes or unmutes BGM while keeping `current_track`.
    pub fn set_bgm_muted(&mut self, muted: bool) {
        self.bgm_muted = muted;
        if muted {
            self.stop_bgm_channel();
        } else {
            self.start_current_track();
        }
    }

    /// Steps through `[SUNBEAM, MATCHA, MOONLIT, PEBBLE, OFF]` in direction `dir` (+1 or -1).
    /// Returns `(new_track, new_muted)`.
    pub fn step_menu_bgm(&mut self, dir: i8) -> (u8, bool) {
        let total_states = (BGM_TRACK_COUNT as i8) + 1; // 0..3 = tracks, 4 = OFF
        let cur_state = if self.bgm_muted {
            BGM_TRACK_COUNT as i8
        } else {
            self.current_track as i8
        };
        let next_state = (cur_state + dir).rem_euclid(total_states);
        if next_state == BGM_TRACK_COUNT as i8 {
            self.set_bgm_muted(true);
        } else {
            self.select_track(next_state as u8);
        }
        (self.current_track, self.bgm_muted)
    }

    /// Live in-game track cycle (`SELECT`): moves to the next track (or unmutes to current track if muted).
    pub fn next_live_track(&mut self) -> (u8, bool) {
        if self.bgm_muted {
            self.select_track(self.current_track);
        } else {
            self.select_track((self.current_track + 1) % BGM_TRACK_COUNT);
        }
        (self.current_track, self.bgm_muted)
    }

    pub fn set_sfx_muted(&mut self, muted: bool) {
        self.sfx_muted = muted;
    }

    pub fn play_sfx(&mut self, sfx: Sfx) {
        if self.sfx_muted {
            return;
        }
        let (data, vol): (SoundData, agb::fixnum::Num<i16, 8>) = match sfx {
            Sfx::Move => (assets::SFX_MOVE, num!(0.55)),
            Sfx::Switch => (assets::SFX_SWITCH, num!(0.65)),
            Sfx::Place => (assets::SFX_PLACE, num!(0.80)),
            Sfx::Invalid => (assets::SFX_INVALID, num!(0.65)),
            Sfx::Clear1 => (assets::SFX_CLEAR1, num!(0.85)),
            Sfx::ClearMulti => (assets::SFX_CLEAR_MULTI, num!(0.90)),
            Sfx::AllClear => (assets::SFX_ALL_CLEAR, num!(0.95)),
            Sfx::GameOver => (assets::SFX_GAMEOVER, num!(0.85)),
        };

        let mut ch = SoundChannel::new(data);
        ch.volume(vol);
        let _ = self.mixer.play_sound(ch);
    }

    /// Mixes audio for the current frame. Must be called once per frame before `frame.commit()`.
    pub fn frame(&mut self) {
        self.mixer.frame();
    }
}
