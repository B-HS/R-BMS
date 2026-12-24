use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize};

use super::*;
use crate::assets::spawn_run_sounds;
use crate::stage::loading::{ChartLoads, KeysoundLoad};
use crate::{App, Config, LaunchOptions};

const MD5: &str = "0123456789abcdef0123456789abcdef";
const RATE: u32 = 44_100;
const NEAR: f32 = 0.02;

fn app() -> App {
    let dir = std::env::temp_dir().join(format!("rbms-loudness-tests-{}-{:?}", std::process::id(), std::thread::current().id()));
    App::new(String::new(), Config::default(), LaunchOptions::default(), dir.join("settings.ron"))
}

/// A chart that plays `loud.wav` four times over.
fn model() -> rbms_model::Model {
    rbms_chart::to_model(&rbms_parser::parse(b"#BPM 120\r\n#WAV01 loud.wav\r\n#00101:01010101\r\n"), rbms_model::Mode::BEAT_7K)
}

/// A 16-bit WAV file of one second of a tone at `level`.
fn wav(level: f64) -> Vec<u8> {
    const HEADER_AFTER_SIZE: u32 = 36;
    let samples = (0..RATE).map(|at| (level * f64::from(i16::MAX) * (f64::from(at) * 0.142).sin()) as i16);
    let data: Vec<u8> = samples.flat_map(i16::to_le_bytes).collect();
    let size = data.len() as u32;
    let mut file = b"RIFF".to_vec();
    file.extend((HEADER_AFTER_SIZE + size).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    file.extend([1u16, 1].map(u16::to_le_bytes).concat());
    file.extend(RATE.to_le_bytes());
    file.extend((RATE * 2).to_le_bytes());
    file.extend([2u16, 16].map(u16::to_le_bytes).concat());
    file.extend(b"data");
    file.extend(size.to_le_bytes());
    file.extend(data);
    file
}

/// Read the chart's one sound in as a load does, and answer once it is all in.
fn read_in(shared: &mut AppShared, folder: &Path, measuring: Option<Measuring>) {
    let cancel = Arc::new(AtomicBool::new(false));
    let jobs = vec![(1, folder.join("loud.wav"), "wav".to_owned())];
    let (rx, progress, total) = spawn_run_sounds(jobs, cancel.clone(), measuring.is_some());
    let mut loads = ChartLoads::new(None, Some(KeysoundLoad { rx, progress, cancel, total, measuring }));
    while !loads.poll(shared, &mut HashMap::new()) {
        std::thread::yield_now();
    }
}

fn folder(tag: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("rbms-loudness-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the folder is made");
    folder
}

#[test]
fn a_chart_is_brought_to_the_target_and_no_further_than_the_limits() {
    let decibels = |level: f32| DB_PER_DECADE * level.log10();
    assert_eq!(matched_level(TARGET_LUFS), ORIGINAL_LEVEL);
    assert!((decibels(matched_level(TARGET_LUFS + 5.0)) + 5.0).abs() < NEAR);
    assert!((decibels(matched_level(TARGET_LUFS - 5.0)) - 5.0).abs() < NEAR);
    assert!((decibels(matched_level(0.0)) - DOWN_AT_MOST_DB).abs() < NEAR);
    assert!((decibels(matched_level(-60.0)) - UP_AT_MOST_DB).abs() < NEAR);
}

/// What the author turned down with `#VOLWAV` is part of how loud the chart is, so it is not turned down
/// for it a second time.
#[test]
fn volwav_counts_towards_how_loud_a_chart_is() {
    let loud = TARGET_LUFS + 6.0;
    assert!((level_with(loud, 0.5) * 0.5 - level_with(loud, 1.0)).abs() < NEAR);
    assert!(level_with(loud, 0.0).is_finite());
}

#[test]
fn a_chart_is_left_alone_while_the_row_is_off() {
    let mut shared = app().shared;
    shared.chart_level = 0.3;
    shared.chart_loudness.charts.insert(MD5.to_owned(), 0.0);
    assert!(shared.level_of_chart(MD5, 1.0, &model()).is_none());
    assert_eq!(shared.chart_level, ORIGINAL_LEVEL, "the level of the chart before was left standing");
}

/// The first time a chart is played it is measured while its sounds come in, and the time after it is not:
/// another start of the program reads the figure from the file.
#[test]
fn a_chart_is_measured_once_and_the_figure_is_kept() {
    let folder = folder("kept");
    std::fs::write(folder.join("loud.wav"), wav(0.9)).expect("the sound is written");
    let settings = folder.join("settings.ron");
    let mut shared = app().shared;
    shared.config.audio.volume_match = true;
    shared.chart_loudness = ChartLoudness::beside(&settings);

    let measuring = shared.level_of_chart(MD5, 1.0, &model()).expect("a chart played for the first time is measured");
    assert_eq!(measuring.plays.len(), 4, "every sound the chart begins is counted");
    read_in(&mut shared, &folder, Some(measuring));
    let level = shared.chart_level;
    assert!(level < ORIGINAL_LEVEL, "a loud chart was not turned down: {level}");

    shared.chart_level = ORIGINAL_LEVEL;
    shared.chart_loudness = ChartLoudness::beside(&settings);
    assert!(shared.level_of_chart(MD5, 1.0, &model()).is_none(), "a chart that was measured is measured again");
    assert!((shared.chart_level - level).abs() < NEAR);
    let _ = std::fs::remove_dir_all(folder);
}

/// A quiet chart and a loud one come out equally loud.
#[test]
fn a_quiet_chart_and_a_loud_one_come_out_alike() {
    let heard = |loudness: f64| {
        let folder = folder(&format!("alike-{loudness}"));
        std::fs::write(folder.join("loud.wav"), wav(loudness)).expect("the sound is written");
        let mut shared = app().shared;
        shared.config.audio.volume_match = true;
        shared.chart_loudness = ChartLoudness::beside(&folder.join("settings.ron"));
        let measuring = shared.level_of_chart(MD5, 1.0, &model());
        read_in(&mut shared, &folder, measuring);
        let _ = std::fs::remove_dir_all(folder);
        f64::from(shared.chart_level) * loudness
    };
    let (quiet, loud) = (heard(0.2), heard(0.8));
    assert!((quiet / loud - 1.0).abs() < f64::from(NEAR), "{quiet} {loud}");
}

#[test]
fn sounds_are_not_measured_when_nothing_asks_and_a_chart_of_silence_is_not_kept() {
    let folder = folder("silence");
    std::fs::write(folder.join("loud.wav"), wav(0.0)).expect("the sound is written");
    let jobs = || vec![(1, folder.join("loud.wav"), "wav".to_owned())];
    let (rx, _, _) = spawn_run_sounds(jobs(), Arc::new(AtomicBool::new(false)), false);
    assert!(rx.recv().expect("the sound is read").1.energy.is_none());

    let mut shared = app().shared;
    shared.config.audio.volume_match = true;
    shared.chart_loudness = ChartLoudness::beside(&folder.join("settings.ron"));
    let measuring = shared.level_of_chart(MD5, 1.0, &model());
    read_in(&mut shared, &folder, measuring);
    assert_eq!(shared.chart_level, ORIGINAL_LEVEL);
    assert!(shared.chart_loudness.charts.is_empty() && !folder.join(CHART_LOUDNESS_FILE).exists());
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_file_that_cannot_be_read_is_an_empty_one() {
    let folder = folder("broken");
    std::fs::write(folder.join(CHART_LOUDNESS_FILE), "not ron").expect("the file is written");
    assert!(ChartLoudness::beside(&folder.join("settings.ron")).charts.is_empty());
    let _ = std::fs::remove_dir_all(folder);
}

/// A load that was called off half way keeps no figure of the half it read.
#[test]
fn a_load_that_was_called_off_keeps_nothing() {
    let mut shared = app().shared;
    shared.config.audio.volume_match = true;
    let measuring = shared.level_of_chart(MD5, 1.0, &model());
    let (_sender, rx) = std::sync::mpsc::channel();
    let load = KeysoundLoad { rx, progress: Arc::new(AtomicUsize::new(1)), cancel: Arc::new(AtomicBool::new(true)), total: 2, measuring };
    let mut loads = ChartLoads::new(None, Some(load));
    assert!(!loads.poll(&mut shared, &mut HashMap::new()));
    assert!(shared.chart_loudness.charts.is_empty());
}
