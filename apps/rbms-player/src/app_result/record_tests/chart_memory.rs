//! What a run of a chart that remembers its speed and its offset leaves behind: the chart its own, and
//! the settings, in memory and in the file, what the player set.

use super::*;

const CHART: &[u8] = b"#BPM 120\r\n#RANK 3\r\n#WAV01 a.wav\r\n#00111:01010101\r\n";
const OTHER_CHART: &[u8] = b"#BPM 120\r\n#RANK 3\r\n#WAV01 a.wav\r\n#00112:01010101\r\n";
const SET_SPEED: f64 = 3.0;
const CHART_SPEED: f64 = 1.5;
const SET_OFFSET_MS: i32 = 5;
const CHART_OFFSET_MS: i32 = 9;

/// The two charts on disk, beside the settings of `shared`.
fn charts(shared: &AppShared) -> [String; 2] {
    [("remembers.bms", CHART), ("other.bms", OTHER_CHART)].map(|(name, bytes)| {
        let path = shared.settings_path.with_file_name(name);
        std::fs::create_dir_all(path.parent().expect("the settings have a folder")).expect("the folder is made");
        std::fs::write(&path, bytes).expect("the chart is written");
        path.to_string_lossy().into_owned()
    })
}

/// A player whose charts remember both halves, with a speed and an offset of their own set.
fn remembering(tag: &str) -> AppShared {
    let mut shared = signed_out(tag);
    shared.config.play.speed_per_chart = true;
    shared.config.play.offset_per_chart = true;
    shared.config.play.hispeed = SET_SPEED;
    shared.config.judge.offset_ms = SET_OFFSET_MS;
    shared
}

/// The speed and the offset the run about to be played of `chart` starts on, and the offset it is judged
/// at.
fn loaded(shared: &mut AppShared, chart: &str) -> (f64, i32, i32) {
    shared.chart_path = chart.to_owned();
    let run = shared.load_without_audio().expect("the chart loads").chart.into_play(std::collections::HashMap::new());
    (shared.config.play.hispeed, shared.config.judge.offset_ms, run.session.judge_offset_ms())
}

/// The next chart starts on the settings and the same one on its own values, and a settings file written
/// while the chart is on holds the player's settings.
#[test]
fn a_chart_is_loaded_on_the_values_it_was_left_on_and_the_file_never_holds_them() {
    let mut shared = remembering("remembered-load");
    let [chart, other] = charts(&shared);
    let set = (SET_SPEED, SET_OFFSET_MS, SET_OFFSET_MS);
    let own = (CHART_SPEED, CHART_OFFSET_MS, CHART_OFFSET_MS);
    assert_eq!(loaded(&mut shared, &chart), set);
    shared.config.play.hispeed = CHART_SPEED;
    shared.config.judge.offset_ms = CHART_OFFSET_MS;

    shared.save_settings();
    shared.finish_saves();
    let on_disk = rbms_config::load(&shared.settings_path).expect("the settings file reads").config;
    assert_eq!((on_disk.play.hispeed, on_disk.judge.offset_ms), (SET_SPEED, SET_OFFSET_MS));

    assert_eq!(loaded(&mut shared, &chart), own, "the chart started over does not start as it was left");
    assert_eq!(loaded(&mut shared, &other), set, "another chart started on the values of the one before");
    assert_eq!(loaded(&mut shared, &chart), own);
    shared.settle_chart_values();
    assert_eq!((shared.config.play.hispeed, shared.config.judge.offset_ms), (SET_SPEED, SET_OFFSET_MS));
}

/// A replay is judged at the offset it was recorded at, and a course that locks the speed plays on the
/// speed the settings hold: neither takes the chart's there.
#[test]
fn a_replay_takes_no_offset_and_a_course_that_locks_the_speed_no_speed() {
    let mut shared = remembering("remembered-replay");
    let [chart, _] = charts(&shared);
    loaded(&mut shared, &chart);
    shared.config.play.hispeed = CHART_SPEED;
    shared.config.judge.offset_ms = CHART_OFFSET_MS;
    let md5 = shared.load_without_audio().expect("the chart loads").chart.model().md5.clone();
    shared.settle_chart_values();

    shared.replay = Some(rbms_store::Replay {
        chart_options: Default::default(),
        chart_path: chart,
        md5: md5.clone(),
        mode: rbms_model::Mode::BEAT_7K.name.to_owned(),
        random: String::new(),
        seed: 0,
        offset_ms: 0,
        scratch_auto: false,
        gauge: String::new(),
        judge: rbms_store::ReplayJudge::default(),
        events: Vec::new(),
    });
    shared.take_up_chart_values(&md5);
    assert_eq!((shared.config.play.hispeed, shared.config.judge.offset_ms), (CHART_SPEED, SET_OFFSET_MS));
    shared.settle_chart_values();
    shared.replay = None;

    left_behind::standing_in_a_course(&mut shared, vec![rbms_course::CourseConstraint::NoSpeed]);
    let locked = shared.config.play.hispeed;
    assert_ne!(locked, CHART_SPEED);
    shared.take_up_chart_values(&md5);
    assert_eq!((shared.config.play.hispeed, shared.config.judge.offset_ms), (locked, CHART_OFFSET_MS));
}

/// The rows ship off, and a player who never turned them on moves the settings themselves as ever.
#[test]
fn with_the_rows_off_a_run_moves_the_settings() {
    let mut shared = signed_out("remembered-off");
    let [chart, other] = charts(&shared);
    loaded(&mut shared, &chart);
    shared.config.play.hispeed = CHART_SPEED;
    shared.config.judge.offset_ms = CHART_OFFSET_MS;
    assert_eq!(loaded(&mut shared, &other), (CHART_SPEED, CHART_OFFSET_MS, CHART_OFFSET_MS));
    assert!(!shared.settings_path.with_file_name(crate::chart_memory::CHART_MEMORY_FILE).exists());
}
