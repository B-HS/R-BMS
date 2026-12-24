//! What single charts are played with in place of the settings: the scroll speed and the judge offset
//! a player left a chart with, kept under the chart and taken up again the next time it is played.
//!
//! The SPEED PER CHART and OFFSET PER CHART rows turn it on, each for its half. While a row is off a run
//! reads and moves the settings, as it always did. While it is on, a run starts on the settings with the
//! chart's own values laid over them, and what the player moves during it is the chart's and not the
//! settings'. So the order is: what this chart remembers, then the settings.
//!
//! The screens of a run read the settings, so the settings hold the chart's values for as long as the
//! chart is on, the way they hold a watched replay's options ([`crate::app_play::OwnPlayOptions`]). The
//! player's own are kept beside them, written to the settings file meanwhile, and put back when the
//! chart is left ([`AppShared::settle_chart_values`]).
//!
//! The speed goes with the lane cover, since a speed is read under the cover it was chosen with: the two
//! are one choice. The offset is kept as how far the chart is from the JUDGE OFFSET, so an offset set
//! again for a new pair of headphones carries over to every chart.
//!
//! A chart left on what the settings say remembers nothing. That is how it is made to forget: put the
//! speed or the offset back to the settings' and leave.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rbms_config::{
    Config, DURATION_MAX_MS, DURATION_MIN_MS, HISPEED_MAX, HISPEED_MIN, JUDGE_OFFSET_MAX_MS, JUDGE_OFFSET_MIN_MS, LANE_SHADE_MAX, LANE_SHADE_MIN, PlayOptions,
    green_of_duration,
};
use rbms_store::write_atomic;
use serde::{Deserialize, Serialize};

use crate::AppShared;
use crate::notify::{Level, notify_text};
use crate::text::notices::NoticeText;

/// The file the charts' values are kept in, beside the settings file.
pub(crate) const CHART_MEMORY_FILE: &str = "chart_memory.ron";

/// How far apart two scroll speeds have to be to be two: well under the finest step one is moved by.
const SAME_SPEED: f64 = 1e-6;

/// How a chart is scrolled: the speed, the travel time that stands in for it while a green number is
/// kept, and the lane cover it was chosen under.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ChartSpeed {
    hispeed: f64,
    duration_ms: i32,
    cover: f32,
    enable_cover: bool,
}

impl Default for ChartSpeed {
    fn default() -> ChartSpeed {
        ChartSpeed::of(&PlayOptions::default())
    }
}

impl ChartSpeed {
    fn of(play: &PlayOptions) -> ChartSpeed {
        ChartSpeed { hispeed: play.hispeed, duration_ms: play.duration_ms, cover: play.cover, enable_cover: play.enable_cover }
    }

    /// Write it into `play`, held to the ranges the rows of the settings declare: the file it came from
    /// may have been written by hand.
    fn put_into(self, play: &mut PlayOptions) {
        play.hispeed = if self.hispeed.is_finite() { self.hispeed.clamp(HISPEED_MIN, HISPEED_MAX) } else { play.hispeed };
        play.duration_ms = self.duration_ms.clamp(DURATION_MIN_MS, DURATION_MAX_MS);
        play.cover = if self.cover.is_finite() { self.cover.clamp(LANE_SHADE_MIN, LANE_SHADE_MAX) } else { play.cover };
        play.enable_cover = self.enable_cover;
    }

    /// Whether `play` scrolls as this does. A run that keeps its green number works its speed out of the
    /// travel time for every chart, so there the travel time is what was chosen and the speed is not.
    fn is_what_holds(self, play: &PlayOptions) -> bool {
        let chosen = if play.keep_green_number { self.duration_ms == play.duration_ms } else { (self.hispeed - play.hispeed).abs() < SAME_SPEED };
        chosen && self.cover == play.cover && self.enable_cover == play.enable_cover
    }
}

/// What one chart remembers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct ChartValues {
    speed: Option<ChartSpeed>,
    /// How many milliseconds the chart is played away from the JUDGE OFFSET.
    offset_ms: Option<i32>,
}

/// The file as it is written.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct StoredMemory {
    charts: BTreeMap<String, ChartValues>,
}

/// The settings a chart's own values stand in place of while the chart is on. A half is `None` when its
/// row is off, and the run moves the settings themselves there.
#[derive(Debug, Clone, PartialEq)]
struct StandingIn {
    md5: String,
    speed: Option<ChartSpeed>,
    offset_ms: Option<i32>,
    /// What the chart's own offset was held to, when the end of the row's range cut it short. Left there,
    /// the chart keeps the distance it had.
    cut_short_at_ms: Option<i32>,
}

/// The values of every chart that remembers any, and the chart they are in force for.
#[derive(Debug, Default)]
pub(crate) struct ChartMemory {
    path: PathBuf,
    /// Ordered so the file reads the same twice running.
    charts: BTreeMap<String, ChartValues>,
    standing_in: Option<StandingIn>,
    /// The chart whose values were last said on the screen, so starting it over does not say them again.
    said_of: String,
}

impl ChartMemory {
    /// The memory kept beside the settings file at `settings_path`. A file that is not there is an empty
    /// one. A file that cannot be read is set aside under another name, reported, and treated the same.
    pub(crate) fn beside(settings_path: &Path) -> ChartMemory {
        let path = settings_path.parent().map_or_else(|| PathBuf::from(CHART_MEMORY_FILE), |dir| dir.join(CHART_MEMORY_FILE));
        let Ok(text) = std::fs::read_to_string(&path) else {
            return ChartMemory { path, ..ChartMemory::default() };
        };
        let charts = match ron::from_str::<StoredMemory>(&text) {
            Ok(stored) => stored.charts,
            Err(error) => {
                notify_text(Level::Warn, NoticeText::ChartMemoryNotLoaded, &[&error]);
                let _ = std::fs::rename(&path, path.with_extension("ron.bad"));
                BTreeMap::new()
            }
        };
        ChartMemory { path, charts, ..ChartMemory::default() }
    }

    /// Write every chart's values out, saying so when that failed.
    fn save(&self) {
        let stored = StoredMemory { charts: self.charts.clone() };
        let written = ron::ser::to_string_pretty(&stored, ron::ser::PrettyConfig::default())
            .map_err(|error| error.to_string())
            .and_then(|text| write_atomic(&self.path, &text).map_err(|error| error.to_string()));
        if let Err(error) = written {
            notify_text(Level::Error, NoticeText::ChartMemorySaveFailed, &[&error]);
        }
    }

    /// Put the player's own settings into `config` where the chart in hand has its values there.
    pub(crate) fn put_settings_back_into(&self, config: &mut Config) {
        let Some(own) = &self.standing_in else {
            return;
        };
        if let Some(speed) = own.speed {
            speed.put_into(&mut config.play);
        }
        if let Some(offset_ms) = own.offset_ms {
            config.judge.offset_ms = offset_ms;
        }
    }

    /// Whether a chart's values stand in the settings right now.
    pub(crate) fn is_standing_in(&self) -> bool {
        self.standing_in.is_some()
    }

    /// Have `config` hold what the chart of `md5` remembers, for the halves `speed` and `offset` turn on.
    fn take_up(&mut self, config: &mut Config, md5: &str, speed: bool, offset: bool) -> ChartValues {
        let remembered = self.charts.get(md5).copied().unwrap_or_default();
        let taken = ChartValues { speed: remembered.speed.filter(|_| speed), offset_ms: remembered.offset_ms.filter(|_| offset) };
        let asked_ms = config.judge.offset_ms.saturating_add(taken.offset_ms.unwrap_or_default());
        let held_ms = asked_ms.clamp(JUDGE_OFFSET_MIN_MS, JUDGE_OFFSET_MAX_MS);
        self.standing_in = Some(StandingIn {
            md5: md5.to_string(),
            speed: speed.then(|| ChartSpeed::of(&config.play)),
            offset_ms: offset.then_some(config.judge.offset_ms),
            cut_short_at_ms: (held_ms != asked_ms).then_some(held_ms),
        });
        if let Some(speed) = taken.speed {
            speed.put_into(&mut config.play);
        }
        if taken.offset_ms.is_some() {
            config.judge.offset_ms = held_ms;
        }
        taken
    }

    /// Let the chart in hand go: what `config` holds is the chart's where it is not the settings', the
    /// settings are put back into `config`, and the answer is whether what the chart remembers changed.
    fn settle(&mut self, config: &mut Config) -> bool {
        let Some(own) = self.standing_in.clone() else {
            return false;
        };
        let was = self.charts.get(&own.md5).copied().unwrap_or_default();
        let now = ChartValues {
            speed: own.speed.map_or(was.speed, |settings| (!settings.is_what_holds(&config.play)).then(|| ChartSpeed::of(&config.play))),
            offset_ms: match own.offset_ms {
                Some(settings) if own.cut_short_at_ms != Some(config.judge.offset_ms) => Some(config.judge.offset_ms - settings).filter(|by_ms| *by_ms != 0),
                _ => was.offset_ms,
            },
        };
        self.put_settings_back_into(config);
        self.standing_in = None;
        if now == was {
            return false;
        }
        if now == ChartValues::default() {
            self.charts.remove(&own.md5);
        } else {
            self.charts.insert(own.md5, now);
        }
        true
    }

    /// How many charts remember something.
    #[cfg(test)]
    fn len(&self) -> usize {
        self.charts.len()
    }
}

/// How the values a chart is about to be played with read on the screen: the figures `config` holds, for
/// the halves that came from the chart.
fn said(config: &Config, taken: ChartValues) -> String {
    let speed = taken.speed.map(|_| match config.play.keep_green_number {
        true => format!("GREEN NUMBER {}", green_of_duration(config.play.duration_ms)),
        false => format!("HI-SPEED {:.2}", config.play.hispeed),
    });
    let offset = taken.offset_ms.map(|by_ms| format!("OFFSET {by_ms:+} MS"));
    [speed, offset].into_iter().flatten().collect::<Vec<_>>().join("  ")
}

impl AppShared {
    /// Have the settings hold what the chart of `md5` remembers, for a run of it that is being loaded,
    /// and say so the first time. The chart that was on before has to have been let go
    /// ([`AppShared::settle_chart_values`]).
    ///
    /// A replay being watched is judged at the offset it was recorded at, so it takes the speed alone. A
    /// course that locks the speed plays every stage on the speed the settings hold.
    pub(crate) fn take_up_chart_values(&mut self, md5: &str) {
        let speed = self.config.play.speed_per_chart && !self.course_locks_speed();
        let offset = self.config.play.offset_per_chart && self.replay.is_none();
        if md5.is_empty() || !(speed || offset) {
            return;
        }
        let taken = self.chart_memory.take_up(&mut self.config, md5, speed, offset);
        let line = said(&self.config, taken);
        if !line.is_empty() && self.chart_memory.said_of != md5 {
            notify_text(Level::Info, NoticeText::ChartValuesTaken, &[&line]);
            self.chart_memory.said_of = md5.to_string();
        }
    }

    /// The chart in hand is left: keep what it was left on when that is not what the settings say, and
    /// put the player's own settings back. Nothing happens when no chart's values are in force.
    pub(crate) fn settle_chart_values(&mut self) {
        if self.chart_memory.settle(&mut self.config) {
            self.chart_memory.save();
        }
    }
}

#[cfg(test)]
mod tests;
