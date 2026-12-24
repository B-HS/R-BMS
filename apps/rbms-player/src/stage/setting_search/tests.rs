use rbms_config::SettingId;
use rbms_model::Language;

use super::*;
use crate::App;
use crate::stage::HeadlessCanvas;
use crate::stage::render_tests::app;
use crate::text::settings::InstalledLanguage;

/// Names the folder the frames are saved in. Nothing is saved without it.
const CAPTURE_DIR_ENV: &str = "RBMS_SKIN_CAPTURE_DIR";

const CAPTURED_SIZE: (u32, u32) = (1920, 1080);

struct Screen {
    app: App,
    stage: Stage,
}

impl Screen {
    fn new(from: FoundAt) -> Screen {
        let app = app();
        let stage = SettingSearchState::stage(&app.shared, from);
        Screen { app, stage }
    }

    fn state(&mut self) -> &mut SettingSearchState {
        let Stage::SettingSearch(state) = &mut self.stage else {
            panic!("the search left its screen");
        };
        state
    }

    fn press(&mut self, code: KeyCode, text: Option<&str>) -> Transition {
        let mut ctx = FrameCtx { shared: &mut self.app.shared, now: std::time::Instant::now(), dt: 0.0 };
        self.stage.handle_key(&mut ctx, KeyInput { code, pressed: true, released: false, text })
    }

    /// Go on to the screen a key leads to, as the application does.
    fn follow(&mut self, code: KeyCode) {
        let Transition::To(next) = self.press(code, None) else {
            panic!("{code:?} leads nowhere");
        };
        self.stage = next;
        self.stage.on_enter(&mut FrameCtx { shared: &mut self.app.shared, now: std::time::Instant::now(), dt: 0.0 });
    }

    fn typed(&mut self, words: &str) -> Vec<Findable> {
        for letter in words.chars() {
            self.press(KeyCode::KeyX, Some(&letter.to_string()));
        }
        let state = self.state();
        state.found.iter().map(|at| state.entries[*at].row.clone()).collect()
    }

    fn draw(&mut self, name: &str) -> HeadlessCanvas {
        let mut pixels = HeadlessCanvas::new(CAPTURED_SIZE.0, CAPTURED_SIZE.1);
        self.stage.draw(&mut FrameCtx { shared: &mut self.app.shared, now: std::time::Instant::now(), dt: 0.0 }, &mut Canvas::Headless(&mut pixels));
        if let Some(folder) = std::env::var_os(CAPTURE_DIR_ENV) {
            let folder = std::path::Path::new(&folder);
            std::fs::create_dir_all(folder).expect("the capture folder can be created");
            let (width, height) = pixels.size();
            image::save_buffer(folder.join(format!("{name}.png")), pixels.rgba(), width, height, image::ExtendedColorType::Rgba8)
                .expect("the capture is written");
        }
        pixels
    }
}

fn labels(found: &[Findable]) -> Vec<&str> {
    found.iter().map(|row| row.label.as_str()).collect()
}

#[test]
fn nothing_typed_finds_nothing_and_a_name_finds_its_row_first() {
    let mut screen = Screen::new(FoundAt::Settings(SettingTab::SHOWN[0], 0));
    assert!(screen.typed("").is_empty());
    let found = screen.typed("green num");
    assert_eq!(found[0].english, descriptor(SettingId::GreenNumber).label);
    assert!(matches!(found[0].at, FoundAt::Play { .. }), "{found:?}");
}

#[test]
fn case_spaces_and_marks_do_not_matter() {
    let of = |words: &str| labels(&Screen::new(FoundAt::Skin(0)).typed(words)).join("|");
    assert_eq!(of("hi-speed"), of("HISPEED"));
    assert_eq!(of("lane cover"), of("lanecover"));
    assert!(!of("lane cover").is_empty());
}

#[test]
fn a_name_that_begins_with_the_word_comes_before_one_that_holds_it_and_what_is_said_comes_last() {
    let mut screen = Screen::new(FoundAt::Skin(0));
    let found = screen.typed("offset");
    let state = screen.state();
    let words = [folded("offset")];
    let answers: Vec<Option<Answer>> = state.found.iter().map(|at| state.entries[*at].answer(&words)).collect();
    assert!(answers.is_sorted() && answers.iter().all(Option::is_some), "{answers:?}");
    assert!(found.len() > 1);
}

/// The names are drawn in the language, and the English one a guide may use still finds the row.
#[test]
fn a_row_is_found_by_its_name_in_the_language_and_in_english() {
    let _korean = InstalledLanguage::new(Language::Korean);
    let target = |words: &str| Screen::new(FoundAt::Skin(0)).typed(words).iter().any(|row| row.english == descriptor(SettingId::GreenNumber).label);
    let shown = crate::text::settings::row_label(SettingId::GreenNumber);
    assert!(target(shown) && target("green number"), "{shown}");
}

/// Every row that can be found is the row the cursor is on once Enter has opened its screen.
#[test]
fn enter_opens_the_screen_of_every_row_with_the_cursor_on_it() {
    let rows: Vec<Findable> = Screen::new(FoundAt::Skin(0)).state().entries.iter().map(|entry| entry.row.clone()).collect();
    assert!(rows.len() > SettingId::ALL.len() / 2);
    for row in rows {
        let mut screen = Screen::new(FoundAt::Skin(0));
        let state = screen.state();
        state.found = vec![state.entries.iter().position(|entry| entry.row.at == row.at).expect("the row is one of them")];
        screen.follow(KeyCode::Enter);
        screen.follow(FIND_KEY);
        assert_eq!(screen.state().from, row.at, "{}", row.label);
    }
}

#[test]
fn escape_goes_back_to_the_row_the_search_was_asked_for_on() {
    for from in [FoundAt::Settings(SettingTab::SHOWN[1], 2), FoundAt::Play { mode: 2, row: 4 }, FoundAt::Skin(1)] {
        let mut screen = Screen::new(from);
        screen.follow(KeyCode::Escape);
        screen.follow(FIND_KEY);
        assert_eq!(screen.state().from, from);
    }
}

#[test]
fn the_cursor_stays_on_the_found_rows_and_a_new_letter_puts_it_on_the_first() {
    let mut screen = Screen::new(FoundAt::Skin(0));
    let count = screen.typed("s").len();
    assert!(count > ROWS_SHOWN);
    screen.press(KeyCode::ArrowUp, None);
    assert_eq!(screen.state().sel, 0);
    for _ in 0..count + 1 {
        screen.press(KeyCode::ArrowDown, None);
    }
    assert_eq!(screen.state().sel, count - 1);
    screen.draw("setting-search-long");
    screen.typed("k");
    assert_eq!(screen.state().sel, 0);
    assert!(matches!(Screen::new(FoundAt::Skin(0)).press(KeyCode::Enter, None), Transition::Stay));
}

#[test]
fn a_press_on_a_found_row_opens_its_screen() {
    let mut screen = Screen::new(FoundAt::Skin(0));
    screen.typed("lane cover");
    screen.draw("setting-search");
    let mut ctx = FrameCtx { shared: &mut screen.app.shared, now: std::time::Instant::now(), dt: 0.0 };
    let pressed = screen.stage.handler().handle_mouse(&mut ctx, (LEFT + ROW_PAD, ROW_TOP + ROW_PAD), MouseButton::Left, true);
    assert!(matches!(pressed, Transition::To(Stage::PlayMenu(_))));
}

#[test]
fn the_box_shows_what_to_type_and_that_nothing_is_found() {
    let mut screen = Screen::new(FoundAt::Skin(0));
    let empty = screen.draw("setting-search-empty").rgba().to_vec();
    assert!(screen.typed("zzzz").is_empty());
    assert_ne!(empty, screen.draw("setting-search-none").rgba());
}
