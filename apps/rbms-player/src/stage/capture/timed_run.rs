//! A run of a chart somebody plays all through, a little off every note, and the screens drawn of it.
//!
//! The other captures of a result scene are of a chart the engine plays, which hits every note on it,
//! or of one nobody plays. What a result screen says of a run's timing says nothing of either. The
//! hand here is a made-up one that is the same every time: it leans one way and then the other as the
//! chart goes on, scatters around that, is worse on the turntable, and lets a note in fifty go by.

use rbms_model::NoteKind;

use super::*;

/// The chart the run is of: how many measures it has, its tempo, and what each measure has on it, a
/// row of sixteenths a lane.
const TIMED_MEASURES: u32 = 48;
const TIMED_BPM: u32 = 150;
const TIMED_ROWS: [(&str, &str); 6] = [
    ("16", "01000000000000000100000000000000"),
    ("11", "01000100000001000000010001000000"),
    ("13", "00010000010000010000000100000100"),
    ("15", "00000100000100000100010000000001"),
    ("18", "01000000010000000001000000010000"),
    ("19", "00000001000001000000000001000001"),
];

/// How far the hand scatters around where it leans on a key and on a turntable, and how far it leans,
/// in microseconds; how many notes it takes to lean one way, the other, and back; and one in how many
/// it lets go by.
const KEY_SCATTER_US: i64 = 26_000;
const SCRATCH_SCATTER_US: i64 = 44_000;
const LEAN_US: f64 = 14_000.0;
const LEAN_NOTES: f64 = 260.0;
const LET_GO_EVERY: u64 = 50;

/// How long a key stays down on a note that is no long note.
const TAP_US: i64 = 30_000;

/// The multiplier, the increment and the discarded low bits of the generator the scatter comes from.
const SCATTER_STEP: (u64, u64, u32) = (6_364_136_223_846_793_005, 1_442_695_040_888_963_407, 33);

/// The chart, as a file of its own folder.
fn timed_chart(tag: &str) -> PathBuf {
    let mut text = format!(
        "#PLAYER 1\n#GENRE Capture Genre\n#TITLE Timed Run\n#ARTIST Capture Artist\n#BPM {TIMED_BPM}\n#PLAYLEVEL 9\n#DIFFICULTY 4\n#RANK 3\n#TOTAL 420\n#WAV01 a.wav\n"
    );
    for measure in 1..=TIMED_MEASURES {
        for (channel, row) in TIMED_ROWS {
            text.push_str(&format!("#{measure:03}{channel}:{row}\n"));
        }
    }
    let path = settings_of(&format!("{tag}-chart")).with_file_name("timed.bms");
    std::fs::write(&path, text).expect("the chart is written");
    path
}

/// What the hand does over the chart, in the order it does it: the moment, the lane, and whether the
/// key goes down.
fn strokes(model: &rbms_model::Model) -> Vec<(i64, usize, bool)> {
    let mut drawn = 1u64;
    let mut scatter = |reach: i64| {
        let mut one = || {
            drawn = drawn.wrapping_mul(SCATTER_STEP.0).wrapping_add(SCATTER_STEP.1);
            (drawn >> SCATTER_STEP.2) as f64 / f64::from(u32::MAX >> 2) - 1.0
        };
        ((one() + one() + one()) / 3.0 * reach as f64) as i64
    };
    let mut done = Vec::new();
    let mut count = 0u64;
    for timeline in &model.timelines {
        for (lane, note) in timeline.notes.iter().enumerate() {
            if !note.as_ref().is_some_and(|note| matches!(note.kind, NoteKind::Normal)) {
                continue;
            }
            count += 1;
            let reach = if model.mode.is_scratch(lane) { SCRATCH_SCATTER_US } else { KEY_SCATTER_US };
            let lean = (count as f64 / LEAN_NOTES * std::f64::consts::TAU).sin() * LEAN_US;
            let down_us = timeline.time_us - lean as i64 + scatter(reach);
            if !count.is_multiple_of(LET_GO_EVERY) {
                done.extend([(down_us, lane, true), (down_us + TAP_US, lane, false)]);
            }
        }
    }
    done.sort_by_key(|(at_us, ..)| *at_us);
    done
}

/// The session the hand leaves of the chart at `chart`, begun with `options` and played to its end.
fn timed_session(app: &mut App, chart: &Path, options: SessionOptions) -> PlaySession {
    let source = std::fs::read_to_string(chart).expect("the chart reads back");
    let model = chart_model(&source, &chart.to_string_lossy(), Some(rbms_model::Mode::BEAT_7K));
    let end_us = rbms_play::play_time_ms(&model, false) * MICROS_PER_MILLI + RESULT_RUN_MARGIN_US;
    let done = strokes(&model);
    app.shared.chart_path = chart.to_string_lossy().into_owned();
    app.shared.mode = model.mode;
    app.shared.config.play.autoplay = false;
    let mut session = PlaySession::new(model, options);
    let mut frame_us = 0;
    let mut run_on = |session: &mut PlaySession, to_us: i64| {
        while frame_us < to_us {
            session.tick(SessionClock::at(frame_us), &mut NullSink);
            frame_us += RESULT_RUN_FRAME_US;
        }
    };
    for (at_us, lane, down) in done {
        run_on(&mut session, at_us);
        if down {
            session.press(lane, at_us, &mut NullSink);
        } else {
            session.release(lane, at_us);
        }
    }
    run_on(&mut session, end_us);
    session
}

/// An app drawing with the default pack whose result scene is up for the hand's run, held against a
/// target a little better than it, and the size the pack's result document was authored at.
pub(super) fn timed_result_app(tag: &str) -> (App, (u32, u32)) {
    timed_result_app_on(tag, SessionOptions::default(), None)
}

/// The same for a run begun with `options`, on the grade gauge when `graded` says how it began.
fn timed_result_app_on(tag: &str, options: SessionOptions, graded: Option<crate::grade_gauge::GradedRun>) -> (App, (u32, u32)) {
    let mut app = pack_app(&default_pack(), tag);
    let size = authored_size(&app, SKIN_TYPE_RESULT).expect("the default pack has a result document");
    app.shared.config.judge.target = rbms_config::ScoreTarget::RateAaaPlus;
    let chart = timed_chart(tag);
    let session = timed_session(&mut app, &chart, options);
    let mut played = PlayState::new(session, std::collections::HashMap::new(), 0, SCORE_LN_MODE_FROM_CHART.to_string());
    played.graded = graded;
    let entered = enter_result(&mut played, &mut app.shared);
    assert!(matches!(entered, Transition::To(Stage::Result(_))), "the run did not reach the result screen");
    app.switch(entered);
    (app, size)
}

/// The result scene of the hand's run is drawn with no figure missing: the judgements that came early
/// and late on the keys and on the turntable are both there to be told apart.
#[test]
fn the_default_pack_draws_the_result_of_a_run_that_was_off_on_the_keys_and_on_the_turntable() {
    let (mut app, size) = timed_result_app("timed-result");
    let saved = walk_result_scene(&mut app, SKIN_TYPE_RESULT, size, "timed-result").unwrap_or_else(|reason| panic!("not drawn: {reason}"));
    assert!(!saved.is_empty() && app.shared.skin_warnings(SKIN_TYPE_RESULT).is_empty());
}

/// The second page of graphs draws the same run's score against its target and every one of its notes,
/// and is on show only once the player turned to it.
#[test]
fn the_default_pack_draws_the_second_page_of_graphs_once_it_is_turned_to() {
    let (mut app, size) = timed_result_app("timed-graphs");
    app.shared.second_result_graphs = true;
    let saved = walk_result_scene(&mut app, SKIN_TYPE_RESULT, size, "timed-graphs").unwrap_or_else(|reason| panic!("not drawn: {reason}"));
    assert!(!saved.is_empty() && app.shared.skin_warnings(SKIN_TYPE_RESULT).is_empty());
}

/// The result of the same run on a course's gauge is drawn on that gauge, with the line that says
/// nothing of it was kept.
#[test]
fn the_default_pack_draws_the_result_of_a_run_on_the_grade_gauge() {
    let options = SessionOptions { initial_gauge: Some((rbms_judge::gauge::GaugeIndex::ExClass, 100.0)), ..SessionOptions::default() };
    let (mut app, size) = timed_result_app_on("graded-result", options, Some(crate::grade_gauge::GradedRun { started: None }));
    let saved = walk_result_scene(&mut app, SKIN_TYPE_RESULT, size, "graded-result").unwrap_or_else(|reason| panic!("not drawn: {reason}"));
    assert!(!saved.is_empty() && app.shared.skin_warnings(SKIN_TYPE_RESULT).is_empty());
}
