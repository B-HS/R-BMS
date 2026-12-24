//! Sets of play settings a player switches between: the scroll speed, the lane shades, the gauge and the
//! arrangement under one name, picked by the kind of chart that is up.
//!
//! The configuration's own play options are always the ones in use. A set is where they are put aside
//! while another is in use: taking one up writes the options in use back to the set they came from and
//! the set's into the options ([`Config::use_preset`]). So whatever moves a setting, on whichever screen,
//! moves the set in use, and a build that knows nothing of sets reads and writes the options in use.
//!
//! The settings a player had before making any set are a set too, without a name or a condition: the
//! default one, which `None` stands for wherever a set is named by its place.
//!
//! The first set whose conditions a chart meets is the chart's. A set with no condition is never picked
//! by itself. Charts that meet none are played on the fallback, which the player chooses and which is the
//! default set until then.

use rbms_chart::shuffle::NoteOption;
use rbms_judge::GaugeKind;
use serde::{Deserialize, Serialize};

use crate::options::{FixHiSpeed, LaneOption};
use crate::schema::{Config, DURATION_MAX_MS, DURATION_MIN_MS, HISPEED_MAX, HISPEED_MIN, LANE_SHADE_MAX, LANE_SHADE_MIN, PlayOptions};

pub use code::{PresetCodeError, preset_from_code};

mod code;

/// How many sets a player can keep beside the default one, and how many characters a name can have.
pub const PRESET_COUNT_MAX: usize = 20;
pub const PRESET_NAME_CHARS: usize = 24;

/// The key modes a set can ask for, as the lanes' rows of the key config name them. The empty one asks
/// for none.
pub const PRESET_KEYS: [&str; 6] = ["", "5K", "7K", "9K", "10K", "14K"];

/// The highest tempo and the highest level a condition can name. A range that reaches one has no upper
/// end.
pub const PRESET_BPM_MAX: i32 = 999;
pub const PRESET_LEVEL_MAX: i32 = 99;

/// The settings a set holds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PresetValues {
    pub hispeed: f64,
    pub constant_speed: bool,
    #[serde(with = "crate::options::fix_hispeed_token")]
    pub fix_hispeed: FixHiSpeed,
    pub keep_green_number: bool,
    pub duration_ms: i32,
    pub cover: f32,
    pub enable_cover: bool,
    pub lift: f32,
    pub enable_lift: bool,
    pub hidden: f32,
    pub enable_hidden: bool,
    #[serde(with = "crate::schema::gauge_kind_token")]
    pub gauge: GaugeKind,
    #[serde(with = "crate::schema::note_option_token")]
    pub random: NoteOption,
    #[serde(with = "crate::options::lane_option_token")]
    pub lane_option: LaneOption,
}

impl Default for PresetValues {
    fn default() -> PresetValues {
        PresetValues::of(&PlayOptions::default())
    }
}

impl PresetValues {
    /// The settings as `play` holds them.
    pub fn of(play: &PlayOptions) -> PresetValues {
        PresetValues {
            hispeed: play.hispeed,
            constant_speed: play.constant_speed,
            fix_hispeed: play.fix_hispeed,
            keep_green_number: play.keep_green_number,
            duration_ms: play.duration_ms,
            cover: play.cover,
            enable_cover: play.enable_cover,
            lift: play.lift,
            enable_lift: play.enable_lift,
            hidden: play.hidden,
            enable_hidden: play.enable_hidden,
            gauge: play.gauge,
            random: play.random,
            lane_option: play.lane_option,
        }
    }

    /// Write the settings into `play`.
    pub fn put_into(self, play: &mut PlayOptions) {
        play.hispeed = self.hispeed;
        play.constant_speed = self.constant_speed;
        play.fix_hispeed = self.fix_hispeed;
        play.keep_green_number = self.keep_green_number;
        play.duration_ms = self.duration_ms;
        play.cover = self.cover;
        play.enable_cover = self.enable_cover;
        play.lift = self.lift;
        play.enable_lift = self.enable_lift;
        play.hidden = self.hidden;
        play.enable_hidden = self.enable_hidden;
        play.gauge = self.gauge;
        play.random = self.random;
        play.lane_option = self.lane_option;
    }

    fn sanitise(&mut self) {
        let shade = |share: f32| if share.is_finite() { share.clamp(LANE_SHADE_MIN, LANE_SHADE_MAX) } else { LANE_SHADE_MIN };
        self.hispeed = if self.hispeed.is_finite() { self.hispeed.clamp(HISPEED_MIN, HISPEED_MAX) } else { PresetValues::default().hispeed };
        self.duration_ms = self.duration_ms.clamp(DURATION_MIN_MS, DURATION_MAX_MS);
        self.cover = shade(self.cover);
        self.lift = shade(self.lift);
        self.hidden = shade(self.hidden);
    }
}

/// What a chart is, as far as a set can ask.
#[derive(Clone, Debug, PartialEq)]
pub struct PresetChart<'a> {
    /// Its key mode, as [`PRESET_KEYS`] writes one.
    pub keys: &'a str,
    /// The tempo it starts at.
    pub bpm: f64,
    /// Its level, or `None` for a chart that states none a number can be read from.
    pub level: Option<i32>,
}

/// One set: its name, the charts it is for, and its settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preset {
    pub name: String,
    /// The key mode it is for, or nothing for any.
    pub keys: String,
    pub bpm_from: i32,
    pub bpm_to: i32,
    pub level_from: i32,
    pub level_to: i32,
    /// Its settings while another set is in use. While this one is, they are the play options.
    pub values: PresetValues,
}

impl Default for Preset {
    fn default() -> Preset {
        Preset {
            name: String::new(),
            keys: String::new(),
            bpm_from: 0,
            bpm_to: PRESET_BPM_MAX,
            level_from: 0,
            level_to: PRESET_LEVEL_MAX,
            values: PresetValues::default(),
        }
    }
}

impl Preset {
    /// Whether the set asks for a tempo.
    pub fn asks_for_a_tempo(&self) -> bool {
        self.bpm_from > 0 || self.bpm_to < PRESET_BPM_MAX
    }

    /// Whether the set asks for a level.
    pub fn asks_for_a_level(&self) -> bool {
        self.level_from > 0 || self.level_to < PRESET_LEVEL_MAX
    }

    /// Whether the set asks for anything of a chart.
    pub fn has_a_condition(&self) -> bool {
        !self.keys.is_empty() || self.asks_for_a_tempo() || self.asks_for_a_level()
    }

    /// Whether `chart` is all the set asks for. A set that asks for nothing is no chart's.
    pub fn is_for(&self, chart: &PresetChart<'_>) -> bool {
        let tempo = chart.bpm >= f64::from(self.bpm_from) && (self.bpm_to >= PRESET_BPM_MAX || chart.bpm <= f64::from(self.bpm_to));
        let level = chart.level.is_some_and(|level| level >= self.level_from && (self.level_to >= PRESET_LEVEL_MAX || level <= self.level_to));
        self.has_a_condition()
            && (self.keys.is_empty() || self.keys == chart.keys)
            && (tempo || !self.asks_for_a_tempo())
            && (level || !self.asks_for_a_level())
    }

    fn sanitise(&mut self) {
        self.name = self.name.trim().chars().filter(|letter| !letter.is_control()).take(PRESET_NAME_CHARS).collect();
        if !PRESET_KEYS.contains(&self.keys.as_str()) {
            self.keys.clear();
        }
        self.bpm_to = self.bpm_to.clamp(0, PRESET_BPM_MAX);
        self.bpm_from = self.bpm_from.clamp(0, self.bpm_to);
        self.level_to = self.level_to.clamp(0, PRESET_LEVEL_MAX);
        self.level_from = self.level_from.clamp(0, self.level_to);
        self.values.sanitise();
    }
}

/// Every set a player made, and which one is in use.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PresetOptions {
    /// The sets, in the order a chart is held against them.
    pub sets: Vec<Preset>,
    /// The set in use, or `None` for the default one.
    pub in_use: Option<usize>,
    /// The set for the charts no set is for, or `None` for the default one.
    pub fallback: Option<usize>,
    /// The default set's settings while another is in use.
    pub default_values: PresetValues,
}

impl PresetOptions {
    /// The set a chart is played on.
    pub fn set_for(&self, chart: &PresetChart<'_>) -> Option<usize> {
        self.sets.iter().position(|set| set.is_for(chart)).or(self.fallback)
    }

    /// Hold every figure to its range and drop what names a set that is not there.
    pub fn sanitise(&mut self) {
        self.sets.truncate(PRESET_COUNT_MAX);
        self.sets.iter_mut().for_each(Preset::sanitise);
        self.default_values.sanitise();
        let there = |at: &usize| *at < self.sets.len();
        self.in_use = self.in_use.filter(there);
        self.fallback = self.fallback.filter(there);
    }

    /// The place of the settings of `set` while it is not in use.
    fn put_aside(&mut self, set: Option<usize>) -> &mut PresetValues {
        match set.filter(|at| *at < self.sets.len()) {
            Some(at) => &mut self.sets[at].values,
            None => &mut self.default_values,
        }
    }
}

impl Config {
    /// The settings of `set`, wherever they are right now.
    pub fn preset_values(&self, set: Option<usize>) -> PresetValues {
        if set == self.presets.in_use {
            return PresetValues::of(&self.play);
        }
        set.and_then(|at| self.presets.sets.get(at)).map_or(self.presets.default_values, |set| set.values)
    }

    /// Take `set` up, and answer whether that was another than the one in use.
    pub fn use_preset(&mut self, set: Option<usize>) -> bool {
        let set = set.filter(|at| *at < self.presets.sets.len());
        if set == self.presets.in_use {
            return false;
        }
        *self.presets.put_aside(self.presets.in_use) = PresetValues::of(&self.play);
        self.preset_values(set).put_into(&mut self.play);
        self.presets.in_use = set;
        true
    }

    /// Take up the set `chart` is played on, and answer whether that was another than the one in use.
    pub fn use_preset_for(&mut self, chart: &PresetChart<'_>) -> bool {
        self.use_preset(self.presets.set_for(chart))
    }

    /// Add `set` after the others, and answer its place, or `None` when there is no room for another.
    pub fn add_preset(&mut self, mut set: Preset) -> Option<usize> {
        if self.presets.sets.len() >= PRESET_COUNT_MAX {
            return None;
        }
        set.sanitise();
        self.presets.sets.push(set);
        Some(self.presets.sets.len() - 1)
    }

    /// Delete the set at `at`. A player it was in use for goes on with the fallback, or with the default
    /// set when it was the fallback too.
    pub fn remove_preset(&mut self, at: usize) {
        if at >= self.presets.sets.len() {
            return;
        }
        let moved = |place: Option<usize>| place.filter(|place| *place != at).map(|place| if place > at { place - 1 } else { place });
        if self.presets.in_use == Some(at) {
            self.use_preset(self.presets.fallback.filter(|fallback| *fallback != at));
        }
        self.presets.sets.remove(at);
        self.presets.in_use = moved(self.presets.in_use);
        self.presets.fallback = moved(self.presets.fallback);
    }

    /// Exchange the set at `at` with the one before or after it, and answer the place it has then.
    pub fn move_preset(&mut self, at: usize, later: bool) -> usize {
        let to = if later { at + 1 } else { at.wrapping_sub(1) };
        if at.max(to) >= self.presets.sets.len() {
            return at;
        }
        self.presets.sets.swap(at, to);
        for place in [&mut self.presets.in_use, &mut self.presets.fallback].into_iter().flatten() {
            *place = match *place {
                place if place == at => to,
                place if place == to => at,
                place => place,
            };
        }
        to
    }

    /// The sets as they are kept when the play options are about to be replaced by ones from somewhere that
    /// knows nothing of sets: every set holds its own settings, and the options to come are the default
    /// set's.
    pub fn presets_without_the_options(&self) -> PresetOptions {
        let mut kept = self.clone();
        kept.use_preset(None);
        kept.presets
    }
}

#[cfg(test)]
mod tests;
