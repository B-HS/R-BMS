//! What the PLAY screen does with a run: the escape modes, the in-play controls, the timing split
//! it keeps for the HUD, and the summary it hands to the result screen.
//!
//! What the screen *paints* is pinned next door in `render_tests_play.rs`; what a keystroke does to
//! the run in progress is here.
#![allow(clippy::wildcard_imports)]

use super::*;
use crate::stage::{KeyInput, Stage};
use crate::{App, Config, LaunchOptions};
use rbms_play::SessionOptions;

/// A one-measure 7-key chart, enough for a session with real lanes.
const CHART: &str = "#PLAYER 1\n#TITLE t\n#BPM 120\n#WAV01 a.wav\n#00111:0101\n";

/// How far before a note a test press lands, well inside the widest window that still counts.
const EARLY_BY_US: i64 = 4_000;

/// How far after a note a test press lands.
const LATE_BY_US: i64 = 4_000;

/// One frame of the clock a replay is fed against.
const REPLAY_STEP_US: i64 = 16_000;

/// How far past the last note a replay is run, so every recorded input is reached.
const REPLAY_TAIL_US: i64 = 1_000_000;

/// An app with no window, no audio and no server, set to interactive play so the lane path is
/// live. `App::new` never opens an output stream, so `shared.audio` is the "no device" case.
fn app() -> App {
    let dir = std::env::temp_dir().join(format!("rbms-play-stage-tests-{}-{:?}", std::process::id(), std::thread::current().id()));
    let mut config = Config::default();
    config.play.autoplay = false;
    let mut app = App::new(String::new(), config, LaunchOptions::default(), dir.join("settings.ron"));
    app.shared.replay = None;
    app
}

fn state_of(chart: &str) -> PlayState {
    let src = rbms_parser::parse_with(chart.as_bytes(), Default::default());
    let mode = rbms_chart::detect_mode(&src, "t.bms");
    let model = rbms_chart::to_model(&src, mode);
    PlayState::new(PlaySession::new(model, SessionOptions::default()), std::collections::HashMap::new(), 0, SCORE_LN_MODE_FROM_CHART.to_string())
}

fn play_state() -> PlayState {
    state_of(CHART)
}

/// The same chart set up to reproduce `events` rather than to take input, which is what a replay
/// and an autoplay run both look like to this screen.
fn replay_state(events: Vec<rbms_store::ReplayEvent>) -> PlayState {
    let src = rbms_parser::parse_with(CHART.as_bytes(), Default::default());
    let mode = rbms_chart::detect_mode(&src, "t.bms");
    let model = rbms_chart::to_model(&src, mode);
    let replay = rbms_store::Replay {
        chart_options: Default::default(),
        chart_path: String::new(),
        md5: String::new(),
        mode: mode.name.to_string(),
        random: String::new(),
        seed: 0,
        offset_ms: 0,
        scratch_auto: false,
        gauge: String::new(),
        judge: rbms_store::ReplayJudge::default(),
        events,
    };
    let options = SessionOptions { replay: Some(replay), ..SessionOptions::default() };
    PlayState::new(PlaySession::new(model, options), std::collections::HashMap::new(), 0, SCORE_LN_MODE_FROM_CHART.to_string())
}

fn key(code: KeyCode, pressed: bool) -> KeyInput<'static> {
    KeyInput { code, pressed, released: !pressed, text: None }
}

/// Send one key to a running chart at `now` and report where it left the app.
fn press_at(state: &mut PlayState, app: &mut App, code: KeyCode, pressed: bool, now: Instant) -> Transition {
    state.handle_key(&mut FrameCtx { shared: &mut app.shared, now, dt: 0.0 }, key(code, pressed))
}

/// Whether a transition leaves the chart, which is what abandoning a run looks like.
fn leaves_the_chart(transition: &Transition) -> bool {
    !matches!(transition, Transition::Stay)
}

/// What Escape has always done, and what a fresh install still holds.
#[test]
fn escape_abandons_a_run_on_the_first_press_by_default() {
    let mut app = app();
    assert_eq!(app.shared.config.play.play_escape, PlayEscape::Immediate, "the shipped setting is the one the key has always had");
    let mut state = play_state();
    let now = Instant::now();
    assert!(leaves_the_chart(&press_at(&mut state, &mut app, KeyCode::Escape, true, now)));
}

/// Every other screen acts on the press. A release carried in from the screen before — the Escape
/// that left it — must not take the run away the moment it starts.
#[test]
fn escape_letting_go_never_abandons_a_run_under_any_setting() {
    for mode in [PlayEscape::Immediate, PlayEscape::Hold, PlayEscape::Double] {
        let mut app = app();
        app.shared.config.play.play_escape = mode;
        let mut state = play_state();
        let now = Instant::now();
        assert!(!leaves_the_chart(&press_at(&mut state, &mut app, KeyCode::Escape, false, now)), "{mode:?} abandoned the run on a release");
    }
}

/// Holding is the guard for a player who keeps hitting the key by accident: a press that is let
/// go of again leaves the run alone.
#[test]
fn escape_held_briefly_leaves_the_run_alone() {
    let mut app = app();
    app.shared.config.play.play_escape = PlayEscape::Hold;
    let mut state = play_state();
    let now = Instant::now();
    assert!(!leaves_the_chart(&press_at(&mut state, &mut app, KeyCode::Escape, true, now)), "the press alone must not end the run");
    assert!(!state.escape_hold_elapsed(now + ESC_HOLD / 2), "and neither does half the hold");
    press_at(&mut state, &mut app, KeyCode::Escape, false, now + ESC_HOLD / 2);
    assert!(!state.escape_hold_elapsed(now + ESC_HOLD * 2), "letting go cancels the hold outright");
}

#[test]
fn escape_held_long_enough_abandons_the_run() {
    let mut app = app();
    app.shared.config.play.play_escape = PlayEscape::Hold;
    let mut state = play_state();
    let now = Instant::now();
    press_at(&mut state, &mut app, KeyCode::Escape, true, now);
    assert!(state.escape_hold_elapsed(now + ESC_HOLD), "the hold is up");
    let moved = state.update(&mut FrameCtx { shared: &mut app.shared, now: now + ESC_HOLD, dt: 0.0 });
    assert!(leaves_the_chart(&moved), "the frame the hold completes on leaves the chart");
}

#[test]
fn escape_pressed_twice_in_time_abandons_the_run_and_once_does_not() {
    let mut app = app();
    app.shared.config.play.play_escape = PlayEscape::Double;
    let mut state = play_state();
    let now = Instant::now();
    assert!(!leaves_the_chart(&press_at(&mut state, &mut app, KeyCode::Escape, true, now)), "one press arms the pair");
    let late = now + ESC_DOUBLE * 2;
    assert!(!leaves_the_chart(&press_at(&mut state, &mut app, KeyCode::Escape, true, late)), "a press too late arms a new pair rather than leaving");
    assert!(leaves_the_chart(&press_at(&mut state, &mut app, KeyCode::Escape, true, late + ESC_DOUBLE / 2)), "the second half of a pair leaves");
}

/// A run with nothing left to hit is finished, not abandoned, so it reaches the result screen
/// on one press whatever guard the setting asks for.
#[test]
fn a_finished_run_reaches_the_result_screen_under_every_escape_setting() {
    for mode in [PlayEscape::Immediate, PlayEscape::Hold, PlayEscape::Double] {
        let mut app = app();
        app.shared.config.play.play_escape = mode;
        let mut state = play_state();
        state.session.tick(SessionClock::at(state.session.last_time_us() + 1_000_000), &mut NullSink);
        assert!(state.session.all_notes_resolved(), "the fixture run is over");
        let moved = press_at(&mut state, &mut app, KeyCode::Escape, true, Instant::now());
        assert!(matches!(moved, Transition::To(Stage::Result(_))), "{mode:?} did not reach the result screen");
    }
}

/// A hold of Escape that completes while the run is closing takes it to its result screen, as the
/// press of the key does. It does not count the notes the run never reached as POORs the closing
/// itself never counted, which a run left by the same hold a frame earlier would have.
#[test]
fn escape_held_through_a_closing_run_reaches_the_result_screen_with_the_notes_it_judged() {
    let mut app = app();
    app.shared.config.play.play_escape = PlayEscape::Hold;
    let mut state = play_state();
    let notes = note_times(&state);
    hit(&mut state, 0, notes[0]);
    let judged = state.session.summary().total_judged;
    assert!(judged > 0 && !state.session.all_notes_resolved(), "the fixture run is left part-way");
    let now = Instant::now();
    press_at(&mut state, &mut app, KeyCode::Escape, true, now);
    state.scene = Some(PlayScene::failed());
    assert!(state.escape_hold_elapsed(now + ESC_HOLD), "the hold, begun while the run was playing, is up as it fails");

    let moved = state.leave_run(&mut FrameCtx { shared: &mut app.shared, now: now + ESC_HOLD, dt: 0.0 });
    assert!(matches!(moved, Transition::To(Stage::Result(_))), "a closing run is not abandoned");
    let stored = app.shared.scoredb.as_ref().expect("the database").all_plays().expect("the history reads");
    let [log] = stored.as_slice() else {
        panic!("one run ended and {} rows were stored", stored.len());
    };
    assert_eq!(log.judge.total(), judged, "no note the run never reached was counted for it");
}

#[test]
fn a_practice_slice_uses_absolute_chart_time_for_clock_schedule_and_end() {
    let mut panel = crate::practice::PracticePanel::new("md5".to_string(), Mode::BEAT_7K, 60_000, None, 300.0);
    panel.property.start_ms = 30_000;
    panel.property.end_ms = 45_000;
    panel.property.freq = 200;
    let mut state = play_state();
    state.set_practice(panel.start());
    let clock = state.practice_clock();

    assert_eq!(clock.chart_time_us(0), 30_000_000);
    assert_eq!(clock.chart_time_us(10_000_000), 50_000_000);
    let scheduled_engine_us = schedule_position_us(10_000_000, 2_000_000, 3_000_000, false);
    assert_eq!(clock.chart_time_us(scheduled_engine_us), 60_000_000);
    assert!(!state.run_is_over(44_999_999));
    assert!(state.run_is_over(45_000_000));
}

/// The whole of the fixture chart as one practice slice, at `freq` percent of its speed.
fn whole_chart_slice(freq: i32) -> crate::practice::PracticeSession {
    const CHART_MS: i32 = 60_000;
    let mut panel = crate::practice::PracticePanel::new("md5".to_string(), Mode::BEAT_7K, CHART_MS, None, 300.0);
    panel.property.start_ms = 0;
    panel.property.end_ms = CHART_MS;
    panel.property.freq = freq;
    panel.start()
}

/// A chart that shows pictures 1 and 2 behind it, one after the other.
const BGA_CHART: &str = "#PLAYER 1\n#TITLE t\n#BPM 120\n#BMP01 one.png\n#BMP02 two.png\n#00104:0102\n#00111:0100\n";

/// The side of [`BGA_CHART`]'s pictures: past 256 pixels, so each is a texture of its own size.
const BGA_SIDE: u32 = 300;

/// [`BGA_CHART`] with its pictures decoded under a plan that left every look of them out, as the
/// whole chart's plan does when the pictures before a practice slice fill its allowance.
fn bga_state_left_out_of_the_plan() -> PlayState {
    let src = rbms_parser::parse_with(BGA_CHART.as_bytes(), Default::default());
    let model = rbms_chart::to_model(&src, rbms_chart::detect_mode(&src, "t.bms"));
    let left_out = || {
        let mut image = crate::DecodedImage::for_test(vec![u8::MAX; (BGA_SIDE * BGA_SIDE) as usize * rbms_render::BYTES_PER_PIXEL], BGA_SIDE, BGA_SIDE);
        image.prepared.ahead = Some(Vec::new());
        image
    };
    let images = std::collections::HashMap::from([(1, left_out()), (2, left_out())]);
    PlayState::new(PlaySession::new(model, SessionOptions::default()), images, 0, SCORE_LN_MODE_FROM_CHART.to_string())
}

/// The pictures a frame before play uploads ahead of it for `state`'s background, with room for all.
fn preload_background(state: &mut PlayState) -> Vec<(i32, rbms_render::skin_render::frame::BgaLook)> {
    let mut pixels = crate::stage::HeadlessCanvas::new(1, 1);
    let PlayState { background_textures, background, bga, .. } = state;
    background_textures.preload(&mut pixels, background, |number| bga.get(&number).map(crate::assets::bga_picture), usize::MAX)
}

/// A practice slice uploads its pictures ahead of play in its own order: the plan their decodes
/// carry is the whole chart's, which may have left the slice's pictures out only because the
/// chart's earlier ones filled the allowance. A run of the whole chart keeps to the plan.
#[test]
fn a_practice_slice_uploads_its_background_ahead_past_the_whole_charts_plan() {
    const FULL_SPEED: i32 = 100;
    use rbms_render::skin_render::frame::BgaLook;
    let mut run = bga_state_left_out_of_the_plan();
    assert_eq!(preload_background(&mut run), Vec::new(), "a run of the whole chart uploaded a look its plan left out");

    let mut slice = bga_state_left_out_of_the_plan();
    slice.set_practice(whole_chart_slice(FULL_SPEED));
    assert_eq!(preload_background(&mut slice), vec![(1, BgaLook::Plain), (2, BgaLook::Plain)], "the slice's pictures were left for its frames to upload");
}

/// A slice played at half speed is judged in the player's own time, as the reference judges the
/// chart it retimed (`BMSModelUtils.changeFrequency`): 30 ms late is a GREAT, as it is at full
/// speed, not the PGREAT the 15 ms of the chart it covers would be.
#[test]
fn a_practice_slice_at_half_speed_judges_in_the_players_own_time() {
    const HALF_SPEED: i32 = 50;
    const REAL_LATE_US: i64 = 30_000;
    let mut state = play_state();
    state.set_practice(whole_chart_slice(HALF_SPEED));
    let clock = state.practice_clock();
    let note_us = note_times(&state)[0];
    let pressed_us = clock.chart_time_us(clock.engine_time_us(note_us) + REAL_LATE_US);
    let judged = state.session.press(0, pressed_us, &mut rbms_play::NullSink).expect("the press is in range");
    assert_eq!(judged.judge, rbms_judge::Judge::Great);
    assert_eq!(judged.delta_us, -REAL_LATE_US, "the timing reported is the player's");
}

/// A practice slice keeps its gauge: one on HARD that empties goes on being judged to the slice's
/// end rather than standing still with the slice running, whatever GAUGE AUTO SHIFT says for a play.
#[test]
fn a_practice_slice_whose_gauge_empties_keeps_judging() {
    const NEARLY_EMPTY: f32 = 1.0;
    let src = rbms_parser::parse_with(CHART.as_bytes(), Default::default());
    let model = rbms_chart::to_model(&src, rbms_chart::detect_mode(&src, "t.bms"));
    let options = SessionOptions {
        gauge: rbms_judge::GaugeKind::Hard,
        initial_gauge: Some((rbms_judge::gauge::GaugeIndex::Hard, NEARLY_EMPTY)),
        ..SessionOptions::default()
    };
    let mut state = PlayState::new(PlaySession::new(model, options), std::collections::HashMap::new(), 0, SCORE_LN_MODE_FROM_CHART.to_string());
    assert_eq!(state.session.judge_setup().gauge_auto_shift, rbms_judge::gauge::GaugeAutoShift::None, "the setting that fails a play");
    state.set_practice(whole_chart_slice(100));
    let [first_us, second_us, ..] = note_times(&state)[..] else {
        panic!("the fixture chart has two notes");
    };
    state.session.tick(SessionClock::at(second_us - LATE_BY_US), &mut NullSink);
    assert_eq!(state.session.judge().gauge.value(), 0.0, "the first note went by and emptied the gauge at {first_us}");
    assert!(!state.session.is_failed(), "a locked gauge does not fail the slice");
    let judged = state.session.press(0, second_us, &mut NullSink).expect("the second note is still judged");
    assert_eq!(judged.judge, rbms_judge::Judge::PerfectGreat);
    assert!(!state.run_is_over(second_us), "the slice runs to its own end");
}

#[test]
fn a_press_is_recorded_for_the_replay_even_with_no_output_device() {
    let mut app = app();
    assert!(app.shared.audio.is_none(), "the fixture is the audio-unavailable case");
    let lane_key = app.shared.active_keys.first().map(|(code, _)| *code).expect("the default key config binds lane 0");

    let mut state = play_state();
    let now = std::time::Instant::now();
    let let_go = now + Duration::from_millis(u64::from(app.shared.config.play.key_debounce_ms));
    state.handle_key(&mut FrameCtx { shared: &mut app.shared, now, dt: 0.0 }, key(lane_key, true));
    state.handle_key(&mut FrameCtx { shared: &mut app.shared, now: let_go, dt: 0.0 }, key(lane_key, false));

    let events = state.session.recorded_events();
    assert_eq!(events.len(), 2, "a run with no device still records what was played: {events:?}");
    assert!(events[0].press, "the press is recorded first");
    assert!(!events[1].press, "and the release after it — never a release on its own");
}

/// A one-measure 7-key chart whose first key holds one long note, from the second beat to the
/// fourth of a 120 BPM measure.
const LONG_NOTE_CHART: &str = "#PLAYER 1\n#TITLE t\n#BPM 120\n#WAV01 a.wav\n#00151:00010001\n";

/// How long past the end of the long note the run is ticked, enough for every judgment to settle.
const SETTLE_AFTER_US: i64 = 1_000_000;

/// A window that loses focus is not told about the keys let go while it is away, so a long note
/// held when the focus left would be held to its end and judged PGREAT by a key nobody is
/// pressing. Losing focus lets go of every key that was down, through the path of a real key-up:
/// the release reaches the session, which records it for the replay and judges the note as let go.
#[test]
fn losing_focus_releases_every_held_lane() {
    let mut app = app();
    let lane_key = app.shared.active_keys.first().map(|(code, _)| *code).expect("the default key config binds lane 0");
    let state = state_of(LONG_NOTE_CHART);
    let times = note_times(&state);
    let (head_us, end_us) = (times[0], times[1]);
    let mut stage = Stage::Play(Box::new(state));

    let at = Instant::now();
    app.shared.stop_clocks_at(at);
    app.shared.clock = at.checked_sub(Duration::from_micros(head_us as u64)).expect("the process has been up for longer than the head's time");
    let mut ctx = FrameCtx { shared: &mut app.shared, now: at, dt: 0.0 };
    stage.handle_key(&mut ctx, key(lane_key, true));
    assert_eq!(ctx.shared.held_key_codes(), [lane_key], "the lane's key is down");

    ctx.now = at + Duration::from_millis(u64::from(ctx.shared.config.play.key_debounce_ms));
    let transitions = stage.release_keys_lost_with_focus(&mut ctx);
    assert!(transitions.iter().all(|t| matches!(t, Transition::Stay)), "letting go of a key leaves nothing");
    assert!(ctx.shared.held_key_codes().is_empty(), "every key reads as let go");

    let Stage::Play(play) = &mut stage else {
        unreachable!("the stage was built as a play screen");
    };
    assert_eq!(play.session.recorded_events().iter().map(|event| event.press).collect::<Vec<_>>(), [true, false], "the release reaches the replay");
    play.session.tick(rbms_play::SessionClock::at(end_us + SETTLE_AFTER_US), &mut rbms_play::NullSink);
    let counts = play.session.judge().counts;
    assert_eq!(counts.iter().sum::<u32>(), 1, "the note is judged once");
    assert_eq!(counts[rbms_judge::Judge::PerfectGreat as usize], 0, "a note let go of a second early is not held to its end: {counts:?}");
}

/// Focus lost a moment after a key went down: the release it stands in for comes inside KEY
/// DEBOUNCE's window after the press, so it is kept out like any such release, and the next frame
/// plays it where the window ended. The key reads as let go of at once.
#[test]
fn losing_focus_inside_the_debounce_window_lets_go_where_the_window_ends() {
    let mut app = app();
    let lane_key = app.shared.active_keys.first().map(|(code, _)| *code).expect("the default key config binds lane 0");
    let state = state_of(LONG_NOTE_CHART);
    let head_us = note_times(&state)[0];
    let mut stage = Stage::Play(Box::new(state));

    let at = Instant::now();
    app.shared.stop_clocks_at(at);
    app.shared.clock = at.checked_sub(Duration::from_micros(head_us as u64)).expect("the process has been up for longer than the head's time");
    let window = Duration::from_millis(u64::from(app.shared.config.play.key_debounce_ms));
    let mut ctx = FrameCtx { shared: &mut app.shared, now: at, dt: 0.0 };
    stage.handle_key(&mut ctx, key(lane_key, true));

    ctx.now = at + window / 2;
    stage.release_keys_lost_with_focus(&mut ctx);
    assert!(ctx.shared.held_key_codes().is_empty(), "every key reads as let go");
    let presses = |stage: &Stage| match stage {
        Stage::Play(play) => play.session.recorded_events().iter().map(|event| (event.t, event.press)).collect::<Vec<_>>(),
        _ => unreachable!("the stage was built as a play screen"),
    };
    assert_eq!(presses(&stage), [(head_us, true)], "the release waits for the window");

    ctx.now = at + window * 2;
    stage.update(&mut ctx);
    let window_us = window.as_micros() as i64;
    assert_eq!(presses(&stage), [(head_us, true), (head_us + window_us, false)], "the next frame plays it where the window ended");
}

/// A run whose gauge is empty under GAUGE AUTO SHIFT = NONE is over: the reference moves to
/// `STATE_FAILED` and stops judging (`BMSPlayer.java:653-661, 694`), so the frame loop has to
/// leave the play screen rather than keep tallying a dead run to the end of the song.
#[test]
fn an_emptied_gauge_under_no_auto_shift_leaves_the_play_screen() {
    let mut app = app();
    let src = rbms_parser::parse_with(CHART.as_bytes(), Default::default());
    let model = rbms_chart::to_model(&src, rbms_chart::detect_mode(&src, "t.bms"));
    let last_us = model.timelines.last().map(|t| t.time_us).unwrap_or(0);
    let session = PlaySession::new(model, SessionOptions { gauge: rbms_judge::GaugeKind::Hazard, ..SessionOptions::default() });
    let mut state = PlayState::new(session, std::collections::HashMap::new(), 0, SCORE_LN_MODE_FROM_CHART.to_string());

    let sweep_us = last_us + 1_000_000;
    state.session.tick(SessionClock::at(sweep_us), &mut NullSink);
    assert!(state.session.is_failed(), "a HAZARD gauge is empty after the first missed note");
    assert!(!state.session.is_finished(sweep_us), "and the song itself is not over yet, so only the failure can end the run");
    assert!(state.run_is_over(sweep_us));

    let now = std::time::Instant::now();
    let moved = state.update(&mut FrameCtx { shared: &mut app.shared, now, dt: 0.0 });
    assert!(matches!(moved, Transition::To(Stage::Result(_))), "the failed run has to reach the result screen");
}

/// A run the gauge auto-shift moved is recorded under the gauge that decided its clear, not
/// under the one the settings still hold, or the record would pair a NORMAL gauge with a HARD
/// lamp.
/// Scrubbing a replay is the player driving the clock, so a gauge that empties along the way
/// must not throw the screen to the result — the same reason `is_finished` stands down.
#[test]
fn a_replay_being_scrubbed_does_not_end_on_a_failed_gauge() {
    let src = rbms_parser::parse_with(CHART.as_bytes(), Default::default());
    let model = rbms_chart::to_model(&src, rbms_chart::detect_mode(&src, "t.bms"));
    let last_us = model.timelines.last().map(|t| t.time_us).unwrap_or(0);
    let replay = rbms_store::Replay {
        chart_options: Default::default(),
        chart_path: String::new(),
        md5: String::new(),
        mode: String::new(),
        random: String::new(),
        seed: 0,
        offset_ms: 0,
        scratch_auto: false,
        gauge: String::new(),
        judge: Default::default(),
        events: Vec::new(),
    };
    let options = SessionOptions { gauge: rbms_judge::GaugeKind::Hazard, analysis: true, replay: Some(replay), ..SessionOptions::default() };
    let mut state = PlayState::new(PlaySession::new(model, options), std::collections::HashMap::new(), 0, SCORE_LN_MODE_FROM_CHART.to_string());

    let sweep_us = last_us + 1_000_000;
    state.session.tick(SessionClock::at(sweep_us), &mut NullSink);
    assert!(state.session.is_failed(), "the gauge really did empty");
    assert!(!state.run_is_over(sweep_us), "an analysis run is scrubbed, not ended");
}

#[test]
fn a_shifted_run_is_recorded_under_the_gauge_it_finished_on() {
    let src = rbms_parser::parse_with(CHART.as_bytes(), Default::default());
    let model = rbms_chart::to_model(&src, rbms_chart::detect_mode(&src, "t.bms"));
    let mut session = PlaySession::new(model, SessionOptions { gauge: rbms_judge::GaugeKind::Normal, ..SessionOptions::default() });
    session.set_judge_setup(rbms_play::JudgeSetup { gauge_auto_shift: rbms_judge::gauge::GaugeAutoShift::BestClear, ..Default::default() });
    session.tick(SessionClock::at(0), &mut NullSink);

    let summary = session.summary();
    let recorded = session.record().finished_gauge;
    assert!(summary.gauge_shifted, "BEST CLEAR re-picks every frame and climbs off NORMAL at once");
    assert_ne!(recorded, rbms_judge::gauge::GaugeIndex::Normal, "the record follows the shift");
    assert_eq!(recorded.kind(), Some(summary.finished_gauge.expect("a selectable gauge decided the clear")));
}

/// A run nothing shifted still reports the gauge it was played on.
#[test]
fn an_unshifted_run_is_recorded_under_the_gauge_that_was_chosen() {
    let state = play_state();
    let summary = state.session.summary();
    assert!(!summary.gauge_shifted);
    assert_eq!(state.session.record().finished_gauge, rbms_judge::gauge::GaugeIndex::Normal);
}

#[test]
fn a_submission_reports_the_candidate_policy_the_run_actually_used() {
    let state = play_state();
    let reported = state.session.judge().algorithm();
    assert_eq!(reported.name(), rbms_judge::JudgeAlgorithm::default().name(), "a fresh run uses the engine default");
    assert_eq!(reported.name(), "Combo", "and the default is the reference's own (JudgeAlgorithm.java:42 lists Combo first)");
}

/// How far two travel times may sit apart and still count as the same one — see the same
/// constant next to the arithmetic itself.
const GREEN_TOLERANCE_MS: f64 = 1e-3;

/// A chart whose tempo changes, so the four tempos are not all the same number.
const VARIABLE_CHART: &str =
    "#PLAYER 1\n#TITLE t\n#BPM 120\n#WAV01 a.wav\n#BPM01 240\n#BPM02 90\n#00108:01\n#00111:0101\n#00208:02\n#00211:0101\n#00311:01010101\n";

fn variable_state() -> PlayState {
    let src = rbms_parser::parse_with(VARIABLE_CHART.as_bytes(), Default::default());
    let mode = rbms_chart::detect_mode(&src, "t.bms");
    let model = rbms_chart::to_model(&src, mode);
    PlayState::new(PlaySession::new(model, SessionOptions::default()), std::collections::HashMap::new(), 0, SCORE_LN_MODE_FROM_CHART.to_string())
}

/// The four tempos are what the SPEED FIX row picks between, so each has to be read off the
/// chart rather than guessed (`LaneRenderer.java:127-144`).
#[test]
fn the_four_tempos_of_a_chart_are_read_off_it() {
    let state = variable_state();
    assert_eq!(state.bpm.start, 120.0, "the chart opens at its header tempo");
    assert_eq!(state.bpm.min, 90.0);
    assert_eq!(state.bpm.max, 240.0);
    assert_eq!(state.bpm.main, 90.0, "the last section carries the most notes");
}

/// A chart that never changes tempo has the same answer four ways, and no pinning at all when
/// the row is off.
#[test]
fn a_single_tempo_chart_pins_to_that_tempo_whichever_way_the_row_points() {
    let state = play_state();
    assert_eq!(state.bpm.target(FixHiSpeed::Off), None, "OFF pins to nothing at all");
    for fix in [FixHiSpeed::StartBpm, FixHiSpeed::MinBpm, FixHiSpeed::MaxBpm, FixHiSpeed::MainBpm] {
        assert_eq!(state.bpm.target(fix), Some(120.0), "{fix:?}");
    }
}

#[test]
fn each_speed_fix_choice_names_the_tempo_it_says_it_does() {
    let state = variable_state();
    assert_eq!(state.bpm.target(FixHiSpeed::StartBpm), Some(120.0));
    assert_eq!(state.bpm.target(FixHiSpeed::MinBpm), Some(90.0));
    assert_eq!(state.bpm.target(FixHiSpeed::MaxBpm), Some(240.0));
    assert_eq!(state.bpm.target(FixHiSpeed::MainBpm), Some(90.0));
}

/// The point of pinning a green number: raising the cover mid-run leaves the number the player
/// reads where it was, by moving the scroll speed instead.
#[test]
fn raising_the_cover_on_a_pinned_run_holds_the_travel_time() {
    let mut app = app();
    app.shared.config.play.fix_hispeed = FixHiSpeed::MainBpm;
    app.shared.config.play.enable_cover = true;
    app.shared.config.play.cover = 0.1;
    app.shared.config.play.hispeed = 3.0;
    let mut state = play_state();
    let before = green_for_hispeed(state.bpm.main, app.shared.config.play.hispeed, app.shared.effective_cover());
    state.in_play_control(&mut app.shared, ControlAction::CoverUp);
    let after = green_for_hispeed(state.bpm.main, app.shared.config.play.hispeed, app.shared.effective_cover());
    assert!((after - before).abs() < GREEN_TOLERANCE_MS, "the travel time moved from {before} to {after}");
    assert!(app.shared.config.play.hispeed < 3.0, "the scroll speed is what moved instead");
}

/// A run with the row off leaves the speed alone when the cover moves, which is what the screen
/// did before the row existed.
#[test]
fn raising_the_cover_on_an_unpinned_run_leaves_the_speed_alone() {
    let mut app = app();
    app.shared.config.play.fix_hispeed = FixHiSpeed::Off;
    app.shared.config.play.hispeed = 3.0;
    let mut state = play_state();
    state.in_play_control(&mut app.shared, ControlAction::CoverUp);
    assert_eq!(app.shared.config.play.hispeed, 3.0);
}

/// Choosing a new speed by hand is the player choosing a new travel time, so the next cover
/// change has to hold the new one rather than the one the run started with.
#[test]
fn changing_the_speed_by_hand_re_reads_the_travel_time_that_is_then_held() {
    let mut app = app();
    app.shared.config.play.fix_hispeed = FixHiSpeed::MainBpm;
    app.shared.config.play.enable_cover = true;
    app.shared.config.play.cover = 0.1;
    app.shared.config.play.hispeed = 3.0;
    let mut state = play_state();
    state.in_play_control(&mut app.shared, ControlAction::HiSpeedUp);
    let chosen = green_for_hispeed(state.bpm.main, app.shared.config.play.hispeed, app.shared.effective_cover());
    state.in_play_control(&mut app.shared, ControlAction::CoverUp);
    let held = green_for_hispeed(state.bpm.main, app.shared.config.play.hispeed, app.shared.effective_cover());
    assert!((held - chosen).abs() < GREEN_TOLERANCE_MS, "the run held {held} rather than the {chosen} the player chose");
}

/// Hold `code` down or let it go the way the window reports a key to the application.
fn hold_key(app: &mut App, code: KeyCode, down: bool) {
    app.shared.note_key(&key(code, down));
}

/// Whether the fine-step modifier reads as held with `code` alone down.
fn fine_with(app: &mut App, code: KeyCode) -> bool {
    hold_key(app, code, true);
    let fine = app.shared.fine_pressed();
    hold_key(app, code, false);
    fine
}

/// The modifier must never take a key the chart needs: on the shipped seven-key layout the left
/// shift is the turntable, so only the free one switches the step.
#[test]
fn a_shift_key_bound_to_a_lane_is_not_the_fine_modifier() {
    let mut app = app();
    let scratch = app.shared.lane_input_for(KeyCode::ShiftLeft);
    assert!(scratch.is_some(), "the fixture layout binds the left shift to a lane");
    assert!(!fine_with(&mut app, KeyCode::ShiftLeft), "a key that plays a lane keeps that job");
    assert!(fine_with(&mut app, KeyCode::ShiftRight), "the free shift is the modifier");
    assert!(!fine_with(&mut app, KeyCode::KeyQ), "and nothing else is");
}

/// Given a key of its own, the modifier is that key and no shift: the fallback is only for a
/// player who never named one.
#[test]
fn the_fine_modifier_is_the_key_it_is_given_and_then_no_shift() {
    let mut app = app();
    app.shared.keyconfig.set_control(ControlAction::Fine, KeyCode::KeyQ);
    assert!(fine_with(&mut app, KeyCode::KeyQ), "the key the control was given is the modifier");
    assert!(!fine_with(&mut app, KeyCode::ShiftRight), "a shift is the modifier only while the control has no key");
    let mut state = play_state();
    let pressed = press_at(&mut state, &mut app, KeyCode::KeyQ, true, Instant::now());
    assert!(matches!(pressed, Transition::Stay), "the modifier's key is the run's own and does nothing by itself");
}

/// Holding the modifier switches the lane shades to their finer step for as long as it is down.
#[test]
fn holding_the_modifier_switches_the_shades_to_the_finer_step() {
    let mut app = app();
    let mut state = play_state();
    hold_key(&mut app, KeyCode::ShiftRight, true);
    app.shared.config.play.cover = 0.5;
    state.in_play_control(&mut app.shared, ControlAction::CoverUp);
    let fine = app.shared.config.play.cover - 0.5;
    hold_key(&mut app, KeyCode::ShiftRight, false);
    app.shared.config.play.cover = 0.5;
    state.in_play_control(&mut app.shared, ControlAction::CoverUp);
    let coarse = app.shared.config.play.cover - 0.5;
    assert!(fine < coarse, "the modifier did not reach the step: {fine} against {coarse}");
}

/// When this chart's notes fall, read off the model so a change to the fixture cannot leave a test
/// pressing at nothing.
fn note_times(state: &PlayState) -> Vec<i64> {
    state.session.model().timelines.iter().filter(|tl| tl.notes.iter().flatten().next().is_some()).map(|tl| tl.time_us).collect()
}

/// Play one lane at `at_us` through the session, which is the path a key on this screen takes.
fn hit(state: &mut PlayState, lane: usize, at_us: i64) {
    state.session.press(lane, at_us, &mut rbms_play::NullSink);
    state.session.release(lane, at_us + 1);
}

/// A note hit early is counted in one column and one late in the other, and the two are kept apart
/// for the keys and for the turntable — a turntable is thrown rather than pressed and drifts in its
/// own direction.
#[test]
fn early_and_late_hits_are_counted_apart_for_the_keys_and_the_turntable() {
    let app = app();
    let mut state = play_state();
    let notes = note_times(&state);
    let scratch = (0..app.shared.mode.key).find(|&lane| app.shared.mode.is_scratch(lane)).expect("the fixture mode has a turntable");
    hit(&mut state, 0, notes[0] - EARLY_BY_US);
    hit(&mut state, 0, notes[1] + LATE_BY_US);
    hit(&mut state, scratch, notes[0]);
    assert_eq!(state.fast()[KEY_LANE_KIND], 1, "the early hit is in the key column");
    assert_eq!(state.slow()[KEY_LANE_KIND], 1, "and the late one beside it");
    assert_eq!(state.fast()[SCRATCH_LANE_KIND] + state.slow()[SCRATCH_LANE_KIND], 0, "the turntable had no note to hit on this chart");
    assert_eq!(
        state.fast().iter().chain(state.slow().iter()).sum::<u32>(),
        state.session.judge().fast + state.session.judge().slow,
        "the columns add up to what the judge engine counted"
    );
}

/// A note nobody hit is swept as a miss, which has no input to be early or late against: the two
/// columns still add up to what the judge engine counted.
#[test]
fn a_judgement_with_no_timing_is_counted_in_neither_column() {
    let mut state = play_state();
    let notes = note_times(&state);
    hit(&mut state, 0, notes[0] - EARLY_BY_US);
    state.session.tick(SessionClock { audible_us: notes[1] + REPLAY_TAIL_US, scheduled_us: notes[1] + REPLAY_TAIL_US }, &mut rbms_play::NullSink);
    let judge = state.session.judge();
    assert!(judge.counts[3..].iter().sum::<u32>() > 0, "the note left alone was not swept");
    assert_eq!(state.fast().iter().chain(state.slow().iter()).sum::<u32>(), judge.fast + judge.slow, "an untimed judgement reached a column");
    assert_eq!(state.fast()[KEY_LANE_KIND] + state.slow()[KEY_LANE_KIND], 1, "only the hit that had timing is counted");
}

/// The split is kept by the session, so a run whose inputs the player is not making — a replay
/// being played back, or an auto-played lane — reports one too. Reading it off this screen's own
/// key handler left every such run at zero.
#[test]
fn a_replayed_run_reports_its_split_as_well_as_an_interactive_one() {
    let mut played = play_state();
    let notes = note_times(&played);
    hit(&mut played, 0, notes[0] - EARLY_BY_US);
    hit(&mut played, 0, notes[1] + LATE_BY_US);
    let expected = (played.fast(), played.slow());
    assert!(expected.0.iter().chain(expected.1.iter()).sum::<u32>() > 0, "the fixture presses did not reach a timed judgement");

    let mut watching = replay_state(played.session.recorded_events().to_vec());
    let last = notes.last().copied().unwrap_or_default() + REPLAY_TAIL_US;
    let mut at = 0;
    while at <= last {
        watching.session.tick(SessionClock { audible_us: at, scheduled_us: at }, &mut rbms_play::NullSink);
        at += REPLAY_STEP_US;
    }
    let judge = watching.session.judge();
    let counted: u32 = watching.fast().iter().chain(watching.slow().iter()).sum();
    assert!(counted > 0, "a replayed run reported no early or late hits at all");
    assert_eq!(counted, judge.fast + judge.slow, "a replayed run reported a different split from the judgements it made");
    assert_eq!((watching.fast(), watching.slow()), expected, "the replay reported a different split from the run it reproduces");
}

/// The result screen reports the run's own split rather than dropping the turntable column, so
/// what the HUD showed while playing is what the summary reports when the run ends.
#[test]
fn the_split_counters_reach_the_result_screen() {
    let mut app = app();
    let mut state = play_state();
    let notes = note_times(&state);
    hit(&mut state, 0, notes[0] - EARLY_BY_US);
    let (fast, slow) = (state.fast(), state.slow());
    assert!(fast.iter().chain(slow.iter()).sum::<u32>() > 0, "the fixture press did not reach a timed judgement");
    let Transition::To(Stage::Result(result)) = enter_result(&mut state, &mut app.shared) else {
        panic!("a finished run moves to the result screen");
    };
    assert_eq!(result.view().fast, fast);
    assert_eq!(result.view().slow, slow);
}

/// A run is paced against a line, not against a total: at the half-way point a target worth 100
/// EX asks for 50, so a run holding 50 there is on the pace rather than 50 behind.
#[test]
fn the_pace_is_the_targets_score_at_this_point_in_the_run() {
    assert_eq!(pace_ex_at(100, 0, 10), 0, "nothing is asked for before the first note");
    assert_eq!(pace_ex_at(100, 5, 10), 50, "half a chart asks for half the target");
    assert_eq!(pace_ex_at(100, 10, 10), 100, "the whole chart asks for the whole target");
    assert_eq!(pace_ex_at(100, 0, 0), 0, "a chart with no notes asks for nothing");
}

/// The HUD paces against the same target the result screen scores the run against, settled once
/// and held for the run.
#[test]
fn the_run_is_paced_against_the_target_the_result_screen_uses() {
    let mut app = app();
    let mut state = play_state();
    state.ensure_pace_target(&app.shared);
    let settled = state.pace_target.clone().expect("a run always has something to pace against");

    let md5 = state.session.model().md5.clone();
    let total_notes = state.session.judge().total_notes();
    let best = app.shared.scores.best_ex_for_md5_in_ln_mode(&md5, &state.ln_mode_key);
    assert_eq!(settled, run_target(&app.shared, &md5, total_notes, best));

    app.shared.config.judge.target = match app.shared.config.judge.target {
        rbms_config::ScoreTarget::Max => rbms_config::ScoreTarget::RateA,
        _ => rbms_config::ScoreTarget::Max,
    };
    state.ensure_pace_target(&app.shared);
    assert_eq!(state.pace_target.as_ref(), Some(&settled), "the target a run is paced against does not move mid-run");
}

/// The layout the run was played on is carried onto the result screen, so the browser, the HUD
/// and the summary all name the same one.
#[test]
fn the_layout_the_run_was_played_on_reaches_the_result_screen() {
    let mut app = app();
    let mut state = play_state();
    let Transition::To(Stage::Result(result)) = enter_result(&mut state, &mut app.shared) else {
        panic!("a finished run moves to the result screen");
    };
    assert_eq!(result.view().mode_label, mode_config_key(app.shared.mode));
}

/// The lane rectangles the fixture states, in the chart's own lane order: the seven keys first and
/// the turntable last, which is how a seven-key chart numbers them.
const DOCUMENT_LANES: [(i32, i32); 8] = [(104, 40), (144, 32), (176, 40), (216, 32), (248, 40), (288, 32), (320, 40), (40, 64)];

/// Where the fixture's lanes sit and how tall its notes are, in its own pixels. The document is
/// authored at the canvas size, so these reach the screen unchanged.
const LANE_FOOT: i32 = 220;
const LANE_HEIGHT: i32 = 500;
const NOTE_HEIGHT: f32 = 22.0;

/// Where the fixture's first lane starts and how wide its whole field is.
const FIELD_X: f32 = 40.0;
const FIELD_W: f32 = 320.0;

/// A seven-key document that draws the whole play screen for itself: a note field and nothing else.
fn play_document() -> String {
    let lanes: Vec<String> = DOCUMENT_LANES.iter().map(|(x, w)| format!(r#"{{ "x": {x}, "y": {LANE_FOOT}, "w": {w}, "h": {LANE_HEIGHT} }}"#)).collect();
    format!(
        r#"{{
    "type": 0,
    "name": "lanes",
    "w": 1280,
    "h": 720,
    "source": [{{ "id": "mark", "path": "mark.png" }}],
    "image": [{{ "id": "note-cell", "src": "mark", "x": 0, "y": 0, "w": 2, "h": 2 }}],
    "note": {{ "id": "notes", "note": [{}], "size": [{}], "dst": [{}] }},
    "destination": [
        {{ "id": "notes", "dst": [{{ "time": 0, "x": {FIELD_X}, "y": {LANE_FOOT}, "w": {FIELD_W}, "h": {LANE_HEIGHT} }}] }}
    ]
}}"#,
        vec!["\"note-cell\""; DOCUMENT_LANES.len()].join(", "),
        vec![NOTE_HEIGHT.to_string(); DOCUMENT_LANES.len()].join(", "),
        lanes.join(", "),
    )
}

/// An app whose settings live in a folder of this test's own, with `document` selected as its
/// seven-key play screen and the source image it draws with written beside it.
fn document_app(tag: &str, document: &str) -> App {
    rbms_render::font::use_embedded_fonts_only();
    let directory = std::env::temp_dir().join(format!("rbms-play-document-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    let folder = directory.join(rbms_config::DEFAULT_SKIN_FOLDER);
    std::fs::create_dir_all(&folder).expect("the fixture folder is writable");
    image::RgbaImage::from_pixel(2, 2, image::Rgba([12, 200, 90, 255])).save(folder.join("mark.png")).expect("the source image is written");
    let path = folder.join("lanes.json");
    std::fs::write(&path, document).expect("the document is written");
    let mut config = Config::default();
    config.play.autoplay = false;
    config.skin.select(rbms_skin::loader::SKIN_TYPE_PLAY_7KEYS, Some(path.to_string_lossy().into_owned()));
    App::new(String::new(), config, LaunchOptions::default(), directory.join("settings.ron"))
}

/// Draws the play screen onto `pixels` until its document has compiled, then draws one more frame so
/// the canvas shows the document; answers whether it compiled in time. The fixture does not animate,
/// so every frame is drawn at the moment the scene began.
fn render_until_document_compiled(app: &mut App, pixels: &mut crate::stage::HeadlessCanvas) -> bool {
    let stage = || crate::stage::Stage::Play(Box::new(crate::stage::render_tests::play_state()));
    crate::stage::capture::draw_until_compiled(app, rbms_skin::loader::SKIN_TYPE_PLAY_7KEYS, crate::stage::capture::SCENE_START_US, pixels, stage)
}

/// Draws the play screen until its document has compiled, answering the app and the last frame.
fn play_until_compiled(tag: &str, document: &str) -> (App, crate::stage::HeadlessCanvas) {
    play_until_compiled_on(tag, document, (CW, CH))
}

/// [`play_until_compiled`] on a target of `size` pixels.
fn play_until_compiled_on(tag: &str, document: &str, size: (u32, u32)) -> (App, crate::stage::HeadlessCanvas) {
    let mut app = document_app(tag, document);
    let mut pixels = crate::stage::HeadlessCanvas::new(size.0, size.1);
    let compiled = render_until_document_compiled(&mut app, &mut pixels);
    assert!(compiled, "the fixture document never finished compiling: {:?}", app.shared.skin_warnings(rbms_skin::loader::SKIN_TYPE_PLAY_7KEYS));
    (app, pixels)
}

#[test]
fn a_lane_going_down_starts_the_key_timer_that_lane_publishes() {
    let (mut app, mut pixels) = play_until_compiled("keyon", &play_document());
    let first_key = rbms_skin::timer::timer_id::KEYON_1P_KEY1;
    assert!(!app.shared.skin_timers.is_on(first_key), "no key has been touched yet");

    let mut state = crate::stage::render_tests::play_state();
    let now = Instant::now();
    state.handle_pad(
        &mut FrameCtx { shared: &mut app.shared, now, dt: 0.0 },
        crate::gamepad::PadEvent::Lane { lane: 0, dir: rbms_judge::matcher::ScratchDir::Forward, press: true },
    );
    crate::stage::render_tests::render_into(&mut app, crate::stage::Stage::Play(Box::new(state)), &mut pixels);

    assert!(app.shared.skin_timers.is_on(first_key), "the first key of the left-hand field went down and its timer did not start");
    assert!(!app.shared.skin_timers.is_on(rbms_skin::timer::timer_id::KEYOFF_1P_KEY1), "a key that is down is not also reported as released");
    assert!(!app.shared.skin_timers.is_on(rbms_skin::timer::timer_id::KEYON_1P_SCRATCH), "and no other lane was touched");
}

/// Where the nudged mark sits in the document, in its own y-up space, and on screen once drawn.
const NUDGED_MARK_DOCUMENT: (i32, i32) = (600, 300);
const NUDGED_MARK_SCREEN: (u32, u32) = (601, 417);
const NUDGE_X: f32 = 50.0;
const NUDGED_MARK_OFFSET_ID: i32 = 40;

/// A target half as large again as the fixture document, which is laid out at 1280x720, how many of
/// its pixels one unit of the document is drawn across, and where the nudged mark sits on it.
const LARGER_TARGET: (u32, u32) = (1920, 1080);
const LARGER_SCALE: f32 = 1.5;
const NUDGED_MARK_LARGER_SCREEN: (u32, u32) = (903, 627);

/// The colour of the mark the fixture draws.
fn mark_colour() -> Color {
    Color::rgb(12, 200, 90)
}

/// The fixture document with a mark that names [`NUDGED_MARK_OFFSET_ID`] at [`NUDGED_MARK_DOCUMENT`].
fn nudged_document() -> String {
    let (x, y) = NUDGED_MARK_DOCUMENT;
    play_document().replacen(r#""image": ["#, r#""image": [{ "id": "mark-dot", "src": "mark", "x": 0, "y": 0, "w": 2, "h": 2 }, "#, 1).replacen(
        r#""destination": ["#,
        &format!(
            r#""destination": [{{ "id": "mark-dot", "offset": {NUDGED_MARK_OFFSET_ID}, "dst": [{{ "time": 0, "x": {x}, "y": {y}, "w": 4, "h": 4 }}] }}, "#
        ),
        1,
    )
}

/// Stores a nudge of [`NUDGE_X`] across under [`NUDGED_MARK_OFFSET_ID`] for the play document, as
/// the skin menu does.
fn store_nudge(app: &mut App) {
    let path = app.shared.config.skin.document(rbms_skin::loader::SKIN_TYPE_PLAY_7KEYS).expect("the fixture document is selected").to_owned();
    app.shared
        .config
        .skin
        .customise(&path)
        .offsets
        .insert(NUDGED_MARK_OFFSET_ID, rbms_skin::dst::SkinOffset { x: NUDGE_X, y: 0.0, w: 0.0, h: 0.0, r: 0.0, a: 0.0 });
}

#[test]
fn a_play_document_reads_the_nudges_the_player_stored_for_it() {
    let (mut app, mut pixels) = play_until_compiled("nudge", &nudged_document());
    let mark = mark_colour();
    let (sx, sy) = NUDGED_MARK_SCREEN;
    assert_eq!(pixels.pixel_at(sx, sy), mark, "before any nudge the object sits where the document put it");

    store_nudge(&mut app);
    let redrawn = render_until_document_compiled(&mut app, &mut pixels);
    assert!(redrawn, "the document stays compiled while a nudge is stored");
    assert_eq!(pixels.pixel_at(sx + NUDGE_X as u32, sy), mark, "the nudge the player stored moved the object on the play screen");
    assert_ne!(pixels.pixel_at(sx, sy), mark, "and it left the place it was drawn at before");
}

/// A nudge is read in the units of the document it is stored for, whatever size that document is
/// laid out at and whatever size it is drawn on: a document laid out at 1280x720 and drawn on a
/// 1920x1080 target moves an object by the stored nudge scaled as the rest of the document is, not
/// by the stored nudge in pixels of the target.
#[test]
fn a_nudge_is_read_in_the_units_of_a_document_laid_out_at_another_size() {
    let (mut app, mut pixels) = play_until_compiled_on("nudge-larger", &nudged_document(), LARGER_TARGET);
    let mark = mark_colour();
    let (sx, sy) = NUDGED_MARK_LARGER_SCREEN;
    assert_eq!(pixels.pixel_at(sx, sy), mark, "before any nudge the object sits where the document put it, scaled onto the target");

    store_nudge(&mut app);
    let redrawn = render_until_document_compiled(&mut app, &mut pixels);
    assert!(redrawn, "the document stays compiled while a nudge is stored");
    let moved = (NUDGE_X * LARGER_SCALE) as u32;
    assert_eq!(pixels.pixel_at(sx + moved, sy), mark, "the nudge was not drawn at the scale of the document");
    assert_ne!(pixels.pixel_at(sx + NUDGE_X as u32, sy), mark, "the nudge was read in pixels of the target");
}
