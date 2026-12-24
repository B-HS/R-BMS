//! Headless companion to the player: inspect a chart, read the player's configuration, scan a song
//! folder, query the local score book, dump a skin pack, write the note layout of a library's
//! charts, rebuild the course data the player carries, or pack the song folders a difficulty table
//! lists for a song mirror. The config, scan, scores and skin-dump
//! subcommands drive `rbms-config`, `rbms-library`, `rbms-store` and `rbms-skin` without a window,
//! which is how those crates get exercised outside the GUI.

#![forbid(unsafe_code)]

mod chart_pattern;
mod course_snapshot;
mod mirror_pack;
mod skin_dump;

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use rbms_chart::{RADAR_AXIS_COUNT, RADAR_VERSION, RadarAxis, radar_display, radar_raw};
use rbms_config::{Config, ConfigError, LoadOutcome, SettingId, SettingTab, descriptor, display_value, tab_rows};
use rbms_library::songdb::{SongRow, mode_from_id};
use rbms_model::{Mode, Model};
use rbms_store::{ScoreBook, ScoreRecord};

const USAGE: &str = "usage:\n  \
    rbms-cli <chart.bms|.bme|.bml|.pms|.bmson>   chart summary\n  \
    rbms-cli scan <dir>                   scan a song folder\n  \
    rbms-cli config <settings.ron>        read (and migrate) the player configuration\n  \
    rbms-cli scores <scores.ron> [--md5 <md5>]   local score book\n  \
    rbms-cli skin-dump <skin pack folder|document>   load skins without a game and report what they came to\n      \
    [--scenario <json>] [--overlay <folder>] [--frames <N>] [--seed <n>] [--json] [--probe-budget]\n      \
    [--strict] [--allow-failure <document>]...   fail unless every document but the allowed ones comes out clean\n  \
    rbms-cli chart-pattern <library folder> --out <folder>   write each chart's note layout as <md5>.json\n      \
    [--table <data.json>] [--mode beat-7k]   with a table, report which of its md5s the library has\n  \
    rbms-cli course-snapshot --zip <2018_course.zip> --normal-header <file> --insane-header <file> --titles <md5-title.json>\n      \
    --retrieved-on <YYYY-MM-DD> --out <courses.json> [--check]   rebuild (or with --check, compare) the bundled GENOSIDE 2018 course data\n  \
    rbms-cli mirror-pack <library folder> --out <folder> (--table <data.json>)... [--all] [--dry-run]\n      \
    pack each song folder a table lists (or, with --all, every song folder) as a zip, with a manifest";

/// Exit code for a usage error, matching the code the bare chart mode has always returned.
const EXIT_USAGE: u8 = 2;

/// What the groups of rows the play menu lists are printed under, before each group's own name.
const PLAY_MENU_HEADING: &str = "PLAY";

/// What PAD DEBOUNCE is printed as: its value is kept in the player's key config file, not in the
/// settings document this command reads, so the document has no number to show for it.
const KEY_CONFIG_VALUE: &str = "(in keyconfig.ron)";

/// What each NOTES RADAR axis is printed as, in [`RadarAxis`] order.
const RADAR_AXIS_LABELS: [&str; RADAR_AXIS_COUNT] = ["NOTES", "PEAK", "SCRATCH", "SOF-LAN", "CHARGE", "CHORD"];

fn main() -> ExitCode {
    run(std::env::args())
}

fn run(args: impl Iterator<Item = String>) -> ExitCode {
    let args: Vec<String> = args.skip(1).collect();
    match args.first().map(String::as_str) {
        None => usage_error("missing argument"),
        Some("-h" | "--help") => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Some("scan") => match args.get(1) {
            Some(dir) => scan_command(Path::new(dir)),
            None => usage_error("scan needs a folder"),
        },
        Some("config") => match args.get(1) {
            Some(path) => config_command(Path::new(path)),
            None => usage_error("config needs a settings.ron path"),
        },
        Some("scores") => match parse_scores_args(&args[1..]) {
            Ok((path, md5)) => scores_command(&path, md5.as_deref()),
            Err(e) => usage_error(&e),
        },
        Some("skin-dump") => match skin_dump::parse_args(&args[1..]) {
            Ok(parsed) => skin_dump::run(&parsed),
            Err(e) => usage_error(&e),
        },
        Some("chart-pattern") => match chart_pattern::parse_args(&args[1..]) {
            Ok(parsed) => chart_pattern::run(&parsed),
            Err(e) => usage_error(&e),
        },
        Some("course-snapshot") => match course_snapshot::parse_args(&args[1..]) {
            Ok(parsed) => course_snapshot::run(&parsed),
            Err(e) => usage_error(&e),
        },
        Some("mirror-pack") => match mirror_pack::parse_args(&args[1..]) {
            Ok(parsed) => mirror_pack::run(&parsed),
            Err(e) => usage_error(&e),
        },
        Some(chart) => chart_command(chart),
    }
}

fn usage_error(reason: &str) -> ExitCode {
    eprintln!("{reason}\n{USAGE}");
    ExitCode::from(EXIT_USAGE)
}

/// `scores <path> [--md5 <md5>]`. The path is required and positional; the filter is optional.
fn parse_scores_args(rest: &[String]) -> Result<(PathBuf, Option<String>), String> {
    let mut path: Option<PathBuf> = None;
    let mut md5: Option<String> = None;
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--md5" => md5 = Some(it.next().ok_or("--md5 needs a value")?.clone()),
            other if other.starts_with("--") => return Err(format!("unknown option: {other}")),
            other if path.is_none() => path = Some(PathBuf::from(other)),
            other => return Err(format!("unexpected argument: {other}")),
        }
    }
    Ok((path.ok_or("scores needs a scores.ron path")?, md5))
}

fn mode_name(row: &SongRow) -> &'static str {
    mode_from_id(row.mode).map(|mode| mode.name).unwrap_or("UNKNOWN")
}

/// Charts per mode, most charts first then by mode name, so the output is deterministic.
fn mode_histogram(songs: &[SongRow]) -> Vec<(&'static str, usize)> {
    let mut counts: Vec<(&'static str, usize)> = Vec::new();
    for row in songs {
        let name = mode_name(row);
        match counts.iter_mut().find(|(existing, _)| *existing == name) {
            Some((_, n)) => *n += 1,
            None => counts.push((name, 1)),
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    counts
}

fn scan_line(row: &SongRow) -> String {
    format!("{}  {:<9} L{:<3} {}", row.md5, mode_name(row), row.level, row.title)
}

fn record_line(r: &ScoreRecord) -> String {
    format!("{:>7} / {:<7} lamp {:<3} combo {:<6} {}", r.ex_score, r.max_ex, r.clear, r.max_combo, r.title)
}

fn scan_database_path() -> PathBuf {
    std::env::temp_dir().join(format!("rbms-cli-scan-{}.sqlite", std::process::id()))
}

fn remove_scan_database(path: &Path) -> std::io::Result<()> {
    for temporary_path in [path.to_path_buf(), path.with_extension("sqlite-wal"), path.with_extension("sqlite-shm")] {
        match std::fs::remove_file(temporary_path) {
            Ok(()) => {}
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn scan_rows(dir: &Path) -> Result<(Vec<SongRow>, usize), String> {
    let db_path = scan_database_path();
    remove_scan_database(&db_path).map_err(|e| format!("scan database not reset: {e}"))?;
    let scan_result = (|| {
        let mut db = rbms_library::songdb::SongDb::open(&db_path).map_err(|e| format!("scan database not opened: {e}"))?;
        db.migrate().map_err(|e| format!("scan database not migrated: {e}"))?;
        let request = rbms_library::scan::ScanRequest::new(vec![dir.to_string_lossy().into_owned()], true);
        rbms_library::scan::scan_into(&mut db, &request).map_err(|e| format!("scan failed: {e}"))?;
        let rows = db.all_songs().map_err(|e| format!("scan results not read: {e}"))?;
        Ok((rows, request.progress.counts().parsed))
    })();
    let cleanup_result = remove_scan_database(&db_path);

    match (scan_result, cleanup_result) {
        (Ok(rows), Ok(())) => Ok(rows),
        (Ok(_), Err(e)) => Err(format!("scan database cleanup failed: {e}")),
        (Err(e), Ok(())) => Err(e),
        (Err(e), Err(cleanup_error)) => Err(format!("{e}; scan database cleanup failed: {cleanup_error}")),
    }
}

fn scan_command(dir: &Path) -> ExitCode {
    if !dir.is_dir() {
        eprintln!("not a folder: {}", dir.display());
        return ExitCode::FAILURE;
    }
    let (songs, parsed) = match scan_rows(dir) {
        Ok(rows) => rows,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    println!("folder     : {}", dir.display());
    println!("charts     : {}", songs.len());
    println!("read       : {parsed}");
    for (mode, n) in mode_histogram(&songs) {
        println!("  {mode:<9} {n}");
    }
    for s in &songs {
        println!("{}", scan_line(s));
    }
    ExitCode::SUCCESS
}

fn scores_command(path: &Path, md5: Option<&str>) -> ExitCode {
    if !path.is_file() {
        eprintln!("no score book at {}", path.display());
        return ExitCode::FAILURE;
    }
    let book = ScoreBook::load(path);
    println!("file       : {}", path.display());
    println!("records    : {}", book.records().len());
    let Some(md5) = md5 else {
        let mut charts: Vec<String> = book.records().iter().map(|r| r.md5.to_ascii_lowercase()).collect();
        charts.sort_unstable();
        charts.dedup();
        println!("charts     : {}", charts.len());
        return ExitCode::SUCCESS;
    };
    let matched = book.for_md5(md5);
    println!("md5        : {md5}");
    println!("plays      : {}", matched.len());
    println!("best ex    : {}", book.best_ex_for_md5(md5).map(|v| v.to_string()).unwrap_or_else(|| "-".into()));
    println!("best lamp  : {}", book.best_clear_for_md5(md5).map(|v| v.to_string()).unwrap_or_else(|| "-".into()));
    for r in matched {
        println!("{}", record_line(r));
    }
    ExitCode::SUCCESS
}

/// Where a configuration came from: the schema it was migrated out of and the copy of the original
/// that migration kept, both as one line each so a migration is visible without diffing files.
fn migration_lines(outcome: &LoadOutcome) -> Vec<String> {
    let mut lines = vec![match outcome.migrated_from {
        Some(from) => format!("migrated   : schema version {from} -> {}", rbms_config::CURRENT_SCHEMA_VERSION),
        None => format!("migrated   : no (already schema version {})", outcome.config.schema_version),
    }];
    if let Some(backup) = &outcome.backup {
        lines.push(format!("kept       : {}", backup.display()));
    }
    lines
}

/// What a group of settings rows is printed under: its own name, with the play menu's name before
/// the groups that menu lists, two of which are called what a tab of the settings screen is.
fn tab_heading(tab: SettingTab) -> String {
    if SettingTab::PLAY_MENU.contains(&tab) { format!("{PLAY_MENU_HEADING} {}", tab.label()) } else { tab.label().to_string() }
}

/// Every settings row of one tab as `label = value`, read straight out of the document. A row whose
/// value another file keeps names that file instead of a number the document cannot vouch for.
fn tab_lines(config: &Config, tab: SettingTab) -> Vec<String> {
    tab_rows(tab, config)
        .into_iter()
        .map(|id| {
            let value = match id {
                SettingId::PadDebounce => KEY_CONFIG_VALUE.to_string(),
                _ => display_value(config, id),
            };
            format!("  {:<22} {value}", descriptor(id).label)
        })
        .collect()
}

fn config_command(path: &Path) -> ExitCode {
    let outcome = match rbms_config::load(path) {
        Ok(outcome) => outcome,
        Err(e) => {
            eprintln!("config not loaded: {e}");
            if let ConfigError::Migrate { .. } = e {
                eprintln!("the file was written by a newer build and has been left untouched");
            }
            return ExitCode::FAILURE;
        }
    };
    println!("file       : {}", path.display());
    for line in migration_lines(&outcome) {
        println!("{line}");
    }
    for tab in SettingTab::ALL.into_iter().filter(|tab| tab.has_settings()) {
        println!("[{}]", tab_heading(tab));
        for line in tab_lines(&outcome.config, tab) {
            println!("{line}");
        }
    }
    ExitCode::SUCCESS
}

/// The chart summary's NOTES RADAR lines: the metric generation, the raw values and the 0..=200
/// display values, or one line saying the mode has no radar.
fn radar_lines(model: &Model, mode: &Mode) -> Vec<String> {
    let Some(raw) = radar_raw(model, mode) else {
        return vec![format!("radar      : none for {}", mode.name)];
    };
    let display = radar_display(&raw, mode);
    let axes = |value: &dyn Fn(RadarAxis) -> String| RadarAxis::ALL.map(|axis| format!("{} {}", RADAR_AXIS_LABELS[axis as usize], value(axis))).join("  ");
    vec![
        format!("radar ver  : {RADAR_VERSION}"),
        format!("radar raw  : {}", axes(&|axis| format!("{:.2}", raw.value(axis)))),
        format!("radar disp : {}", axes(&|axis| format!("{:.1}", display[axis as usize]))),
    ]
}

fn chart_command(path: &str) -> ExitCode {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("read error: {e}");
            return ExitCode::FAILURE;
        }
    };

    let is_bmson = Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case(rbms_parser::bmson::EXTENSION));
    let (mode, model, wav_defs, measures) = if is_bmson {
        let chart = match rbms_parser::bmson::parse(&bytes) {
            Ok(chart) => chart,
            Err(e) => {
                eprintln!("bmson parse error: {e}");
                return ExitCode::FAILURE;
            }
        };
        let mode = chart.mode();
        let model = chart.to_model();
        let wav_defs = model.wavmap.len();
        (mode, model, wav_defs, 0)
    } else {
        let src = rbms_parser::parse(&bytes);
        let mode = rbms_chart::detect_mode(&src, path);
        let model = rbms_chart::to_model(&src, mode);
        (mode, model, src.wav.len(), src.measures.len())
    };
    let length_s = model.timelines.last().map(|t| t.time_us).unwrap_or(0) as f64 / 1_000_000.0;

    println!("file       : {path}");
    println!("title      : {}", model.meta.title);
    println!("artist     : {}", model.meta.artist);
    println!("genre      : {}", model.meta.genre);
    println!("level      : {}", model.meta.play_level);
    println!("init bpm   : {}", model.init_bpm);
    println!("md5        : {}", model.md5);
    println!("sha256     : {}", model.sha256);
    println!("wav defs   : {wav_defs}");
    println!("measures   : {measures}");
    println!("timelines  : {}", model.timelines.len());
    println!("mode       : {}", mode.name);
    println!("notes      : {}", rbms_chart::count_playable_notes(&model));
    println!("length     : {length_s:.1}s");
    for line in radar_lines(&model, &mode) {
        println!("{line}");
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use rbms_model::Mode;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn scores_args_take_a_bare_path() {
        let (path, md5) = parse_scores_args(&args(&["/tmp/scores.ron"])).expect("a path alone is enough");
        assert_eq!(path, PathBuf::from("/tmp/scores.ron"));
        assert_eq!(md5, None);
    }

    #[test]
    fn scores_args_take_an_md5_filter_on_either_side_of_the_path() {
        let (path, md5) = parse_scores_args(&args(&["/tmp/s.ron", "--md5", "AABB"])).unwrap();
        assert_eq!(path, PathBuf::from("/tmp/s.ron"));
        assert_eq!(md5.as_deref(), Some("AABB"));
        let (path, md5) = parse_scores_args(&args(&["--md5", "AABB", "/tmp/s.ron"])).unwrap();
        assert_eq!(path, PathBuf::from("/tmp/s.ron"));
        assert_eq!(md5.as_deref(), Some("AABB"), "the option may come first");
    }

    #[test]
    fn scores_args_reject_a_missing_path_value_or_extra_positional() {
        assert!(parse_scores_args(&args(&[])).is_err(), "the path is required");
        assert!(parse_scores_args(&args(&["/tmp/s.ron", "--md5"])).is_err(), "--md5 needs a value");
        assert!(parse_scores_args(&args(&["/a", "/b"])).is_err(), "only one positional path is accepted");
        assert!(parse_scores_args(&args(&["--nope", "/a"])).is_err(), "unknown options are rejected");
    }

    fn song(md5: &str, mode: Mode, title: &str) -> SongRow {
        SongRow { title: title.into(), level: "7".into(), md5: md5.into(), mode: rbms_library::songdb::mode_id(mode), ..SongRow::default() }
    }

    #[test]
    fn mode_histogram_counts_and_orders_by_size_then_name() {
        let songs =
            vec![song("A", Mode::BEAT_7K, "one"), song("B", Mode::BEAT_14K, "two"), song("C", Mode::BEAT_7K, "three"), song("D", Mode::BEAT_5K, "four")];
        let hist = mode_histogram(&songs);
        assert_eq!(hist[0], (Mode::BEAT_7K.name, 2), "the busiest mode comes first");
        assert_eq!(hist.len(), 3);
        assert!(hist[1].0 < hist[2].0, "ties break on the mode name: {hist:?}");
    }

    #[test]
    fn config_is_a_subcommand_and_not_read_as_a_chart_path() {
        assert!(USAGE.contains("rbms-cli config"), "the usage line lists it: {USAGE}");
        let dir = std::env::temp_dir().join(format!("rbms-cli-config-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch dir");
        let path = dir.join("settings.ron");
        std::fs::write(&path, "(hispeed: 4.5, gauge: \"hard\")").expect("stage a pre-version file");

        assert_eq!(run(args(&["rbms-cli", "config", path.to_str().unwrap()]).into_iter()), ExitCode::SUCCESS);
        assert!(path.with_extension("ron.v0.bak").exists(), "the migration kept the original");
        assert_eq!(run(args(&["rbms-cli", "config"]).into_iter()), ExitCode::from(EXIT_USAGE), "the path is required");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn chart_pattern_is_a_subcommand_and_not_read_as_a_chart_path() {
        assert!(USAGE.contains("rbms-cli chart-pattern"), "the usage line lists it: {USAGE}");
        assert_eq!(run(args(&["rbms-cli", "chart-pattern"]).into_iter()), ExitCode::from(EXIT_USAGE), "the library folder is required");
        assert_eq!(run(args(&["rbms-cli", "chart-pattern", "/library"]).into_iter()), ExitCode::from(EXIT_USAGE), "--out is required");
    }

    #[test]
    fn course_snapshot_is_a_subcommand_and_not_read_as_a_chart_path() {
        assert!(USAGE.contains("rbms-cli course-snapshot"), "the usage line lists it: {USAGE}");
        assert_eq!(run(args(&["rbms-cli", "course-snapshot"]).into_iter()), ExitCode::from(EXIT_USAGE), "the inputs are required");
        assert_eq!(run(args(&["rbms-cli", "course-snapshot", "--nope"]).into_iter()), ExitCode::from(EXIT_USAGE), "an unknown option is a usage error");
    }

    #[test]
    fn mirror_pack_is_a_subcommand_and_not_read_as_a_chart_path() {
        assert!(USAGE.contains("rbms-cli mirror-pack"), "the usage line lists it: {USAGE}");
        assert_eq!(run(args(&["rbms-cli", "mirror-pack"]).into_iter()), ExitCode::from(EXIT_USAGE), "the library folder is required");
        assert_eq!(
            run(args(&["rbms-cli", "mirror-pack", "/library", "--out", "/mirror"]).into_iter()),
            ExitCode::from(EXIT_USAGE),
            "a table or --all is required"
        );
    }

    #[test]
    fn a_migrated_configuration_reports_the_schema_it_came_from_and_the_copy_it_kept() {
        let migrated = LoadOutcome { config: Config::default(), migrated_from: Some(0), backup: Some(PathBuf::from("/cfg/settings.ron.v0.bak")) };
        let lines = migration_lines(&migrated);
        assert!(lines[0].contains("schema version 0"), "{lines:?}");
        assert!(lines[1].contains("settings.ron.v0.bak"), "{lines:?}");

        let current = LoadOutcome { config: Config::default(), migrated_from: None, backup: None };
        let lines = migration_lines(&current);
        assert_eq!(lines.len(), 1, "nothing was migrated, so nothing was kept: {lines:?}");
        assert!(lines[0].contains("no"), "{lines:?}");
    }

    /// Every row a tab offers is printed with its value, and each is printed once. A row the table
    /// keeps but does not offer — one nothing acts on yet — is not printed, so the count here is the
    /// offered rows rather than the whole table.
    #[test]
    fn every_settings_tab_prints_its_rows_with_a_value() {
        let config = Config::default();
        let mut rows = 0;
        for tab in SettingTab::ALL {
            let lines = tab_lines(&config, tab);
            assert_eq!(!lines.is_empty(), tab.has_settings(), "{tab:?}");
            for line in &lines {
                assert!(line.split_whitespace().count() >= 2, "{tab:?} row has no value: {line}");
            }
            rows += lines.len();
        }
        let offered: usize = SettingTab::ALL.iter().map(|tab| rbms_config::tab_rows(*tab, &config).len()).sum();
        assert_eq!(rows, offered, "every row the settings table offers is printed exactly once");
    }

    /// PAD DEBOUNCE is the key config's, not the settings document's: the INPUT group names the file
    /// it is kept in rather than printing the shipped number as though the document held it.
    #[test]
    fn pad_debounce_names_the_key_config_rather_than_a_number() {
        let pad = descriptor(SettingId::PadDebounce).label;
        let lines = tab_lines(&Config::default(), SettingTab::Input);
        let line = lines.iter().find(|line| line.trim_start().starts_with(pad)).expect("the INPUT group prints PAD DEBOUNCE");
        assert!(line.ends_with(KEY_CONFIG_VALUE), "PAD DEBOUNCE printed a value the document does not hold: {line}");
    }

    /// Every group is printed under a heading of its own, the play menu's under that menu's name.
    #[test]
    fn every_settings_group_is_printed_under_its_own_heading() {
        let mut headings: Vec<String> = SettingTab::ALL.into_iter().map(tab_heading).collect();
        assert_eq!(headings[..SettingTab::PLAY_MENU.len()], ["PLAY SPEED", "PLAY LANE", "PLAY JUDGE", "PLAY INFO", "PLAY CHART"]);
        let count = headings.len();
        headings.sort_unstable();
        headings.dedup();
        assert_eq!(headings.len(), count, "two groups are printed under one heading");
    }

    #[test]
    fn mode_histogram_of_an_empty_scan_is_empty() {
        assert!(mode_histogram(&[]).is_empty());
    }

    #[test]
    fn scan_line_carries_the_md5_mode_and_title() {
        let line = scan_line(&song("DEADBEEF", Mode::BEAT_7K, "A Song"));
        assert!(line.starts_with("DEADBEEF"), "the md5 leads the line: {line}");
        assert!(line.contains(Mode::BEAT_7K.name), "the mode is shown: {line}");
        assert!(line.ends_with("A Song"), "the title closes the line: {line}");
    }

    #[test]
    fn scan_rows_reads_song_rows_from_the_temporary_database() {
        let dir = std::env::temp_dir().join(format!("rbms-cli-scan-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create the fixture folder");
        std::fs::write(dir.join("song.bms"), "#TITLE CLI scan\n#BPM 120\n#00111:01\n").expect("write the fixture chart");

        let (rows, parsed) = scan_rows(&dir).expect("scan the fixture folder");
        assert_eq!(parsed, 1);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].title, "CLI scan");
        assert!(!scan_database_path().exists(), "the scan database is removed after reading rows");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_chart_with_a_radar_prints_its_raw_and_display_values_for_every_axis() {
        let source = rbms_parser::parse(b"#BPM 120\n#00111:01010101\n");
        let model = rbms_chart::to_model(&source, Mode::BEAT_7K);

        let lines = radar_lines(&model, &Mode::BEAT_7K);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], format!("radar ver  : {RADAR_VERSION}"));
        assert_eq!(lines[1], "radar raw  : NOTES 2.67  PEAK 4.00  SCRATCH 0.00  SOF-LAN 0.00  CHARGE 0.00  CHORD 0.00");
        assert!(lines[2].starts_with("radar disp : NOTES "), "{}", lines[2]);
        assert!(!lines[2].starts_with("radar disp : NOTES 0.0 "), "a chart with notes has a display value for NOTES: {}", lines[2]);
        for label in RADAR_AXIS_LABELS {
            assert!(lines[2].contains(label), "{label} is printed in the display line");
        }
    }

    #[test]
    fn a_mode_without_a_radar_prints_one_line_saying_so() {
        let source = rbms_parser::parse(b"#BPM 120\n#00111:01010101\n");
        let model = rbms_chart::to_model(&source, Mode::POPN_9K);

        assert_eq!(radar_lines(&model, &Mode::POPN_9K), [format!("radar      : none for {}", Mode::POPN_9K.name)]);
    }

    #[test]
    fn chart_command_reads_a_bmson_document() {
        let dir = std::env::temp_dir().join(format!("rbms-cli-bmson-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create the fixture folder");
        let path = dir.join("minimal.bmson");
        std::fs::write(&path, include_bytes!("../../../crates/rbms-parser/tests/bmson/minimal.bmson")).expect("write the bmson fixture");

        assert_eq!(chart_command(path.to_str().expect("a UTF-8 temporary path")), ExitCode::SUCCESS);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn chart_command_rejects_an_invalid_bmson_document() {
        let dir = std::env::temp_dir().join(format!("rbms-cli-bmson-invalid-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create the fixture folder");
        let path = dir.join("broken.bmson");
        std::fs::write(&path, "not JSON").expect("write the invalid bmson fixture");

        assert_eq!(chart_command(path.to_str().expect("a UTF-8 temporary path")), ExitCode::FAILURE);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
