//! Playing every chart about equally loud (the VOLUME MATCH row).
//!
//! How loud a chart is on the whole is worked out while its sounds are read in, by the threads that read
//! them ([`rbms_audio::SoundEnergy`]), and is known before its first note. It is kept under the chart in a
//! file of its own, so a chart is measured the first time it is played with the row on and never again.
//! Nothing is measured while the song folders are scanned, and nothing at all while the row is off.
//!
//! Only the sounds of the chart are moved, as a gain on each as it begins. The volumes the player set, the
//! chart's own `#VOLWAV` and the system sounds stand as they are, and a chart played with the row off sounds
//! as its author mixed it.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use rbms_audio::{SoundEnergy, mixed_loudness};
use rbms_play::Player;
use rbms_store::write_atomic;
use serde::{Deserialize, Serialize};

use crate::AppShared;

/// The file the loudness of charts is kept in, beside the settings file. All of it can be worked out again.
pub(crate) const CHART_LOUDNESS_FILE: &str = "chart_loudness.ron";

/// The loudness every chart is brought to, in LUFS: a little under where charts mostly are, so few have to
/// be turned up, and turning one up is what runs into the limiter.
const TARGET_LUFS: f32 = -14.0;

/// How far a chart is turned down and up at most. A chart of a few quiet sounds is meant to be quiet.
const DOWN_AT_MOST_DB: f32 = -12.0;
const UP_AT_MOST_DB: f32 = 6.0;

const DB_PER_DECADE: f32 = 20.0;

/// The gain of a chart that plays as its author mixed it.
pub(crate) const ORIGINAL_LEVEL: f32 = 1.0;

/// How long past its last note a chart is run for the sounds it begins.
const LAST_SOUND_TAIL_US: i64 = 1_000_000;

/// The gain that brings a chart of `lufs` to the loudness of every other.
fn matched_level(lufs: f32) -> f32 {
    10f32.powf((TARGET_LUFS - lufs).clamp(DOWN_AT_MOST_DB, UP_AT_MOST_DB) / DB_PER_DECADE)
}

/// What is kept of the charts that have been measured, by the hash of the chart file: how loud its sounds
/// are together in LUFS, before its `#VOLWAV`.
#[derive(Debug, Default)]
pub(crate) struct ChartLoudness {
    path: PathBuf,
    charts: BTreeMap<String, f32>,
}

/// The file as it is written.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct StoredLoudness {
    charts: BTreeMap<String, f32>,
}

impl ChartLoudness {
    /// What was kept beside the settings file at `settings_path`. A file that cannot be read is an empty
    /// one: the charts are measured again as they are played.
    pub(crate) fn beside(settings_path: &Path) -> ChartLoudness {
        let path = settings_path.with_file_name(CHART_LOUDNESS_FILE);
        let stored: StoredLoudness = std::fs::read_to_string(&path).ok().and_then(|text| ron::from_str(&text).ok()).unwrap_or_default();
        ChartLoudness { path, charts: stored.charts.into_iter().filter(|(_, lufs)| lufs.is_finite()).collect() }
    }

    fn keep(&mut self, md5: String, lufs: f32) {
        self.charts.insert(md5, lufs);
        let stored = StoredLoudness { charts: std::mem::take(&mut self.charts) };
        let written = ron::to_string(&stored).map_err(|error| error.to_string());
        self.charts = stored.charts;
        if let Err(error) = written.and_then(|text| write_atomic(&self.path, &text).map_err(|error| error.to_string())) {
            println!("the loudness of charts was not kept: {error}");
        }
    }
}

/// A chart that is being measured while its sounds are read in: when each of them begins, and the ones that
/// have come in.
pub(crate) struct Measuring {
    md5: String,
    volwav: f32,
    plays: Vec<(i64, u32)>,
    sounds: HashMap<u32, SoundEnergy>,
}

impl Measuring {
    fn new(md5: &str, volwav: f32, model: &rbms_model::Model) -> Measuring {
        let mut plays = Vec::new();
        let mut player = Player::new(model.clone(), true);
        let end = player.last_time_us() + LAST_SOUND_TAIL_US;
        player.update_schedule(end, |event| plays.extend(u32::try_from(event.wav).ok().map(|wav| (event.at_us, wav))));
        Measuring { md5: md5.to_owned(), volwav, plays, sounds: HashMap::new() }
    }

    /// Take in what was measured of one sound.
    pub(crate) fn take(&mut self, wav: u32, energy: SoundEnergy) {
        self.sounds.insert(wav, energy);
    }
}

/// The level of a chart whose sounds are `lufs` together and whose author turned them all by `volwav`.
fn level_with(lufs: f32, volwav: f32) -> f32 {
    matched_level(lufs + DB_PER_DECADE * volwav.max(f32::MIN_POSITIVE).log10())
}

impl AppShared {
    /// Set the level the chart about to be read is played at. Answers what is to be measured while its
    /// sounds come in when it takes that to know: the row is on and the chart has not been measured.
    pub(crate) fn level_of_chart(&mut self, md5: &str, volwav: f32, model: &rbms_model::Model) -> Option<Measuring> {
        self.chart_level = ORIGINAL_LEVEL;
        if !self.config.audio.volume_match {
            return None;
        }
        match self.chart_loudness.charts.get(md5) {
            Some(lufs) => {
                self.chart_level = level_with(*lufs, volwav);
                None
            }
            None => Some(Measuring::new(md5, volwav, model)),
        }
    }

    /// Every sound of the chart is in: work out how loud it is, play it at the level that takes, and keep it
    /// for the next time.
    pub(crate) fn finish_measuring(&mut self, measured: Measuring) {
        let Some(lufs) = mixed_loudness(&measured.plays, &measured.sounds) else {
            return;
        };
        self.chart_level = level_with(lufs, measured.volwav);
        println!("loudness {lufs:.1} LUFS (level {:.2})", self.chart_level);
        self.chart_loudness.keep(measured.md5, lufs);
    }
}

#[cfg(test)]
mod tests;
