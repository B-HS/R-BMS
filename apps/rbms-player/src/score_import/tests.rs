use std::time::{Duration, Instant};

use super::*;
use crate::{App, Config, LaunchOptions};

/// A score database as LR2 lays one out, with one chart in it.
const LR2_SCORES: &str = "../../crates/rbms-store/tests/fixtures/lr2-score.db";
const MD5: &str = "0123456789abcdef0123456789abcdef";

/// How long a test waits for the worker: far past what it takes.
const PATIENCE: Duration = Duration::from_secs(60);

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rbms-score-import-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the folder is writable");
    dir
}

fn open(dir: &Path) -> App {
    App::new(String::new(), Config::default(), LaunchOptions::default(), dir.join("settings.ron"))
}

/// Waits for the running import and answers what was said.
fn finish(app: &mut App) -> Vec<(Level, String)> {
    crate::notify::exclusive(|| {
        let deadline = Instant::now() + PATIENCE;
        while app.shared.score_import.is_some() {
            assert!(Instant::now() < deadline, "the import never ended");
            app.shared.poll_score_import();
            std::thread::yield_now();
        }
        let mut said = Vec::new();
        crate::notify::drain(&mut said);
        said
    })
}

#[test]
fn lr2s_scores_become_bests_that_outlive_the_session_and_can_be_taken_out() {
    let dir = folder("lr2");
    let theirs = dir.join("player.db");
    std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join(LR2_SCORES), &theirs).expect("the database is written");

    let mut app = open(&dir);
    app.shared.start_score_import(theirs);
    let said = finish(&mut app);
    assert!(said.iter().any(|(level, text)| *level == Level::Info && text.contains("LR2: 1 new, 0 better, 0 unchanged")), "{said:?}");
    let best = |app: &App| (app.shared.scores.best_ex_for_md5(MD5), app.shared.scores.best_clear_for_md5(MD5));
    assert_eq!(best(&app), (Some(1600), Some(6)));
    assert_eq!(app.shared.setting_line(rbms_config::SettingId::ImportScores).1, "1");
    drop(app);

    let mut again = open(&dir);
    assert_eq!(best(&again), (Some(1600), Some(6)), "the next start lost them");
    assert!(again.shared.scores.records().is_empty(), "they were kept as plays");
    again.shared.forget_imported_scores();
    assert_eq!(best(&again), (None, None));
    drop(again);
    assert_eq!(best(&open(&dir)), (None, None));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_of_something_else_is_refused_and_nothing_changes() {
    let dir = folder("other");
    let other = dir.join("other.db");
    std::fs::write(&other, "some other file, long enough to be looked at as a database ".repeat(20)).expect("the file is written");
    let mut app = open(&dir);
    app.shared.start_score_import(other);
    let said = finish(&mut app);
    assert!(said.iter().any(|(level, text)| *level == Level::Warn && text.contains("not a score database")), "{said:?}");
    assert_eq!(app.shared.scores.imported_charts(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}
