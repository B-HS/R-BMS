//! The screens following the match: opening the song everyone is to play, and noticing that the
//! player has left it.
//!
//! A song of a room is opened over the ONLINE MATCH screen, so whichever way it ends its last screen
//! goes back there. The rules of the room are in force from when it is opened until its last screen
//! is left; the settings file is never written with them.

use super::Step;
use super::rules::OwnSettings;
use crate::stage::online::OnlineState;
use crate::stage::{LoadingState, Stage, StageId, Transition};
use crate::{App, AppShared, Config};
use rbms_match::ClientMessage;

/// Whether a screen is one the player can be taken from when the room starts its song: nothing is
/// being played, read or scanned on it.
fn can_be_left(stage: StageId) -> bool {
    !matches!(stage, StageId::Loading | StageId::Play | StageId::Decide | StageId::Practice | StageId::LayoutPick | StageId::CourseResult)
}

/// Whether a screen is one a song goes through once it has been opened.
fn plays_a_song(stage: StageId) -> bool {
    matches!(stage, StageId::Loading | StageId::Play | StageId::Result)
}

impl App {
    /// Open the song the room has asked for, and take note when the player is on none of its screens
    /// any more. Called once a frame, after the screen has had its update.
    pub(crate) fn follow_match(&mut self) {
        let stage = self.stage.id();
        if !plays_a_song(stage) {
            self.shared.leave_the_match_song();
        }
        if std::mem::take(&mut self.shared.online.found_players) && stage == StageId::Select {
            self.switch(Transition::Open(OnlineState::stage()));
        }
        let is_ordered = self.shared.online.song.as_ref().is_some_and(|song| song.step == Step::Ordered);
        if !is_ordered {
            return;
        }
        let index = self.shared.online.song.as_ref().and_then(|song| self.shared.library.indices_for_md5(&song.order.chart.md5).first().copied());
        let Some(index) = index.filter(|_| can_be_left(stage)) else {
            self.shared.online.could_not_load();
            return;
        };
        self.go_back_to_the_room();
        self.shared.begin_the_match_song(index);
        self.switch(Transition::Open(Stage::Loading(LoadingState::song(index))));
    }

    /// Leave whatever is open over the ONLINE MATCH screen, and open that screen over the song list
    /// when it is not.
    fn go_back_to_the_room(&mut self) {
        while !matches!(self.stage.id(), StageId::Online | StageId::Select) {
            let back = if self.stage.id() == StageId::Result { self.shared.leave_play() } else { Transition::Back };
            self.switch(back);
        }
        self.shared.leave_the_match_song();
        if self.stage.id() == StageId::Select {
            self.switch(Transition::Open(OnlineState::stage()));
        }
    }
}

impl AppShared {
    /// Have the chart at `index` be the room's song: the set of play settings the player has for the chart
    /// is taken up, the room's rules are in force over it, and RANDOM is laid out from the room's seed
    /// when the rules share it.
    fn begin_the_match_song(&mut self, index: usize) {
        self.save_settings();
        self.end_replay();
        self.release_play_audio();
        self.follow_preset_of_song(index);
        let Some(song) = self.online.song.as_mut() else {
            return;
        };
        song.step = Step::Loading;
        let (rules, seed) = (song.order.rules, song.order.seed);
        self.retry_seed = rules.shared_random.then_some(u64::from(seed));
        self.practice_requested = false;
        self.autoplay_once = false;
        self.online.own_settings = Some(OwnSettings::give_way_to(&rules, &mut self.config));
        if let Some(song) = self.library.songs().get(index) {
            self.chart_path = song.path.to_string_lossy().into_owned();
        }
    }

    /// The player is on none of the song's screens: put their settings back, and tell the server when
    /// the song was left before it was over.
    fn leave_the_match_song(&mut self) {
        if let Some(own) = self.online.own_settings.take() {
            own.put_back_into(&mut self.config);
        }
        match self.online.song.as_ref().map(|song| song.step) {
            Some(Step::Loading) => self.online.could_not_load(),
            Some(Step::Loaded | Step::Playing) => self.online.run_ended(None),
            _ => {}
        }
    }

    /// Write the player's own settings into `config`, in the place of the ones the room's rules put
    /// there.
    pub(crate) fn put_own_match_settings_into(&self, config: &mut Config) {
        if let Some(own) = &self.online.own_settings {
            own.put_back_into(config);
        }
    }
}

impl super::OnlineMatch {
    fn could_not_load(&mut self) {
        let Some(song) = self.song.as_mut() else {
            return;
        };
        song.step = Step::Out;
        let message = ClientMessage::LoadFailed { play: song.order.play };
        self.say(message);
    }
}
