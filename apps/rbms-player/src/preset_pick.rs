//! Which set of play settings is in use, as the charts go by: the browser takes up the set of the chart
//! the cursor stands on, so what the option panel and the PLAY menu show and change is what the chart
//! will be played on, and a chart started some other way takes up its own as it is loaded.
//!
//! What a set is and how one is picked is the configuration's ([`rbms_config::PresetOptions`]).

use rbms_config::PresetChart;
use rbms_library::SongEntry;
use rbms_model::translations::Catalog;
use rbms_render::text::language;

use crate::AppShared;
use crate::keyconfig::mode_config_key;
use crate::notify::{Level, notify_text};
use crate::text::menus::presets::PresetText;
use crate::text::notices::NoticeText;

/// What the program remembers of the sets between two charts.
#[derive(Debug, Default)]
pub(crate) struct PresetPick {
    /// The chart whose set was taken up last. A set the player picks by hand after that stands until
    /// another chart comes up.
    followed: String,
    /// The set last said to be in use, so the same one is not said for every chart.
    said: Option<usize>,
}

/// The number a chart's level starts with, or `None` for a level with none, like `？`.
pub(crate) fn level_of(level: &str) -> Option<i32> {
    let digits: String = level.trim().chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// What a set can ask of a chart of the library.
fn chart_of(song: &SongEntry) -> PresetChart<'static> {
    PresetChart { keys: mode_config_key(song.mode), bpm: song.init_bpm, level: level_of(&song.level) }
}

impl AppShared {
    /// Take up the set of `chart`, whose md5 is `md5`, when it is another chart than the one before. A
    /// replay being watched and a course being played hold options of their own, and leave the sets
    /// alone. So does a song of a match: a room's rules put into a set would stay in it.
    pub(crate) fn follow_preset(&mut self, md5: &str, chart: &PresetChart<'_>) {
        if self.config.presets.sets.is_empty() || self.replay.is_some() || self.course_run.is_some() || self.own_play_options.is_some() {
            return;
        }
        if self.preset_pick.followed == md5 || self.online.is_in_a_song() {
            return;
        }
        self.preset_pick.followed = md5.to_owned();
        if self.config.use_preset_for(chart) {
            self.rebuild_skin();
        }
    }

    /// The same for the chart at `index` of the library.
    pub(crate) fn follow_preset_of_song(&mut self, index: usize) {
        let Some((md5, chart)) =
            self.library.songs().get(index).filter(|song| song.md5 != self.preset_pick.followed).map(|song| (song.md5.clone(), chart_of(song)))
        else {
            return;
        };
        self.follow_preset(&md5, &chart);
    }

    /// Take up the set the player picked by hand. It is also what a chart no set is for is played on from
    /// then on.
    pub(crate) fn pick_preset(&mut self, set: Option<usize>) -> bool {
        self.config.presets.fallback = set;
        let moved = self.config.use_preset(set);
        if moved {
            self.rebuild_skin();
        }
        moved
    }

    /// Say which set a run is starting on, when it is another than the last one said.
    pub(crate) fn say_preset(&mut self) {
        let set = self.config.presets.in_use;
        if self.preset_pick.said != set {
            self.preset_pick.said = set;
            notify_text(Level::Info, NoticeText::PresetInUse, &[&self.preset_name(set)]);
        }
    }

    /// What `set` is called on the screens: its name, its number when it has none, or the default set's.
    pub(crate) fn preset_name(&self, set: Option<usize>) -> String {
        match set.and_then(|at| self.config.presets.sets.get(at).map(|set| (at, set))) {
            None => PresetText::Default.get(language()).to_owned(),
            Some((at, set)) if set.name.is_empty() => PresetText::Unnamed.fill(language(), &[&(at + 1)]),
            Some((_, set)) => set.name.clone(),
        }
    }
}

#[cfg(test)]
mod tests;
