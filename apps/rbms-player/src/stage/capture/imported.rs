//! What the scores brought over from LR2 look like: the browser of the default pack over a library
//! nobody has played here, before and after, and the rows of the settings screen that bring them over.
//!
//! The browser has to change with them, which is held wherever the tests run. The frames are saved for
//! a person to look at with [`CAPTURE_DIR_ENV`] set.

use rbms_config::SettingTab;
use rbms_store::scoredb::{ImportSource, ImportedBest, UNSET_MINIMUM};

use super::*;
use crate::select_tree::SelectFolder;
use crate::stage::{SettingsState, StageHandler};

/// The bests LR2 would have kept of the charts written for the browser, which are the ones their
/// records name.
fn brought_over(app: &App) -> Vec<ImportedBest> {
    let named = BROWSE_CHARTS.iter().filter_map(|chart| Some((chart, chart.record?)));
    named
        .filter_map(|(chart, (clear, ex))| {
            let entry = app.shared.library.songs().iter().find(|entry| entry.title == chart.title && entry.subtitle == chart.subtitle)?;
            let kept = record(&entry.md5, clear, ex, BROWSER_RECORD_BREAKS, BROWSER_RECORD_PLAYED_AT);
            Some(ImportedBest {
                source: ImportSource::Lr2,
                chart_key: entry.md5.to_ascii_lowercase(),
                mode: rbms_store::scoredb::mode_id(entry.mode.name),
                ln_mode: "LN".to_owned(),
                clear,
                judge: rbms_store::scoredb::JudgeCounts::all_late([ex / EX_PER_PGREAT, ex % EX_PER_PGREAT, 0, 0, 0, 0]),
                notes: kept.max_ex / EX_PER_PGREAT,
                combo: kept.max_combo,
                minbp: if clear > 0 { i64::from(BROWSER_RECORD_BREAKS) } else { UNSET_MINIMUM },
                playcount: 1,
                clearcount: 1,
                date: 0,
            })
        })
        .collect()
}

/// The browser on the chart that names pictures, as `prefix`: its last frame.
fn browser(app: &mut App, pixels: &mut HeadlessCanvas, size: (u32, u32), prefix: &str) -> Vec<u8> {
    app.shared.open_for_tests([SelectFolder::AllSongs]);
    app.shared.rebuild_select_items();
    app.shared.sel = browser_row_of(app, BROWSER_FOCUS_TITLE).and_then(|row| row.checked_sub(1)).expect("the chart is on the list and not first");
    capture_browser_view(app, pixels, size, prefix, SelectState::new()).expect("the browser draws");
    pixels.rgba().to_vec()
}

#[test]
fn scores_brought_over_show_in_the_browser_and_the_settings() {
    let mut app = browse_app(&default_pack(), "imported").expect("the library is scanned");
    let bests = brought_over(&app);
    app.shared.scores = rbms_store::ScoreBook::default();
    let mut scores = ScoreDb::open_in_memory().expect("the score database opens");
    scores.migrate().expect("the score database is laid out");
    app.shared.scoredb = Some(scores);
    let size = authored_size(&app, SKIN_TYPE_MUSIC_SELECT).expect("the pack draws the browser");
    let mut screen = HeadlessCanvas::new(size.0, size.1);
    let before = browser(&mut app, &mut screen, size, "imported-before");

    let charts = bests.len();
    app.shared.scoredb.as_mut().expect("it is open").import_bests(&bests).expect("the bests are kept");
    app.shared.scores.set_imported(bests);
    let after = browser(&mut app, &mut screen, size, "imported-after");
    assert_ne!(before, after, "the browser shows nothing of them");

    let mut settings = SettingsState::on_tab(SettingTab::Select);
    let mut pixels = HeadlessCanvas::new(UI_SIZE.0, UI_SIZE.1);
    let mut ctx = FrameCtx { shared: &mut app.shared, now: Instant::now(), dt: FRAME_DT };
    settings.on_enter(&mut ctx);
    settings.draw(&mut ctx, &mut Canvas::Headless(&mut pixels));
    let rows = rbms_config::tab_rows(SettingTab::Select, &ctx.shared.config);
    for _ in rows.iter().take_while(|row| **row != rbms_config::SettingId::ImportScores) {
        settings.handle_key(&mut ctx, key_down(KeyCode::ArrowDown));
    }
    settings.draw(&mut ctx, &mut Canvas::Headless(&mut pixels));
    save("imported-settings", CAPTURE_EXTENSION, UI_SIZE, pixels.rgba());
    assert_eq!(app.shared.setting_line(rbms_config::SettingId::ImportScores).1, charts.to_string());
}
