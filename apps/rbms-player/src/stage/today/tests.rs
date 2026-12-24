//! The screen that sums up a day: what it reads for a day, how it turns from one day to another, and
//! how it is drawn.
//!
//! With [`CAPTURE_DIR_ENV`] naming a folder, the screen is also saved there for a person to look at.

use rbms_store::scoredb::{JUDGE_GREAT, JUDGE_PGREAT, JUDGE_TIER_COUNT, JudgeCounts, PlayLog};

use super::*;
use crate::App;
use crate::stage::HeadlessCanvas;
use crate::stage::render_tests::app;

const CAPTURE_DIR_ENV: &str = "RBMS_SKIN_CAPTURE_DIR";
const CAPTURED_SIZE: (u32, u32) = (1920, 1080);

/// Noon in UTC of 24 December 2026, which no zone of the world has at the edge of a day.
const NOON: i64 = 1_798_113_600;
const DAY: i64 = 86_400;

const FAILED: u8 = 1;
const EASY: u8 = 4;
const CLEAR: u8 = 5;
const HARD: u8 = 6;
const FULL_COMBO: u8 = 8;

fn play(title: &str, date: i64, clear: u8, [perfect, great]: [u32; 2]) -> PlayLog {
    let mut counts = [0; JUDGE_TIER_COUNT];
    (counts[JUDGE_PGREAT], counts[JUDGE_GREAT]) = (perfect, great);
    PlayLog {
        chart_key: title.to_lowercase(),
        md5: title.to_lowercase(),
        title: title.into(),
        mode: 7,
        ln_mode: "CHART".into(),
        clear,
        judge: JudgeCounts::all_late(counts),
        notes: 1_600,
        playtime_ms: 118_000,
        date,
        rule_version: rbms_store::SCORE_RULE_VERSION,
        ..PlayLog::default()
    }
}

fn app_with(plays: &[PlayLog]) -> App {
    let mut app = app();
    let mut db = ScoreDb::open_in_memory().expect("a database in memory");
    db.migrate().expect("the tables are made");
    for play in plays {
        db.record_play(play, true).expect("the play is kept");
    }
    app.shared.scoredb = Some(db);
    app
}

fn press(app: &mut App, state: &mut TodayState, code: KeyCode) -> Transition {
    let mut ctx = FrameCtx { shared: &mut app.shared, now: std::time::Instant::now(), dt: 0.0 };
    state.handle_key(&mut ctx, KeyInput { code, pressed: true, released: false, text: None })
}

/// A few days of play of an invented library.
fn days() -> Vec<PlayLog> {
    vec![
        play("Paper Moon [ANOTHER]", NOON - 9 * DAY, CLEAR, [760, 277]),
        play("Aurora Line [ANOTHER]", NOON - 3 * DAY, EASY, [1_120, 389]),
        play("Midnight Rail [HYPER]", NOON - 3 * DAY + 300, FAILED, [780, 442]),
        play("Aurora Line [ANOTHER]", NOON - 900, HARD, [1_150, 371]),
        play("Midnight Rail [HYPER]", NOON - 600, CLEAR, [850, 420]),
        play("Glass Tide [INSANE]", NOON - 300, EASY, [770, 448]),
        play("Aurora Line [ANOTHER]", NOON - 200, FAILED, [400, 100]),
        play("Paper Moon [ANOTHER]", NOON, FULL_COMBO, [765, 274]),
    ]
}

#[test]
fn the_screen_opens_on_today_with_what_rose_since_the_day_before() {
    let app = app_with(&days());
    let state = TodayState::at(&app.shared, NOON);
    assert_eq!((state.stretch.plays, state.stretch.clears), (5, 4));
    let lamps: Vec<&str> = state.lamps_up().iter().map(|chart| chart.title.as_str()).collect();
    assert_eq!(lamps, ["Paper Moon [ANOTHER]", "Aurora Line [ANOTHER]", "Glass Tide [INSANE]", "Midnight Rail [HYPER]"]);
    assert_eq!(state.scores_up().iter().map(|chart| chart.score_raised()).next(), Some(Some((Some(1_797), 1_804))));
}

#[test]
fn it_turns_to_the_days_something_was_played_on_and_back_to_today() {
    let mut app = app_with(&days());
    let mut state = TodayState::at(&app.shared, NOON + 2 * DAY);
    assert_eq!(state.stretch.plays, 0, "nothing was played today");
    let mut turned = |code| {
        press(&mut app, &mut state, code);
        (state.day.from.div_euclid(DAY) - state.today.from.div_euclid(DAY), state.stretch.plays)
    };
    assert_eq!(turned(KeyCode::ArrowRight), (0, 0), "there is no day after today");
    assert_eq!([KeyCode::ArrowLeft; 4].map(&mut turned), [(-2, 5), (-5, 2), (-11, 1), (-11, 1)]);
    assert_eq!([KeyCode::ArrowRight; 3].map(&mut turned), [(-5, 2), (-2, 5), (0, 0)]);
    assert!(matches!(press(&mut app, &mut state, KeyCode::Escape), Transition::Back));
}

#[test]
fn the_lists_scroll_to_their_last_row_and_no_further() {
    let many: Vec<PlayLog> = (0..ROWS_SHOWN as i64 + 3).map(|index| play(&format!("CHART {index}"), NOON + index, CLEAR, [100, 0])).collect();
    let mut app = app_with(&many);
    let mut state = TodayState::at(&app.shared, NOON);
    for _ in 0..ROWS_SHOWN {
        press(&mut app, &mut state, KeyCode::ArrowDown);
    }
    assert_eq!(state.scrolled, 3);
    press(&mut app, &mut state, KeyCode::ArrowUp);
    assert_eq!(state.scrolled, 2);
}

#[test]
fn a_player_whose_database_is_not_open_is_shown_an_empty_day() {
    let mut app = app();
    app.shared.scoredb = None;
    assert_eq!(TodayState::at(&app.shared, NOON).stretch, PlayedStretch::default());
}

#[test]
fn figures_are_written_the_way_they_are_read() {
    assert_eq!([0, 999, 1_000, 31_204, 1_234_567].map(grouped), ["0", "999", "1,000", "31,204", "1,234,567"]);
    assert_eq!([0, 59_999, 51 * 60_000, 125 * 60_000].map(play_time), ["0 MIN", "0 MIN", "51 MIN", "2 H 5 MIN"]);
}

/// The frames a person looks at: a day with something to show, and one with nothing.
#[test]
fn the_day_is_drawn_and_captured() {
    let mut app = app_with(&days());
    let mut drawn = Vec::new();
    for (name, now) in [("today", NOON), ("today-empty", NOON + 2 * DAY)] {
        let mut state = TodayState::at(&app.shared, now);
        let (wide, high) = CAPTURED_SIZE;
        let mut pixels = HeadlessCanvas::new(wide, high);
        let mut ctx = FrameCtx { shared: &mut app.shared, now: std::time::Instant::now(), dt: 0.0 };
        state.draw(&mut ctx, &mut Canvas::Headless(&mut pixels));
        if let Some(folder) = std::env::var_os(CAPTURE_DIR_ENV) {
            let file = std::path::PathBuf::from(folder).join(format!("{name}.png"));
            image::save_buffer(file, pixels.rgba(), wide, high, image::ExtendedColorType::Rgba8).expect("the capture is written");
        }
        drawn.push(pixels.rgba().to_vec());
    }
    assert_ne!(drawn[0], drawn[1]);
}
