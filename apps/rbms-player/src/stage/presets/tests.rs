use rbms_judge::GaugeKind;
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
    state: PresetsState,
}

impl Screen {
    fn new() -> Screen {
        let app = app();
        let state = PresetsState::new(&app.shared);
        Screen { app, state }
    }

    fn press(&mut self, code: KeyCode, text: Option<&str>) -> Transition {
        let mut ctx = FrameCtx { shared: &mut self.app.shared, now: std::time::Instant::now(), dt: 0.0 };
        self.state.handle_key(&mut ctx, KeyInput { code, pressed: true, released: false, text })
    }

    fn keys(&mut self, codes: &[KeyCode]) {
        codes.iter().for_each(|code| drop(self.press(*code, None)));
    }

    fn type_name(&mut self, name: &str) {
        self.keys(&[KeyCode::Enter]);
        for letter in name.chars() {
            self.press(KeyCode::KeyX, Some(&letter.to_string()));
        }
        self.keys(&[KeyCode::Enter]);
    }

    fn sets(&self) -> &[Preset] {
        &self.app.shared.config.presets.sets
    }

    fn draw(&mut self, name: &str) -> HeadlessCanvas {
        let mut pixels = HeadlessCanvas::new(CAPTURED_SIZE.0, CAPTURED_SIZE.1);
        self.state.draw(&mut FrameCtx { shared: &mut self.app.shared, now: std::time::Instant::now(), dt: 0.0 }, &mut Canvas::Headless(&mut pixels));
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

/// A new set starts as the settings in use, is named and given its charts, and is used with ENTER.
#[test]
fn a_set_is_made_named_given_its_charts_and_used() {
    let mut screen = Screen::new();
    screen.app.shared.config.play.hispeed = 2.5;
    screen.keys(&[KeyCode::KeyN, KeyCode::ArrowRight]);
    screen.type_name("느린 곡");
    screen.keys(&[KeyCode::ArrowDown, KeyCode::ArrowRight, KeyCode::ArrowRight]);
    screen.press(KeyCode::ShiftLeft, None);
    screen.keys(&[KeyCode::ArrowDown, KeyCode::ArrowRight]);
    let mut ctx = FrameCtx { shared: &mut screen.app.shared, now: std::time::Instant::now(), dt: 0.0 };
    screen.state.handle_key(&mut ctx, KeyInput { code: KeyCode::ShiftLeft, pressed: false, released: true, text: None });
    screen.keys(&[KeyCode::ArrowDown, KeyCode::Digit0, KeyCode::ArrowLeft, KeyCode::Escape]);
    let set = &screen.sets()[0];
    assert_eq!((set.name.as_str(), set.keys.as_str(), set.bpm_from, set.bpm_to), ("느린 곡", "7K", 10, PRESET_BPM_MAX - 1));
    assert_eq!(set.values.hispeed, 2.5);
    screen.keys(&[KeyCode::Enter]);
    let presets = &screen.app.shared.config.presets;
    assert_eq!((presets.in_use, presets.fallback), (Some(0), Some(0)));
    assert!(matches!(screen.press(KeyCode::Escape, None), Transition::Back));
}

/// One end of a range pushes the other, and a row put back asks for nothing.
#[test]
fn the_ends_of_a_range_push_each_other() {
    let mut set = Preset { bpm_to: 100, level_from: 5, ..Preset::default() };
    Field::BpmFrom.step(&mut set, 120);
    assert_eq!((set.bpm_from, set.bpm_to), (120, 120));
    Field::LevelTo.step(&mut set, -97);
    assert_eq!((set.level_from, set.level_to), (2, 2));
    FIELDS.into_iter().for_each(|field| field.clear(&mut set));
    assert!(!set.has_a_condition());
    assert!(FIELDS[1..].iter().all(|field| field.value(&set) == "ANY"));
}

/// A set is deleted at the second press alone, and any other key in between takes the question back.
#[test]
fn a_set_is_deleted_at_the_second_press() {
    let mut screen = Screen::new();
    screen.keys(&[KeyCode::KeyN, KeyCode::KeyN, KeyCode::Delete, KeyCode::ArrowUp, KeyCode::Delete]);
    assert_eq!(screen.sets().len(), 2);
    screen.keys(&[KeyCode::Delete]);
    assert_eq!(screen.sets().len(), 1);
    screen.keys(&[KeyCode::ArrowDown, KeyCode::Delete, KeyCode::Delete]);
    assert_eq!(screen.sets().len(), 1, "the default set was deleted");
}

/// The code of one player's set is another player's set, and text that is none adds nothing.
#[test]
fn a_set_is_handed_on_by_its_code() {
    let mut screen = Screen::new();
    screen.app.shared.config.play.gauge = GaugeKind::Hard;
    screen.keys(&[KeyCode::KeyN, KeyCode::ArrowRight]);
    screen.type_name("SP");
    screen.keys(&[KeyCode::Escape, KeyCode::Enter]);
    screen.app.shared.config.play.hispeed = 3.75;
    let code = screen.state.code(&screen.app.shared);

    let mut other = Screen::new();
    other.state.add_from(&mut other.app.shared, "no code");
    assert!(other.sets().is_empty() && !other.state.said.is_empty());
    other.state.add_from(&mut other.app.shared, &code);
    let set = &other.sets()[0];
    assert_eq!(
        (set.name.as_str(), set.values.gauge, set.values.hispeed),
        ("SP", GaugeKind::Hard, 3.75),
        "what was changed while the set was in use is not in its code"
    );
}

/// The screen with a few sets, in each language, for a person to look at.
#[test]
fn the_screen_is_drawn_in_every_language() {
    for language in [Language::English, Language::Korean, Language::Japanese] {
        let _installed = InstalledLanguage::new(language);
        let mut screen = Screen::new();
        let [slow, sp, dp] = match language {
            Language::Korean => ["7키 저속", "7키", "DP"],
            _ => ["7K SLOW", "7K", "DP"],
        };
        let config = &mut screen.app.shared.config;
        config.play.keep_green_number = false;
        for (name, keys, bpm_to, level_from, hispeed) in [(slow, "7K", 140, 0, 3.2), (sp, "7K", PRESET_BPM_MAX, 0, 2.5), (dp, "14K", PRESET_BPM_MAX, 10, 2.25)]
        {
            let values = PresetValues { hispeed, cover: 0.32, lift: 0.08, enable_lift: true, gauge: GaugeKind::Hard, ..PresetValues::default() };
            config.add_preset(Preset { name: name.to_owned(), keys: keys.to_owned(), bpm_to, level_from, values, ..Preset::default() });
        }
        config.use_preset(Some(0));
        screen.state = PresetsState::new(&screen.app.shared);
        assert!(screen.draw(&format!("presets-{}", language.code())).painted_pixels() > 0);
        screen.keys(&[KeyCode::ArrowRight, KeyCode::Enter]);
        assert!(screen.state.is_typing());
        assert!(screen.draw(&format!("presets-typing-{}", language.code())).painted_pixels() > 0);
    }
}
