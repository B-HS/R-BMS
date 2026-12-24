//! What a run of a single chart on a course's gauge comes to: nothing kept or sent, as with a run at
//! another PLAYBACK RATE, whatever its lamp would have been, and what is left of the gauge for the next.

use rbms_judge::gauge::GaugeIndex;

use super::*;
use crate::grade_gauge::{GradeCarry, GradedRun};
use crate::unsaved::{GRADE_GAUGE_BLOCK_REASON, UnsavedRun};

/// The recorded chart played by hand at `offsets_us` on the hardest course gauge, started on `value`.
fn played_on_the_grade_gauge(shared: &mut AppShared, value: f32, offsets_us: &[Option<i64>]) -> PlayState {
    let model = recorded_model();
    shared.mode = model.mode;
    shared.chart_path = RECORDED_CHART_NAME.to_owned();
    shared.replay = None;
    let options = SessionOptions { initial_gauge: Some((GaugeIndex::ExHardClass, value)), ..SessionOptions::default() };
    let session = run_to_its_end(options, &inputs_by_hand(&model, offsets_us, false));
    let mut played = PlayState::new(session, std::collections::HashMap::new(), 0, SCORE_LN_MODE_FROM_CHART.to_owned());
    played.graded = Some(GradedRun { started: None });
    played
}

/// A clear on the EXHARD GRADE gauge would be an EX-HARD lamp on the chart, and a run on it more EX than
/// the player has: neither is kept or sent, and the result says so.
#[test]
fn a_clear_on_the_grade_gauge_raises_no_lamp_and_no_score_and_is_not_sent() {
    let server = Arc::new(AcceptingServer::default());
    let mut shared = signed_in("grade-result", server.clone());
    let mut played = played_on_the_grade_gauge(&mut shared, 100.0, &HAND_OFFSETS_US);
    assert_eq!((played.unsaved(), played.keeps_no_record()), (Some(UnsavedRun::GradeGauge), true));

    let entered = enter_result(&mut played, &mut shared);
    assert_eq!(shared.ir_status, IrStatus::Skipped(GRADE_GAUGE_BLOCK_REASON));
    let notices = result_notices(&entered, &shared);
    assert!(notices.iter().any(|line| line == "GRADE GAUGE: NOT SAVED, NOT SENT"), "the result screen does not say why: {notices:?}");
    let Transition::To(Stage::Result(result)) = &entered else {
        panic!("a run on the grade gauge does not reach its result screen");
    };
    assert!(!result.updates_score(), "a run on the grade gauge says it set a best");
    shared.finish_saves();
    assert!(every_play(&shared).is_empty(), "a run on the grade gauge was stored");
    assert_eq!(std::fs::read_dir(&shared.replay_dir).map_or(0, Iterator::count), 0, "a replay of it was written");
    assert!(shared.scores.for_md5(&recorded_model().md5).is_empty(), "the book the screens read gained the run");
    assert!(server.sent_for.lock().expect("the submission log").is_empty(), "a run on the grade gauge was sent");
}

/// What is left of the gauge waits for the next chart, and a failure leaves nothing to wait.
#[test]
fn a_run_on_the_grade_gauge_leaves_its_gauge_and_a_failed_one_leaves_none() {
    let mut shared = signed_out("grade-carry");
    let mut cleared = played_on_the_grade_gauge(&mut shared, 60.0, &HAND_OFFSETS_US);
    let left = cleared.session.gauge_values();
    enter_result(&mut cleared, &mut shared);
    assert_eq!(shared.grade_carry, GradeCarry::of(&recorded_model().md5, None, left, true));

    let mut failed = played_on_the_grade_gauge(&mut shared, 1.0, &FAILING_OFFSETS_US);
    assert!(failed.session.is_failed(), "the fixture run empties the gauge");
    enter_result(&mut failed, &mut shared);
    assert_eq!(shared.grade_carry, None);
}

/// GRADE GAUGE loads a single chart onto the course gauge it names, on the table courses are played on,
/// and CARRY GAUGE onto what the run before left of it. A chart about to be practised is loaded as ever.
#[test]
fn a_single_chart_is_loaded_onto_the_grade_gauge_and_what_was_left_of_it() {
    use rbms_judge::gauge_tables::GaugeSetId;

    const CHART: &[u8] = b"#BPM 120\r\n#RANK 3\r\n#WAV01 a.wav\r\n#00111:01010101\r\n";
    const FULL: f32 = 100.0;
    const LEFT: f32 = 48.0;

    let mut shared = signed_out("grade-load");
    let chart = shared.settings_path.with_file_name("graded.bms");
    std::fs::create_dir_all(chart.parent().expect("the settings have a folder")).expect("the folder is made");
    std::fs::write(&chart, CHART).expect("the chart is written");
    shared.chart_path = chart.to_string_lossy().into_owned();
    let loaded = |shared: &mut AppShared| {
        let run = shared.load_without_audio().expect("the chart loads").chart.into_play(std::collections::HashMap::new());
        (run.graded.is_some(), run.session.judge().gauge.selected_index(), run.session.gauge_set(), run.session.summary().gauge_value)
    };
    let shipped = loaded(&mut shared);
    assert_eq!((shipped.0, shipped.1, shipped.2), (false, GaugeIndex::Normal, GaugeSetId::FiveKeys), "the row ships off");

    shared.config.play.grade_gauge = rbms_config::GradeGauge::ExGrade;
    shared.config.play.carry_gauge = true;
    assert_eq!(loaded(&mut shared), (true, GaugeIndex::ExClass, GaugeSetId::Lr2, FULL));
    shared.grade_carry = GradeCarry::of("another chart", None, [LEFT; GaugeIndex::COUNT], true);
    assert_eq!(loaded(&mut shared), (true, GaugeIndex::ExClass, GaugeSetId::Lr2, LEFT));
    shared.config.play.carry_gauge = false;
    assert_eq!(loaded(&mut shared).3, FULL);
    shared.practice_requested = true;
    assert!(!loaded(&mut shared).0, "a chart about to be practised");
}
