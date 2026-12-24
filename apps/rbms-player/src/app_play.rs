//! `AppShared` methods behind the play path: loading a chart, the shared output stream, the song
//! clock and the timing instrumentation. The PLAY screen itself lives in `stage::play`.
#![allow(clippy::wildcard_imports)]
use rbms_render::skin_render::frame::AUTO_LANE_NOTE;

use crate::assets::{BgaMovieFile, bga_jobs, bga_movies, spawn_bga_decode, spawn_run_sounds};
use crate::chart_options::ChartOptions;
use crate::ghost::{GhostJob, GhostLoad, GhostSources};
use crate::grade_gauge::GradedRun;
use crate::notify::notify_text;
use crate::practice::looping::{LoopRun, carried_sounds, written_out};
use crate::skin_host::overview::ChartOverview;
use crate::stage::loading::{BgaLoad, ChartAssets};
use crate::stage::{KeysoundLoad, LoadingState, PlayState, Stage, StageId, Transition};
use crate::text::notices::NoticeText;
use crate::*;

/// How much of the output device's name the debug overlay shows before it is cut.
const DEVICE_NAME_OVERLAY_CHARS: usize = 20;

/// The bits a fresh layout seed keeps. The seed travels to the score server in JSON, where a number
/// above 2^53 is no longer an exact integer (and the server's check refused the whole run, 2026-10-14),
/// so a new seed stays below it. A seed carried from a replay or a retry is used as it was recorded.
const LAYOUT_SEED_MASK: u64 = (1 << 53) - 1;

/// A new layout seed from the clock, kept inside [`LAYOUT_SEED_MASK`] and never zero.
fn fresh_layout_seed(nanos_since_epoch: u128) -> u64 {
    match nanos_since_epoch as u64 & LAYOUT_SEED_MASK {
        0 => 1,
        seed => seed,
    }
}

/// The play options a replay is watched with in place of the player's: the SCRATCH AUTO, the gauge,
/// the lane arrangement, the LANE OPTION and the NO MINE it was recorded under. The screens of the run read them from the
/// settings, so the settings hold the replay's for as long as it plays, and the player's own are
/// kept in one of these to be written to the settings file meanwhile and put back after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OwnPlayOptions {
    pub(crate) scratch_auto: bool,
    pub(crate) gauge: rbms_judge::GaugeKind,
    pub(crate) random: NoteOption,
    pub(crate) lane_option: LaneOption,
    pub(crate) no_mine: bool,
}

impl OwnPlayOptions {
    /// The options as `play` holds them.
    pub(crate) fn of(play: &rbms_config::PlayOptions) -> OwnPlayOptions {
        OwnPlayOptions { scratch_auto: play.scratch_auto, gauge: play.gauge, random: play.random, lane_option: play.lane_option, no_mine: play.no_mine }
    }

    /// The options a replay was recorded under.
    fn recorded_in(replay: &Replay) -> OwnPlayOptions {
        let ChartOptions { lane_option, no_mine, .. } = ChartOptions::of_replay(replay);
        OwnPlayOptions {
            scratch_auto: replay.scratch_auto,
            gauge: gauge_from_name(&replay.gauge),
            random: NoteOption::from_str(&replay.random),
            lane_option,
            no_mine,
        }
    }

    /// Write the options into `play`.
    pub(crate) fn put_into(self, play: &mut rbms_config::PlayOptions) {
        play.scratch_auto = self.scratch_auto;
        play.gauge = self.gauge;
        play.random = self.random;
        play.lane_option = self.lane_option;
        play.no_mine = self.no_mine;
    }
}

impl AppShared {
    /// Have the settings hold the options the replay in hand was recorded under, keeping the
    /// player's own to put back, and answer the arrangement and the seed it lays the lanes out
    /// with. `None` when no replay is in hand.
    ///
    /// The player's options are kept once: a replay watched again before the first one ended keeps
    /// the ones the player had, not the ones the first replay put in their place.
    pub(crate) fn play_as_recorded(&mut self) -> Option<(NoteOption, u64)> {
        let replay = self.replay.as_ref()?;
        let recorded = OwnPlayOptions::recorded_in(replay);
        let seed = replay.seed;
        let own = OwnPlayOptions::of(&self.config.play);
        self.own_play_options.get_or_insert(own);
        recorded.put_into(&mut self.config.play);
        Some((recorded.random, seed))
    }

    /// The arrangement and the seed the chart of `md5` being loaded lays its lanes out with, the
    /// settings made to hold the arrangement the run plays on. A replay in hand is laid out as it was
    /// recorded ([`AppShared::play_as_recorded`]), and lets go of any layout borrowed from one; a run
    /// a layout was borrowed for is laid out with it ([`AppShared::lay_out_as_borrowed`]); any other
    /// run is laid out on the player's own arrangement, from `carried_seed` when a run started again
    /// as it was laid out hands one on, and from a fresh seed otherwise.
    pub(crate) fn layout_to_load(&mut self, md5: &str, carried_seed: Option<u64>) -> (NoteOption, u64) {
        let borrowed = match self.replay {
            Some(_) => {
                self.let_go_of_borrowed_layout();
                None
            }
            None => self.lay_out_as_borrowed(md5),
        };
        match (borrowed, self.play_as_recorded()) {
            (Some(borrowed), _) => borrowed,
            (None, Some(recorded)) => recorded,
            (None, None) => {
                self.put_back_own_play_options();
                let fresh = || fresh_layout_seed(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(1));
                (self.config.play.random, carried_seed.unwrap_or_else(fresh))
            }
        }
    }

    /// Put the player's own SCRATCH AUTO, gauge and arrangement back where a watched replay put its
    /// own, if one did.
    pub(crate) fn put_back_own_play_options(&mut self) {
        if let Some(own) = self.own_play_options.take() {
            own.put_into(&mut self.config.play);
        }
    }

    /// Forget the replay in hand and any layout borrowed from one, and put back the options it was
    /// watched or played with.
    pub(crate) fn end_replay(&mut self) {
        self.replay = None;
        self.borrowed_layout = None;
        self.put_back_own_play_options();
    }

    /// The settings as the settings file is to hold them: the ones in force, with the player's own
    /// options in place of the ones a replay is being watched with, and the player's own play
    /// settings in place of the ones a course's constraints narrowed them to and of the ones the chart
    /// being played remembers ([`crate::chart_memory`]).
    ///
    /// A course's constraints are the course's, as the reference applies them to the run alone
    /// (`BMSPlayer`) and never to the configuration: a file saved mid-course holds what the player set,
    /// so a course left by quitting, or a crash in one, never leaves the next start on the course's
    /// options. What the course left to the player is saved as the player set it during the course,
    /// as the reference saves the hi-speed and lane shades of a course without NO SPEED
    /// ([`crate::course_ui::CourseOverrides::put_back_into`]). What an ONLINE MATCH room's rules took over
    /// is the room's in the same way.
    pub(crate) fn settings_to_save(&self) -> std::borrow::Cow<'_, Config> {
        if self.own_play_options.is_none() && self.course_settings_backup.is_none() && !self.online.is_in_a_song() && !self.chart_memory.is_standing_in() {
            return std::borrow::Cow::Borrowed(&self.config);
        }
        let mut config = self.config.clone();
        self.chart_memory.put_settings_back_into(&mut config);
        if let Some(own) = self.own_play_options {
            own.put_into(&mut config.play);
        }
        if let (Some(own), Some(overrides)) = (&self.course_settings_backup, &self.course_overrides) {
            overrides.put_back_into(own, &mut config.play);
        }
        self.put_own_match_settings_into(&mut config);
        std::borrow::Cow::Owned(config)
    }
}

/// The chart file a saved `replay` is played on: where it was recorded, while the library still has
/// the same chart there, and otherwise wherever in the library that chart is now.
///
/// A replay names its chart by the path it was at and by its hash. Until 2026-12-24 only the path
/// was followed, so moving or renaming a song folder, or bringing the settings over to another
/// machine, left every replay of its charts unable to open although the chart was in the library and
/// under the cursor. A chart the library has nowhere is still looked for where it was, for a replay
/// opened from the command line.
pub(crate) fn chart_file_of(replay: &Replay, library: &rbms_library::Library) -> String {
    let copies: Vec<String> = library.indices_for_md5(&replay.md5).iter().map(|at| library.songs()[*at].path.to_string_lossy().into_owned()).collect();
    match copies.first() {
        Some(copy) if !replay.md5.is_empty() && !copies.contains(&replay.chart_path) => copy.clone(),
        _ => replay.chart_path.clone(),
    }
}

/// A parsed chart, ready to play as soon as the files it names have been decoded.
///
/// The background images are not part of it yet: they are decoded on the worker pool like the
/// keysounds are, and the screen is built once they have arrived. Holding the session apart from
/// them is what lets the decode happen off the frame loop at all.
pub(crate) struct PendingChart {
    session: PlaySession,
    lntype: i32,
    ln_mode_key: String,
    /// The rate the run is played at, in percent of the chart's own speed ([`AppShared::run_playback_percent`]).
    playback_percent: i32,
    /// What the run's grade gauge starts on, when it is played on one ([`crate::grade_gauge`]).
    graded: Option<GradedRun>,
    /// The movies its background names.
    movies: Vec<BgaMovieFile>,
}

impl PendingChart {
    /// The chart as it was parsed, for what the Discord profile says of it.
    pub(crate) fn model(&self) -> &rbms_model::Model {
        self.session.model()
    }

    /// Turn the parsed chart into the screen that plays it, now that its images are in.
    pub(crate) fn into_play(self, bga: std::collections::HashMap<i32, crate::DecodedImage>) -> PlayState {
        let mut play = PlayState::new(self.session, bga, self.lntype, self.ln_mode_key);
        play.set_playback_rate(self.playback_percent);
        play.graded = self.graded;
        play.set_movies(self.movies);
        play
    }
}

/// How a run lays its chart out: what it does to the chart as a whole, and the arrangement and the
/// seed its lanes are shuffled by after that.
#[derive(Debug, Clone, Copy)]
pub(crate) struct NoteLayout {
    pub(crate) options: ChartOptions,
    pub(crate) random: NoteOption,
    pub(crate) seed: u64,
}

impl NoteLayout {
    /// How a run played by `play` is laid out, its lanes arranged by `random` from `seed`.
    pub(crate) fn of_settings(play: &rbms_config::PlayOptions, random: NoteOption, seed: u64) -> NoteLayout {
        NoteLayout { options: ChartOptions::of_settings(play), random, seed }
    }

    /// How the run `replay` records was laid out.
    pub(crate) fn of_replay(replay: &Replay) -> NoteLayout {
        NoteLayout { options: ChartOptions::of_replay(replay), random: NoteOption::from_str(&replay.random), seed: replay.seed }
    }
}

/// Lay `model`'s notes out as a run of it plays them, and answer which of the layout's options did
/// something to it: its TOTAL settled, bmson's from its share of the chart's notes and the mode's own
/// for a chart that states none, then the options put on it and its lanes shuffled. A battle leaves
/// the chart in its double mode.
///
/// The TOTAL is the chart's as it was written, before a battle deals its notes twice, as the
/// reference settles it before the run is laid out. The long-note flavour has to be resolved first,
/// since it decides how many notes there are. A TOTAL the run overrides is the caller's to put in
/// afterwards.
pub(crate) fn lay_out_notes(model: &mut rbms_model::Model, layout: NoteLayout, bmson: Option<&rbms_parser::bmson::BmsonChart>) -> ChartOptions {
    let (mode, notes) = (model.mode, rbms_chart::count_playable_notes(model));
    if let Some(chart) = bmson {
        model.meta.total = chart.total_for_notes(&mode, notes);
    }
    if model.meta.total <= 0.0 {
        model.meta.total = default_total_for_mode(&mode, notes);
    }
    let options = layout.options.put_on(model);
    rbms_chart::shuffle::apply(model, layout.random, layout.seed);
    options
}

/// The lanes SCRATCH AUTO plays by itself on a chart of `mode`: every turntable lane when it is
/// on, and none when it is off.
pub(crate) fn scratch_auto_lanes(mode: rbms_model::Mode, scratch_auto: bool) -> Vec<bool> {
    match scratch_auto {
        true => (0..mode.key).map(|lane| mode.is_scratch(lane)).collect(),
        false => Vec::new(),
    }
}

/// The colour the notes SCRATCH AUTO plays are drawn in until the player picks another: the green the
/// renderer ships.
pub(crate) const SCRATCH_AUTO_SHIPPED_COLOR: rbms_skin::dst::SkinColor =
    rbms_skin::dst::SkinColor::rgba(AUTO_LANE_NOTE.r, AUTO_LANE_NOTE.g, AUTO_LANE_NOTE.b, AUTO_LANE_NOTE.a);

/// The colour the notes SCRATCH AUTO plays are drawn in under `play`, its alpha being how opaque
/// they are.
pub(crate) fn scratch_auto_color(play: &rbms_config::PlayOptions) -> rbms_skin::dst::SkinColor {
    play.scratch_auto_color.unwrap_or(SCRATCH_AUTO_SHIPPED_COLOR)
}

/// What the load path needs from a chart file, whatever format it is written in.
pub(crate) struct DecodedChart {
    pub(crate) mode: rbms_model::Mode,
    pub(crate) model: rbms_model::Model,
    /// The file hash a replay is checked against.
    pub(crate) md5: String,
    /// The long-note mode the chart states, in `#LNMODE` codes.
    pub(crate) lnmode: i32,
    /// The bmson document, kept only because bmson states TOTAL as a percentage of the mode default
    /// and that percentage is not final until the long-note flavour is resolved.
    pub(crate) bmson: Option<Box<rbms_parser::bmson::BmsonChart>>,
}

/// Whether a chart path names a bmson document, which is decoded from JSON rather than from the BMS
/// line grammar.
fn is_bmson_path(path: &str) -> bool {
    Path::new(path).extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case(rbms_parser::bmson::EXTENSION)).unwrap_or(false)
}

/// Decode a chart file of either format into the play model. `None` when the bytes are not a chart
/// this build can read, which the caller reports instead of playing silence.
pub(crate) fn decode_chart(bytes: &[u8], path: &str) -> Option<DecodedChart> {
    if is_bmson_path(path) {
        let chart = rbms_parser::bmson::parse(bytes).ok()?;
        let mode = chart.mode();
        let model = chart.to_model();
        let (md5, lnmode) = (chart.md5.clone(), chart.info.ln_type as i32);
        return Some(DecodedChart { mode, model, md5, lnmode, bmson: Some(Box::new(chart)) });
    }
    let src = rbms_parser::parse_with(bytes, Default::default());
    let mode = rbms_chart::detect_mode(&src, path);
    let model = to_model(&src, mode);
    Some(DecodedChart { mode, model, md5: src.md5.clone(), lnmode: src.headers.lnmode, bmson: None })
}

/// The play model of the chart in `bytes`, whatever format it is written in, for the screens that
/// need to know a chart they are not playing. `None` when the bytes are not a chart.
pub(crate) fn chart_model(bytes: &[u8], path: &str) -> Option<rbms_model::Model> {
    decode_chart(bytes, path).map(|decoded| decoded.model)
}

/// The chart a practice session is set up on: the model as it stood before any range was cut from
/// it, plus everything a slice's own session has to be built with.
///
/// Every slice is cut from this original rather than from the previous cut, so walking back to the
/// panel and widening the range gives back the notes the last slice dropped.
pub(crate) struct PracticeChart {
    model: rbms_model::Model,
    mode: rbms_model::Mode,
    title: String,
    images: std::collections::HashMap<i32, crate::DecodedImage>,
    /// The movies its background names, which every slice opens for itself.
    movies: Vec<BgaMovieFile>,
    lntype: i32,
    ln_mode_key: String,
    judge_setup: rbms_play::JudgeSetup,
    seed: u64,
}

impl PracticeChart {
    /// The whole chart the panel is set up on, for what the Discord profile says of it.
    pub(crate) fn model(&self) -> &rbms_model::Model {
        &self.model
    }
}

/// The gauge kind a practice slice runs on, folding the three course gauges onto the six a session
/// can be opened with — the same rule the replay path uses for a course-gauge replay.
fn practice_gauge_kind(index: rbms_judge::gauge::GaugeIndex) -> rbms_judge::GaugeKind {
    match index.kind() {
        Some(kind) => kind,
        None => match index {
            rbms_judge::gauge::GaugeIndex::Class => rbms_judge::GaugeKind::Normal,
            _ => rbms_judge::GaugeKind::ExHard,
        },
    }
}

fn practice_boundary_timeline(model: &rbms_model::Model, time_us: i64) -> rbms_model::TimeLine {
    let context = model.timelines.iter().rev().find(|timeline| timeline.time_us <= time_us);
    let (section, bpm, scroll) = match context {
        Some(timeline) => (timeline.section, timeline.bpm, timeline.scroll),
        None => (0.0, model.init_bpm, 1.0),
    };
    let mut timeline = rbms_model::TimeLine::empty(model.mode.key, time_us, section, bpm);
    timeline.scroll = scroll;
    timeline
}

fn practice_start_bga_timeline(model: &rbms_model::Model, time_us: i64) -> Option<rbms_model::TimeLine> {
    let mut timeline = practice_boundary_timeline(model, time_us);
    timeline.bga = match model.timelines.iter().any(|candidate| candidate.time_us == time_us && candidate.bga >= 0) {
        true => -1,
        false => model.timelines.iter().rev().find(|candidate| candidate.time_us < time_us && candidate.bga >= 0).map_or(-1, |candidate| candidate.bga),
    };
    timeline.layer = match model.timelines.iter().any(|candidate| candidate.time_us == time_us && candidate.layer >= 0) {
        true => -1,
        false => model.timelines.iter().rev().find(|candidate| candidate.time_us < time_us && candidate.layer >= 0).map_or(-1, |candidate| candidate.layer),
    };
    (timeline.bga >= 0 || timeline.layer >= 0).then_some(timeline)
}

fn practice_boundary_note(mut note: rbms_model::Note, time_us: i64, section: f64) -> rbms_model::Note {
    note.time_us = time_us;
    note.section = section;
    note
}

fn slice_practice_model(model: &rbms_model::Model, start_us: i64, end_us: i64) -> rbms_model::Model {
    let mut pending_starts = vec![None; model.mode.key];
    let mut clipped_starts = Vec::new();
    let mut clipped_ends = Vec::new();

    for timeline in &model.timelines {
        for (lane, note) in timeline.notes.iter().enumerate() {
            let Some(note) = note else {
                continue;
            };
            match note.kind {
                rbms_model::NoteKind::LongStart { .. } => pending_starts[lane] = Some(note.clone()),
                rbms_model::NoteKind::LongEnd { .. } => {
                    let Some(start) = pending_starts[lane].take() else {
                        continue;
                    };
                    let start_time_us = start.time_us;
                    if start_time_us < start_us && note.time_us >= start_us {
                        clipped_starts.push((lane, start));
                    }
                    if start_time_us <= end_us && note.time_us > end_us {
                        clipped_ends.push((lane, note.clone()));
                    }
                }
                rbms_model::NoteKind::Mine { .. } | rbms_model::NoteKind::Normal => {}
            }
        }
    }

    let mut ordered_timelines = Vec::new();
    let mut order = 0;
    for timeline in model.timelines.iter().filter(|timeline| timeline.time_us >= start_us && timeline.time_us <= end_us) {
        ordered_timelines.push((timeline.time_us, 1, order, timeline.clone()));
        order += 1;
    }
    if let Some(timeline) = practice_start_bga_timeline(model, start_us) {
        ordered_timelines.push((start_us, 0, order, timeline));
        order += 1;
    }
    for (lane, note) in clipped_starts {
        let mut timeline = practice_boundary_timeline(model, start_us);
        timeline.notes[lane] = Some(practice_boundary_note(note, start_us, timeline.section));
        ordered_timelines.push((start_us, 0, order, timeline));
        order += 1;
    }
    for (lane, note) in clipped_ends {
        let mut timeline = practice_boundary_timeline(model, end_us);
        timeline.notes[lane] = Some(practice_boundary_note(note, end_us, timeline.section));
        ordered_timelines.push((end_us, 2, order, timeline));
        order += 1;
    }
    ordered_timelines.sort_by_key(|(time_us, priority, order, _)| (*time_us, *priority, *order));

    let mut sliced = model.clone();
    sliced.timelines = ordered_timelines.into_iter().map(|(_, _, _, timeline)| timeline).collect();
    sliced
}

/// A chart that has just been parsed, plus whatever is still being decoded for it. Either decode is
/// `None` when there was nothing of that kind to wait for.
pub(crate) struct LoadedChart {
    pub(crate) chart: PendingChart,
    pub(crate) bga: Option<BgaLoad>,
    pub(crate) keysounds: Option<KeysoundLoad>,
    /// The record runs this one is held against, being judged again from their replays
    /// ([`crate::ghost`]). `None` when there is no such run to judge.
    pub(crate) ghost: Option<GhostLoad>,
    /// What the chart says about itself, read before any lane option moved a note, for the screen
    /// that shows the chart while its files decode.
    pub(crate) overview: ChartOverview,
}

/// Song position from a raw audio-clock reading: rebased on the play anchor, then clamped against
/// the previous reading so an interpolated clock can never step backwards inside a frame.
pub(crate) fn song_position_us(audio_clock_us: i64, anchor_us: i64, previous_us: i64) -> i64 {
    rbms_audio::monotonic_us(previous_us, audio_clock_us - anchor_us)
}

/// The song position a frame reads ([`song_position_us`]), and how far past it the frame books its
/// sounds: the engine's lead from the audible axis, less whatever the clamp holds the position
/// above that axis.
///
/// The clamp binds at the start of every run, whose position waits at zero until the audible
/// position reaches the anchor on the booking position ([`rbms_audio::AudioClocks::run_anchor_us`]).
/// Booking from the held position would reach the hold further into the chart than the engine
/// asks for, and a sound booked that early cuts short the same sound booked before it: the mixer
/// stops a key the moment it is handed a new play of it, and the earlier one, still waiting for its
/// frame, never sounds.
pub(crate) fn song_and_booking_lead_us(audible_us: i64, lookahead_us: i64, anchor_us: i64, previous_us: i64) -> (i64, i64) {
    let song_us = song_position_us(audible_us, anchor_us, previous_us);
    (song_us, lookahead_us + (audible_us - anchor_us - song_us))
}

pub(crate) fn timing_quantized_us(audio_clock_us: i64, anchor_us: i64, clock: crate::practice::PracticeClock) -> i64 {
    clock.chart_time_us(audio_clock_us.saturating_sub(anchor_us))
}

/// Shortest horizon the scheduler is allowed to book against, so a frame that measured as almost
/// instant does not shrink it to nothing.
const MIN_SCHEDULE_POLL_US: i64 = 1_000;

/// Longest horizon a frame-time spike may push the scheduler out to. Past this the sound is better
/// late than booked a visible fraction of a second early.
const MAX_SCHEDULE_POLL_US: i64 = 50_000;

/// How much of the previous frame's horizon survives into the next one, as a fraction. A peak hold
/// that decays keeps one long frame from being forgotten immediately and from inflating the horizon
/// for the rest of the song.
const SCHEDULE_POLL_DECAY_NUMERATOR: i64 = 15;
const SCHEDULE_POLL_DECAY_DENOMINATOR: i64 = 16;

/// The stretch of song the next scheduling pass has to cover. Sounds are booked once per frame, so
/// an onset falling just past this frame's horizon waits for the following frame and is already that
/// much late by the time it is queued; the horizon therefore has to include the frame period, not
/// just the device lead.
pub(crate) fn schedule_poll_interval_us(previous_us: i64, frame_us: i64) -> i64 {
    let decayed = previous_us.clamp(0, MAX_SCHEDULE_POLL_US) * SCHEDULE_POLL_DECAY_NUMERATOR / SCHEDULE_POLL_DECAY_DENOMINATOR;
    frame_us.max(decayed).clamp(MIN_SCHEDULE_POLL_US, MAX_SCHEDULE_POLL_US)
}

/// Position the sound scheduler books against: the device lead the engine reports plus this loop's
/// own polling interval. The manual analysis clock is virtual, has no device behind it, and must
/// stay on the position being scrubbed to.
pub(crate) fn schedule_position_us(song_us: i64, lookahead_us: i64, poll_interval_us: i64, manual: bool) -> i64 {
    if manual { song_us } else { song_us + lookahead_us + poll_interval_us }
}

/// Id namespaces released from the shared engine on a stage change. Entering Play drops both the
/// previous chart's bank and whatever the select preview left behind; leaving Play drops only the
/// chart, so the engine's memory stays bounded even though the stream itself never closes.
pub(crate) fn released_namespaces(entering_play: bool) -> &'static [IdNamespace] {
    if entering_play { &[IdNamespace::PREVIEW, IdNamespace::PLAY] } else { &[IdNamespace::PLAY] }
}

/// When a pending audio-settings change should be applied. The deadline is pushed back for as long
/// as the rows keep moving, so walking one row through several values reopens the stream once at the
/// end instead of once per step; once nothing is pending the armed deadline stands.
pub(crate) fn audio_reopen_deadline(pending: bool, armed: Option<Instant>, now: Instant) -> Option<Instant> {
    if pending { Some(now + AUDIO_REOPEN_DEBOUNCE) } else { armed }
}

/// The shortest compensated device delay the player is told about. A wired device's few
/// milliseconds change nothing anyone would have set JUDGE OFFSET for.
const OUTPUT_LATENCY_NOTICE_MIN: Duration = Duration::from_millis(30);

/// What the player was told about a compensated device delay: the device that reported it, and
/// the whole milliseconds the notice gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OutputLatencyNotice {
    device_name: String,
    compensated_ms: u128,
}

/// The notice to give for a device delay just read, with what to remember it by: one when it is
/// worth a notice ([`output_latency_notice`]) and the device that reported it, or the whole
/// milliseconds compensated, differ from what the player was last told. A stream reopened on the
/// same device says nothing again; a run starting on a device the system default moved to, or on
/// one whose delay changed, does.
pub(crate) fn output_latency_notice_to_give(
    last: Option<&OutputLatencyNotice>,
    reading: Option<&rbms_audio::DeviceLatency>,
    compensated: Duration,
) -> Option<(NoticeText, OutputLatencyNotice)> {
    let reading = reading?;
    let notice = output_latency_notice(Some(reading.latency), compensated)?;
    let given = OutputLatencyNotice { device_name: reading.device_name.clone(), compensated_ms: compensated.as_millis() };
    (last != Some(&given)).then_some((notice, given))
}

/// The notice a stream opened with `compensated` of its device's delay taken out gives, if any:
/// one for a delay worth knowing about, worded for a Bluetooth device when the device is one.
pub(crate) fn output_latency_notice(reported: Option<rbms_audio::OutputLatency>, compensated: Duration) -> Option<NoticeText> {
    if compensated < OUTPUT_LATENCY_NOTICE_MIN {
        return None;
    }
    match reported.is_some_and(|latency| latency.bluetooth) {
        true => Some(NoticeText::OutputLatencyCompensatedBluetooth),
        false => Some(NoticeText::OutputLatencyCompensated),
    }
}

/// The debug overlay's line about the device's own delay: what it reported, how much of that the
/// clock is compensating for, and which device was asked -- for a stream on the system default,
/// the default as it was when it was last asked, marked as such.
pub(crate) fn output_latency_line(reading: Option<&rbms_audio::DeviceLatency>, target: &rbms_audio::LatencyTarget, compensated: Duration) -> String {
    let compensated_ms = us_to_millis(compensated.as_micros() as f64);
    let following = match target {
        rbms_audio::LatencyTarget::SystemDefault => "DEFAULT ",
        rbms_audio::LatencyTarget::Named(_) => "",
    };
    let asked = match (reading, target) {
        (Some(reading), _) => reading.device_name.as_str(),
        (None, rbms_audio::LatencyTarget::Named(name)) => name.as_str(),
        (None, rbms_audio::LatencyTarget::SystemDefault) => "",
    };
    let asked: String = asked.chars().take(DEVICE_NAME_OVERLAY_CHARS).collect();
    match reading {
        Some(reading) => format!(
            "OUTPUT LATENCY {} FR {:.1} MS{}  COMPENSATED {compensated_ms:.1} MS  FROM {following}{asked}",
            reading.latency.frames,
            us_to_millis(reading.latency.delay.as_micros() as f64),
            if reading.latency.bluetooth { " BLUETOOTH" } else { "" }
        ),
        None => format!("OUTPUT LATENCY NOT REPORTED  COMPENSATED {compensated_ms:.1} MS  ASKED {following}{asked}").trim_end().to_string(),
    }
}

/// Say on standard output what the device that was asked reported about its own delay.
fn log_output_latency(reading: Option<&rbms_audio::DeviceLatency>, compensated: Duration) {
    if let Some(reading) = reading {
        println!(
            "audio: {} adds {} frames ({:.1} ms){}, compensating {:.1} ms",
            reading.device_name,
            reading.latency.frames,
            us_to_millis(reading.latency.delay.as_micros() as f64),
            if reading.latency.bluetooth { " over Bluetooth" } else { "" },
            us_to_millis(compensated.as_micros() as f64)
        );
    }
}

/// Tell the player about a compensated device delay worth knowing about, unless what they were
/// last told was this device and this much ([`output_latency_notice_to_give`]). The notice names the
/// device the delay was read from.
///
/// `last` is what the player was last told ([`AppShared::output_latency_noticed`]). It outlives the
/// stream the delay was read on, so a reopen of the same device for another buffer, sample rate or
/// polyphony does not tell the player again.
fn announce_output_latency(last: &mut Option<OutputLatencyNotice>, reading: Option<&rbms_audio::DeviceLatency>, compensated: Duration) {
    if let Some((notice, given)) = output_latency_notice_to_give(last.as_ref(), reading, compensated) {
        notify_text(Level::Info, notice, &[&given.device_name, &given.compensated_ms]);
        *last = Some(given);
    }
}

/// Screens that hold the loaded chart's keysound bank in the shared stream.
///
/// DECIDE and LOADING are where the bank is filled, PLAY sounds from it, and RESULT still holds it —
/// the bank is only handed back by [`AppShared::release_play_audio`], which runs when the run is
/// left, not when the result screen opens. PRACTICE holds it between the slices it plays: every
/// slice it starts ([`AppShared::start_practice_slice`]) sounds from the bank the chart's load
/// filled, and nothing fills it again.
pub(crate) fn stage_owns_chart_audio(stage: StageId) -> bool {
    matches!(stage, StageId::Decide | StageId::Play | StageId::Loading | StageId::Result | StageId::Practice)
}

/// Whether a chart owns the shared stream right now, in which case a reopen has to wait. Closing
/// the engine throws its keysound bank away: a new engine starts empty, the decode workers have
/// already reported the samples they handed to the old one, and the chart gain would fall back to
/// neutral.
pub(crate) fn audio_reopen_blocked(stage: StageId, keysounds_decoding: bool) -> bool {
    stage_owns_chart_audio(stage) || keysounds_decoding
}

/// The open attempts a reopen makes, in order: the newly requested settings, then the last ones
/// that actually worked, then the built-in defaults. Repeats are dropped so a configuration that
/// just failed is not retried.
pub(crate) fn reopen_attempts(requested: AudioOptions, last_ok: Option<AudioOptions>) -> Vec<AudioOptions> {
    let mut attempts = vec![requested];
    for candidate in last_ok.into_iter().chain(std::iter::once(AudioOptions::default())) {
        if !attempts.contains(&candidate) {
            attempts.push(candidate);
        }
    }
    attempts
}

impl AppShared {
    /// Load the current `chart_path` and set up the player. Returns `false` (after logging) if the
    /// chart file can't be read, so callers can recover instead of panicking. Keysounds decode on
    /// background threads — a big chart has 650+ of them and serial decode froze the UI for seconds
    /// — so `frame` drains them behind the progress bar and `start_play` captures the song clock
    /// once they are all in. The shared output stream stays open across stages: entering Play only
    /// releases the namespaces the previous chart and the select preview held.
    pub(crate) fn load(&mut self) -> Option<LoadedChart> {
        self.load_with(AppShared::prepare_audio_for_run)
    }

    /// The same load with no output stream opened for it, which is how a test loads a chart. The host
    /// that opens one belongs to the thread that first asks it, and a test's thread does not outlive the
    /// test: on Windows the next to ask reads what went with it, and the whole run of tests dies.
    #[cfg(test)]
    pub(crate) fn load_without_audio(&mut self) -> Option<LoadedChart> {
        self.load_with(|_| {})
    }

    fn load_with(&mut self, prepare_audio: impl FnOnce(&mut AppShared)) -> Option<LoadedChart> {
        let carried_seed = self.retry_seed.take();
        self.settle_chart_values();
        let bytes = match std::fs::read(&self.chart_path) {
            Ok(b) => b,
            Err(e) => {
                notify_text(Level::Error, NoticeText::ChartNotFound, &[&self.chart_path, &e]);
                return None;
            }
        };
        let decoded = match decode_chart(&bytes, &self.chart_path) {
            Some(decoded) => decoded,
            None => {
                notify_text(Level::Error, NoticeText::ChartCouldNotBeRead, &[&self.chart_path]);
                return None;
            }
        };
        let mode = decoded.mode;
        if let Some(rp) = &self.replay
            && !rp.md5.is_empty()
            && rp.md5 != decoded.md5
        {
            notify_text(Level::Warn, NoticeText::ChartMd5Mismatch, &[&rp.md5, &decoded.md5]);
        }
        if self.replay.is_none() && self.course_run.is_none() {
            self.put_back_own_play_options();
            let level = crate::preset_pick::level_of(&decoded.model.meta.play_level);
            let chart = rbms_config::PresetChart { keys: crate::keyconfig::mode_config_key(mode), bpm: decoded.model.init_bpm, level };
            self.follow_preset(&decoded.md5, &chart);
            self.say_preset();
        }
        self.take_up_chart_values(&decoded.md5);
        let (random, seed) = self.layout_to_load(&decoded.md5, carried_seed);
        let (mut judge_setup, course_stage) = self.stage_judge_setup(&mode);
        let grade = self.grade_gauge_of(&mode, &decoded.md5);
        if let Some(grade) = &grade {
            judge_setup.gauge_set = Some(grade.set);
        }
        let started_on = course_stage.or(grade);
        let course_combo = course_stage.and(self.course_run.as_ref()).map(|run| run.totals.combo_carry);
        let mut model = decoded.model;
        let ln_mode_decides_flavour = rbms_chart::contains_undefined_long_note(&model);
        let lntype = run_lntype(decoded.lnmode, judge_setup.ln_mode);
        let ln_mode_key = crate::judge_setup::run_record_key(&judge_setup, ln_mode_decides_flavour);
        self.warn_of_a_borrowed_layout_the_ln_mode_decides(ln_mode_decides_flavour, ln_mode_token(judge_setup.ln_mode));
        let ghost_sources = (!self.practice_requested).then(|| crate::ghost::ghost_sources(self, &decoded.md5, &ln_mode_key)).filter(GhostSources::any);
        let ghost_model = ghost_sources.as_ref().map(|_| model.clone());
        rbms_chart::resolve_long_note_flavour(&mut model, judge_setup.ln_mode.resolve());
        if self.practice_requested {
            self.practice_chart = Some(Box::new(PracticeChart {
                model: model.clone(),
                mode,
                title: model.meta.title.clone(),
                images: std::collections::HashMap::new(),
                movies: Vec::new(),
                lntype,
                ln_mode_key: ln_mode_key.clone(),
                judge_setup,
                seed,
            }));
        }
        let mut overview = ChartOverview::of_model(&model);
        let layout = NoteLayout::of_settings(&self.config.play, random, seed);
        self.run_options = lay_out_notes(&mut model, layout, decoded.bmson.as_deref());
        let mode = model.mode;
        overview.total = model.meta.total;
        let cancel = Arc::new(AtomicBool::new(false));
        self.audio_dead_at.set(None);
        let total_override = crate::run_total_override(&self.config, self.replay.as_ref());
        if crate::overrides_total(total_override) {
            model.meta.total = total_override;
        }
        self.mode = mode;
        self.active_keys = self.launch.keys_override.clone().unwrap_or_else(|| self.keyconfig.lane_keys(mode));
        self.active_reverse_keys = match self.launch.keys_override {
            Some(_) => Vec::new(),
            None => self.keyconfig.scratch_reverse_keys(mode),
        };
        self.skin_cfg = match &self.launch.skin_path {
            Some(p) => SkinConfig::load(p).unwrap_or_else(|e| {
                notify(Level::Warn, format!("skin load failed ({e}), using bundled"));
                bundled_skin(&self.config.display.skin)
            }),
            None => bundled_skin(&self.config.display.skin),
        };
        self.rebuild_skin();
        let dir = Path::new(&self.chart_path).parent().unwrap_or(Path::new(".")).to_path_buf();

        self.audio_failed = false;
        prepare_audio(self);
        let mut keysounds: Option<KeysoundLoad> = None;
        let chart_gain = rbms_chart::chart_gain(model.meta.volwav);
        self.chart_gain = chart_gain;
        let measuring = self.level_of_chart(&decoded.md5, chart_gain, &model);
        if let Some(audio) = self.audio.as_mut() {
            for ns in released_namespaces(true) {
                audio.clear_namespace(*ns);
            }
            audio.set_chart_gain(chart_gain);
            let jobs = keysound_jobs(&model.wavmap, &dir);
            let total = jobs.len();
            println!("device {} Hz — decoding {total} keysounds (chart gain {chart_gain:.2})...", audio.out_rate());
            if total > 0 {
                let (rx, progress, _) = spawn_run_sounds(jobs, cancel.clone(), measuring.is_some());
                keysounds = Some(KeysoundLoad { rx, progress, cancel, total, measuring });
            }
        } else {
            println!("audio unavailable — visual only");
        }

        let status = if self.run_plays_itself() {
            "AUTOPLAY".to_string()
        } else {
            let mut keys = self.active_keys.clone();
            keys.sort_by_key(|(_, lane)| *lane);
            let hint = keys
                .iter()
                .map(|(code, lane)| {
                    let name = key_name(*code);
                    if mode.is_scratch(*lane) { format!("{name}=SC") } else { name.to_string() }
                })
                .collect::<Vec<_>>()
                .join(" ");
            format!("interactive ({hint})")
        };
        println!("playing '{}' [{}] ({} notes) — {}", model.meta.title, mode.name, rbms_chart::count_playable_notes(&model), status);
        let bga_cancel = Arc::new(AtomicBool::new(false));
        let mut bga: Option<BgaLoad> = None;
        let mut movies = Vec::new();
        let skin_places_bga =
            self.has_play_scene().then(|| mode_skin_type(mode).and_then(|screen| self.skins.document(screen)).is_none_or(|skin| skin.def.bga.is_some()));
        let built_in_slot = skin_places_bga.is_none() && self.skin.bga.is_some();
        if crate::assets::wants_bga_pictures(self.config.display.bga, skin_places_bga, built_in_slot) {
            let shown = (skin_places_bga == Some(true)).then(|| rbms_render::skin_render::frame::BgaPlayhead::of_chart(&model.timelines));
            movies = bga_movies(&model.bgamap, &dir);
            if let Some(chart) = self.practice_chart.as_mut().filter(|_| self.practice_requested) {
                chart.movies.clone_from(&movies);
            }
            let jobs = bga_jobs(&model.bgamap, &dir, shown.as_ref());
            let total = jobs.len();
            if total > 0 {
                println!("decoding {total} BGA images...");
                let (rx, progress, _) =
                    spawn_bga_decode(jobs, shown.as_ref().map(rbms_render::skin_render::frame::BgaPlayhead::first_looks), bga_cancel.clone());
                bga = Some(BgaLoad { rx, progress, cancel: bga_cancel, total });
            }
        }

        if self.online.is_in_a_song() {
            let mut whole = Player::new(model.clone(), false);
            whole.set_ln_mode(judge_setup.ln_mode);
            self.online.chart_has(whole.judge().total_notes());
        }
        let auto_lanes = scratch_auto_lanes(mode, self.config.play.scratch_auto || self.run_options.plays_the_turntables());
        let ghost = ghost_sources.zip(ghost_model).map(|(sources, model)| {
            GhostJob {
                model,
                bmson: decoded.bmson,
                md5: decoded.md5,
                replay_dir: self.replay_dir.clone(),
                sources,
                server: self.server.clone(),
                fetched: self.fetched_replay.clone(),
                settled: self.saves.settled(),
            }
            .spawn()
        });
        let options = SessionOptions {
            autoplay: self.run_plays_itself() && self.replay.is_none(),
            gauge: self.config.play.gauge,
            judge_offset_us: self.offset_us(),
            auto_lanes,
            seed,
            analysis: self.replay.is_some() && self.config.display.replay_analysis,
            auto_calibration: self.config.judge.auto_offset,
            replay: self.replay.clone(),
            initial_gauge: started_on.map(|stage| (stage.start, stage.value)),
            initial_combo: course_combo.unwrap_or(0),
            carried_gauges: started_on.and_then(|stage| stage.carried),
            ..SessionOptions::default()
        };
        let mut session = PlaySession::new(model, options);
        session.set_judge_setup(judge_setup);
        let playback_percent = self.run_playback_percent();
        let graded = grade.map(|grade| GradedRun { started: grade.carried });
        Some(LoadedChart { chart: PendingChart { session, lntype, ln_mode_key, playback_percent, graded, movies }, bga, keysounds, ghost, overview })
    }

    /// The rate the run about to be played is played at, in percent of the chart's own speed: the
    /// PLAYBACK RATE setting, except that a replay being watched and a course play at the chart's own
    /// speed. A replay was recorded at it, and a course keeps a record of every stage. A practice
    /// slice builds its own run at its own FREQUENCY and does not read this.
    pub(crate) fn run_playback_percent(&self) -> i32 {
        if self.replay.is_some() || self.course_run.is_some() {
            return rbms_config::PLAYBACK_RATE_UNCHANGED_PERCENT;
        }
        self.config.play.playback_percent
    }

    /// How the gauge of the chart about to be loaded starts when it is played on the grade gauge
    /// ([`crate::grade_gauge`]): never in a course, which has its own, nor for a replay being watched or
    /// a chart about to be practised, which are played on the gauge they name.
    fn grade_gauge_of(&self, mode: &rbms_model::Mode, md5: &str) -> Option<crate::course_ui::CourseStageGauge> {
        if self.replay.is_some() || self.course_run.is_some() || self.practice_requested {
            return None;
        }
        crate::grade_gauge::grade_gauge(&self.config, mode, md5, self.grade_carry.as_ref())
    }

    /// How the chart of `mode` about to be loaded is judged, and, when it is a course stage played
    /// by hand, how its gauge starts ([`crate::course_ui::course_stage_gauge`]). A course stage is
    /// played on the table the COURSE GAUGE setting picks, ahead of the GAUGE SET setting and of the
    /// course's own gauge constraint, and on the long-note flavour the course's LN, CN or HCN
    /// constraint forces (`MusicSelector.java:501-503`), which has to be settled here, before the
    /// run's long-note type and the key its record is kept under are read from it. A replay of a
    /// stage is judged as it was recorded. The COURSE GAUGE read is the one the course started under
    /// ([`crate::course_ir::CourseFacts`]), so every stage is judged by the rule its submission names.
    pub(crate) fn stage_judge_setup(&self, mode: &rbms_model::Mode) -> (rbms_play::JudgeSetup, Option<crate::course_ui::CourseStageGauge>) {
        let mut judge_setup = run_judge_setup(&self.config, self.replay.as_ref());
        let course_stage = self
            .course_run
            .as_ref()
            .filter(|_| self.replay.is_none())
            .map(|run| crate::course_ui::course_stage_gauge(self.course_facts.gauge_rule, self.config.play.gauge, mode, run));
        if let Some(stage) = &course_stage {
            judge_setup.gauge_set = Some(stage.set);
            if let Some(overrides) = self.course_overrides.as_ref() {
                judge_setup.ln_mode = overrides.ln_mode_for(judge_setup.ln_mode);
            }
        }
        (judge_setup, course_stage)
    }

    /// Whether a skin can draw the play screen of a chart of `mode`: one is chosen for the mode, and
    /// it has not already been found unreadable.
    ///
    /// This is what decides which way a run goes. With a skin the play screen runs the reference's
    /// states -- it loads, readies, plays and closes on the skin's own times -- and without one the
    /// chart is waited for on the LOADING screen and the run starts the moment the screen is up, as
    /// it always did. A skin that failed to read is not tried again until the player moves a choice
    /// or reloads, so a broken play skin costs one run a moment and no run after it anything.
    pub(crate) fn has_play_scene_for(&self, mode: rbms_model::Mode) -> bool {
        mode_skin_type(mode).is_some_and(|screen| {
            self.skins.document_path(&self.config, screen).is_some()
                && (self.skins.document(screen).is_some() || self.skins.is_waiting(screen) || self.skins.needs_reload_for(&self.config, screen))
        })
    }

    /// [`AppShared::has_play_scene_for`] the chart in hand.
    pub(crate) fn has_play_scene(&self) -> bool {
        self.has_play_scene_for(self.mode)
    }

    /// Put the scene clock at `at_us`, for a run whose own clock is being driven by hand: a replay
    /// that is paused, slowed or scrubbed carries the scene with it, so what a skin animates on its
    /// timers stands still, slows and jumps with the chart. A scene held still for its document is
    /// left held.
    pub(crate) fn set_skin_scene_clock(&mut self, at_us: i64) {
        if self.skin_is_held() {
            return;
        }
        self.scene_clock = scene_clock::SceneClock::at(self.scene_instant(), Duration::from_micros(u64::try_from(at_us).unwrap_or_default()));
    }

    /// Cut every keysound of `model` that is still sounding, which is what the reference does the
    /// moment a run fails (`BMSPlayer.java:657-659`). The bank itself stays loaded.
    pub(crate) fn stop_chart_sounds(&mut self, model: &rbms_model::Model) {
        let Some(audio) = self.audio.as_mut() else {
            return;
        };
        for wav in (0..model.wavmap.len()).filter(|wav| !model.wavmap[*wav].is_empty()) {
            if let Ok(wav) = u32::try_from(wav) {
                audio.stop(crate::play_sink::play_sample_id(wav));
            }
        }
    }

    /// Enter a chart that has just been parsed: keep the LOADING screen up while its files decode,
    /// or start play right away when there is nothing left to wait for. A chart whose play screen a
    /// skin draws goes to that screen at once instead, and waits there.
    pub(crate) fn enter_loaded_chart(&mut self, loaded: LoadedChart) -> Stage {
        if ChartAssets::preloads_on_the_play_screen(self) {
            let nothing_to_decode = loaded.bga.is_none() && loaded.keysounds.is_none();
            let mut assets = ChartAssets::of(loaded);
            if nothing_to_decode {
                assets.mark_announced();
            }
            return assets.enter_preloading(self);
        }
        if loaded.bga.is_none() && loaded.keysounds.is_none() && loaded.ghost.is_some() {
            let mut assets = ChartAssets::of(loaded);
            assets.mark_announced();
            return Stage::Loading(LoadingState::waiting_on(Box::new(assets)));
        }
        if loaded.bga.is_none() && loaded.keysounds.is_none() {
            let mut images = std::collections::HashMap::new();
            if let Some(stage) = self.practice_stage_if_requested(&mut images) {
                return stage;
            }
            self.start_play();
            return Stage::Play(Box::new(loaded.chart.into_play(images)));
        }
        Stage::Loading(LoadingState::assets(loaded))
    }

    pub(crate) fn has_practice_request(&self) -> bool {
        self.practice_requested
    }

    /// Whether the run in hand plays itself: the AUTOPLAY setting is on, or the browser started this
    /// one run to play itself ([`AppShared::autoplay_once`]). Everything that treats a run nobody
    /// played differently -- the keys it ignores, the score, the replay and the ranking it does not
    /// write -- asks this rather than the setting, so a run started that way is told apart without
    /// the setting ever being changed for it.
    pub(crate) fn run_plays_itself(&self) -> bool {
        self.config.play.autoplay || self.autoplay_once
    }

    /// The practice panel for the chart that has just finished loading, when the browser asked for
    /// one. The parsed session that came with it is dropped: a practice slice builds its own from
    /// the untrimmed model, so nothing of the full run is reused.
    pub(crate) fn practice_stage_if_requested(&mut self, images: &mut std::collections::HashMap<i32, crate::DecodedImage>) -> Option<Stage> {
        if !self.practice_requested {
            return None;
        }
        self.practice_requested = false;
        let chart = self.practice_chart.as_mut()?;
        chart.images = std::mem::take(images);
        let last_ms = crate::practice::last_timeline_ms(&chart.model);
        let total = match chart.model.meta.total > 0.0 {
            true => chart.model.meta.total,
            false => default_total_for_mode(&chart.mode, rbms_chart::count_playable_notes(&chart.model)),
        };
        let saved = self.practice_book.get(&chart.model.md5);
        let bars = crate::practice::looping::bar_lines(&chart.model);
        let panel = crate::practice::PracticePanel::new(chart.model.md5.clone(), chart.mode, last_ms, saved, total).with_bars(bars);
        let title = chart.title.clone();
        Some(Stage::Practice(Box::new(crate::stage::PracticeState::new(panel, title))))
    }

    /// Build the run for the range the practice panel describes.
    ///
    /// Trimming the timelines is what gives range playback without reaching into `rbms-play`:
    /// seeking is a replay-only path there, and merely moving the clock would have the first update
    /// sweep every note before the start time into MISS. The cost is that the gauge's TOTAL is
    /// spread over the slice's notes rather than the chart's, which is recorded as a divergence.
    ///
    /// A loop is the same slice written out as many times as it is played
    /// ([`crate::practice::looping`]), once its lanes are laid out, so every time through has the same
    /// arrangement.
    pub(crate) fn start_practice_slice(&mut self, panel: &mut crate::practice::PracticePanel) -> Option<PlayState> {
        let mut practice = panel.start();
        let chart = self.practice_chart.as_mut()?;
        let mode = chart.mode;
        let seed = chart.seed;
        let lntype = chart.lntype;
        let ln_mode_key = chart.ln_mode_key.clone();
        let images = std::mem::take(&mut chart.images);
        let movies = chart.movies.clone();
        let mut judge_setup = chart.judge_setup;
        let once_through_us = practice.looped.map_or(practice.end_us, |looped| looped.start_us + looped.length_us - 1);
        let mut model = slice_practice_model(&chart.model, practice.start_us, once_through_us);
        rbms_chart::shuffle::apply(&mut model, practice.option, seed);
        match practice.total {
            Some(total) => model.meta.total = total,
            None => {
                if model.meta.total <= 0.0 {
                    model.meta.total = default_total_for_mode(&mode, rbms_chart::count_playable_notes(&model));
                }
            }
        }
        let loop_run = practice.looped.map(|looped| {
            let looped = looped.held_to_rows(model.timelines.len());
            LoopRun::new(looped, carried_sounds(&chart.model, looped.start_us))
        });
        if let Some(run) = &loop_run {
            model = written_out(model, &chart.model, &run.looped);
            (practice.looped, practice.end_us) = (Some(run.looped), run.looped.end_us());
        }
        self.mode = mode;
        self.run_options = ChartOptions::default();
        self.active_keys = self.launch.keys_override.clone().unwrap_or_else(|| self.keyconfig.lane_keys(mode));
        self.active_reverse_keys = match self.launch.keys_override {
            Some(_) => Vec::new(),
            None => self.keyconfig.scratch_reverse_keys(mode),
        };
        let options = SessionOptions {
            gauge: practice_gauge_kind(practice.gauge),
            judge_offset_us: self.offset_us(),
            judge_rate_percent: practice.judge_rate_percent,
            seed,
            initial_gauge: Some((practice.gauge, practice.start_gauge)),
            ..SessionOptions::default()
        };
        let mut session = PlaySession::new(model, options);
        judge_setup.gauge_set = Some(practice.gauge_set);
        judge_setup.judge_rate_key = [practice.judge_rate_percent; rbms_config::JUDGE_WIDTH_TIER_COUNT];
        judge_setup.judge_rate_scratch = [practice.judge_rate_percent; rbms_config::JUDGE_WIDTH_TIER_COUNT];
        session.set_judge_setup(judge_setup);
        let mut play = PlayState::new(session, images, lntype, ln_mode_key);
        play.set_practice(practice);
        play.loop_run = loop_run;
        play.set_movies(movies);
        self.start_play();
        Some(play)
    }

    pub(crate) fn restore_practice_images(&mut self, images: &mut std::collections::HashMap<i32, crate::DecodedImage>) {
        let Some(chart) = self.practice_chart.as_mut() else {
            return;
        };
        chart.images = std::mem::take(images);
    }

    pub(crate) fn release_practice_chart(&mut self) {
        self.practice_chart = None;
    }

    /// Raise a system sound on the shared stream. Silent when the stream is not open or the set has
    /// no file for it.
    ///
    /// The set is taken out and put back because the sound bank and the output stream are two
    /// fields of the same struct and the call needs one of each.
    pub(crate) fn play_system_sound(&mut self, sound: SystemSound) {
        let syssound = std::mem::take(&mut self.syssound);
        if let Some(engine) = self.audio.as_mut() {
            syssound.play(engine, sound, SYSTEM_SOUND_GAIN);
        }
        self.syssound = syssound;
    }

    /// Re-read the system sound set after the SOUND FOLDER row changed, and hand it to the running
    /// stream so the next cue is heard without a restart.
    pub(crate) fn reload_system_sounds(&mut self) {
        self.syssound = SystemSoundSet::load_optional(sound_folder_path(&self.settings_path, &self.config).as_deref());
        self.syssound.set_guide_enabled(self.config.audio.guide_se);
        if let Some(engine) = self.audio.as_mut() {
            self.syssound.install(engine);
        }
    }

    /// Leave a run: back to the song browser, or out of the app when there is no library to return
    /// to (a chart or replay launched straight from the command line).
    pub(crate) fn leave_play(&mut self) -> Transition {
        if self.library.is_empty() {
            return Transition::Quit;
        }
        self.release_play_audio();
        self.end_replay();
        self.rebuild_select_items();
        self.print_selection();
        Transition::Back
    }

    /// Hit-test the last frame's clickable regions against a cursor position. Regions are tested
    /// topmost-first (later pushes draw on top).
    pub(crate) fn hit_test(&self, at: (f32, f32)) -> Option<Hot> {
        let (cx, cy) = at;
        self.hot.iter().rev().find(|(r, _)| cx >= r.x && cx <= r.x + r.w && cy >= r.y && cy <= r.y + r.h).map(|(_, h)| *h)
    }

    /// Open the one output stream the whole app shares, unless it is already open or the last
    /// attempt failed. Play, Result and the select preview all use it, so nothing else opens or
    /// closes a cpal stream.
    pub(crate) fn ensure_audio(&mut self) {
        if self.audio.is_some() || self.audio_failed {
            return;
        }
        let options = self.audio_options();
        self.open_audio_with(&options);
    }

    /// Have the shared stream ready for a run with the device delay that holds while it plays: a
    /// stream already open asks its device again ([`AppShared::refresh_output_latency`]), and one
    /// that has to be opened first has just asked it on the way, so it is not asked twice.
    fn prepare_audio_for_run(&mut self) {
        match self.audio.is_some() {
            true => self.refresh_output_latency(),
            false => self.ensure_audio(),
        }
    }

    fn open_audio_with(&mut self, options: &AudioOptions) {
        match AudioEngine::open(options) {
            Ok((mut audio, report)) => {
                println!("audio: {} — {} Hz, {} ch", report.device_name, report.sample_rate, report.channels);
                for note in &report.notes {
                    println!("audio: {note}");
                }
                audio.set_output_latency_compensation(self.config.audio.compensate_output_latency);
                log_output_latency(audio.output_latency_reading(), audio.output_latency());
                announce_output_latency(&mut self.output_latency_noticed, audio.output_latency_reading(), audio.output_latency());
                self.audio_max_voices = options.max_voices;
                self.audio_opened_with = Some(options.clone());
                self.audio_report = Some(report);
                self.audio = Some(audio);
                self.audio_failed = false;
                self.audio_dead_at.set(None);
                self.apply_audio_gains();
                let syssound = std::mem::take(&mut self.syssound);
                if let Some(engine) = self.audio.as_mut() {
                    engine.set_chart_gain(self.chart_gain);
                    syssound.install(engine);
                }
                self.syssound = syssound;
            }
            Err(e) => {
                notify(Level::Warn, format!("audio unavailable ({e}) — visual only"));
                self.audio_report = None;
                self.audio_failed = true;
            }
        }
    }

    /// Reopen the shared stream for changed audio settings, falling back to the settings that last
    /// worked and then to the defaults. The app keeps running silently if none of them open.
    /// Dropping the old engine takes the select preview's samples and anchors with it; the browser
    /// rebuilds them against the new stream the next time it is up.
    pub(crate) fn reopen_audio(&mut self) {
        self.audio = None;
        self.audio_report = None;
        self.audio_dead_at.set(None);
        for options in reopen_attempts(self.audio_options(), self.audio_opened_with.clone()) {
            self.audio_failed = false;
            self.open_audio_with(&options);
            if self.audio.is_some() {
                return;
            }
            notify_text(Level::Warn, NoticeText::AudioReopenFailed, &[]);
        }
        self.audio_failed = true;
    }

    /// Apply a pending audio-settings change once it has rested for [`AUDIO_REOPEN_DEBOUNCE`].
    /// The deadline is pushed back on every frame the change is still moving, so walking a row
    /// through several values reopens the stream once at the end instead of once per step. Never
    /// while a chart owns the stream: the reopen waits until the player is back on the song list.
    ///
    /// The OUTPUT LATENCY row is followed here too, on the same terms: at once wherever a chart does
    /// not own the stream, so the clock of a run never moves while it is being played.
    pub(crate) fn poll_audio_reopen(&mut self, now: Instant, stage: StageId, keysounds_decoding: bool) {
        if !audio_reopen_blocked(stage, keysounds_decoding)
            && let Some(audio) = self.audio.as_mut()
        {
            audio.set_output_latency_compensation(self.config.audio.compensate_output_latency);
        }
        self.audio_reopen_at = audio_reopen_deadline(self.audio_reopen_pending(), self.audio_reopen_at, now);
        self.clear_audio_reopen_pending();
        let Some(due) = self.audio_reopen_at else {
            return;
        };
        if now < due || audio_reopen_blocked(stage, keysounds_decoding) {
            return;
        }
        self.audio_reopen_at = None;
        self.reopen_audio();
    }

    /// Ask the output device again how long it holds a frame back, and compensate as the OUTPUT
    /// LATENCY row says. Called while a chart loads, before its run starts: a device can change its
    /// delay while the stream stays open (macOS Game Mode does on a Bluetooth device), a stream on
    /// the system default moves to whatever device the default becomes (AirPods connected while
    /// the app runs), and the run must start on the delay that holds while it plays, which is never
    /// read again until it ends. A device or a delay the player has not been told about is told.
    pub(crate) fn refresh_output_latency(&mut self) {
        let Some(audio) = self.audio.as_mut() else {
            return;
        };
        let before = audio.output_latency_reading().cloned();
        audio.set_output_latency_compensation(self.config.audio.compensate_output_latency);
        audio.refresh_output_latency();
        if audio.output_latency_reading() != before.as_ref() {
            log_output_latency(audio.output_latency_reading(), audio.output_latency());
        }
        announce_output_latency(&mut self.output_latency_noticed, audio.output_latency_reading(), audio.output_latency());
    }

    /// Release everything the loaded chart owns in the shared stream without closing it: drop its
    /// keysound bank, silence what it left ringing, and restore the neutral chart gain.
    pub(crate) fn release_play_audio(&mut self) {
        self.song_us_last.set(0);
        self.chart_gain = rbms_chart::chart_gain(rbms_chart::VOLWAV_DEFAULT_PERCENT);
        if let Some(audio) = self.audio.as_mut() {
            for ns in released_namespaces(false) {
                audio.clear_namespace(*ns);
            }
            audio.set_chart_gain(rbms_chart::chart_gain(rbms_chart::VOLWAV_DEFAULT_PERCENT));
        }
    }

    /// Begin actual play: capture the song-clock anchor, so the position starts at ~0. Called once
    /// keysounds finish decoding (or immediately when there are none), and for every practice
    /// slice. The skin's scene clock is not touched: it belongs to the scene, which the screen
    /// change into the run has restarted.
    ///
    /// The anchor is the position the run books its sounds against
    /// ([`rbms_audio::AudioClocks::run_anchor_us`]): the audible position plus the engine's lead
    /// and this loop's polling interval, which is also where the select preview starts. The song
    /// position waits at zero until the audible position gets there, and the chart's opening
    /// sounds are booked at frames the mixer has not rendered yet rather than started late, on any
    /// device and whatever its delay.
    pub(crate) fn start_play(&mut self) {
        self.start_play_at(None);
    }

    /// Begin actual play with the first beat heard at `start`, which is how the players of a match
    /// start together, or as soon as it can be with none. A start that is too near for the opening
    /// sounds to be booked in time is put off until they can be.
    pub(crate) fn start_play_at(&mut self, start: Option<Instant>) {
        let now = self.song_instant();
        self.clock = now;
        self.audio_dead_at.set(None);
        let until_us = start.map_or(0, |start| start.saturating_duration_since(now).as_micros() as i64);
        self.anchor_us = match self.audio.as_ref().filter(|audio| audio.is_alive()) {
            Some(audio) => {
                let clocks = audio.clocks(now);
                clocks.run_anchor_us(self.schedule_poll_us).max(clocks.audible_us + until_us)
            }
            None => self.audio_clock_us() + until_us,
        };
        self.song_us_last.set(0);
        self.timing.clear();
    }

    /// Read the audio clock once per frame outside play, so a stream that dies while the player is
    /// sitting on a menu is noticed there rather than only when the next chart starts.
    pub(crate) fn poll_audio_clock(&self) {
        let _ = self.song_and_lookahead_us();
    }

    /// The browser lines of the debug overlay, shown on every screen but PLAY.
    pub(crate) fn browser_debug_lines(&self) -> Vec<String> {
        let store = match self.scoredb.is_some() {
            true => scoredb_store::SCOREDB_FILE.to_string(),
            false => self.scores_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| scoredb_store::SCORES_RON_FILE.to_string()),
        };
        vec![
            format!("SEL {} / {}", self.sel + 1, self.select_items.len()),
            format!("SCORES {} ({store})  SONGS {}", self.scores.records().len(), self.library.len()),
            format!("CURSOR {:.0} {:.0}", self.cursor.0, self.cursor.1),
        ]
    }

    /// Where the shared stream is audible right now on the engine's own absolute axis, and the
    /// head start a scheduled sound needs, taken from one engine snapshot so the two cannot come
    /// from different callbacks. The position is interpolated between callbacks, so it does not
    /// step once per buffer. If the stream has died (device unplugged / driver error) the audio
    /// clock stops advancing, so it continues on the wall clock from the last position that clock
    /// reported and nothing is scheduled. Play and the select preview both rebase the position by
    /// their own anchor, which is why the fallback covers both.
    pub(crate) fn audio_clocks(&self) -> (i64, i64) {
        self.audio_clocks_at(self.song_instant())
    }

    /// [`audio_clocks`](Self::audio_clocks) as they stood at `now`, which may be an instant already
    /// gone by: the audible position is a straight line through the last callback the engine
    /// published, so it reads back to any instant on it.
    fn audio_clocks_at(&self, now: Instant) -> (i64, i64) {
        let Some(audio) = self.audio.as_ref() else {
            return (now.saturating_duration_since(self.clock).as_micros() as i64, 0);
        };
        if audio.is_alive() {
            self.audio_dead_at.set(None);
            let clocks = audio.clocks(now);
            return (clocks.audible_us, clocks.lookahead_us);
        }
        let (last, at) = match self.audio_dead_at.get() {
            Some(v) => v,
            None => {
                let v = (audio.audible_us(now), now);
                self.audio_dead_at.set(Some(v));
                notify_text(Level::Warn, NoticeText::AudioStreamStopped, &[]);
                v
            }
        };
        (resumed_clock_us(last, now.saturating_duration_since(at).as_micros() as i64), 0)
    }

    /// The instant the song clock is read at and started from: now.
    ///
    /// Everything that reads the song clock or starts it goes through here, so a test can stop the
    /// machine's side of it the way it stops the scene clock's ([`AppShared::stop_clocks_at`]).
    fn song_instant(&self) -> Instant {
        #[cfg(test)]
        if let Some(stopped) = self.song_stopped_at {
            return stopped;
        }
        Instant::now()
    }

    /// Stop the machine's side of both clocks a frame is drawn against at `now`, for the captures
    /// that count a run's time themselves: the scene clock, and the song clock as it is read
    /// without a sound device. Until they are stopped somewhere else every read of either sees
    /// `now`, so a frame that is handed `now` and stops them there before it runs is drawn at the
    /// moment the capture asked for, however long the machine takes over its update and its draw.
    #[cfg(test)]
    pub(crate) fn stop_clocks_at(&mut self, now: Instant) {
        self.stop_scene_clock_at(now);
        self.song_stopped_at = Some(now);
    }

    pub(crate) fn audio_clock_us(&self) -> i64 {
        self.audio_clocks().0
    }

    /// The head start a scheduled sound needs so the mixer sees its command before the callback
    /// that has to render it: the device lead plus the buffer that callback renders. Zero without a
    /// live stream, where nothing is being scheduled anyway.
    pub(crate) fn audio_lookahead_us(&self) -> i64 {
        self.audio_clocks().1
    }

    /// Current song position on the audible axis — what the player is hearing — clamped so it can
    /// never step backwards, together with the scheduling lead from that position, read from the same
    /// snapshot ([`song_and_booking_lead_us`]). Judgement, note rendering and replay recording use
    /// the position only; sound scheduling adds the lead and this loop's polling interval on top.
    pub(crate) fn song_and_lookahead_us(&self) -> (i64, i64) {
        let (audible, lookahead) = self.audio_clocks();
        let (value, lead) = song_and_booking_lead_us(audible, lookahead, self.anchor_us, self.song_us_last.get());
        self.song_us_last.set(value);
        (value, lead)
    }

    /// The song position an input that happened at `at` is judged at: the audible axis read at that
    /// instant rather than at the one the input is handled at, so whatever kept the frame thread
    /// from handling it sooner is not added to its timing.
    ///
    /// It is clamped against the last position read, as every reading is, so the run never sees an
    /// input earlier than a clock it has already gone past; that only binds on an input that was
    /// read after a frame had already moved the song on beyond it.
    pub(crate) fn song_us_at(&self, at: Instant) -> i64 {
        let value = song_position_us(self.audio_clocks_at(at).0, self.anchor_us, self.song_us_last.get());
        self.song_us_last.set(value);
        value
    }

    /// Record one input on both clocks so the overlay and the CSV dump can compare the interpolated
    /// reading against the quantised one, stamped with the wall clock it was taken at.
    pub(crate) fn push_timing_sample(&mut self, input_at_us: i64, clock: crate::practice::PracticeClock, judge_delta_us: Option<i64>) {
        let Some(audio) = self.audio.as_ref() else {
            return;
        };
        let snapshot = audio.snapshot();
        let sample = TimingSample {
            wall_us: self.clock.elapsed().as_micros() as i64,
            input_at_us,
            quantized_us: timing_quantized_us(audio.clock_us(), self.anchor_us, clock),
            judge_delta_us,
            frames_at_start: snapshot.frames_at_callback_start,
            buffer_frames: snapshot.buffer_frames,
        };
        self.timing.push(sample);
    }

    /// Feed the clock fit one reading per frame. The soak gate is the scatter of the interpolated
    /// clock around a straight line in wall-clock time, and an unattended autoplay run produces no
    /// key presses at all, so the readings cannot come from the input path.
    pub(crate) fn push_clock_sample(&mut self, song_us: i64) {
        let wall_us = self.clock.elapsed().as_micros() as i64;
        self.timing.push_clock(wall_us, song_us);
    }

    /// Dump every retained timing sample to the path from `--timing-csv` or `RBMS_TIMING_CSV`.
    pub(crate) fn dump_timing_csv(&self) {
        let configured = self.launch.timing_csv.clone().or_else(|| std::env::var(TIMING_CSV_ENV).ok());
        let Some(path) = env_path(configured) else {
            return;
        };
        if self.timing.is_empty() {
            return;
        }
        match self.timing.write_csv(&path) {
            Ok(()) => println!("timing: {} samples -> {}", self.timing.len(), path.display()),
            Err(e) => notify(Level::Error, format!("timing csv write failed ({}): {e}", path.display())),
        }
    }

    /// Append one soak row, reporting a write failure only the first time it happens.
    pub(crate) fn write_soak_row(&mut self, now: Instant, stage: StageId) {
        let stats = self.timing.stats();
        let mix = self.audio.as_ref().map(AudioEngine::mix_stats).unwrap_or_default();
        let snapshot = SoakSnapshot {
            stage: stage.label(),
            rss_mb: self.ram_mb,
            active_voices: mix.active_voices,
            underruns: self.audio.as_ref().map(AudioEngine::underruns).unwrap_or(0),
            drops: self.audio.as_ref().map(AudioEngine::dropped_commands).unwrap_or(0),
            steals: mix.steals,
            hard_steals: mix.hard_steals,
            late: mix.late_schedules,
            ts_fallbacks: self.audio.as_ref().map(AudioEngine::timestamp_fallbacks).unwrap_or(0),
            retire_overflows: self.audio.as_ref().map(AudioEngine::retire_overflows).unwrap_or(0),
            interp_sd_us: stats.interp_residual_sd_us,
            judge_sd_us: stats.judge_delta_sd_us,
        };
        if let Err(e) = self.soak.write_row(now, &snapshot)
            && !self.soak_failed
        {
            self.soak_failed = true;
            notify(Level::Error, format!("soak log write failed: {e}"));
        }
    }

    /// The audio and timing lines of the debug overlay. Built before the GPU is borrowed for
    /// rendering, so it can read the whole app state.
    pub(crate) fn debug_audio_lines(&self, anchor_us: i64, in_play: bool) -> Vec<String> {
        let mut lines = Vec::new();
        if in_play {
            lines.push(format!("AUDIO {} US  ANCHOR {}  LOOKAHEAD {:.2} MS", self.audio_clock_us(), anchor_us, us_to_millis(self.audio_lookahead_us() as f64)));
        }
        if let Some(audio) = self.audio.as_ref() {
            let mix = audio.mix_stats();
            lines.push(format!(
                "STREAM {}  DROP {}  REALLOC {}  UNDERRUN~{}  RETIRE-OF {}",
                if audio.is_alive() { "ALIVE" } else { "DEAD" },
                audio.dropped_commands(),
                audio.scratch_reallocations(),
                audio.underruns(),
                audio.retire_overflows()
            ));
            lines.push(format!(
                "VOICES {}/{}  STEAL {}/{}  LATE {}  TS-FB {}",
                mix.active_voices,
                self.audio_max_voices,
                mix.steals,
                mix.hard_steals,
                mix.late_schedules,
                audio.timestamp_fallbacks()
            ));
            lines.push(output_latency_line(audio.output_latency_reading(), audio.output_latency_target(), audio.output_latency()));
        }
        if let Some(report) = self.audio_report.as_ref() {
            let name: String = report.device_name.chars().take(DEVICE_NAME_OVERLAY_CHARS).collect();
            lines.push(format!("DEVICE {name}  {} HZ  CH {}  FB {}", report.sample_rate, report.channels, report.fallback_step));
        }
        if in_play {
            let t = self.timing.stats();
            lines.push(format!(
                "JUDGE n={}  d(mean) {:+.2}MS  sd {:.2}MS  p95 {:.2}MS",
                t.n,
                us_to_millis(t.judge_delta_mean_us),
                us_to_millis(t.judge_delta_sd_us),
                us_to_millis(t.judge_delta_p95_abs_us as f64)
            ));
            lines.push(format!(
                "CLOCK n={}  fit sd {:.3}MS  quantised gap {:+.2}MS",
                t.clock_n,
                us_to_millis(t.interp_residual_sd_us),
                us_to_millis(t.interp_minus_quantized_mean_us)
            ));
        }
        lines
    }

    /// Print the row under the cursor, after the folders the browser has opened.
    pub(crate) fn print_selection(&mut self) {
        self.play_system_sound(SystemSound::Scratch);
        let total = self.select_items.len();
        let path: String = self.open_titles().iter().map(|title| format!("{title}/")).collect();
        match self.select_items.get(self.sel) {
            Some(SelectItem::Song(i)) => {
                if let Some(e) = self.library.songs().get(*i) {
                    println!("[{}/{}] {path}{} [{}]", self.sel + 1, total, e.title, e.mode.name);
                }
            }
            Some(SelectItem::Folder { label, .. }) => {
                println!("[{}/{}] {path}{label}/", self.sel + 1, total)
            }
            Some(SelectItem::Missing(missing)) => {
                if let Some(chart) = self.missing_chart(missing) {
                    println!("[{}/{}] {path}{} [not in the library]", self.sel + 1, total, chart.title)
                }
            }
            Some(SelectItem::Course(course)) => {
                if let Some(course) = self.table_course(course) {
                    println!("[{}/{}] {path}{} [course of {} stages]", self.sel + 1, total, course.name, course.stage_count())
                }
            }
            None => {}
        }
    }
}

/// A parsed chart with nothing in it, for the screens that have to hold one while its files are
/// still being decoded.
#[cfg(test)]
pub(crate) fn pending_chart_for_tests() -> PendingChart {
    let src = rbms_parser::parse_with(b"#PLAYER 1\n#TITLE pending\n#BPM 120\n", Default::default());
    let mode = rbms_chart::detect_mode(&src, "pending.bms");
    let model = to_model(&src, mode);
    PendingChart {
        session: PlaySession::new(model, SessionOptions::default()),
        lntype: 0,
        ln_mode_key: SCORE_LN_MODE_FROM_CHART.to_string(),
        playback_percent: rbms_config::PLAYBACK_RATE_UNCHANGED_PERCENT,
        graded: None,
        movies: Vec::new(),
    }
}

/// The chart in `bytes`, parsed the way [`AppShared::load`] parses one and with nothing left to
/// decode, for the screens a test has to hand a parsed chart without opening an output stream.
/// `name` is the file name the chart's mode is read from.
#[cfg(test)]
pub(crate) fn loaded_chart_for_tests(bytes: &[u8], name: &str) -> LoadedChart {
    let decoded = decode_chart(bytes, name).expect("the fixture is a chart");
    let overview = ChartOverview::of_model(&decoded.model);
    let session = PlaySession::new(decoded.model, SessionOptions::default());
    LoadedChart {
        chart: PendingChart {
            session,
            lntype: 0,
            ln_mode_key: SCORE_LN_MODE_FROM_CHART.to_string(),
            playback_percent: rbms_config::PLAYBACK_RATE_UNCHANGED_PERCENT,
            graded: None,
            movies: Vec::new(),
        },
        bga: None,
        keysounds: None,
        ghost: None,
        overview,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage::StageHandler;

    #[test]
    fn a_fresh_layout_seed_fits_what_the_score_server_reads_exactly() {
        let now = 1_791_970_074_354_123_456_u128;
        let seed = fresh_layout_seed(now);
        assert!(seed <= LAYOUT_SEED_MASK, "{seed} is above 2^53");
        assert_ne!(seed, 0);
        assert_ne!(fresh_layout_seed(now), fresh_layout_seed(now + 1), "two clocks one nanosecond apart gave the same seed");
        assert_eq!(fresh_layout_seed(1 << 53), 1, "a clock whose kept bits are all zero still gives a seed");
    }

    #[test]
    fn scratch_auto_colour_is_the_shipped_green_until_one_is_set() {
        let mut play = rbms_config::PlayOptions::default();
        assert_eq!(scratch_auto_color(&play), SCRATCH_AUTO_SHIPPED_COLOR);
        assert_eq!(SCRATCH_AUTO_SHIPPED_COLOR, rbms_skin::dst::SkinColor::rgba(0x30, 0xe0, 0x50, u8::MAX));
        let picked = rbms_skin::dst::SkinColor::rgba(0xff, 0x40, 0xc0, 0x80);
        play.scratch_auto_color = Some(picked);
        assert_eq!(scratch_auto_color(&play), picked);
    }

    const BUFFER_US_512_AT_48K: i64 = 10_687;

    fn decoded_images() -> std::collections::HashMap<i32, crate::DecodedImage> {
        [(1, crate::DecodedImage::for_test(vec![1, 2, 3, 4], 1, 1)), (2, crate::DecodedImage::for_test(vec![5, 6, 7, 8], 1, 1))].into_iter().collect()
    }

    fn practice_chart() -> PracticeChart {
        let src =
            rbms_parser::parse_with(b"#PLAYER 1\n#TITLE practice\n#BPM 120\n#BMP01 one.png\n#BMP02 two.png\n#00104:0102\n#00111:0100\n", Default::default());
        let mode = rbms_chart::detect_mode(&src, "practice.bms");
        let model = to_model(&src, mode);
        PracticeChart {
            title: model.meta.title.clone(),
            model,
            mode,
            images: std::collections::HashMap::new(),
            movies: Vec::new(),
            lntype: 0,
            ln_mode_key: SCORE_LN_MODE_FROM_CHART.to_string(),
            judge_setup: rbms_play::JudgeSetup::default(),
            seed: 1,
        }
    }

    fn practice_long_note_model(head_us: i64, end_us: i64) -> rbms_model::Model {
        let mut head = rbms_model::TimeLine::empty(rbms_model::Mode::BEAT_7K.key, head_us, 0.25, 180.0);
        head.scroll = 0.75;
        head.notes[0] = Some(rbms_model::Note {
            kind: rbms_model::NoteKind::LongStart { ln: rbms_model::LnKind::Hcn },
            wav: 11,
            start_us: 7,
            duration_us: 13,
            time_us: head_us,
            section: 0.25,
            layered: vec![rbms_model::Note::normal(12, head_us, 0.25)],
        });
        let mut end = rbms_model::TimeLine::empty(rbms_model::Mode::BEAT_7K.key, end_us, 0.5, 200.0);
        end.scroll = 1.25;
        end.notes[0] = Some(rbms_model::Note {
            kind: rbms_model::NoteKind::LongEnd { ln: rbms_model::LnKind::Hcn },
            wav: 21,
            start_us: 17,
            duration_us: 23,
            time_us: end_us,
            section: 0.5,
            layered: vec![rbms_model::Note::normal(22, end_us, 0.5)],
        });
        rbms_model::Model {
            mode: rbms_model::Mode::BEAT_7K,
            meta: rbms_model::ModelMeta::default(),
            wavmap: Vec::new(),
            bgamap: Vec::new(),
            init_bpm: 120.0,
            timelines: vec![head, end],
            md5: String::new(),
            sha256: String::new(),
        }
    }

    fn long_note_points(model: &rbms_model::Model) -> Vec<(i64, rbms_model::Note)> {
        model
            .timelines
            .iter()
            .flat_map(|timeline| {
                timeline
                    .notes
                    .iter()
                    .flatten()
                    .filter(|note| matches!(note.kind, rbms_model::NoteKind::LongStart { .. } | rbms_model::NoteKind::LongEnd { .. }))
                    .cloned()
            })
            .map(|note| (note.time_us, note))
            .collect()
    }

    fn practice_bga_model(timelines: Vec<rbms_model::TimeLine>) -> rbms_model::Model {
        rbms_model::Model {
            mode: rbms_model::Mode::BEAT_7K,
            meta: rbms_model::ModelMeta::default(),
            wavmap: Vec::new(),
            bgamap: Vec::new(),
            init_bpm: 120.0,
            timelines,
            md5: String::new(),
            sha256: String::new(),
        }
    }

    #[test]
    fn practice_slice_clips_a_long_note_that_started_before_its_range() {
        let sliced = slice_practice_model(&practice_long_note_model(10, 30), 20, 40);
        let points = long_note_points(&sliced);

        assert_eq!(points.iter().map(|(time_us, _)| *time_us).collect::<Vec<_>>(), vec![20, 30]);
        assert!(matches!(points[0].1.kind, rbms_model::NoteKind::LongStart { ln: rbms_model::LnKind::Hcn }));
        assert_eq!(points[0].1.wav, 11);
        assert_eq!(points[0].1.start_us, 7);
        assert_eq!(points[0].1.duration_us, 13);
        assert_eq!(points[0].1.layered.len(), 1);
        assert_eq!(sliced.timelines[0].bpm, 180.0);
        assert_eq!(sliced.timelines[0].scroll, 0.75);
        assert_eq!(rbms_judge::JudgeEngine::from_model_for_mode(&sliced).total_notes(), 2);
    }

    #[test]
    fn practice_slice_clips_a_long_note_that_ends_after_its_range() {
        let sliced = slice_practice_model(&practice_long_note_model(20, 50), 10, 40);
        let points = long_note_points(&sliced);

        assert_eq!(points.iter().map(|(time_us, _)| *time_us).collect::<Vec<_>>(), vec![20, 40]);
        assert!(matches!(points[1].1.kind, rbms_model::NoteKind::LongEnd { ln: rbms_model::LnKind::Hcn }));
        assert_eq!(points[1].1.wav, 21);
        assert_eq!(points[1].1.start_us, 17);
        assert_eq!(points[1].1.duration_us, 23);
        assert_eq!(points[1].1.layered.len(), 1);
        assert_eq!(rbms_judge::JudgeEngine::from_model_for_mode(&sliced).total_notes(), 2);
    }

    #[test]
    fn practice_slice_clips_both_boundaries_of_a_spanning_long_note() {
        let sliced = slice_practice_model(&practice_long_note_model(10, 50), 20, 40);
        let points = long_note_points(&sliced);

        assert_eq!(points.iter().map(|(time_us, _)| *time_us).collect::<Vec<_>>(), vec![20, 40]);
        assert!(matches!(points[0].1.kind, rbms_model::NoteKind::LongStart { .. }));
        assert!(matches!(points[1].1.kind, rbms_model::NoteKind::LongEnd { .. }));
        assert_eq!(rbms_judge::JudgeEngine::from_model_for_mode(&sliced).total_notes(), 2);
    }

    #[test]
    fn practice_slice_does_not_duplicate_long_note_endpoints_on_its_boundaries() {
        let sliced = slice_practice_model(&practice_long_note_model(20, 40), 20, 40);
        let points = long_note_points(&sliced);

        assert_eq!(points.iter().map(|(time_us, _)| *time_us).collect::<Vec<_>>(), vec![20, 40]);
        assert_eq!(sliced.timelines.len(), 2);
        assert_eq!(rbms_judge::JudgeEngine::from_model_for_mode(&sliced).total_notes(), 2);
    }

    #[test]
    fn practice_slice_keeps_a_long_note_fully_inside_its_range_unchanged() {
        let sliced = slice_practice_model(&practice_long_note_model(25, 35), 20, 40);
        let points = long_note_points(&sliced);

        assert_eq!(points.iter().map(|(time_us, _)| *time_us).collect::<Vec<_>>(), vec![25, 35]);
        assert_eq!(points[0].1.wav, 11);
        assert_eq!(points[1].1.wav, 21);
        assert_eq!(sliced.timelines.len(), 2);
        assert_eq!(rbms_judge::JudgeEngine::from_model_for_mode(&sliced).total_notes(), 2);
    }

    #[test]
    fn practice_slice_carries_prior_bga_and_layer_to_its_start() {
        let mut before = rbms_model::TimeLine::empty(rbms_model::Mode::BEAT_7K.key, 10, 0.25, 180.0);
        before.scroll = 0.75;
        before.bga = 3;
        before.layer = 4;
        let later = rbms_model::TimeLine::empty(rbms_model::Mode::BEAT_7K.key, 30, 0.5, 200.0);
        let sliced = slice_practice_model(&practice_bga_model(vec![before, later]), 20, 40);

        assert_eq!(sliced.timelines[0].time_us, 20);
        assert_eq!(sliced.timelines[0].bga, 3);
        assert_eq!(sliced.timelines[0].layer, 4);
        assert_eq!(sliced.timelines[0].bpm, 180.0);
        assert_eq!(sliced.timelines[0].scroll, 0.75);

        let mut session = rbms_play::PlaySession::new(sliced, rbms_play::SessionOptions::default());
        session.tick(rbms_play::SessionClock::at(20), &mut rbms_play::NullSink);
        assert_eq!(session.bga_frame(), 3);
    }

    #[test]
    fn practice_slice_keeps_start_bga_and_layer_events_ahead_of_prior_state() {
        let mut before = rbms_model::TimeLine::empty(rbms_model::Mode::BEAT_7K.key, 10, 0.25, 180.0);
        before.bga = 3;
        before.layer = 4;
        let mut at_start = rbms_model::TimeLine::empty(rbms_model::Mode::BEAT_7K.key, 20, 0.5, 200.0);
        at_start.bga = 6;
        at_start.layer = 7;
        let sliced = slice_practice_model(&practice_bga_model(vec![before, at_start]), 20, 40);

        assert_eq!(sliced.timelines.len(), 1);
        assert_eq!(sliced.timelines[0].bga, 6);
        assert_eq!(sliced.timelines[0].layer, 7);

        let mut session = rbms_play::PlaySession::new(sliced, rbms_play::SessionOptions::default());
        session.tick(rbms_play::SessionClock::at(20), &mut rbms_play::NullSink);
        assert_eq!(session.bga_frame(), 6);
    }

    #[test]
    fn practice_slice_carries_bms_poor_bga_as_its_base_frame() {
        let source = rbms_parser::parse_with(b"#PLAYER 1\n#BPM 120\n#BMP01 poor.png\n#00106:01\n", Default::default());
        let model = rbms_chart::to_model(&source, rbms_chart::detect_mode(&source, "poor.bms"));
        let poor_time_us = model.timelines.iter().find(|timeline| timeline.bga == 1).expect("the poor channel becomes a BGA event").time_us;
        let sliced = slice_practice_model(&model, poor_time_us + 1, poor_time_us + 2);

        assert_eq!(sliced.timelines[0].bga, 1);

        let mut session = rbms_play::PlaySession::new(sliced, rbms_play::SessionOptions::default());
        session.tick(rbms_play::SessionClock::at(poor_time_us + 1), &mut rbms_play::NullSink);
        assert_eq!(session.bga_frame(), 1);
    }

    #[test]
    fn practice_slice_does_not_add_a_bga_boundary_without_an_active_frame() {
        let timeline = rbms_model::TimeLine::empty(rbms_model::Mode::BEAT_7K.key, 10, 0.25, 180.0);
        let sliced = slice_practice_model(&practice_bga_model(vec![timeline]), 20, 40);

        assert!(sliced.timelines.is_empty());
    }

    #[test]
    fn practice_moves_loaded_images_between_the_chart_and_each_slice() {
        let settings = std::env::temp_dir().join(format!("rbms-practice-images-{}.ron", std::process::id()));
        let mut app = App::new(String::new(), Config::default(), LaunchOptions::default(), settings);
        app.shared.practice_requested = true;
        app.shared.practice_chart = Some(Box::new(practice_chart()));
        let mut images = decoded_images();

        assert!(matches!(app.shared.practice_stage_if_requested(&mut images), Some(Stage::Practice(_))));
        assert!(images.is_empty());
        assert_eq!(app.shared.practice_chart.as_ref().expect("practice chart").images.len(), 2);

        let mut panel = crate::practice::PracticePanel::new("practice".to_string(), rbms_model::Mode::BEAT_7K, 60_000, None, 300.0);
        let mut first = app.shared.start_practice_slice(&mut panel).expect("first practice slice");

        assert_eq!(first.bga_count(), 2);
        assert!(app.shared.practice_chart.as_ref().expect("practice chart").images.is_empty());

        first.on_exit(&mut crate::stage::FrameCtx { shared: &mut app.shared, now: std::time::Instant::now(), dt: 0.0 });

        assert_eq!(app.shared.practice_chart.as_ref().expect("practice chart").images.len(), 2);

        let mut second = app.shared.start_practice_slice(&mut panel).expect("second practice slice");
        assert_eq!(second.bga_count(), 2);
        assert!(app.shared.practice_chart.as_ref().expect("practice chart").images.is_empty());

        second.on_exit(&mut crate::stage::FrameCtx { shared: &mut app.shared, now: std::time::Instant::now(), dt: 0.0 });
        assert_eq!(app.shared.practice_chart.as_ref().expect("practice chart").images.len(), 2);
    }

    #[test]
    fn a_looped_slice_is_written_out_to_the_end_of_the_loop() {
        let settings = std::env::temp_dir().join(format!("rbms-practice-loop-{}.ron", std::process::id()));
        let mut app = App::new(String::new(), Config::default(), LaunchOptions::default(), settings);
        let chart = practice_chart();
        let bars = crate::practice::looping::bar_lines(&chart.model);
        let once = rbms_chart::count_playable_notes(&chart.model);
        app.shared.practice_chart = Some(Box::new(chart));
        let mut panel = crate::practice::PracticePanel::new("practice".to_string(), rbms_model::Mode::BEAT_7K, 60_000, None, 300.0).with_bars(bars);
        panel.property.looped = true;

        let play = app.shared.start_practice_slice(&mut panel).expect("a looped slice");

        let run = play.loop_run.as_ref().expect("the slice is a loop");
        let practice = play.practice.as_ref().expect("the slice is a practice");
        assert_eq!((practice.start_us, practice.end_us), (run.looped.start_us, run.looped.end_us()));
        assert!(run.looped.passes > 1);
        assert_eq!(rbms_chart::count_playable_notes(play.session.model()), once * usize::try_from(run.looped.passes).expect("a handful of times"));
        assert!(
            app.shared.practice_chart.as_ref().is_some_and(|chart| rbms_chart::count_playable_notes(&chart.model) == once),
            "the chart itself is left as it is"
        );
    }

    #[test]
    fn a_practice_slice_returns_images_before_the_panel_releases_its_chart() {
        let settings = std::env::temp_dir().join(format!("rbms-practice-release-{}.ron", std::process::id()));
        let mut app = App::new(String::new(), Config::default(), LaunchOptions::default(), settings);
        let mut chart = practice_chart();
        chart.images = decoded_images();
        app.shared.practice_chart = Some(Box::new(chart));
        let panel = crate::practice::PracticePanel::new("practice".to_string(), rbms_model::Mode::BEAT_7K, 60_000, None, 300.0);
        let mut state = crate::stage::PracticeState::new(panel, "practice".to_string());

        let transition = state.handle_key(
            &mut crate::stage::FrameCtx { shared: &mut app.shared, now: std::time::Instant::now(), dt: 0.0 },
            crate::stage::KeyInput { code: KeyCode::Enter, pressed: true, released: false, text: None },
        );
        let Transition::Open(Stage::Play(mut play)) = transition else {
            panic!("practice enter must open a play stage");
        };
        state.on_exit(&mut crate::stage::FrameCtx { shared: &mut app.shared, now: std::time::Instant::now(), dt: 0.0 });
        assert!(app.shared.practice_chart.as_ref().expect("practice chart").images.is_empty());

        play.on_exit(&mut crate::stage::FrameCtx { shared: &mut app.shared, now: std::time::Instant::now(), dt: 0.0 });
        assert_eq!(app.shared.practice_chart.as_ref().expect("practice chart").images.len(), 2);

        state.on_enter(&mut crate::stage::FrameCtx { shared: &mut app.shared, now: std::time::Instant::now(), dt: 0.0 });
        state.on_exit(&mut crate::stage::FrameCtx { shared: &mut app.shared, now: std::time::Instant::now(), dt: 0.0 });

        assert!(app.shared.practice_chart.is_none());
    }

    #[test]
    fn the_song_clock_is_the_audio_clock_rebased_on_the_anchor() {
        assert_eq!(song_position_us(1_500_000, 500_000, 0), 1_000_000);
        assert_eq!(song_position_us(500_000, 500_000, 0), 0);
    }

    #[test]
    fn the_song_clock_never_steps_backwards() {
        let anchor = 500_000;
        let first = song_position_us(1_000_000, anchor, 0);
        let second = song_position_us(999_000, anchor, first);
        assert_eq!(first, 500_000);
        assert_eq!(second, first, "a clock that reads earlier than the last reading is held");
        assert_eq!(song_position_us(1_200_000, anchor, second), 700_000);
    }

    #[test]
    fn an_audio_clock_behind_the_anchor_is_clamped_to_the_start() {
        assert_eq!(song_position_us(499_000, 500_000, 0), 0);
    }

    /// What an AirPods Pro 2 adds before a frame is heard, which a compensating run waits out at
    /// song position zero.
    const AIRPODS_DELAY_US: i64 = 160_000;

    /// A run starts with its song position held at zero until the audible position reaches the
    /// anchor, which is on the booking position ([`rbms_audio::AudioClocks::run_anchor_us`]): the
    /// engine's lead -- the device delay inside it -- and a polling interval past the audible one.
    /// Its sounds still have to be booked from the audible axis: booked from the held position, the
    /// first frames reach the hold further into the chart than the engine asks for, and a sound
    /// booked that early cuts the same sound booked before it short, because the mixer stops a key
    /// the moment it is handed a new play of it. Two hits of one drum sample 100 ms apart at the
    /// start of a run or a practice slice were booked in the same frame, and the first was stopped
    /// before its frame.
    #[test]
    fn a_run_waiting_out_the_device_delay_books_as_far_ahead_as_a_run_on_a_device_without_one() {
        const AUDIBLE_AT_START_US: i64 = 10_000_000;
        const LATER_US: i64 = 50_000;
        const POLL_US: i64 = 16_667;
        for latency_us in [0, AIRPODS_DELAY_US] {
            let lookahead = latency_us + BUFFER_US_512_AT_48K;
            let hold = lookahead + POLL_US;
            let anchor = AUDIBLE_AT_START_US + hold;
            let mut song = 0;
            for elapsed in [0, POLL_US, hold / 2, hold, hold + LATER_US] {
                let (read, lead) = song_and_booking_lead_us(AUDIBLE_AT_START_US + elapsed, lookahead, anchor, song);
                song = read;
                assert_eq!(read, (elapsed - hold).max(0), "{latency_us} us device, {elapsed} us in: the song position");
                assert_eq!(schedule_position_us(read, lead, POLL_US, false), elapsed, "{latency_us} us device, {elapsed} us in: the booking position");
            }
        }
    }

    #[test]
    fn timing_samples_use_the_practice_clock_axis() {
        let clock = crate::practice::PracticeClock::new(30_000_000, 200);
        let quantized_us = timing_quantized_us(45_000_000, 40_000_000, clock);
        assert_eq!(quantized_us, 40_000_000);
        assert_eq!(quantized_us, clock.chart_time_us(5_000_000));
    }

    #[test]
    fn timing_samples_keep_the_normal_clock_axis_unchanged() {
        assert_eq!(timing_quantized_us(45_000_000, 40_000_000, crate::practice::PracticeClock::normal()), 5_000_000);
    }

    #[test]
    fn scheduling_leads_the_audible_axis_by_the_device_lead_and_the_frame_period() {
        let song = 4_000_000;
        let poll = 16_667;
        assert_eq!(schedule_position_us(song, BUFFER_US_512_AT_48K, poll, false), song + BUFFER_US_512_AT_48K + poll);
        assert!(
            schedule_position_us(song, BUFFER_US_512_AT_48K, poll, false) > song + BUFFER_US_512_AT_48K,
            "an onset booked one frame from now must still clear the device lead"
        );
    }

    #[test]
    fn the_manual_analysis_clock_gets_no_lookahead() {
        assert_eq!(schedule_position_us(4_000_000, BUFFER_US_512_AT_48K, 16_667, true), 4_000_000);
    }

    #[test]
    fn a_dead_stream_reports_no_lookahead_so_only_the_poll_interval_remains() {
        assert_eq!(schedule_position_us(4_000_000, 0, 0, false), 4_000_000);
    }

    /// A stream that opens on a delayed device tells the player once, worded for the kind of device,
    /// and says nothing for a delay too small to matter or one that is not being compensated for.
    #[test]
    fn the_player_hears_of_a_compensated_device_delay_only_when_it_matters() {
        let airpods = rbms_audio::OutputLatency::of_frames(7_680, 48_000, true);
        let usb = rbms_audio::OutputLatency::of_frames(1_680, 48_000, false);
        let speakers = rbms_audio::OutputLatency::of_frames(108, 48_000, false);
        assert_eq!(output_latency_notice(Some(airpods), airpods.delay), Some(NoticeText::OutputLatencyCompensatedBluetooth));
        assert_eq!(output_latency_notice(Some(usb), usb.delay), Some(NoticeText::OutputLatencyCompensated));
        assert_eq!(output_latency_notice(Some(speakers), speakers.delay), None, "a built-in speaker's 2 ms is not worth a notice");
        assert_eq!(output_latency_notice(Some(airpods), Duration::ZERO), None, "OUTPUT LATENCY OFF compensates nothing and says nothing");
        assert_eq!(output_latency_notice(None, Duration::ZERO), None);
    }

    /// What a device answers about its delay, under the name it answers with.
    fn reading(device_name: &str, latency: rbms_audio::OutputLatency) -> rbms_audio::DeviceLatency {
        rbms_audio::DeviceLatency { device_name: device_name.to_owned(), latency }
    }

    #[test]
    fn the_debug_overlay_shows_what_the_device_reported_and_what_is_compensated() {
        let airpods = reading("AirPods Pro", rbms_audio::OutputLatency::of_frames(7_680, 48_000, true));
        let named = rbms_audio::LatencyTarget::Named("AirPods Pro".to_owned());
        assert_eq!(
            output_latency_line(Some(&airpods), &named, airpods.latency.delay),
            "OUTPUT LATENCY 7680 FR 160.0 MS BLUETOOTH  COMPENSATED 160.0 MS  FROM AirPods Pro"
        );
        assert_eq!(
            output_latency_line(Some(&airpods), &named, Duration::ZERO),
            "OUTPUT LATENCY 7680 FR 160.0 MS BLUETOOTH  COMPENSATED 0.0 MS  FROM AirPods Pro"
        );
        assert_eq!(output_latency_line(None, &named, Duration::ZERO), "OUTPUT LATENCY NOT REPORTED  COMPENSATED 0.0 MS  ASKED AirPods Pro");
    }

    /// A stream on the system default is asked about whatever the default is now, so the line
    /// names the device that answered, which need not be the one the stream opened on, and says it
    /// is the default. A long name is cut where the DEVICE line cuts it.
    #[test]
    fn the_debug_overlay_names_the_device_the_delay_was_read_from() {
        let default = rbms_audio::LatencyTarget::SystemDefault;
        let airpods = reading("AirPods Pro", rbms_audio::OutputLatency::of_frames(7_680, 48_000, true));
        assert_eq!(
            output_latency_line(Some(&airpods), &default, airpods.latency.delay),
            "OUTPUT LATENCY 7680 FR 160.0 MS BLUETOOTH  COMPENSATED 160.0 MS  FROM DEFAULT AirPods Pro"
        );
        assert_eq!(output_latency_line(None, &default, Duration::ZERO), "OUTPUT LATENCY NOT REPORTED  COMPENSATED 0.0 MS  ASKED DEFAULT");
        let long = reading("Galaxy Buds2 Pro of the living room", airpods.latency);
        let line = output_latency_line(Some(&long), &default, airpods.latency.delay);
        let cut: String = long.device_name.chars().take(DEVICE_NAME_OVERLAY_CHARS).collect();
        assert!(line.ends_with(&format!("FROM DEFAULT {cut}")), "{line}");
    }

    /// The player is told about a compensated delay once per device and figure: a stream reopened
    /// on the same device for a new buffer, sample rate or polyphony says nothing again, and a run
    /// that starts on a device the system default moved to (AirPods connected while the app runs),
    /// or on a delay that changed, says so, naming the device the delay was read from.
    #[test]
    fn the_player_is_told_of_a_device_delay_again_only_when_the_device_or_the_figure_changed() {
        let airpods = reading("AirPods Pro", rbms_audio::OutputLatency::of_frames(7_680, 48_000, true));
        let speakers = reading("MacBook Pro Speakers", rbms_audio::OutputLatency::of_frames(108, 48_000, false));
        let usb = reading("USB DAC", rbms_audio::OutputLatency::of_frames(1_680, 48_000, false));
        let game_mode = reading("AirPods Pro", rbms_audio::OutputLatency::of_frames(4_800, 48_000, true));

        let (notice, told) = output_latency_notice_to_give(None, Some(&airpods), airpods.latency.delay).expect("a first 160 ms delay is told");
        assert_eq!(notice, NoticeText::OutputLatencyCompensatedBluetooth);
        assert_eq!(told, OutputLatencyNotice { device_name: "AirPods Pro".to_owned(), compensated_ms: 160 });
        assert_eq!(output_latency_notice_to_give(Some(&told), Some(&airpods), airpods.latency.delay), None, "the same device reopened says nothing again");

        let (_, moved) = output_latency_notice_to_give(Some(&told), Some(&usb), usb.latency.delay).expect("another device is told");
        assert_eq!(moved.device_name, "USB DAC", "the notice names the device the delay was read from");
        let (_, changed) = output_latency_notice_to_give(Some(&told), Some(&game_mode), game_mode.latency.delay).expect("a changed figure is told");
        assert_eq!(changed.compensated_ms, 100);

        assert_eq!(output_latency_notice_to_give(Some(&told), Some(&speakers), speakers.latency.delay), None, "a delay too small to matter is never told");
        assert_eq!(output_latency_notice_to_give(None, Some(&airpods), Duration::ZERO), None, "OUTPUT LATENCY OFF tells nothing");
        assert_eq!(output_latency_notice_to_give(None, None, Duration::ZERO), None, "a device that does not say tells nothing");
    }

    #[test]
    fn the_poll_horizon_holds_a_frame_spike_and_then_decays() {
        assert_eq!(schedule_poll_interval_us(0, 8_000), 8_000);
        assert_eq!(schedule_poll_interval_us(0, 0), MIN_SCHEDULE_POLL_US, "a zero frame time still leaves a horizon");
        assert_eq!(schedule_poll_interval_us(0, 10_000_000), MAX_SCHEDULE_POLL_US, "a stall does not book a second of sound early");

        let spike = schedule_poll_interval_us(8_000, 40_000);
        assert_eq!(spike, 40_000);
        let next = schedule_poll_interval_us(spike, 8_000);
        assert!(next < spike && next > 8_000, "the spike decays instead of vanishing or sticking, got {next}");

        let mut held = spike;
        for _ in 0..200 {
            held = schedule_poll_interval_us(held, 8_000);
        }
        assert_eq!(held, 8_000, "a settled frame time wins in the end");
    }

    #[test]
    fn a_row_that_keeps_moving_pushes_the_reopen_back_instead_of_firing_mid_edit() {
        let start = Instant::now();
        let first = audio_reopen_deadline(true, None, start).expect("a change arms the debounce");
        assert_eq!(first, start + AUDIO_REOPEN_DEBOUNCE);

        let later = start + AUDIO_REOPEN_DEBOUNCE / 2;
        let second = audio_reopen_deadline(true, Some(first), later).expect("a second change rearms it");
        assert!(second > first, "the deadline must follow the last change, not the first");
        assert_eq!(second, later + AUDIO_REOPEN_DEBOUNCE);

        let settled = later + Duration::from_millis(1);
        assert_eq!(audio_reopen_deadline(false, Some(second), settled), Some(second), "an idle frame leaves the deadline alone");
        assert_eq!(audio_reopen_deadline(false, None, settled), None, "no change, nothing armed");
    }

    #[test]
    fn reopening_the_stream_waits_while_a_chart_owns_it() {
        let stages = [
            (StageId::Decide, true),
            (StageId::Play, true),
            (StageId::Loading, true),
            (StageId::Result, true),
            (StageId::Practice, true),
            (StageId::Select, false),
            (StageId::Settings, false),
        ];
        for (stage, blocked) in stages {
            assert_eq!(audio_reopen_blocked(stage, false), blocked, "stage {stage:?}");
        }
        assert!(audio_reopen_blocked(StageId::Select, true), "keysounds are still decoding");
    }

    /// The practice screen plays slice after slice from the bank its chart's load filled, and
    /// nothing fills it again: a reopen there would leave every later slice silent. A reopen armed
    /// on the settings screen just before a chart was picked for practice came due there.
    #[test]
    fn the_practice_screen_owns_the_chart_bank_so_a_reopen_waits_for_it() {
        assert!(stage_owns_chart_audio(StageId::Practice), "the slices sound from the bank the load filled");
        assert!(audio_reopen_blocked(StageId::Practice, false), "reopening here would throw the chart's keysounds away");
    }

    #[test]
    fn the_result_screen_still_owns_the_chart_bank_so_a_reopen_waits_for_it() {
        assert!(stage_owns_chart_audio(StageId::Result), "the bank is only handed back when the run is left");
        assert!(audio_reopen_blocked(StageId::Result, false), "reopening here would throw the chart's keysounds away");
        for stage in StageId::ALL {
            assert_eq!(audio_reopen_blocked(stage, false), stage_owns_chart_audio(stage), "stage {stage:?}");
        }
    }

    #[test]
    fn entering_play_releases_the_preview_and_the_previous_chart() {
        assert_eq!(released_namespaces(true), &[IdNamespace::PREVIEW, IdNamespace::PLAY]);
    }

    #[test]
    fn leaving_play_releases_only_the_chart_so_a_preview_can_keep_sounding() {
        assert_eq!(released_namespaces(false), &[IdNamespace::PLAY]);
    }

    #[test]
    fn the_released_namespaces_do_not_overlap() {
        for id in [IdNamespace::PLAY.base, IdNamespace::PLAY.base + IdNamespace::PLAY.len - 1] {
            assert!(IdNamespace::PLAY.contains(id));
            assert!(!IdNamespace::PREVIEW.contains(id));
        }
        for id in [IdNamespace::PREVIEW.base, IdNamespace::PREVIEW.base + IdNamespace::PREVIEW.len - 1] {
            assert!(IdNamespace::PREVIEW.contains(id));
            assert!(!IdNamespace::PLAY.contains(id));
        }
    }

    #[test]
    fn a_reopen_falls_back_to_the_last_working_settings_then_the_defaults() {
        let requested = AudioOptions { device_name: Some("Studio".into()), sample_rate: Some(96_000), buffer_frames: Some(128), max_voices: 256 };
        let last_ok = AudioOptions { device_name: Some("Built-in".into()), sample_rate: None, buffer_frames: None, max_voices: 512 };
        let attempts = reopen_attempts(requested.clone(), Some(last_ok.clone()));
        assert_eq!(attempts, vec![requested, last_ok, AudioOptions::default()]);
    }

    #[test]
    fn a_reopen_never_retries_the_same_settings_twice() {
        assert_eq!(reopen_attempts(AudioOptions::default(), Some(AudioOptions::default())), vec![AudioOptions::default()]);
        let requested = AudioOptions { buffer_frames: Some(256), ..AudioOptions::default() };
        assert_eq!(reopen_attempts(requested.clone(), None), vec![requested, AudioOptions::default()]);
    }

    #[test]
    fn every_stage_has_a_distinct_soak_label() {
        let mut names: Vec<&str> = StageId::ALL.iter().map(|s| s.label()).collect();
        let total = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), total);
        assert_eq!(StageId::Play.label(), "Play");
    }
}
