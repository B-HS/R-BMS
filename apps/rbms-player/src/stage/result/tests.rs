//! The result screen, first as the bare scene with a clock the test counts, then as the screen:
//! drawn by a small skin of its own and left for the browser or another run, and last as the
//! built-in screen it is without a skin.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use rbms_chart::shuffle::NoteOption;
use rbms_library::{Library, SongEntry};
use rbms_play::{NullSink, ScratchDir, SessionClock, SessionOptions};
use rbms_render::result::TargetView;
use rbms_store::{Replay, SCORE_LN_MODE_FROM_CHART};

use super::*;
use crate::app_result::enter_result;
use crate::app_result::record_tests::{HAND_OFFSETS_US, end_run, played_by_hand};
use crate::ir_ext::MultiIr;
use crate::ir_outcome::format_submit_outcome;
use crate::ir_ranking::{RankingBoard, RankingRow};
use crate::keyconfig::{SCRATCH_BACKWARD_INDEX, SCRATCH_FORWARD_INDEX, key_index_of};
use crate::stage::capture::{app_in, settings_of};
use crate::stage::render_tests::FRAME_DT;
use crate::stage::select::recorded_tests::{PACK_LOAD_WAIT, default_pack_app, frame_size, save_frame};
use crate::stage::select::tests::{press, release};
use crate::stage::{HeadlessCanvas, PlayState, Stage, StageId};
use crate::{App, CH, CW, Config, LaunchOptions, SelectItem};

/// The times the scene tests run on, which are the fixture skin's own.
const TIMES: SceneTimes = SceneTimes { input_ms: 2000, scene_ms: 3_600_000, fadeout_ms: 4000 };

/// The first moment the scene listens, and a moment while it does.
const LISTENING_MS: i64 = TIMES.input_ms + 1;
const WHILE_LISTENING_MS: i64 = TIMES.input_ms + 500;

/// The key indices of the seven-key layout by what they do.
const OK_INDICES: [usize; 4] = [0, 1, 2, 3];
const AFRESH_INDEX: usize = 4;
const GRAPH_INDEX: usize = 5;
const AGAIN_INDEX: usize = 6;

/// The blue keys of the seven-key layout: the second, fourth and sixth.
const BLUE_INDICES: [usize; 3] = [1, 3, 5];

/// The keys the shipped seven-key layout plays those indices on.
const OK_KEY: KeyCode = KeyCode::KeyZ;
const AFRESH_KEY: KeyCode = KeyCode::KeyC;
const GRAPH_KEY: KeyCode = KeyCode::KeyF;
const AGAIN_KEY: KeyCode = KeyCode::KeyV;

fn at_ms(millis: i64) -> i64 {
    millis * MICROS_PER_MILLI
}

/// Nothing held, on a run that can be started again and followed on.
const IDLE: SceneInput = SceneInput { held: [false; KEY_INDEX_COUNT], start: false, submitting: false, can_run_again: true, can_follow_on: true };

/// The same with the key of one index down.
fn holding(index: usize) -> SceneInput {
    let mut input = IDLE;
    input.held[index] = true;
    input
}

/// A scene that has begun on [`TIMES`] in the seven-key layout, with its timers.
fn begun() -> (Scene, TimerState) {
    let mut scene = Scene::new();
    assert!(scene.begin(TIMES, Mode::BEAT_7K));
    (scene, TimerState::new())
}

/// A scene that has begun and reached the moment it listens with nothing held.
fn listening() -> (Scene, TimerState) {
    let (mut scene, mut timers) = begun();
    assert_eq!(scene.step(&mut timers, at_ms(LISTENING_MS), IDLE), None);
    assert!(takes_input(&timers));
    (scene, timers)
}

/// Hand the scene one key as the screen does on a key configuration as shipped: R is the run-again
/// shortcut, N the next-chart one, and every other key is itself.
fn as_shipped(scene: &mut Scene, key: &KeyInput<'_>) {
    for shortcut in [Shortcut::Retry, Shortcut::NextSong] {
        if shortcut.default_key() == key.code {
            scene.shortcut_key(shortcut, key);
        }
    }
    scene.key(key);
}

/// Run a fading scene to just past the end of its fade and answer the way it leaves.
fn fade_out(scene: &mut Scene, timers: &mut TimerState, input: SceneInput) -> Option<Leave> {
    let began = timers.value_us(timer_id::FADEOUT);
    assert_eq!(scene.step(timers, began + at_ms(TIMES.fadeout_ms), input), None, "the scene left before its fade was over");
    scene.step(timers, began + at_ms(TIMES.fadeout_ms + 1), input)
}

/// The three score timers go on together on the scene's first frame, as the reference switches
/// them on every frame of the screen, and stay as they were switched.
#[test]
fn the_score_timers_go_on_together_on_the_scenes_first_frame() {
    let (mut scene, mut timers) = begun();
    scene.step(&mut timers, 0, IDLE);
    for timer in [timer_id::RESULTGRAPH_BEGIN, timer_id::RESULTGRAPH_END, timer_id::RESULT_UPDATESCORE] {
        assert_eq!(timers.value_us(timer), 0, "{timer:?} did not go on with the scene's first frame");
    }
    scene.step(&mut timers, at_ms(WHILE_LISTENING_MS), IDLE);
    assert_eq!(timers.value_us(timer_id::RESULTGRAPH_END), 0, "a score timer was started again");
    assert!(!timers.is_on(timer_id::FADEOUT), "a scene with an hour to run faded on its own");
}

/// Until its skin has drawn, a scene has no clock to run on: nothing is switched and no key acts.
#[test]
fn a_scene_that_has_not_begun_neither_runs_nor_listens() {
    let mut scene = Scene::new();
    let mut timers = TimerState::new();
    scene.key(&press(KeyCode::Enter));
    assert_eq!(scene.step(&mut timers, at_ms(TIMES.input_ms + 10_000), holding(OK_INDICES[0])), None);
    assert!(!timers.is_on(timer_id::RESULTGRAPH_BEGIN) && !timers.is_on(timer_id::STARTINPUT) && !timers.is_on(timer_id::FADEOUT));
}

/// A key tapped while the scene does not listen is forgotten, and one still down when it starts
/// listening acts then: the reference reads a key's state with whether it changed, not its press.
#[test]
fn a_key_acts_only_once_the_scene_listens() {
    let (mut tapped, mut timers) = begun();
    for code in [KeyCode::Enter, KeyCode::Escape, KeyCode::KeyR, KeyCode::KeyN] {
        as_shipped(&mut tapped, &press(code));
        tapped.step(&mut timers, at_ms(TIMES.input_ms / 2), holding(OK_INDICES[0]));
        as_shipped(&mut tapped, &release(code));
    }
    assert_eq!(tapped.step(&mut timers, at_ms(TIMES.input_ms), IDLE), None);
    assert_eq!(tapped.step(&mut timers, at_ms(WHILE_LISTENING_MS), IDLE), None);
    assert!(!timers.is_on(timer_id::FADEOUT), "a key tapped before the scene took input was acted on");

    let (mut held, mut timers) = begun();
    assert_eq!(held.step(&mut timers, at_ms(TIMES.input_ms), holding(OK_INDICES[0])), None);
    assert!(!timers.is_on(timer_id::FADEOUT), "a key acted before the scene took input");
    held.step(&mut timers, at_ms(LISTENING_MS), holding(OK_INDICES[0]));
    assert_eq!(timers.value_us(timer_id::FADEOUT), at_ms(LISTENING_MS), "a key held through the wait did not act when input opened");
}

/// Each confirming key starts the fade, and the scene leaves for the browser once the fade has run
/// for longer than the skin's fade time.
#[test]
fn a_confirming_key_fades_the_scene_out_to_the_browser() {
    for index in OK_INDICES.into_iter().filter(|index| !BLUE_INDICES.contains(index)) {
        let (mut scene, mut timers) = listening();
        assert_eq!(scene.step(&mut timers, at_ms(WHILE_LISTENING_MS), holding(index)), None);
        assert_eq!(timers.value_us(timer_id::FADEOUT), at_ms(WHILE_LISTENING_MS), "key index {index} did not start the fade");
        assert_eq!(fade_out(&mut scene, &mut timers, IDLE), Some(Leave::Browser));
    }
    for index in OK_INDICES.into_iter().filter(|index| BLUE_INDICES.contains(index)) {
        let (mut scene, mut timers) = listening();
        assert_eq!(scene.step(&mut timers, at_ms(WHILE_LISTENING_MS), holding(index)), None);
        assert!(!timers.is_on(timer_id::FADEOUT), "blue key index {index} confirmed before it was let go");
        assert_eq!(scene.step(&mut timers, at_ms(WHILE_LISTENING_MS + 100), IDLE), None);
        assert_eq!(timers.value_us(timer_id::FADEOUT), at_ms(WHILE_LISTENING_MS + 100), "blue key index {index} did not confirm when let go");
        assert_eq!(fade_out(&mut scene, &mut timers, IDLE), Some(Leave::Browser));
    }
    for code in [KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Escape] {
        let (mut scene, mut timers) = listening();
        scene.key(&press(code));
        assert_eq!(scene.step(&mut timers, at_ms(WHILE_LISTENING_MS), IDLE), None);
        assert!(timers.is_on(timer_id::FADEOUT), "{code:?} did not start the fade");
        assert_eq!(fade_out(&mut scene, &mut timers, IDLE), Some(Leave::Browser));
    }
}

/// The same with START down as well.
fn with_start(input: SceneInput) -> SceneInput {
    SceneInput { start: true, ..input }
}

/// START pressed while any blue key is held runs the chart again laid out as it was, and the blue
/// key itself does not send the scene to the browser on the way.
#[test]
fn start_with_a_blue_key_held_runs_the_chart_again_laid_out_as_it_was() {
    for index in BLUE_INDICES {
        let (mut scene, mut timers) = listening();
        scene.step(&mut timers, at_ms(WHILE_LISTENING_MS), holding(index));
        assert_eq!(scene.step(&mut timers, at_ms(WHILE_LISTENING_MS + 100), with_start(holding(index))), None);
        assert_eq!(timers.value_us(timer_id::FADEOUT), at_ms(WHILE_LISTENING_MS + 100), "START beside blue key {index} did not start the fade");
        assert_eq!(scene.step(&mut timers, at_ms(WHILE_LISTENING_MS + 200), IDLE), None, "letting the keys go changes nothing");
        assert_eq!(fade_out(&mut scene, &mut timers, IDLE), Some(Leave::RunSameLayout), "blue key {index}");
    }
}

/// START alone does nothing on the result screen, START held from before the screen opened is not a
/// press, and a run that cannot be started again leaves the combination with nothing to do.
#[test]
fn start_alone_or_held_over_or_with_nowhere_to_go_does_not_run_the_chart_again() {
    let (mut scene, mut timers) = listening();
    assert_eq!(scene.step(&mut timers, at_ms(WHILE_LISTENING_MS), with_start(IDLE)), None);
    assert!(!timers.is_on(timer_id::FADEOUT), "START alone closed the screen");

    let (mut scene, mut timers) = begun();
    scene.hold_start_as_it_is(true);
    scene.step(&mut timers, at_ms(LISTENING_MS), with_start(IDLE));
    scene.step(&mut timers, at_ms(WHILE_LISTENING_MS), with_start(holding(BLUE_INDICES[0])));
    assert!(!timers.is_on(timer_id::FADEOUT), "a START held since the run was read as a press");
    scene.step(&mut timers, at_ms(WHILE_LISTENING_MS + 100), holding(BLUE_INDICES[0]));
    scene.step(&mut timers, at_ms(WHILE_LISTENING_MS + 200), with_start(holding(BLUE_INDICES[0])));
    assert_eq!(fade_out(&mut scene, &mut timers, IDLE), Some(Leave::RunSameLayout), "a fresh press of START did not count");

    let (mut scene, mut timers) = listening();
    let stuck = SceneInput { can_run_again: false, ..holding(BLUE_INDICES[0]) };
    scene.step(&mut timers, at_ms(WHILE_LISTENING_MS), stuck);
    scene.step(&mut timers, at_ms(WHILE_LISTENING_MS + 100), with_start(stuck));
    assert!(!timers.is_on(timer_id::FADEOUT), "the combination acted on a run that cannot be started again");
}

/// The seventh key keeps the reference's own run-again, laid out as it was only for a run that set
/// a best, beside the new combination.
#[test]
fn the_seventh_key_still_runs_the_chart_again_as_the_reference_does() {
    let (mut scene, mut timers) = listening();
    scene.step(&mut timers, at_ms(WHILE_LISTENING_MS), holding(AGAIN_INDEX));
    assert_eq!(fade_out(&mut scene, &mut timers, holding(AGAIN_INDEX)), Some(Leave::RunAgain));
}

/// Which keys are blue in each layout: on both sides of a double-play layout, which reads its
/// second side on the first side's indices.
#[test]
fn the_blue_keys_of_each_layout() {
    assert_eq!(blue_keys(Mode::BEAT_7K), BLUE_INDICES);
    assert_eq!(blue_keys(Mode::BEAT_14K), BLUE_INDICES);
    assert_eq!(blue_keys(Mode::BEAT_5K), [1, 3]);
    assert_eq!(blue_keys(Mode::BEAT_10K), [1, 3]);
    assert_eq!(blue_keys(Mode::POPN_9K), [3, 5]);
    assert!(blue_keys(Mode::KEYBOARD_24K).is_empty());
    for (lane, blue) in [(1, true), (3, true), (5, true), (0, false), (6, false), (9, true), (13, true), (14, false)] {
        let index = key_index_of(Mode::BEAT_14K, lane, ScratchDir::Forward).expect("a key lane has an index");
        assert_eq!(blue_keys(Mode::BEAT_14K).contains(&index), blue, "lane {lane} of fourteen keys");
    }
}

/// Once the fade has begun no key starts it over or turns the gauge.
#[test]
fn a_fading_scene_takes_no_more_keys() {
    let (mut scene, mut timers) = listening();
    scene.step(&mut timers, at_ms(WHILE_LISTENING_MS), holding(OK_INDICES[0]));
    let shown = scene.gauge_type;
    scene.key(&press(KeyCode::Enter));
    assert_eq!(scene.step(&mut timers, at_ms(WHILE_LISTENING_MS + 100), holding(GRAPH_INDEX)), None);
    assert_eq!(timers.value_us(timer_id::FADEOUT), at_ms(WHILE_LISTENING_MS), "a key pressed during the fade started it again");
    assert_eq!(scene.gauge_type, shown, "the gauge was turned during the fade");
}

/// The sixth key turns the gauge the graph plots, once a press, round the six gauges a chart is
/// played on or round the three a course is, and does not close the screen.
#[test]
fn the_graph_key_turns_the_gauge_to_the_next_kind() {
    let (mut scene, mut timers) = listening();
    scene.gauge_type = DEFAULT_GAUGE_TYPE;
    let mut seen = Vec::new();
    for press in 0..CHART_GAUGES as i64 {
        let now = at_ms(WHILE_LISTENING_MS + press * 10);
        scene.step(&mut timers, now, holding(GRAPH_INDEX));
        seen.push(scene.gauge_type);
        scene.step(&mut timers, now + 1, holding(GRAPH_INDEX));
        assert_eq!(seen.last(), Some(&scene.gauge_type), "a key that stayed down turned the gauge twice");
        scene.step(&mut timers, now + 2, IDLE);
    }
    assert_eq!(seen, [3, 4, 5, 0, 1, 2]);
    assert!(!timers.is_on(timer_id::FADEOUT), "turning the gauge closed the screen");

    assert_eq!([6, 7, 8].map(next_gauge_type), [7, 8, 6], "a course's gauges turn among themselves");
    assert_eq!(next_gauge_type(LAST_CHART_GAUGE), 0);
}

/// The two run-again lane keys confirm like any other, and which way the scene leaves is read when
/// the fade ends: for another run while one of them is still down, the fifth key before the
/// seventh, and for the browser when neither is or the run cannot be started again.
#[test]
fn a_run_again_key_still_down_when_the_fade_ends_starts_another_run() {
    let faded_by = |index: usize| {
        let (mut scene, mut timers) = listening();
        scene.step(&mut timers, at_ms(WHILE_LISTENING_MS), holding(index));
        assert!(timers.is_on(timer_id::FADEOUT), "key index {index} did not start the fade");
        (scene, timers)
    };
    let (mut scene, mut timers) = faded_by(AGAIN_INDEX);
    assert_eq!(fade_out(&mut scene, &mut timers, holding(AGAIN_INDEX)), Some(Leave::RunAgain));
    let (mut scene, mut timers) = faded_by(AFRESH_INDEX);
    assert_eq!(fade_out(&mut scene, &mut timers, holding(AFRESH_INDEX)), Some(Leave::RunAfresh));

    let (mut scene, mut timers) = faded_by(AGAIN_INDEX);
    let mut both = holding(AGAIN_INDEX);
    both.held[AFRESH_INDEX] = true;
    assert_eq!(fade_out(&mut scene, &mut timers, both), Some(Leave::RunAfresh), "the fifth key is read before the seventh");

    let (mut scene, mut timers) = faded_by(AGAIN_INDEX);
    assert_eq!(fade_out(&mut scene, &mut timers, IDLE), Some(Leave::Browser), "a key let go during the fade still started a run");

    let (mut scene, mut timers) = faded_by(AGAIN_INDEX);
    let watched = SceneInput { can_run_again: false, can_follow_on: false, ..holding(AGAIN_INDEX) };
    assert_eq!(fade_out(&mut scene, &mut timers, watched), Some(Leave::Browser), "a run nobody played was started again");
}

/// R and N decide the way out when they are pressed, behind the same wait and the same fade, and
/// do nothing at all for a run that cannot be repeated or followed.
#[test]
fn the_players_own_run_again_keys_wait_for_the_scene_and_ride_its_fade() {
    for (code, leave) in [(KeyCode::KeyR, Leave::RunAgain), (KeyCode::KeyN, Leave::FollowOn)] {
        let (mut scene, mut timers) = begun();
        as_shipped(&mut scene, &press(code));
        assert_eq!(scene.step(&mut timers, at_ms(TIMES.input_ms), IDLE), None);
        assert!(!timers.is_on(timer_id::FADEOUT), "{code:?} acted before the scene took input");
        assert_eq!(scene.step(&mut timers, at_ms(LISTENING_MS), IDLE), None);
        assert!(timers.is_on(timer_id::FADEOUT), "{code:?} still down when input opened did not act");
        as_shipped(&mut scene, &release(code));
        assert_eq!(fade_out(&mut scene, &mut timers, IDLE), Some(leave), "{code:?} did not decide the way out");

        let (mut scene, mut timers) = listening();
        as_shipped(&mut scene, &press(code));
        let unrepeatable = SceneInput { can_run_again: false, can_follow_on: false, ..IDLE };
        assert_eq!(scene.step(&mut timers, at_ms(WHILE_LISTENING_MS), unrepeatable), None);
        assert!(!timers.is_on(timer_id::FADEOUT), "{code:?} closed a screen it has nothing to start from");
    }

    let (mut scene, mut timers) = listening();
    as_shipped(&mut scene, &press(KeyCode::KeyN));
    scene.step(&mut timers, at_ms(WHILE_LISTENING_MS), SceneInput { can_follow_on: false, ..IDLE });
    assert!(!timers.is_on(timer_id::FADEOUT), "N closed the screen at the end of the list");
}

/// While the score server has not answered, a confirming key is taken and closes nothing; the
/// player presses again once it has.
#[test]
fn the_screen_stays_open_while_the_score_is_being_submitted() {
    let (mut scene, mut timers) = listening();
    let submitting = SceneInput { submitting: true, ..holding(OK_INDICES[0]) };
    scene.key(&press(KeyCode::Enter));
    as_shipped(&mut scene, &press(KeyCode::KeyR));
    assert_eq!(scene.step(&mut timers, at_ms(WHILE_LISTENING_MS), submitting), None);
    assert!(!timers.is_on(timer_id::FADEOUT), "the screen closed while the score was being submitted");

    assert_eq!(scene.step(&mut timers, at_ms(WHILE_LISTENING_MS + 100), holding(OK_INDICES[0])), None);
    assert!(!timers.is_on(timer_id::FADEOUT), "a press made during the submission closed the screen after it");

    scene.step(&mut timers, at_ms(WHILE_LISTENING_MS + 200), IDLE);
    scene.step(&mut timers, at_ms(WHILE_LISTENING_MS + 300), holding(OK_INDICES[0]));
    assert!(timers.is_on(timer_id::FADEOUT), "a new press after the submission did not close the screen");
    assert_eq!(fade_out(&mut scene, &mut timers, IDLE), Some(Leave::Browser), "a run-again asked for during the submission was kept");
}

/// A scene left alone for its whole length fades on its own and leaves for the browser.
#[test]
fn a_scene_left_alone_runs_its_length_and_leaves_for_the_browser() {
    let (mut scene, mut timers) = begun();
    assert_eq!(scene.step(&mut timers, at_ms(TIMES.scene_ms), IDLE), None);
    assert!(!timers.is_on(timer_id::FADEOUT));
    assert_eq!(scene.step(&mut timers, at_ms(TIMES.scene_ms + 1), IDLE), None);
    assert!(timers.is_on(timer_id::FADEOUT));
    assert_eq!(fade_out(&mut scene, &mut timers, IDLE), Some(Leave::Browser));
}

/// The keys are assigned by mode as the reference assigns them: with seven keys a side the
/// turntable does nothing, with five the turntable has the two roles the sixth and seventh key
/// have, the nine buttons confirm with their last two, and the keyboard layout has its own order.
#[test]
fn each_mode_assigns_its_keys_as_the_reference_does() {
    for mode in [Mode::BEAT_7K, Mode::BEAT_14K] {
        assert_eq!(key_assignment(mode), BEAT_KEYS, "{}", mode.name);
    }
    assert_eq!(BEAT_KEYS[AFRESH_INDEX], Some(ResultKey::ReplayDifferent));
    assert_eq!(BEAT_KEYS[GRAPH_INDEX], Some(ResultKey::ChangeGraph));
    assert_eq!(BEAT_KEYS[AGAIN_INDEX], Some(ResultKey::ReplaySame));
    assert_eq!(BEAT_KEYS[7..], [None, None], "the turntable closes the screen");
    for mode in [Mode::BEAT_5K, Mode::BEAT_10K] {
        let keys = key_assignment(mode);
        assert_eq!(keys[..=AFRESH_INDEX], BEAT_KEYS[..=AFRESH_INDEX], "{}", mode.name);
        assert_eq!(keys[GRAPH_INDEX..=AGAIN_INDEX], [None, None], "{} has a sixth and a seventh key", mode.name);
        assert_eq!(keys[SCRATCH_FORWARD_INDEX], Some(ResultKey::ChangeGraph), "{}", mode.name);
        assert_eq!(keys[SCRATCH_BACKWARD_INDEX], Some(ResultKey::ReplaySame), "{}", mode.name);
    }
    assert_eq!(key_assignment(Mode::POPN_9K)[7..], [Some(ResultKey::Ok), Some(ResultKey::Ok)]);
    assert_eq!(
        key_assignment(Mode::KEYBOARD_24K)[..4],
        [Some(ResultKey::Ok), Some(ResultKey::ReplayDifferent), Some(ResultKey::ChangeGraph), Some(ResultKey::ReplaySame)]
    );
}

/// What the inputs of `mode` do on the result screen: every way every lane is played, through the
/// index the screens read it by.
fn roles_within_reach(mode: Mode) -> Vec<ResultKey> {
    (0..mode.key)
        .flat_map(|lane| [ScratchDir::Forward, ScratchDir::Backward].map(|dir| key_index_of(mode, lane, dir)))
        .flatten()
        .filter_map(|index| key_assignment(mode)[index])
        .collect()
}

/// Every mode a chart is played in has an input for each thing a lane key does here. Five and ten
/// keys once had none that turned the gauge or ran the chart again as it was: their table gave
/// those to a sixth and a seventh key, which they do not have.
#[test]
fn every_mode_has_an_input_for_each_role() {
    for mode in Mode::ALL {
        let reach = roles_within_reach(*mode);
        for role in [ResultKey::Ok, ResultKey::ReplayDifferent, ResultKey::ChangeGraph, ResultKey::ReplaySame] {
            assert!(reach.contains(&role), "{} has no input for {role:?}", mode.name);
        }
    }
}

/// On a five-key chart the turntable turned forward turns the gauge and does not close the
/// screen, and turned backward it closes the screen for another run of the chart as it was.
#[test]
fn the_turntable_of_five_keys_turns_the_gauge_and_runs_the_chart_again() {
    let mut scene = Scene::new();
    assert!(scene.begin(TIMES, Mode::BEAT_5K));
    let mut timers = TimerState::new();
    assert_eq!(scene.step(&mut timers, at_ms(LISTENING_MS), IDLE), None);
    scene.gauge_type = DEFAULT_GAUGE_TYPE;

    scene.step(&mut timers, at_ms(WHILE_LISTENING_MS), holding(SCRATCH_FORWARD_INDEX));
    assert_eq!(scene.gauge_type, next_gauge_type(DEFAULT_GAUGE_TYPE));
    assert!(!timers.is_on(timer_id::FADEOUT), "turning the gauge closed the screen");
    scene.step(&mut timers, at_ms(WHILE_LISTENING_MS + 1), IDLE);

    scene.step(&mut timers, at_ms(WHILE_LISTENING_MS + 2), holding(SCRATCH_BACKWARD_INDEX));
    assert!(timers.is_on(timer_id::FADEOUT));
    assert_eq!(fade_out(&mut scene, &mut timers, holding(SCRATCH_BACKWARD_INDEX)), Some(Leave::RunAgain));
}

/// The fixture skin: a result skin stating the [`TIMES`] above, which paints the screen one colour
/// and a square for each timer the scene switches.
const SKIN: &str = include_str!("fixture/result.luaskin");

/// A result skin whose body raises, so it can never draw.
const BROKEN_SKIN: &str = r#"
if skin_config then
    error("no such asset")
end
return { type = 7, name = "Broken", w = 1280, h = 720 }
"#;

/// What the fixture paints the screen with, and its markers: listening and fading in the top
/// corners, the three score timers along the bottom.
const GROUND: Color = Color::rgb(20, 40, 80);
const LISTENING_MARK: Color = Color::rgb(0, 255, 0);
const FADING_MARK: Color = Color::rgb(255, 0, 0);
const SCORE_MARKS: [(u32, Color); 3] = [(10, Color::rgb(255, 255, 0)), (110, Color::rgb(255, 0, 255)), (210, Color::rgb(0, 255, 255))];

/// The squares the fixture paints along the bottom for what it is told of the run, each drawn only
/// while the skin reads the stated values back from its host: every note of the fixture chart a
/// PGREAT (EX 8, combo 4, a rate of 100); a clear with a lamp above FAILED and a new best; a failure
/// under the FAILED lamp; nothing scored with all four notes missed late; no score server; one set
/// up; and the timer of a submission under way.
const PERFECT_SCORE_MARK: (u32, Color) = (310, Color::rgb(255, 128, 0));
const CLEARED_MARK: (u32, Color) = (410, Color::rgb(0, 128, 255));
const FAILED_MARK: (u32, Color) = (510, Color::rgb(255, 0, 128));
const ALL_MISSED_LATE_MARK: (u32, Color) = (610, Color::rgb(128, 255, 0));
const OFFLINE_MARK: (u32, Color) = (710, Color::rgb(128, 0, 255));
const ONLINE_MARK: (u32, Color) = (810, Color::rgb(255, 255, 255));
const SENDING_MARK: (u32, Color) = (910, Color::rgb(0, 0, 255));

/// A pixel the submission lines cover when they are drawn over a skin: inside the strip of the
/// first line, which is also inside the fixture's fading square.
const IR_LINE_AT: (u32, u32) = (CW - 30, 20);

/// How far the fixture run is driven to play the whole chart out.
const WHOLE_RUN_US: i64 = 9_000_000;

/// How many notes the fixture chart has.
const RECORD_NOTES: u32 = 4;

/// The judgement a note that went by unplayed takes, as a score numbers its judgements.
const POOR: i32 = 4;

/// A pixel inside each top marker, one on bare ground, and the row the bottom markers are on.
const LISTENING_MARK_AT: (u32, u32) = (10, 10);
const FADING_MARK_AT: (u32, u32) = (CW - 10, 10);
const GROUND_AT: (u32, u32) = (CW / 2, 100);
const SCORE_MARK_ROW: u32 = CH - 10;

/// Frames a skin with no files is given to be read and compiled.
const SKIN_FRAMES: usize = 240;

/// Where the chart the fixture run was played on sits, and the chart after it.
const PLAYED_PATH: &str = "/songs/played.bms";
const AFTER_PATH: &str = "/songs/after.bms";

/// Four notes on one key lane, which is all a run needs to leave a record behind.
const RECORD_CHART: &[u8] = b"#PLAYER 1\n#TITLE Recorded\n#BPM 120\n#WAV01 a.wav\n#00111:01010101\n";

/// The same with a note on the turntable as well, which is what SCRATCH AUTO plays for the player:
/// a run of it with the switch on is an assisted run.
const TURNTABLE_CHART: &[u8] = b"#PLAYER 1\n#TITLE Recorded\n#BPM 120\n#WAV01 a.wav\n#00111:01010101\n#00116:01\n";

/// How far the fixture run is driven, and at what step: past the first two notes.
const RECORD_RUN_US: i64 = 3_000_000;
const RECORD_FRAME_US: i64 = 10_000;

fn song(path: &str, md5: &str) -> SongEntry {
    SongEntry {
        path: PathBuf::from(path),
        title: md5.to_string(),
        subtitle: String::new(),
        artist: String::new(),
        genre: String::new(),
        maker: String::new(),
        level: String::new(),
        difficulty: 0,
        init_bpm: 120.0,
        rank: 2,
        total: 100.0,
        mode: Mode::BEAT_7K,
        md5: md5.to_string(),
        stagefile: String::new(),
        banner: String::new(),
        preview: String::new(),
    }
}

/// Put the played chart and a second one after it in `app`'s library, played by the player on the
/// shipped seven-key layout, which is what puts every run-again key within reach.
fn with_library(mut app: App) -> App {
    app.shared.config.play.autoplay = false;
    app.shared.replay = None;
    app.shared.library = Library::from_songs(vec![song(PLAYED_PATH, "played"), song(AFTER_PATH, "after")]);
    app.shared.select_items = vec![SelectItem::Song(0), SelectItem::Song(1)];
    app.shared.chart_path = PLAYED_PATH.to_string();
    app.shared.mode = Mode::BEAT_7K;
    app.shared.active_keys = app.shared.keyconfig.lane_keys(app.shared.mode);
    app.shared.active_reverse_keys = app.shared.keyconfig.scratch_reverse_keys(app.shared.mode);
    app
}

/// An app with no skin at all, on a settings folder of this test's own.
fn plain_app() -> App {
    let dir = std::env::temp_dir().join(format!("rbms-result-stage-tests-{}-{:?}", std::process::id(), std::thread::current().id()));
    App::new(String::new(), Config::default(), LaunchOptions::default(), dir.join("settings.ron"))
}

/// An app whose skin pack is one folder holding `skin` as its result skin, with the library above.
fn app_with_result_skin(tag: &str, skin: &str) -> App {
    let settings = settings_of(&format!("result-{tag}"));
    let pack: PathBuf = settings.with_file_name("pack");
    std::fs::create_dir_all(&pack).expect("the pack folder is writable");
    std::fs::write(pack.join("result.luaskin"), skin).expect("the skin is written");
    let mut config = Config::default();
    config.skin.pack = Some(pack.to_string_lossy().into_owned());
    with_library(app_in(settings, config))
}

fn view() -> ResultView {
    ResultView {
        title: "run".into(),
        artist: String::new(),
        mode_label: "7K",
        counts: [1, 0, 0, 0, 0, 0],
        ex_score: 2,
        max_score: 2,
        max_combo: 1,
        total_notes: 1,
        fast: [0, 0],
        slow: [0, 0],
        gauge: 100.0,
        clear_label: "CLEAR",
        clear_color: Color::GREEN,
        prev_best_ex: None,
        prev_ex: None,
        show_graph: true,
        show_result_graphs: true,
        gauge_series: Vec::new(),
        timing_hist: Box::new([]),
        judge_dist: [0; 6],
    }
}

fn state() -> ResultState {
    ResultState::new(view())
}

/// A run on [`RECORD_CHART`] that has been ticked from its start, so its gauges have a history.
fn finished_session() -> PlaySession {
    finished_session_of(RECORD_CHART)
}

/// The fixture run of the chart `chart` instead.
fn finished_session_of(chart: &[u8]) -> PlaySession {
    finished_session_with(chart, false)
}

/// The fixture run of the chart `chart`, with the turntable left to the chart when `scratch_auto`
/// says so, as the play screen sets SCRATCH AUTO up.
fn finished_session_with(chart: &[u8], scratch_auto: bool) -> PlaySession {
    let src = rbms_parser::parse_with(chart, Default::default());
    let model = rbms_chart::to_model(&src, rbms_chart::detect_mode(&src, "record.bms"));
    let mode = model.mode;
    let auto_lanes = if scratch_auto { (0..mode.key).map(|lane| mode.is_scratch(lane)).collect() } else { Vec::new() };
    let mut session = PlaySession::new(model, SessionOptions { auto_lanes, ..SessionOptions::default() });
    for frame in 0..=RECORD_RUN_US / RECORD_FRAME_US {
        session.tick(SessionClock::at(frame * RECORD_FRAME_US), &mut NullSink);
    }
    session
}

/// The play screen at the end of a run of the fixture chart played out whole: by the autoplayer,
/// every note a PGREAT, or by nobody, every note missed.
fn played_out(autoplay: bool) -> PlayState {
    let src = rbms_parser::parse_with(RECORD_CHART, Default::default());
    let model = rbms_chart::to_model(&src, rbms_chart::detect_mode(&src, "record.bms"));
    let mut session = PlaySession::new(model, SessionOptions { autoplay, ..SessionOptions::default() });
    for frame in 0..=WHOLE_RUN_US / RECORD_FRAME_US {
        session.tick(SessionClock::at(frame * RECORD_FRAME_US), &mut NullSink);
    }
    PlayState::new(session, std::collections::HashMap::new(), 0, SCORE_LN_MODE_FROM_CHART.to_string())
}

/// End a run of the fixture chart the way the application does and bring its result screen up,
/// drawn by the fixture skin, as far as the frame its scene begins on.
fn result_of_a_run(tag: &str, autoplay: bool) -> (App, HeadlessCanvas) {
    let mut app = app_with_result_skin(tag, SKIN);
    app.shared.config.play.autoplay = autoplay;
    let mut play = played_out(autoplay);
    let entered = enter_result(&mut play, &mut app.shared);
    assert!(matches!(entered, Transition::To(Stage::Result(_))), "the run did not end on its result screen");
    app.switch(entered);
    let mut pixels = HeadlessCanvas::new(CW, CH);
    run_until_begun(&mut app, &mut pixels);
    (app, pixels)
}

/// The run the result screen that is up reports to a skin.
fn reported(app: &App) -> &ResultSnapshot {
    &result(app).run.as_ref().expect("the screen was built from a run").snapshot
}

fn mark_at(pixels: &HeadlessCanvas, (x, color): (u32, Color)) -> bool {
    pixels.pixel_at(x, SCORE_MARK_ROW) == color
}

/// How a fixture run stands when the test has nothing to say of it: reported under the normal
/// lamp, on a chart never played, against no target.
fn standing(replay_saved: bool) -> RunStanding {
    RunStanding { replay_saved, lamp: ClearType::Normal, previous: PreviousScore::default(), target: None, unsaved: None }
}

/// A replay of the played chart, as the one a run was started from.
fn watched_replay() -> Replay {
    Replay {
        chart_options: Default::default(),
        chart_path: PLAYED_PATH.to_string(),
        md5: String::new(),
        mode: String::new(),
        random: String::new(),
        seed: 0,
        offset_ms: 0,
        scratch_auto: false,
        gauge: String::new(),
        judge: Default::default(),
        events: Vec::new(),
    }
}

/// Enter the result screen the way the application does.
fn enter(app: &mut App, state: ResultState) {
    app.switch(Transition::To(Stage::Result(state)));
    assert_eq!(app.stage.id(), StageId::Result);
}

/// One frame of whatever screen is up, as the application runs one: its update, and its draw
/// unless the update asked to leave.
fn frame(app: &mut App, pixels: &mut HeadlessCanvas) -> Transition {
    let now = Instant::now();
    let transition = app.stage.update(&mut FrameCtx { shared: &mut app.shared, now, dt: FRAME_DT });
    if matches!(transition, Transition::Stay) {
        app.stage.draw(&mut FrameCtx { shared: &mut app.shared, now, dt: FRAME_DT }, &mut Canvas::Headless(pixels));
    }
    transition
}

/// The result screen that is up.
fn result(app: &App) -> &ResultState {
    let Stage::Result(state) = &app.stage else {
        panic!("the {:?} screen is up, not the result screen", app.stage);
    };
    state
}

/// Run frames until the skin has drawn and the scene has begun.
fn run_until_begun(app: &mut App, pixels: &mut HeadlessCanvas) {
    for _ in 0..SKIN_FRAMES {
        assert!(matches!(frame(app, pixels), Transition::Stay), "the screen left before its scene began");
        if result(app).stage.scene.begun {
            return;
        }
    }
    panic!("the result skin never drew: {:?}", app.shared.skin_failure(SKIN_TYPE_RESULT));
}

/// Move the scene clock on by `millis` and run one frame.
fn frame_after_ms(app: &mut App, pixels: &mut HeadlessCanvas, millis: i64) -> Transition {
    app.shared.age_skin_scene(Duration::from_millis(u64::try_from(millis).expect("a scene only moves forward")));
    frame(app, pixels)
}

/// Send one key to the screen that is up, through the path the window's keys take.
fn key(app: &mut App, key: KeyInput<'_>) -> Transition {
    let now = Instant::now();
    app.stage.handle_key(&mut FrameCtx { shared: &mut app.shared, now, dt: 0.0 }, key)
}

/// A result screen drawn by the fixture skin whose scene has begun and is listening.
fn listening_screen(tag: &str, state: ResultState) -> (App, HeadlessCanvas) {
    let mut app = app_with_result_skin(tag, SKIN);
    let mut pixels = HeadlessCanvas::new(CW, CH);
    enter(&mut app, state);
    run_until_begun(&mut app, &mut pixels);
    assert!(matches!(frame_after_ms(&mut app, &mut pixels, LISTENING_MS), Transition::Stay));
    assert!(takes_input(&app.shared.skin_timers), "the scene is not listening past its input time");
    (app, pixels)
}

/// The frame the skin first draws on is the scene's first moment: the clock is back at zero, the
/// three score timers are on from it, and the skin shows them while neither listening nor fading.
#[test]
fn the_scene_begins_on_the_frame_its_skin_first_draws() {
    const WAITED: Duration = Duration::from_secs(30);
    let mut app = app_with_result_skin("begins", SKIN);
    let mut pixels = HeadlessCanvas::new(CW, CH);
    enter(&mut app, state());
    app.shared.age_skin_scene(WAITED);
    run_until_begun(&mut app, &mut pixels);

    let now_us = app.shared.skin_now_us();
    assert!(now_us < WAITED.as_micros() as i64 / 2, "the scene clock was not started with the skin: {now_us} us");
    for timer in [timer_id::RESULTGRAPH_BEGIN, timer_id::RESULTGRAPH_END, timer_id::RESULT_UPDATESCORE] {
        assert!(app.shared.skin_timers.is_on(timer), "{timer:?} is not on");
        assert!(app.shared.skin_timers.value_us(timer) <= now_us, "{timer:?} was switched on against the old clock");
    }
    assert_eq!(pixels.pixel_at(GROUND_AT.0, GROUND_AT.1), GROUND, "the skin did not draw the screen");
    for (x, mark) in SCORE_MARKS {
        assert_eq!(pixels.pixel_at(x, SCORE_MARK_ROW), mark, "a score timer's mark is missing at {x}");
    }
    assert_ne!(pixels.pixel_at(LISTENING_MARK_AT.0, LISTENING_MARK_AT.1), LISTENING_MARK, "the scene listens from its first frame");
    assert_ne!(pixels.pixel_at(FADING_MARK_AT.0, FADING_MARK_AT.1), FADING_MARK);
}

/// A key pressed while the scene waits out its input time does nothing; the same key once it
/// listens starts the fade, and the screen leaves for the browser when the fade has run its time.
///
/// The scene's time is counted here rather than left to the machine, which would otherwise have
/// to get through the three frames of the wait inside the input time for them to be in it.
#[test]
fn a_confirming_key_is_ignored_until_the_scene_listens_and_then_fades_it_out() {
    let mut app = app_with_result_skin("confirm", SKIN);
    let mut pixels = HeadlessCanvas::new(CW, CH);
    enter(&mut app, state());
    app.shared.stop_scene_clock();
    run_until_begun(&mut app, &mut pixels);

    for code in [KeyCode::Enter, KeyCode::Escape] {
        assert!(matches!(key(&mut app, press(code)), Transition::Stay), "{code:?} left the screen at once");
        assert!(matches!(frame(&mut app, &mut pixels), Transition::Stay));
        key(&mut app, release(code));
    }
    app.shared.note_key(&press(OK_KEY));
    assert!(matches!(frame(&mut app, &mut pixels), Transition::Stay));
    app.shared.note_key(&release(OK_KEY));
    assert!(!app.shared.skin_timers.is_on(timer_id::FADEOUT), "a key acted while the scene was not listening");

    assert!(matches!(frame_after_ms(&mut app, &mut pixels, LISTENING_MS), Transition::Stay));
    assert_eq!(pixels.pixel_at(LISTENING_MARK_AT.0, LISTENING_MARK_AT.1), LISTENING_MARK);
    assert!(!app.shared.skin_timers.is_on(timer_id::FADEOUT), "a key tapped during the wait was acted on afterwards");

    key(&mut app, press(KeyCode::Enter));
    assert!(matches!(frame(&mut app, &mut pixels), Transition::Stay), "the screen left without fading");
    assert_eq!(pixels.pixel_at(FADING_MARK_AT.0, FADING_MARK_AT.1), FADING_MARK, "Enter did not start the fade");
    assert!(matches!(frame_after_ms(&mut app, &mut pixels, TIMES.fadeout_ms / 2), Transition::Stay), "the screen left before its fade was over");
    assert!(matches!(frame_after_ms(&mut app, &mut pixels, TIMES.fadeout_ms), Transition::Back), "the faded screen did not go back to the browser");
}

/// The lane keys are read by key index from whatever is held: the first key confirms, and the
/// sixth turns the gauge the screen shows without closing it.
#[test]
fn the_lane_keys_confirm_and_turn_the_gauge() {
    let (mut app, mut pixels) = listening_screen("lanes", state());
    let shown = result(&app).stage.scene.gauge_type;
    app.shared.note_key(&press(GRAPH_KEY));
    assert!(matches!(frame(&mut app, &mut pixels), Transition::Stay));
    app.shared.note_key(&release(GRAPH_KEY));
    assert_eq!(result(&app).stage.scene.gauge_type, next_gauge_type(shown), "the sixth key did not turn the gauge");
    assert_eq!(result(&app).scene_facts(&app.shared).gauge_type, next_gauge_type(shown), "the gauge a skin is told is not the one on show");
    assert!(!app.shared.skin_timers.is_on(timer_id::FADEOUT));

    app.shared.note_key(&press(OK_KEY));
    assert!(matches!(frame(&mut app, &mut pixels), Transition::Stay));
    assert!(app.shared.skin_timers.is_on(timer_id::FADEOUT), "the first key did not confirm");
}

/// R runs the chart again as it was laid out and N starts the chart after it, each once the fade
/// they start has run out. The run laid out as it was hands its seed to the load that follows.
///
/// The scene's time is counted here rather than left to the machine, which would otherwise have
/// to get from the scene's first frame to the tap inside the input time for it to be in the wait.
#[test]
fn the_players_own_keys_start_another_run_when_the_fade_ends() {
    for (code, carries_seed) in [(KeyCode::KeyR, true), (KeyCode::KeyN, false)] {
        let session = finished_session();
        let mut app = app_with_result_skin(&format!("own-{code:?}"), SKIN);
        let run = ResultRun::of(&session, &app.shared, standing(false));
        assert!(run.updates_score, "a run the player played counts towards the records");
        let mut pixels = HeadlessCanvas::new(CW, CH);
        enter(&mut app, state().played(run));
        app.shared.stop_scene_clock();
        run_until_begun(&mut app, &mut pixels);

        assert!(matches!(key(&mut app, press(code)), Transition::Stay), "{code:?} started a run without waiting for the scene");
        assert!(matches!(frame(&mut app, &mut pixels), Transition::Stay));
        key(&mut app, release(code));
        assert!(matches!(frame_after_ms(&mut app, &mut pixels, LISTENING_MS), Transition::Stay));
        assert!(!app.shared.skin_timers.is_on(timer_id::FADEOUT), "{code:?} tapped during the wait was acted on");

        key(&mut app, press(code));
        assert!(matches!(frame(&mut app, &mut pixels), Transition::Stay), "{code:?} started a run without fading");
        key(&mut app, release(code));
        assert!(app.shared.skin_timers.is_on(timer_id::FADEOUT), "{code:?} did not start the fade");
        let moved = frame_after_ms(&mut app, &mut pixels, TIMES.fadeout_ms + 1);
        assert!(matches!(moved, Transition::To(Stage::Loading(_))), "{code:?} did not start a run when the fade ended");
        assert_eq!(app.shared.retry_seed, carries_seed.then(|| session.seed()), "{code:?}: the arrangement handed on is wrong");
    }
}

/// The seventh key held through the fade runs the chart again as it was, and the fifth runs it on
/// a new arrangement: only the first hands the run's seed on.
#[test]
fn a_run_again_lane_key_held_through_the_fade_starts_the_run_it_names() {
    for (code, carries_seed) in [(AGAIN_KEY, true), (AFRESH_KEY, false)] {
        let session = finished_session();
        let mut app = app_with_result_skin(&format!("lane-{code:?}"), SKIN);
        let run = ResultRun::of(&session, &app.shared, standing(false));
        let mut pixels = HeadlessCanvas::new(CW, CH);
        enter(&mut app, state().played(run));
        run_until_begun(&mut app, &mut pixels);
        assert!(matches!(frame_after_ms(&mut app, &mut pixels, LISTENING_MS), Transition::Stay));

        app.shared.note_key(&press(code));
        assert!(matches!(frame(&mut app, &mut pixels), Transition::Stay));
        assert!(app.shared.skin_timers.is_on(timer_id::FADEOUT), "{code:?} did not start the fade");
        let moved = frame_after_ms(&mut app, &mut pixels, TIMES.fadeout_ms + 1);
        assert!(matches!(moved, Transition::To(Stage::Loading(_))), "{code:?} held through the fade did not start a run");
        assert_eq!(app.shared.retry_seed, carries_seed.then(|| session.seed()));
    }
}

/// The result of a replay that was watched has nothing to run again: R and N do nothing, the
/// seventh key only closes the screen, and the first replay slot reports the replay that exists.
#[test]
fn the_result_of_a_watched_replay_closes_without_offering_another_run() {
    let session = finished_session();
    let mut app = app_with_result_skin("watched", SKIN);
    app.shared.replay = Some(watched_replay());
    let run = ResultRun::of(&session, &app.shared, standing(false));
    assert_eq!(run.replay, ReplaySlot::Exists, "the replay being watched is not reported as stored");
    assert!(!run.updates_score);
    let mut pixels = HeadlessCanvas::new(CW, CH);
    enter(&mut app, state().played(run));
    run_until_begun(&mut app, &mut pixels);
    assert!(matches!(frame_after_ms(&mut app, &mut pixels, LISTENING_MS), Transition::Stay));
    assert_eq!(result(&app).scene_facts(&app.shared).replay, [ReplaySlot::Exists, ReplaySlot::Missing, ReplaySlot::Missing, ReplaySlot::Missing]);

    for code in [KeyCode::KeyR, KeyCode::KeyN] {
        key(&mut app, press(code));
        assert!(matches!(frame(&mut app, &mut pixels), Transition::Stay));
        key(&mut app, release(code));
        assert!(!app.shared.skin_timers.is_on(timer_id::FADEOUT), "{code:?} closed the result of a replay");
    }
    app.shared.note_key(&press(AGAIN_KEY));
    assert!(matches!(frame(&mut app, &mut pixels), Transition::Stay));
    assert!(app.shared.skin_timers.is_on(timer_id::FADEOUT), "the seventh key did not confirm");
    assert!(matches!(frame_after_ms(&mut app, &mut pixels, TIMES.fadeout_ms + 1), Transition::Back), "a watched replay was run again");
    assert_eq!(app.shared.retry_seed, None);
}

/// A run that ended is handed to the skin's host: an autoplayed run of four PGREATs reads as EX 8,
/// a combo of 4, a rate of 100, a clear and a new best, and nothing of a failure.
#[test]
fn a_run_that_cleared_reaches_its_skin_as_the_score_it_made() {
    let (app, pixels) = result_of_a_run("cleared-run", true);
    let run = reported(&app);
    assert_eq!((run.score.sheet.ex_score(), run.score.sheet.max_combo, run.score.sheet.notes), (RECORD_NOTES * 2, RECORD_NOTES, RECORD_NOTES));
    assert!(run.cleared() && run.score.sheet.clear > rbms_judge::clear_type_id(ClearType::Failed), "the lamp is {}", run.score.sheet.clear);
    assert!(!run.updates_score, "an autoplayed run counts towards no record");

    assert!(mark_at(&pixels, PERFECT_SCORE_MARK), "the skin did not read EX 8, combo 4 and a rate of 100 back");
    assert!(mark_at(&pixels, CLEARED_MARK), "the skin did not read a clear, its lamp and a new best back");
    assert!(!mark_at(&pixels, FAILED_MARK) && !mark_at(&pixels, ALL_MISSED_LATE_MARK), "a cleared run reads as a failure");
}

/// A run nobody played fails with every note missed late: the skin reads the FAILED lamp, four POOR
/// and all four of them on the late side. The best it is held against is the one that stood before
/// the run joined the book, which for a chart never played is none.
#[test]
fn a_run_that_failed_reaches_its_skin_with_its_misses_on_the_late_side() {
    let (app, pixels) = result_of_a_run("failed-run", false);
    let run = reported(&app);
    assert_eq!((run.score.sheet.ex_score(), run.score.sheet.max_combo), (0, 0));
    assert_eq!((run.score.sheet.count(POOR), run.score.sheet.count_on(POOR, false)), (RECORD_NOTES, RECORD_NOTES), "the misses are not late ones");
    assert_eq!(run.score.sheet.clear, rbms_judge::clear_type_id(ClearType::Failed));
    assert!(!run.cleared() && run.updates_score);
    assert_eq!(run.previous, PreviousScore::default(), "the run was held against a book it had already joined");
    assert_eq!(app.shared.scores.for_md5(&result(&app).run.as_ref().expect("a run").chart.md5).len(), 1, "the run did not join the book");

    assert!(mark_at(&pixels, FAILED_MARK), "the skin did not read the failure and its lamp back");
    assert!(mark_at(&pixels, ALL_MISSED_LATE_MARK), "the skin did not read four late POOR back");
    assert!(!mark_at(&pixels, CLEARED_MARK) && !mark_at(&pixels, PERFECT_SCORE_MARK), "a failed run reads as a clear");
}

/// A screen built without a run tells the result clusters nothing, so a skin reads none of the
/// run's marks from it.
#[test]
fn a_screen_built_without_a_run_reports_no_score_to_its_skin() {
    let (_, pixels) = listening_screen("no-run", state());
    for mark in [PERFECT_SCORE_MARK, CLEARED_MARK, ALL_MISSED_LATE_MARK] {
        assert!(!mark_at(&pixels, mark), "a mark of a run is drawn at {} with no run on the screen", mark.0);
    }
}

/// The ranking cluster is told whether a score server is set up, on every frame: a skin reads
/// offline without one and online with one.
#[test]
fn a_skin_reads_whether_a_score_server_is_set_up() {
    let (mut app, mut pixels) = listening_screen("ir-link", state());
    assert!(!app.shared.has_primary_ir_server(), "the fixture app has a score server");
    assert!(mark_at(&pixels, OFFLINE_MARK) && !mark_at(&pixels, ONLINE_MARK), "a player with no score server does not read as offline");

    let network = rbms_config::NetworkOptions { server_url: Some("http://127.0.0.1:9".to_string()), ..app.shared.config.network.clone() };
    app.shared.multi_ir = MultiIr::from_network(&network);
    assert!(matches!(frame(&mut app, &mut pixels), Transition::Stay));
    assert!(mark_at(&pixels, ONLINE_MARK) && !mark_at(&pixels, OFFLINE_MARK), "a player with a score server does not read as online");
}

/// The submission lines are this player's own, drawn over the skin: not at all when no server is
/// set up, while a submission has something to say, and no longer once the scene fades.
#[test]
fn the_submission_lines_are_drawn_over_a_skin_only_while_they_say_something() {
    let (mut app, mut pixels) = listening_screen("ir-lines", state());
    assert_eq!(app.shared.ir_status, IrStatus::Off);
    assert_eq!(pixels.pixel_at(IR_LINE_AT.0, IR_LINE_AT.1), GROUND, "a line was drawn with no score server set up");

    app.shared.ir_status = IrStatus::Skipped("autoplay");
    assert!(matches!(frame(&mut app, &mut pixels), Transition::Stay));
    assert_ne!(pixels.pixel_at(IR_LINE_AT.0, IR_LINE_AT.1), GROUND, "a run that was not sent does not say why");

    key(&mut app, press(KeyCode::Enter));
    assert!(matches!(frame(&mut app, &mut pixels), Transition::Stay));
    assert!(app.shared.skin_timers.is_on(timer_id::FADEOUT));
    assert_eq!(pixels.pixel_at(IR_LINE_AT.0, IR_LINE_AT.1), FADING_MARK, "a line is still drawn over the fading scene");
}

/// The connection dot is drawn over every screen after the screen itself, so a line that reached
/// under it would lose its last letter, which for a rank is its last digit.
#[test]
fn the_submission_line_over_a_skin_stops_short_of_the_connection_dot() {
    let (mut app, mut pixels) = listening_screen("ir-line-dot", state());
    app.shared.ir_status = IrStatus::Skipped("autoplay");
    assert!(matches!(frame(&mut app, &mut pixels), Transition::Stay));
    assert_ne!(pixels.pixel_at(IR_LINE_AT.0, IR_LINE_AT.1), GROUND, "the line is not drawn");

    let (left, top) = (crate::BUILT_IN_DOT_ORIGIN.0 as u32, crate::BUILT_IN_DOT_ORIGIN.1 as u32);
    let side = crate::CONNECTION_DOT_SIZE as u32;
    for (x, y) in (top..top + side).flat_map(|y| (left..left + side).map(move |x| (x, y))) {
        assert_eq!(pixels.pixel_at(x, y), GROUND, "the line reaches under the connection dot at {x},{y}");
    }
}

/// Where the second of the screen's own lines is drawn over a skin: a line below [`IR_LINE_AT`].
const SECOND_LINE_AT: (u32, u32) = (CW - 30, 40);

/// The moment of the default pack's result scene its settled layout is drawn at, in milliseconds.
const SETTLED_MS: i64 = 3000;

/// Only a run the player played with an assist on is told what the assist did to it: the stronger
/// assist when both are on, and nothing for a run played without one, for a run the engine played
/// and for a replay that was watched, none of which is a record at all. A SCRATCH AUTO run sets a
/// best like any other; a widened one does not.
#[test]
fn only_a_run_played_with_an_assist_on_is_told_what_it_did() {
    let none = RunAssists::NONE;
    let scratch_auto = RunAssists { scratch_auto: true, ..none };
    let custom = RunAssists { custom_judge: true, ..none };
    let custom_scratch = RunAssists { custom_judge: true, ..scratch_auto };
    assert_eq!(assist_note(false, none), None);
    assert_eq!(assist_note(false, scratch_auto), Some(SCRATCH_AUTO_NOTE));
    assert_eq!(assist_note(true, custom), Some(WIDENED_JUDGE_NOTE));
    assert_eq!(assist_note(true, custom_scratch), Some(WIDENED_JUDGE_NOTE));
    assert_eq!(assist_note(false, custom), Some(OWN_TOTAL_NOTE));
    assert_eq!(assist_note(false, custom_scratch), Some(OWN_TOTAL_NOTE), "a TOTAL of the player's own outweighs SCRATCH AUTO");
    for note in [SCRATCH_AUTO_NOTE, WIDENED_JUDGE_NOTE] {
        assert!(note.chars().count() <= crate::ir_outcome::IR_LINE_MAX_CHARS, "{note:?} is longer than a line of the built-in screen's column");
    }
    {
        let _korean = crate::text::settings::InstalledLanguage::new(rbms_model::Language::Korean);
        assert_eq!(assist_note(false, scratch_auto), Some("SCRATCH AUTO: 턴테이블 제외, 어시스트 램프"));
        assert_eq!(assist_note(true, custom_scratch), Some("판정 폭 확대: 전송·보관됨, 최고 스코어 없음"));
        assert_eq!(assist_note(false, custom_scratch), Some("자체 TOTAL: 전송·보관됨, 최고 스코어 없음"));
    }

    let mut app = app_with_result_skin("assist-note", SKIN);
    assert_eq!(ResultRun::of(&finished_session_of(TURNTABLE_CHART), &app.shared, standing(false)).assist_note, None, "a run with no assist on");
    app.shared.config.play.scratch_auto = true;
    let session = finished_session_with(TURNTABLE_CHART, true);
    let assisted = ResultRun::of(&session, &app.shared, standing(false));
    assert_eq!((assisted.assist_note, assisted.updates_score), (Some(SCRATCH_AUTO_NOTE), true));

    let no_turntable = ResultRun::of(&finished_session_with(RECORD_CHART, true), &app.shared, standing(false));
    assert_eq!((no_turntable.assist_note, no_turntable.updates_score), (None, true), "SCRATCH AUTO had no turntable note to play");

    app.shared.config.play.autoplay = true;
    assert_eq!(ResultRun::of(&session, &app.shared, standing(false)).assist_note, None, "a run the engine played");
    app.shared.config.play.autoplay = false;
    app.shared.replay = Some(watched_replay());
    assert_eq!(ResultRun::of(&session, &app.shared, standing(false)).assist_note, None, "a replay that was watched");
}

/// A run played at another PLAYBACK RATE is told, in place of any assist, that nothing of it was kept
/// or sent and at what rate; it sets no best, and a skin is told the rate. A run the engine played at
/// it is told nothing, being no record anyway.
#[test]
fn a_run_at_another_playback_rate_is_told_it_was_not_kept_and_sets_no_best() {
    let mut app = app_with_result_skin("rate-note", SKIN);
    app.shared.config.play.scratch_auto = true;
    let session = finished_session_with(TURNTABLE_CHART, true);
    let faster = RunStanding { unsaved: Some(crate::unsaved::UnsavedRun::PlaybackRate(FASTER_PERCENT)), ..standing(false) };
    let run = ResultRun::of(&session, &app.shared, faster.clone());
    assert_eq!(run.unsaved_note.as_deref(), Some("PLAYBACK RATE 115%: NOT SAVED, NOT SENT"));
    assert_eq!(run.assist_note, None, "the SCRATCH AUTO note says the run was kept, which it was not");
    assert!(!run.updates_score && !run.snapshot.updates_score, "a run at another rate set a best");
    assert_eq!(run.snapshot.changed_playback_percent, Some(FASTER_PERCENT));
    {
        let _korean = crate::text::settings::InstalledLanguage::new(rbms_model::Language::Korean);
        let run = ResultRun::of(&session, &app.shared, faster.clone());
        assert_eq!(run.unsaved_note.as_deref(), Some("재생 속도 115%: 저장·전송 안 됨"));
    }
    app.shared.config.play.autoplay = true;
    assert_eq!(ResultRun::of(&session, &app.shared, faster).unsaved_note, None, "a run the engine played");
}

/// A PLAYBACK RATE other than the chart's own.
const FASTER_PERCENT: i32 = 115;

/// The line is the screen's own, drawn over a skin with the submission lines and under them: on
/// the first line while no score server has anything to say, and on the second once one has.
#[test]
fn the_line_of_an_assisted_run_is_drawn_over_a_skin_under_the_submission_lines() {
    let session = finished_session_with(TURNTABLE_CHART, true);
    let mut app = app_with_result_skin("assist-line", SKIN);
    app.shared.config.play.scratch_auto = true;
    let run = ResultRun::of(&session, &app.shared, standing(false));
    let mut pixels = HeadlessCanvas::new(CW, CH);
    enter(&mut app, state().played(run));
    run_until_begun(&mut app, &mut pixels);
    assert_eq!(app.shared.ir_status, IrStatus::Off);
    assert_eq!(result(&app).notices(&app.shared), [SCRATCH_AUTO_NOTE]);
    assert_ne!(pixels.pixel_at(IR_LINE_AT.0, IR_LINE_AT.1), GROUND, "an assisted run does not say what the assist did");
    assert_eq!(pixels.pixel_at(SECOND_LINE_AT.0, SECOND_LINE_AT.1), GROUND, "a second line was drawn with one thing to say");

    app.shared.ir_status = IrStatus::Sending;
    assert!(matches!(frame(&mut app, &mut pixels), Transition::Stay));
    let notices = result(&app).notices(&app.shared);
    assert_eq!(notices.last().map(String::as_str), Some(SCRATCH_AUTO_NOTE), "{notices:?}");
    assert_eq!(notices.len(), 2, "{notices:?}");
    assert_ne!(pixels.pixel_at(SECOND_LINE_AT.0, SECOND_LINE_AT.1), GROUND, "the line was not moved under the submission line");
}

/// The built-in screen says the same under its own submission lines, which it has always drawn
/// whether or not a score server is set up.
#[test]
fn the_built_in_screen_says_the_same_of_an_assisted_run() {
    let session = finished_session_with(TURNTABLE_CHART, true);
    let mut app = with_library(plain_app());
    app.shared.config.play.scratch_auto = true;
    let run = ResultRun::of(&session, &app.shared, standing(false));
    let screen = state().played(run);
    assert_eq!(screen.notice_lines(&app.shared, false), [("IR: OFF".to_owned(), IrLineKind::Info), (SCRATCH_AUTO_NOTE.to_owned(), IrLineKind::Warn)]);
    assert_eq!(
        state().notice_lines(&app.shared, false),
        [("IR: OFF".to_owned(), IrLineKind::Info)],
        "a screen built without a run says nothing more than it did"
    );
}

/// The default pack's result of a run played by hand with SCRATCH AUTO on, as the application
/// brings it up with nobody signed in: the score is saved like any other, and the screen's own
/// line says the turntable was not counted and the lamp is a light assist. Saved as
/// `result-recorded-scratch-auto.png` when a capture folder is named.
#[test]
fn the_default_packs_result_of_a_run_played_with_scratch_auto_says_what_was_left_out() {
    let mut app = default_pack_app("result-recorded-scratch-auto");
    app.shared.config.play.scratch_auto = true;
    let (entered, summary) = end_run(&mut app.shared, played_by_hand(&HAND_OFFSETS_US, true));
    assert!(summary.ex_score > 0 && matches!(entered, Transition::To(Stage::Result(_))), "the run did not score and reach its result screen");
    app.switch(entered);
    let (width, height) = frame_size();
    let mut pixels = HeadlessCanvas::new(width, height);
    let deadline = Instant::now() + PACK_LOAD_WAIT;
    while !result(&app).stage.scene.begun {
        assert!(matches!(frame(&mut app, &mut pixels), Transition::Stay), "the screen left before its scene began");
        assert_eq!(app.shared.skin_failure(SKIN_TYPE_RESULT), None, "the default pack's result failed to load");
        assert!(Instant::now() < deadline, "the default pack's result never drew");
    }
    assert!(matches!(frame_after_ms(&mut app, &mut pixels, SETTLED_MS), Transition::Stay));
    save_frame("result-recorded-scratch-auto", &pixels);
    assert_eq!(result(&app).notices(&app.shared), [SCRATCH_AUTO_NOTE]);
    assert!(reported(&app).updates_score, "the pack is told the score was not saved");
}

/// Until the skin can be drawn the screen is black and takes no key but Escape, which leaves at
/// once: there is no scene yet to fade out.
#[test]
fn a_screen_waiting_for_its_skin_is_black_and_takes_escape_alone() {
    let mut app = app_with_result_skin("reading", SKIN);
    let mut pixels = HeadlessCanvas::new(CW, CH);
    enter(&mut app, state());
    assert_eq!(result(&app).stage.skin, SkinStatus::Reading);
    assert!(matches!(frame(&mut app, &mut pixels), Transition::Stay));
    if result(&app).stage.skin == SkinStatus::Reading {
        assert_eq!(pixels.lit_pixels(), 0, "something was drawn before the skin was");
    }
    assert!(matches!(key(&mut app, press(KeyCode::Enter)), Transition::Stay), "Enter left a screen whose scene had not begun");
    assert!(matches!(key(&mut app, press(KeyCode::KeyR)), Transition::Stay));

    let mut waiting = app_with_result_skin("reading-escape", SKIN);
    enter(&mut waiting, state());
    assert!(matches!(key(&mut waiting, press(KeyCode::Escape)), Transition::Back), "Escape did not leave a screen still waiting for its skin");
}

/// A skin that cannot be read hands the screen to the built-in layout, whose keys act at once.
#[test]
fn a_skin_that_cannot_be_read_leaves_the_built_in_screen_and_its_keys() {
    let mut app = app_with_result_skin("broken", BROKEN_SKIN);
    let mut pixels = HeadlessCanvas::new(CW, CH);
    enter(&mut app, state());
    for _ in 0..SKIN_FRAMES {
        assert!(matches!(frame(&mut app, &mut pixels), Transition::Stay));
        if result(&app).stage.skin == SkinStatus::Gone {
            break;
        }
    }
    assert_eq!(result(&app).stage.skin, SkinStatus::Gone, "a skin that raised was still waited for");
    assert!(pixels.painted_pixels() > 0, "the built-in screen did not take over");
    assert!(matches!(key(&mut app, press(KeyCode::KeyR)), Transition::To(Stage::Loading(_))), "the built-in run-again key did not act at once");
    assert_eq!(app.shared.retry_seed, None, "the built-in run-again key handed an arrangement on");
}

/// What the run left reaches a skin in the shapes its objects read: every gauge's history, the
/// gauge on show with its last value, the timing spread a millisecond to a count with the judge
/// windows, and the chart's notes and tempo.
#[test]
fn the_run_reaches_a_skin_as_the_series_its_graphs_plot() {
    let session = finished_session();
    let app = with_library(plain_app());
    let run = ResultRun::of(&session, &app.shared, standing(true));
    let record = session.record();
    assert_eq!(run.replay, ReplaySlot::Saved);
    assert_eq!(run.gauges.len(), GAUGE_TYPES);
    assert!(run.gauges.iter().all(|history| history.len() == record.gauge_log.len()) && !record.gauge_log.is_empty());
    assert!(run.judge_area[0][0] < 0 && run.judge_area[0][1] > 0, "the best judgement has no window: {:?}", run.judge_area);
    assert!(run.judge_area.windows(2).all(|pair| pair[1][0] <= pair[0][0] && pair[1][1] >= pair[0][1]), "the windows do not widen: {:?}", run.judge_area);

    let state = ResultState::new(ResultView { judge_dist: [1, 2, 3, 4, 5, 6], ..view() }).played(run);
    assert_eq!(state.stage.scene.gauge_type, record.finished_gauge.index(), "the graph does not open on the gauge the run ended on");
    let run = state.run.as_ref().expect("the screen keeps its run");
    let series = state.series();
    let history = series.gauge_history.expect("a gauge history");
    assert_eq!(history.of(record.finished_gauge.index()), Some(record.gauge_log.of(record.finished_gauge)));
    let timing = series.timing.expect("a timing spread");
    assert_eq!(timing.bins, record.timing.buckets());
    assert_eq!((timing.average, timing.std_dev, timing.judge_area), (record.timing.average(), record.timing.std_dev(), run.judge_area));
    let notes = series.notes.expect("a note distribution");
    assert_eq!(*notes.judged, [1, 2, 3, 4, 5, 6]);
    assert_eq!((notes.judgements, notes.early_late), (record.seconds.by_judge.as_slice(), record.seconds.by_timing.as_slice()));
    assert!(!notes.kinds.is_empty(), "the chart's notes by kind are missing");
    assert!(!series.bpm.expect("a tempo graph").changes.is_empty());

    let gauge = run.gauge(record.finished_gauge.index());
    assert_eq!(gauge.value, record.gauge_log.last(record.finished_gauge));
    assert!(gauge.result, "the gauge is not a finished run's");
}

/// The wheel moves the ranking between its first row and its last, and stays put when there is no
/// ranking to move through.
#[test]
fn the_wheel_scrolls_the_ranking_within_its_rows() {
    const ROWS: usize = 5;
    let session = finished_session();
    let mut app = app_with_result_skin("wheel", SKIN);
    let run = ResultRun::of(&session, &app.shared, standing(false));
    let md5 = run.chart.md5.clone();
    enter(&mut app, state().played(run));
    let scroll = |app: &mut App, lines: f32| {
        let now = Instant::now();
        app.stage.handle_pointer(&mut FrameCtx { shared: &mut app.shared, now, dt: 0.0 }, (0.0, 0.0), crate::pointer::PointerInput::Scroll { lines });
        app.stage.update(&mut FrameCtx { shared: &mut app.shared, now, dt: FRAME_DT });
        result(app).scene_facts(&app.shared).ranking_offset
    };
    assert_eq!(scroll(&mut app, 3.0), 0, "a ranking with nobody in it was scrolled");

    let row = RankingRow {
        rank: None,
        player: "p".into(),
        ex_score: 1,
        record_lamp: rbms_store::RecordLamp::default(),
        lamp: "CLEAR",
        lamp_color: Color::GREEN,
        fast_slow: None,
        replay_id: None,
        played_at: 0,
        ..Default::default()
    };
    let board = RankingBoard { rows: vec![row; ROWS], you: None, rivals: Vec::new(), ..Default::default() };
    app.shared.ranking_cache.insert(md5, RankingState::Ready(Box::new(board)));
    assert_eq!(result(&app).scene_facts(&app.shared).ranking_total, ROWS as i32);
    assert_eq!(scroll(&mut app, 3.0), 3);
    assert_eq!(scroll(&mut app, 10.0), ROWS as i32 - 1, "the ranking was scrolled past its last row");
    assert_eq!(scroll(&mut app, -20.0), 0, "the ranking was scrolled above its first row");

    const PART_OF_A_LINE: f32 = 0.4;
    assert_eq!(scroll(&mut app, PART_OF_A_LINE), 0, "less than a line moved the ranking");
    assert_eq!(scroll(&mut app, PART_OF_A_LINE), 0);
    assert_eq!(scroll(&mut app, PART_OF_A_LINE), 1, "turns of less than a line never added up to one");
    assert_eq!(scroll(&mut app, -PART_OF_A_LINE), 1, "the part of a line left over was thrown away");
    assert_eq!(scroll(&mut app, -PART_OF_A_LINE), 1);
    assert_eq!(scroll(&mut app, -PART_OF_A_LINE), 0);
}

/// What the skin asks of the screen is carried out on the next frame: the favourite button stars
/// the chart that was played, and the replay slots save nothing, the run's replay being saved by
/// itself.
#[test]
fn the_skins_events_are_carried_out_by_the_screen() {
    let session = finished_session();
    let (mut app, mut pixels) = listening_screen("events", state());
    let run = ResultRun::of(&session, &app.shared, standing(false));
    let md5 = run.chart.md5.clone();
    let Stage::Result(up) = &mut app.stage else {
        panic!("the result screen is not up");
    };
    up.run = Some(Box::new(run));

    for id in [BUTTON_REPLAY, BUTTON_REPLAY2, BUTTON_REPLAY3, BUTTON_REPLAY4, BUTTON_FAVORITTE_CHART] {
        app.shared.skin_requests().push(Cluster::Result, ClusterRequest::Event { id, arg1: 1, arg2: 0 });
    }
    assert!(matches!(frame(&mut app, &mut pixels), Transition::Stay), "an event of the skin's left the screen");
    assert!(app.shared.favorites.contains(&md5), "the favourite button did not star the chart");
    assert_eq!(reported(&app).favorite_chart, Some(true), "the skin's favourite button is not told the chart is starred now");
    assert_eq!(result(&app).scene_facts(&app.shared).replay[0], ReplaySlot::Missing, "a save event changed a replay slot");
    assert!(app.shared.skin_requests().take(Cluster::Result).is_empty(), "the screen left its own requests waiting");
}

/// The score server's timers follow the submission: one when the run is sent, and one for how it
/// ended.
#[test]
fn the_submission_switches_the_score_servers_timers() {
    let (mut app, mut pixels) = listening_screen("submission", state());
    assert!(!app.shared.skin_timers.is_on(timer_id::IR_CONNECT_BEGIN), "a run that was never sent started the connection timer");
    assert!(!mark_at(&pixels, SENDING_MARK));

    app.shared.ir_status = IrStatus::Sending;
    frame(&mut app, &mut pixels);
    assert!(app.shared.skin_timers.is_on(timer_id::IR_CONNECT_BEGIN));
    assert!(mark_at(&pixels, SENDING_MARK), "the skin does not show the submission under way");
    assert!(!app.shared.skin_timers.is_on(timer_id::IR_CONNECT_SUCCESS) && !app.shared.skin_timers.is_on(timer_id::IR_CONNECT_FAIL));

    let unanswered = rbms_ir::SubmitOutcome { submit: Err(rbms_ir::IrError::Network("no answer".into())), replay: None };
    app.shared.ir_status = IrStatus::Reported(format_submit_outcome(&unanswered));
    frame(&mut app, &mut pixels);
    assert!(app.shared.skin_timers.is_on(timer_id::IR_CONNECT_FAIL), "a failed submission did not start its timer");
    assert!(!app.shared.skin_timers.is_on(timer_id::IR_CONNECT_SUCCESS));
}

#[test]
fn without_a_skin_the_leaving_keys_go_back_to_the_browser_at_once() {
    for code in [KeyCode::Escape, KeyCode::Enter, KeyCode::NumpadEnter] {
        let mut app = plain_app();
        app.shared.config.play.autoplay = false;
        enter(&mut app, state());
        assert_eq!(result(&app).stage.skin, SkinStatus::Gone);
        assert!(!matches!(key(&mut app, press(code)), Transition::Stay), "{code:?} did not leave the result screen");
    }
}

/// Without a skin both run-again keys start a chart at once, so the LOADING screen replaces the
/// result and the browser stays suspended underneath for the next run to return to. Neither hands
/// an arrangement on.
#[test]
fn without_a_skin_the_run_again_keys_start_another_run_at_once() {
    for code in [KeyCode::KeyR, KeyCode::KeyN] {
        let mut app = with_library(plain_app());
        enter(&mut app, state());
        assert!(matches!(key(&mut app, press(code)), Transition::To(Stage::Loading(_))), "{code:?} did not start a run");
        assert_eq!(app.shared.retry_seed, None);
    }
}

/// A run the player did not play has nothing to repeat, and a chart that is not in the library
/// has nothing to start again from, so neither key may start a run in either case.
#[test]
fn without_a_skin_the_run_again_keys_stand_down_for_a_run_that_cannot_be_repeated() {
    let mut demonstration = with_library(plain_app());
    demonstration.shared.config.play.autoplay = true;
    let mut shown = state();
    let tap = |app: &mut App, state: &mut ResultState, code: KeyCode| {
        let now = Instant::now();
        state.handle_key(&mut FrameCtx { shared: &mut app.shared, now, dt: 0.0 }, press(code))
    };
    assert!(matches!(tap(&mut demonstration, &mut shown, KeyCode::KeyR), Transition::Stay));
    assert!(matches!(tap(&mut demonstration, &mut shown, KeyCode::KeyN), Transition::Stay));

    let mut loose = plain_app();
    loose.shared.config.play.autoplay = false;
    let mut played = state();
    assert!(matches!(tap(&mut loose, &mut played, KeyCode::KeyR), Transition::Stay), "there is no library to start from");
    assert!(matches!(tap(&mut loose, &mut played, KeyCode::KeyN), Transition::Stay));
}

/// A key going back up is not a press, or every leaving key would fire twice.
#[test]
fn without_a_skin_a_released_key_does_nothing() {
    let mut app = plain_app();
    let mut state = state();
    let now = Instant::now();
    let moved = state.handle_key(&mut FrameCtx { shared: &mut app.shared, now, dt: 0.0 }, release(KeyCode::Escape));
    assert!(matches!(moved, Transition::Stay));
}

/// Without a skin nothing about the screen waits: its update asks for nothing, however old the
/// scene is, and the score timers are on from the moment it opened.
#[test]
fn without_a_skin_the_screen_runs_no_scene() {
    let mut app = with_library(plain_app());
    let mut pixels = HeadlessCanvas::new(CW, CH);
    enter(&mut app, state());
    for timer in [timer_id::RESULTGRAPH_BEGIN, timer_id::RESULTGRAPH_END, timer_id::RESULT_UPDATESCORE] {
        assert!(app.shared.skin_timers.is_on(timer), "{timer:?} is not on as the screen opens");
    }
    assert!(matches!(frame_after_ms(&mut app, &mut pixels, TIMES.scene_ms), Transition::Stay), "the built-in screen left on its own");
    assert!(!app.shared.skin_timers.is_on(timer_id::FADEOUT) && !app.shared.skin_timers.is_on(timer_id::STARTINPUT));
    assert!(pixels.painted_pixels() > 0);
}

/// The chart's tempo reaches the screen as one point per tempo it holds, each placed by how far
/// through the chart that tempo started.
#[test]
fn the_charts_tempo_changes_become_the_points_a_document_plots() {
    use crate::app_result::tempo_points;
    use rbms_model::TimeLine;

    const LANES: usize = 8;
    let lines = vec![
        TimeLine::empty(LANES, 0, 0.0, 120.0),
        TimeLine::empty(LANES, 1_000_000, 1.0, 120.0),
        TimeLine::empty(LANES, 2_000_000, 2.0, 180.0),
        TimeLine::empty(LANES, 4_000_000, 4.0, 180.0),
    ];
    assert_eq!(tempo_points(&lines), vec![(0.0, 120.0), (0.5, 180.0)], "a tempo is carried once, at the progress it started from");
    assert!(tempo_points(&[]).is_empty(), "a chart with no lines has no tempo to plot");
    assert!(tempo_points(&lines[..1]).is_empty(), "a chart with no length has nothing to place a point on");
}

/// A screen built without a run still hands a document the measurements the built-in panels are
/// drawn from, and the tempo it was given.
#[test]
fn a_screen_built_without_a_run_hands_over_the_views_measurements() {
    let state = ResultState::new(ResultView { gauge_series: vec![50.0, 60.0], judge_dist: [1, 2, 3, 4, 5, 6], ..view() }).tempo(vec![(0.0, 150.0)]);
    let series = state.series();
    assert_eq!(series.gauge_history.map(|history| history.samples), Some(&[50.0, 60.0][..]), "the gauge the run held is not the one the document reads");
    assert_eq!(series.notes.map(|notes| *notes.judged), Some([1, 2, 3, 4, 5, 6]), "the judgements the run took are not the ones the document reads");
    assert_eq!(series.bpm.map(|timeline| timeline.points), Some(&[(0.0, 150.0)][..]), "the chart's tempo is not the one the document reads");
}

/// What surrounds the run reaches the built-in screen: a screen built with a target and the
/// run-again offer cannot paint the same frame as the bare one.
#[test]
fn the_target_and_the_run_again_offer_are_carried_onto_the_screen() {
    let mut app = with_library(plain_app());
    let paint = |app: &mut App, state: &mut ResultState| {
        rbms_render::font::use_embedded_fonts_only();
        let mut pixels = HeadlessCanvas::new(CW, CH);
        let mut canvas = Canvas::Headless(&mut pixels);
        let now = Instant::now();
        app.shared.hot.clear();
        state.draw(&mut FrameCtx { shared: &mut app.shared, now, dt: 0.0 }, &mut canvas);
        pixels.signature()
    };
    let bare = paint(&mut app, &mut state());
    let extras = ResultExtras { target: Some(TargetView { name: "RANK AAA".into(), ex: 2 }), run_again: true };
    let paced = paint(&mut app, &mut ResultState::new(view()).paced_by(extras));
    assert_ne!(bare, paced, "the target and the run-again hint are not drawn");
}

/// A skin's screen over a run the player played, whose scene has begun and is listening.
fn listening_on_a_run(tag: &str) -> (App, HeadlessCanvas) {
    let mut app = app_with_result_skin(tag, SKIN);
    let run = ResultRun::of(&finished_session(), &app.shared, standing(false));
    let mut pixels = HeadlessCanvas::new(CW, CH);
    enter(&mut app, state().played(run));
    run_until_begun(&mut app, &mut pixels);
    assert!(matches!(frame_after_ms(&mut app, &mut pixels, LISTENING_MS), Transition::Stay));
    assert!(takes_input(&app.shared.skin_timers), "the scene is not listening past its input time");
    (app, pixels)
}

/// Tap each of `codes` in turn through the path the window's keys take, a frame of the screen after
/// each press.
fn tap(app: &mut App, pixels: &mut HeadlessCanvas, codes: &[KeyCode]) {
    for code in codes {
        assert!(matches!(key(app, press(*code)), Transition::Stay), "{code:?} left the screen at once");
        assert!(matches!(frame(app, pixels), Transition::Stay), "{code:?} left the screen without fading");
    }
    for code in codes.iter().rev() {
        key(app, release(*code));
    }
}

/// The run-again and the next-chart key are read from where the key configuration has them: a skin's
/// scene acts on a moved key and not on the key it shipped on, a key taken away acts on nothing,
/// and the built-in screen reads the same two keys.
#[test]
fn the_run_again_keys_are_read_from_where_the_key_configuration_has_them() {
    use crate::keyconfig::{Bindable, Shortcut};

    let (mut app, mut pixels) = listening_on_a_run("moved-keys-scene");
    let mode = app.shared.mode;
    app.shared.keyconfig.bind(mode, Bindable::Shortcut(Shortcut::Retry), Some(KeyCode::F6));
    app.shared.keyconfig.bind(mode, Bindable::Shortcut(Shortcut::NextSong), None);
    tap(&mut app, &mut pixels, &[KeyCode::KeyR]);
    tap(&mut app, &mut pixels, &[KeyCode::KeyN]);
    assert!(!app.shared.skin_timers.is_on(timer_id::FADEOUT), "a key the scene no longer listens on closed it");
    tap(&mut app, &mut pixels, &[KeyCode::F6]);
    assert!(app.shared.skin_timers.is_on(timer_id::FADEOUT), "the moved run-again key did not act");
    let moved = frame_after_ms(&mut app, &mut pixels, TIMES.fadeout_ms + 1);
    assert!(matches!(moved, Transition::To(Stage::Loading(_))), "the moved run-again key did not start a run when the fade ended");
    assert_eq!(app.shared.sel, 0, "the moved run-again key started the chart after this one");

    let mut app = app_with_result_skin("broken-moved-keys", BROKEN_SKIN);
    let mut pixels = HeadlessCanvas::new(CW, CH);
    enter(&mut app, state());
    for _ in 0..SKIN_FRAMES {
        frame(&mut app, &mut pixels);
        if result(&app).stage.skin == SkinStatus::Gone {
            break;
        }
    }
    assert_eq!(result(&app).stage.skin, SkinStatus::Gone);
    let mode = app.shared.mode;
    app.shared.keyconfig.bind(mode, Bindable::Shortcut(Shortcut::Retry), Some(KeyCode::F6));
    assert!(matches!(key(&mut app, press(KeyCode::KeyR)), Transition::Stay), "the key the run-again shipped on still starts a run");
    assert!(matches!(key(&mut app, press(KeyCode::F6)), Transition::To(Stage::Loading(_))), "the moved run-again key did not act on the built-in screen");
}

/// A skin's scene reads a run-again or a next-chart key bound to two keys held together as the
/// built-in screen does: the press that makes the two is their shortcut and never the single key's
/// own. With RETRY on R and NEXT SONG on LSHIFT + R, LSHIFT then R starts the chart after this one
/// and does not run this one again; RETRY on two keys of its own runs it again.
#[test]
fn a_skins_scene_reads_the_run_again_keys_bound_to_two_keys_held_together() {
    use crate::keyconfig::{Bindable, KeyBind, Shortcut};

    let two_keys = |first, second| KeyBind::chord(first, second).expect("two keys");
    let (mut app, mut pixels) = listening_on_a_run("chord-next");
    let mode = app.shared.mode;
    app.shared.keyconfig.bind(mode, Bindable::Shortcut(Shortcut::Retry), Some(KeyCode::KeyR));
    app.shared.keyconfig.bind_keys(mode, Bindable::Shortcut(Shortcut::NextSong), two_keys(KeyCode::ShiftLeft, KeyCode::KeyR));
    tap(&mut app, &mut pixels, &[KeyCode::ShiftLeft, KeyCode::KeyR]);
    assert!(app.shared.skin_timers.is_on(timer_id::FADEOUT), "the two keys of NEXT SONG did not act");
    let moved = frame_after_ms(&mut app, &mut pixels, TIMES.fadeout_ms + 1);
    assert!(matches!(moved, Transition::To(Stage::Loading(_))), "the two keys of NEXT SONG started nothing");
    assert_eq!(app.shared.sel, 1, "the press that made NEXT SONG ran this chart again");
    assert_eq!(app.shared.retry_seed, None);

    let (mut app, mut pixels) = listening_on_a_run("chord-retry");
    let mode = app.shared.mode;
    app.shared.keyconfig.bind_keys(mode, Bindable::Shortcut(Shortcut::Retry), two_keys(KeyCode::ShiftLeft, KeyCode::KeyQ));
    tap(&mut app, &mut pixels, &[KeyCode::ShiftLeft]);
    assert!(!app.shared.skin_timers.is_on(timer_id::FADEOUT), "one of the two keys of RETRY acted alone");
    tap(&mut app, &mut pixels, &[KeyCode::ShiftLeft, KeyCode::KeyQ]);
    assert!(app.shared.skin_timers.is_on(timer_id::FADEOUT), "the two keys of RETRY did not act");
    let moved = frame_after_ms(&mut app, &mut pixels, TIMES.fadeout_ms + 1);
    assert!(matches!(moved, Transition::To(Stage::Loading(_))), "the two keys of RETRY did not run the chart again");
    assert_eq!(app.shared.sel, 0, "RETRY started the chart after this one");
}

/// A controller button bound to the run-again shortcut does what its key does: through the scene
/// on a skin's screen, where it waits for the scene to listen, and at once on the built-in one.
#[test]
fn a_controller_button_bound_to_run_again_does_what_its_key_does() {
    use crate::gamepad::{PadEvent, PadMark};
    use crate::keyconfig::Shortcut;

    let (mut scene, mut timers) = listening();
    scene.ask(Shortcut::Search);
    assert_eq!(scene.step(&mut timers, at_ms(WHILE_LISTENING_MS), IDLE), None);
    assert!(!timers.is_on(timer_id::FADEOUT), "a shortcut of another screen closed the result");
    scene.ask(Shortcut::NextSong);
    assert_eq!(scene.step(&mut timers, at_ms(WHILE_LISTENING_MS), IDLE), None);
    assert!(timers.is_on(timer_id::FADEOUT), "the button did not act");
    assert_eq!(fade_out(&mut scene, &mut timers, IDLE), Some(Leave::FollowOn));

    let mut app = app_with_result_skin("broken-pad", BROKEN_SKIN);
    let mut pixels = HeadlessCanvas::new(CW, CH);
    enter(&mut app, state());
    for _ in 0..SKIN_FRAMES {
        frame(&mut app, &mut pixels);
        if result(&app).stage.skin == SkinStatus::Gone {
            break;
        }
    }
    let now = Instant::now();
    let asked = app.stage.handle_marked_pad(&mut FrameCtx { shared: &mut app.shared, now, dt: 0.0 }, PadEvent::Shortcut(Shortcut::Retry), PadMark::default());
    assert!(matches!(asked, Transition::To(Stage::Loading(_))), "the button did not act on the built-in screen");
}

/// The seed the run a capture is taken of was laid out with.
const CAPTURED_SEED: u64 = 0x5EED;

/// An app whose library holds the fixture chart, written to a file of the test's own, and which keeps
/// its captures in a file of the test's own; played on `random`.
fn capturing_app(tag: &str, random: NoteOption) -> App {
    let dir = std::env::temp_dir().join(format!("rbms-result-capture-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a temp dir");
    let path = dir.join("captured.bms");
    std::fs::write(&path, RECORD_CHART).expect("the chart is written");
    let decoded = crate::app_play::decode_chart(RECORD_CHART, &path.to_string_lossy()).expect("the chart decodes");
    let mut app = with_library(plain_app());
    app.shared.library = Library::from_songs(vec![SongEntry { path, mode: decoded.mode, ..song(PLAYED_PATH, &decoded.md5) }]);
    app.shared.captured_layouts = crate::captured_layouts::CapturedLayouts::load(&dir.join(crate::captured_layouts::CAPTURED_LAYOUTS_FILE));
    app.shared.config.play.random = random;
    app
}

/// The fixture run of the chart laid out from the capture seed.
fn run_to_capture() -> PlaySession {
    let decoded = crate::app_play::decode_chart(RECORD_CHART, "captured.bms").expect("the chart decodes");
    PlaySession::new(decoded.model, SessionOptions { seed: CAPTURED_SEED, ..SessionOptions::default() })
}

/// What the screens said, in English, while `body` ran.
fn said_while(body: impl FnOnce()) -> Vec<String> {
    crate::notify::exclusive(|| {
        body();
        let mut said = Vec::new();
        crate::notify::drain(&mut said);
        said.into_iter().map(|(_, line)| line).collect()
    })
}

/// The capture key on the built-in screen keeps the layout of the run -- its arrangement, its seed,
/// its lane order, what it came to -- once, says so, and says that a second press finds it kept.
#[test]
fn the_capture_key_keeps_the_runs_layout_once() {
    let mut app = capturing_app("kept", NoteOption::RRandom);
    let run = ResultRun::of(&run_to_capture(), &app.shared, standing(false));
    let mut screen = state().played(run);
    let capture = press(Shortcut::CaptureLayout.default_key());
    let said = said_while(|| {
        let first = screen.handle_key(&mut FrameCtx { shared: &mut app.shared, now: Instant::now(), dt: 0.0 }, capture);
        assert!(matches!(first, Transition::Stay), "the capture key left the screen");
        screen.handle_key(&mut FrameCtx { shared: &mut app.shared, now: Instant::now(), dt: 0.0 }, press(Shortcut::CaptureLayout.default_key()));
    });
    let kept = app.shared.captured_layouts.all();
    assert_eq!(kept.len(), 1, "the same layout was kept twice");
    let md5 = app.shared.library.songs()[0].md5.clone();
    let layout = kept[0].layout_text();
    assert_eq!((kept[0].md5.as_str(), kept[0].random_label.as_str(), kept[0].seed, kept[0].lamp.as_str()), (md5.as_str(), "R-RANDOM", CAPTURED_SEED, "CLEAR"));
    assert_eq!(kept[0].layout.len(), 1);
    assert_eq!(said, [format!("layout captured: R-RANDOM {layout}"), format!("this layout is captured already: R-RANDOM {layout}")]);
}

/// A run that is no lane order of the player's own is not captured, and the screen says why: a
/// run that lays its notes out one by one, one on OFF, one AUTOPLAY played, a replay watched, a
/// course stage, and a screen with no run.
#[test]
fn the_capture_key_says_why_a_run_is_not_captured() {
    let refused = |app: &mut App, screen: &mut ResultState| {
        let said = said_while(|| {
            screen.handle_key(&mut FrameCtx { shared: &mut app.shared, now: Instant::now(), dt: 0.0 }, press(Shortcut::CaptureLayout.default_key()));
        });
        assert!(app.shared.captured_layouts.all().is_empty(), "{said:?} kept a capture");
        said
    };
    let mut app = capturing_app("note-by-note", NoteOption::SRandom);
    let mut screen = state().played(ResultRun::of(&run_to_capture(), &app.shared, standing(false)));
    assert_eq!(refused(&mut app, &mut screen), ["layout not captured: S-RANDOM lays the notes out one by one, not as a lane order"]);
    let mut app = capturing_app("off", NoteOption::Off);
    let mut screen = state().played(ResultRun::of(&run_to_capture(), &app.shared, standing(false)));
    assert_eq!(refused(&mut app, &mut screen), ["layout not captured: the run was played on OFF"]);
    let mut app = capturing_app("autoplay", NoteOption::Random);
    app.shared.config.play.autoplay = true;
    let mut screen = state().played(ResultRun::of(&run_to_capture(), &app.shared, standing(false)));
    assert_eq!(refused(&mut app, &mut screen), ["layout not captured: AUTOPLAY played this run"]);
    let mut app = capturing_app("replay", NoteOption::Random);
    app.shared.replay = Some(watched_replay());
    let mut screen = state().played(ResultRun::of(&run_to_capture(), &app.shared, standing(false)));
    assert_eq!(refused(&mut app, &mut screen), ["layout not captured: this is a replay being watched"]);
    let mut app = capturing_app("course", NoteOption::Random);
    app.shared.course_run = Some(rbms_course::CourseRun::new(rbms_course::Course::default(), 100.0));
    let mut screen = state().played(ResultRun::of(&run_to_capture(), &app.shared, standing(false)));
    assert_eq!(refused(&mut app, &mut screen), ["layout not captured: a course stage or a practice run is not captured"]);
    let mut app = capturing_app("no-run", NoteOption::Random);
    assert_eq!(refused(&mut app, &mut state()), ["layout not captured: there is no run on this screen"]);
}

/// On a skin's scene the capture key acts at once, before the scene listens, and leaves the scene
/// as it was; a controller button bound to it does the same.
#[test]
fn the_capture_key_acts_at_once_on_a_skins_scene_and_from_a_controller() {
    let built = capturing_app("skin-run", NoteOption::Mirror);
    let run = ResultRun::of(&run_to_capture(), &built.shared, standing(false));
    let (mut app, _pixels) = listening_screen("capture", state().played(run));
    app.shared.captured_layouts = built.shared.captured_layouts.clone();
    assert!(matches!(key(&mut app, press(Shortcut::CaptureLayout.default_key())), Transition::Stay));
    assert!(!app.shared.skin_timers.is_on(timer_id::FADEOUT), "the capture key closed the result");
    assert_eq!(app.shared.captured_layouts.all().first().map(|capture| capture.random_label.as_str()), Some("MIRROR"));
    app.shared.captured_layouts.remove(&app.shared.captured_layouts.all()[0].clone());
    let now = Instant::now();
    let asked = app.stage.handle_marked_pad(
        &mut FrameCtx { shared: &mut app.shared, now, dt: 0.0 },
        crate::gamepad::PadEvent::Shortcut(Shortcut::CaptureLayout),
        crate::gamepad::PadMark::default(),
    );
    assert!(matches!(asked, Transition::Stay));
    assert_eq!(app.shared.captured_layouts.all().len(), 1, "the controller button did not capture the layout");
    assert!(!app.shared.skin_timers.is_on(timer_id::FADEOUT));
}

/// The key that turns the graphs does so at once on a skin's scene, before the scene listens and
/// without closing it, a controller button bound to it turns them back, and the next result opens on
/// the page that was left up. A screen with no run of one chart on it has no second page.
#[test]
fn the_graphs_turn_at_once_and_stay_turned_for_the_next_result() {
    let (mut app, _pixels) = result_of_a_run("graphs", true);
    let second = |app: &App| result(app).scene_facts(&app.shared).second_graphs;
    assert!(!second(&app), "a result opens on the first page");
    assert!(matches!(key(&mut app, press(Shortcut::ResultGraphs.default_key())), Transition::Stay));
    assert!(second(&app) && !app.shared.skin_timers.is_on(timer_id::FADEOUT), "the key closed the result");
    let mut next = played_out(true);
    let entered = enter_result(&mut next, &mut app.shared);
    app.switch(entered);
    assert!(second(&app), "the next result opens on the page left up");
    assert!(!state().scene_facts(&app.shared).second_graphs, "a screen with no run has no second page");
    let asked = app.stage.handle_marked_pad(
        &mut FrameCtx { shared: &mut app.shared, now: Instant::now(), dt: 0.0 },
        crate::gamepad::PadEvent::Shortcut(Shortcut::ResultGraphs),
        crate::gamepad::PadMark::default(),
    );
    assert!(matches!(asked, Transition::Stay) && !second(&app));
}

/// A finished run is measured note by note for the second page: the last point of the pace graph is
/// the score difference the screen itself reports, and there is a dot for every note.
#[test]
fn the_second_page_ends_on_the_score_difference_the_screen_reports() {
    let (app, _pixels) = result_of_a_run("graph-ends", true);
    let run = result(&app).run.as_ref().expect("the screen was built from a run");
    let standing = &run.snapshot.score.standing;
    assert_eq!(run.charts.pace.last().map(|point| i64::from(point.lead)), Some(i64::from(standing.now_ex) - i64::from(standing.rival_score)));
    assert_eq!(run.charts.dots.len() as u32, result(&app).view().total_notes);
    assert!(run.charts.paced_evenly && run.charts.dots.iter().all(|dot| dot.early_us.is_some()));
}

/// A run captured on its result is played again from LAYOUT PICK on the same arrangement and the
/// same seed: the list of the chart's captures opens on it, and START borrows it as it was.
#[test]
fn a_captured_run_is_played_again_from_layout_pick_on_its_arrangement_and_seed() {
    const WAIT: Duration = Duration::from_secs(30);
    let mut app = capturing_app("again", NoteOption::RRandom);
    let run = ResultRun::of(&run_to_capture(), &app.shared, standing(false));
    let mut screen = state().played(run);
    screen.handle_key(&mut FrameCtx { shared: &mut app.shared, now: Instant::now(), dt: 0.0 }, press(Shortcut::CaptureLayout.default_key()));
    app.shared.config.play.random = NoteOption::Off;
    let mut pick = crate::stage::LayoutPickState::open(&app.shared, 0);
    pick.handle_key(&mut FrameCtx { shared: &mut app.shared, now: Instant::now(), dt: 0.0 }, press(KeyCode::ArrowRight));
    let deadline = Instant::now() + WAIT;
    let started = loop {
        pick.update(&mut FrameCtx { shared: &mut app.shared, now: Instant::now(), dt: 0.0 });
        let started = pick.handle_key(&mut FrameCtx { shared: &mut app.shared, now: Instant::now(), dt: 0.0 }, press(KeyCode::Enter));
        if !matches!(started, Transition::Stay) {
            break started;
        }
        assert!(Instant::now() < deadline, "the chart was never ready to play");
        std::thread::sleep(Duration::from_millis(2));
    };
    assert!(matches!(started, Transition::To(Stage::Loading(_) | Stage::Decide(_))));
    let borrowed = app.shared.borrowed_layout().map(|layout| (layout.random, layout.seed));
    assert_eq!(borrowed, Some((NoteOption::RRandom, CAPTURED_SEED)));
}

/// The pulses a beat of the one-note-a-lane charts is, and the most lanes any of their modes has.
const ONE_NOTE_RESOLUTION: i64 = 240;
const ONE_NOTE_LANES: i64 = 16;

/// A bmson chart of the mode `hint` names with one note on each of its lanes, each on a beat of its
/// own, so where a note is played after the lanes are laid out says which lane it came from.
fn one_note_a_lane(hint: &str) -> String {
    let notes: Vec<String> = (1..=ONE_NOTE_LANES).map(|x| format!(r#"{{"x":{x},"y":{}}}"#, x * ONE_NOTE_RESOLUTION)).collect();
    format!(
        r#"{{"info":{{"init_bpm":120,"resolution":{ONE_NOTE_RESOLUTION},"mode_hint":"{hint}"}},"sound_channels":[{{"name":"a.ogg","notes":[{}]}}]}}"#,
        notes.join(",")
    )
}

/// Where each note of `model` is, by the moment it is on and its lane.
fn lanes_by_time(model: &rbms_model::Model) -> Vec<(i64, usize)> {
    let lanes = model.timelines.iter().flat_map(|line| line.notes.iter().enumerate().filter(|(_, note)| note.is_some()).map(|(lane, _)| (line.time_us, lane)));
    lanes.collect()
}

/// A run of the chart at `path` laid out as the load lays it out -- the arrangement and the seed
/// the app hands the load, a seed carried from a run before taking the place of a fresh one -- and
/// where its notes went.
fn run_laid_out(app: &mut App, path: &std::path::Path, carried_seed: Option<u64>) -> (PlayState, Vec<(i64, usize)>) {
    let bytes = std::fs::read(path).expect("the chart reads");
    let mut decoded = crate::app_play::decode_chart(&bytes, &path.to_string_lossy()).expect("the chart decodes");
    app.shared.chart_path = path.to_string_lossy().into_owned();
    let (random, seed) = app.shared.layout_to_load(&decoded.md5, carried_seed);
    let layout = crate::app_play::NoteLayout::of_settings(&app.shared.config.play, random, seed);
    app.shared.run_options = crate::app_play::lay_out_notes(&mut decoded.model, layout, decoded.bmson.as_deref());
    let lanes = lanes_by_time(&decoded.model);
    app.shared.mode = decoded.model.mode;
    let session = PlaySession::new(decoded.model, SessionOptions { seed, ..SessionOptions::default() });
    (PlayState::new(session, std::collections::HashMap::new(), 0, SCORE_LN_MODE_FROM_CHART.to_string()), lanes)
}

/// Play `played` through by hand, end it on its result screen, and press the capture key there
/// after the arrangement in the settings was changed to `changed_to`, as the option panel of the
/// screen changes it.
fn capture_on_its_result(app: &mut App, played: &mut PlayState, changed_to: NoteOption) {
    crate::borrowed_layout::tests::play_through(played);
    app.shared.replay = None;
    let Transition::To(Stage::Result(mut screen)) = enter_result(played, &mut app.shared) else {
        panic!("the run did not end on its result screen");
    };
    app.shared.config.play.random = changed_to;
    screen.handle_key(&mut FrameCtx { shared: &mut app.shared, now: Instant::now(), dt: 0.0 }, press(Shortcut::CaptureLayout.default_key()));
}

/// The modes LAYOUT PICK lays out, by the mode hint a bmson chart names them with, and the
/// arrangements a capture is kept of.
const LAID_OUT_MODES: [(&str, Mode); 5] =
    [("beat-5k", Mode::BEAT_5K), ("beat-7k", Mode::BEAT_7K), ("popn-9k", Mode::POPN_9K), ("beat-10k", Mode::BEAT_10K), ("beat-14k", Mode::BEAT_14K)];
const CAPTURED_ARRANGEMENTS: [NoteOption; 4] = [NoteOption::Random, NoteOption::RRandom, NoteOption::Mirror, NoteOption::Rotate];

/// How long the test of every mode waits for a chart to be read for its preview.
const PREVIEW_READ_WAIT: Duration = Duration::from_secs(30);

/// What a capture says is what the run was: on every mode LAYOUT PICK lays out, one side or two, and
/// on every arrangement a capture is kept of, the lane order written for a run played through and
/// ended on its result is where that run put each lane's notes, whatever the option panel of the
/// result screen was turned to before the key was pressed. LAYOUT PICK previews the capture laid out
/// as the run was, START plays it laid out so again, and that run captured is the same capture.
#[test]
fn a_capture_is_the_layout_the_run_was_played_on_in_every_mode_and_arrangement() {
    for (hint, mode) in LAID_OUT_MODES {
        let text = one_note_a_lane(hint);
        for option in CAPTURED_ARRANGEMENTS {
            let tag = format!("faithful-{hint}-{}", option.label());
            let dir = std::env::temp_dir().join(format!("rbms-result-capture-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("a temp dir");
            let path = dir.join("chart.bmson");
            std::fs::write(&path, &text).expect("the chart is written");
            let decoded = crate::app_play::decode_chart(text.as_bytes(), &path.to_string_lossy()).expect("the chart decodes");
            assert_eq!(decoded.mode, mode, "{hint}");
            let original = lanes_by_time(&decoded.model);
            assert!((0..mode.key).all(|lane| original.iter().any(|(_, from)| *from == lane)), "{tag}: a lane of the chart has no note to follow");
            let mut app = with_library(plain_app());
            app.shared.library = Library::from_songs(vec![SongEntry { path: path.clone(), mode, ..song(PLAYED_PATH, &decoded.md5) }]);
            app.shared.captured_layouts = crate::captured_layouts::CapturedLayouts::load(&dir.join(crate::captured_layouts::CAPTURED_LAYOUTS_FILE));
            app.shared.config.play.random = option;

            let (mut played, played_lanes) = run_laid_out(&mut app, &path, Some(CAPTURED_SEED));
            capture_on_its_result(&mut app, &mut played, NoteOption::Off);
            let kept = app.shared.captured_layouts.all().to_vec();
            assert_eq!(kept.len(), 1, "{tag}: the run was not captured");
            assert_eq!((kept[0].random_label.as_str(), kept[0].seed), (option.label(), CAPTURED_SEED), "{tag}");

            let mut perm: Vec<usize> = (0..mode.key).collect();
            for ((at, from), (moved_at, to)) in original.iter().zip(&played_lanes) {
                assert_eq!(at, moved_at, "{tag}: a note moved in time");
                perm[*from] = *to;
            }
            let rows = rbms_chart::shuffle::layout_of_permutation(mode, &perm).expect("the run kept its lanes on their sides");
            let written: Vec<String> = rows.iter().map(|row| rbms_chart::shuffle::layout_row_text(row)).collect();
            assert_eq!(kept[0].layout, written, "{tag}: the lane order written is not where the run put the notes");

            let mut pick = crate::stage::LayoutPickState::open(&app.shared, 0);
            pick.handle_key(&mut FrameCtx { shared: &mut app.shared, now: Instant::now(), dt: 0.0 }, press(KeyCode::ArrowRight));
            let deadline = Instant::now() + PREVIEW_READ_WAIT;
            while pick.previewed().is_none() {
                pick.update(&mut FrameCtx { shared: &mut app.shared, now: Instant::now(), dt: 0.0 });
                assert!(Instant::now() < deadline, "{tag}: the chart was never read");
                std::thread::sleep(Duration::from_millis(2));
            }
            assert_eq!(pick.previewed().map(lanes_by_time), Some(played_lanes.clone()), "{tag}: the preview is not laid out as the run was");
            let started = pick.handle_key(&mut FrameCtx { shared: &mut app.shared, now: Instant::now(), dt: 0.0 }, press(KeyCode::Enter));
            assert!(matches!(started, Transition::To(Stage::Loading(_) | Stage::Decide(_))), "{tag}: the capture was not played");

            let (mut again, again_lanes) = run_laid_out(&mut app, &path, None);
            assert_eq!(again.session.seed(), CAPTURED_SEED, "{tag}");
            assert_eq!(again_lanes, played_lanes, "{tag}: the run on the capture is not laid out as the captured run was");
            capture_on_its_result(&mut app, &mut again, NoteOption::Off);
            assert_eq!(app.shared.captured_layouts.all(), kept.as_slice(), "{tag}: the run on the capture is another capture");
        }
    }
}
