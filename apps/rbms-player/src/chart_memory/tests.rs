use super::*;

const CHART: &str = "00000000000000000000000000000001";
const OTHER_CHART: &str = "00000000000000000000000000000002";

/// A folder of its own for a test's files.
fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rbms-chart-memory-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder for the test");
    dir
}

/// Settings at a speed and an offset no default holds.
fn settings() -> Config {
    let mut config = Config::default();
    config.play.hispeed = 3.0;
    config.play.cover = 0.2;
    config.judge.offset_ms = 5;
    config
}

/// What the speed and the offset of `config` are.
fn figures(config: &Config) -> (f64, f32, i32) {
    (config.play.hispeed, config.play.cover, config.judge.offset_ms)
}

/// What is moved during a run is the chart's: the settings come back as they were, another chart starts
/// on them, and the chart starts on its own again.
#[test]
fn a_chart_is_taken_up_as_it_was_left_and_the_settings_stay_the_players() {
    let mut memory = ChartMemory::default();
    let mut config = settings();
    assert_eq!(memory.take_up(&mut config, CHART, true, true), ChartValues::default());
    config.play.hispeed = 1.5;
    config.play.cover = 0.4;
    config.judge.offset_ms = 9;
    let mut kept = config.clone();
    memory.put_settings_back_into(&mut kept);
    assert_eq!(figures(&kept), (3.0, 0.2, 5), "the file is written with the chart's values");
    assert!(memory.settle(&mut config));
    assert_eq!(figures(&config), (3.0, 0.2, 5));

    memory.take_up(&mut config, OTHER_CHART, true, true);
    assert_eq!(figures(&config), (3.0, 0.2, 5));
    assert!(!memory.settle(&mut config), "a chart nothing was moved on remembers something");

    let taken = memory.take_up(&mut config, CHART, true, true);
    assert_eq!(figures(&config), (1.5, 0.4, 9));
    assert_eq!(said(&config, taken), "HI-SPEED 1.50  OFFSET +4 MS");
}

/// The offset is kept as a distance, so a JUDGE OFFSET set anew carries over to the chart, inside the
/// range the row can hold.
#[test]
fn the_offset_of_a_chart_follows_the_judge_offset() {
    let mut memory = ChartMemory::default();
    let mut config = settings();
    memory.take_up(&mut config, CHART, false, true);
    config.judge.offset_ms += 4;
    memory.settle(&mut config);
    config.judge.offset_ms = -20;
    memory.take_up(&mut config, CHART, false, true);
    assert_eq!(config.judge.offset_ms, -16);
    memory.settle(&mut config);
    config.judge.offset_ms = JUDGE_OFFSET_MAX_MS;
    memory.take_up(&mut config, CHART, false, true);
    assert_eq!(config.judge.offset_ms, JUDGE_OFFSET_MAX_MS);
    assert!(!memory.settle(&mut config), "an offset held to the end of its range was taken for one the player chose");
}

/// A chart put back to what the settings say forgets, and a row that is off neither takes a value up nor
/// loses the one that is kept.
#[test]
fn a_chart_forgets_at_the_settings_values_and_keeps_what_a_row_that_is_off_leaves_alone() {
    let mut memory = ChartMemory::default();
    let mut config = settings();
    memory.take_up(&mut config, CHART, true, true);
    config.play.hispeed = 1.5;
    config.judge.offset_ms = 9;
    memory.settle(&mut config);

    memory.take_up(&mut config, CHART, false, true);
    assert_eq!(figures(&config), (3.0, 0.2, 9), "the speed was taken up with its row off");
    config.play.hispeed = 2.0;
    config.judge.offset_ms = 5;
    assert!(memory.settle(&mut config));
    assert_eq!(config.play.hispeed, 2.0, "a speed moved with the row off is the settings'");

    memory.take_up(&mut config, CHART, true, true);
    assert_eq!(figures(&config), (1.5, 0.2, 5), "the speed kept from before is gone, or the offset is not");
    config.play.hispeed = 2.0;
    assert!(memory.settle(&mut config));
    assert_eq!(memory.len(), 0);
}

/// While the green number is kept the travel time is what a player chooses: the speed the run worked out
/// of it is no choice, and a chart it moved for remembers nothing.
#[test]
fn a_kept_green_number_is_remembered_and_the_speed_worked_out_of_it_is_not() {
    let mut memory = ChartMemory::default();
    let mut config = settings();
    config.play.keep_green_number = true;
    memory.take_up(&mut config, CHART, true, false);
    config.play.hispeed = 4.25;
    assert!(!memory.settle(&mut config));
    memory.take_up(&mut config, CHART, true, false);
    config.play.duration_ms = 700;
    assert!(memory.settle(&mut config));
    assert_ne!(config.play.duration_ms, 700);
    let taken = memory.take_up(&mut config, CHART, true, false);
    assert_eq!(config.play.duration_ms, 700);
    assert_eq!(said(&config, taken), "GREEN NUMBER 420");
}

/// What is kept outlives the program, a file nobody can read is set aside and not written over, and a
/// figure a hand put out of its range is held to it.
#[test]
fn the_file_reads_back_and_a_broken_one_is_set_aside() {
    let dir = folder("file");
    let settings_path = dir.join("settings.ron");
    let mut memory = ChartMemory::beside(&settings_path);
    let mut config = settings();
    memory.take_up(&mut config, CHART, true, true);
    config.play.hispeed = 1.5;
    memory.settle(&mut config);
    memory.save();
    assert_eq!(ChartMemory::beside(&settings_path).charts, memory.charts);

    std::fs::write(dir.join(CHART_MEMORY_FILE), format!("(charts: {{\"{CHART}\": (speed: Some((hispeed: 9000.0, cover: -3.0)))}})")).expect("written");
    let mut by_hand = ChartMemory::beside(&settings_path);
    by_hand.take_up(&mut config, CHART, true, true);
    assert_eq!((config.play.hispeed, config.play.cover), (HISPEED_MAX, LANE_SHADE_MIN));

    std::fs::write(dir.join(CHART_MEMORY_FILE), "nonsense").expect("written");
    assert_eq!(ChartMemory::beside(&settings_path).len(), 0);
    assert_eq!(std::fs::read_to_string(dir.join("chart_memory.ron.bad")).expect("set aside"), "nonsense");
    let _ = std::fs::remove_dir_all(&dir);
}
