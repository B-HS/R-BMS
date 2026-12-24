use rbms_config::{Preset, PresetValues};

use super::*;
use crate::{App, Config, LaunchOptions};

fn app() -> App {
    let dir = std::env::temp_dir().join(format!("rbms-preset-pick-tests-{}-{:?}", std::process::id(), std::thread::current().id()));
    App::new(String::new(), Config::default(), LaunchOptions::default(), dir.join("settings.ron"))
}

/// A set for `keys` at a speed of its own.
fn set(name: &str, keys: &str, hispeed: f64) -> Preset {
    Preset { name: name.to_owned(), keys: keys.to_owned(), values: PresetValues { hispeed, ..PresetValues::default() }, ..Preset::default() }
}

fn chart(keys: &str) -> PresetChart<'_> {
    PresetChart { keys, bpm: 150.0, level: None }
}

#[test]
fn a_level_is_the_number_it_starts_with() {
    assert_eq!(["12", " 7", "10+", "?", "", "sl3"].map(level_of), [Some(12), Some(7), Some(10), None, None, None]);
}

/// The set follows the chart that comes up, and one picked by hand stands until the next chart does.
#[test]
fn the_set_follows_the_chart_until_the_player_picks_one() {
    let mut app = app();
    let shared = &mut app.shared;
    shared.config.add_preset(set("SP", "7K", 3.0));
    shared.config.add_preset(set("DP", "14K", 4.0));
    let own = shared.config.play.hispeed;
    shared.follow_preset("a", &chart("7K"));
    assert_eq!((shared.config.presets.in_use, shared.config.play.hispeed), (Some(0), 3.0));
    assert!(shared.pick_preset(None));
    shared.follow_preset("a", &chart("7K"));
    assert_eq!((shared.config.presets.in_use, shared.config.play.hispeed), (None, own));
    shared.follow_preset("b", &chart("14K"));
    assert_eq!(shared.config.presets.in_use, Some(1));
    shared.pick_preset(Some(0));
    shared.follow_preset("c", &chart("9K"));
    assert_eq!(shared.config.presets.in_use, Some(0), "a chart no set is for is not played on the one picked by hand");
}

/// What a replay is watched with and what a course narrowed the options to are no set's.
#[test]
fn a_replays_options_and_a_courses_are_left_alone() {
    let mut app = app();
    let shared = &mut app.shared;
    shared.config.add_preset(set("SP", "7K", 3.0));
    shared.own_play_options = Some(crate::app_play::OwnPlayOptions::of(&shared.config.play));
    shared.follow_preset("a", &chart("7K"));
    assert_eq!(shared.config.presets.in_use, None);
    shared.put_back_own_play_options();
    shared.follow_preset("a", &chart("7K"));
    assert_eq!(shared.config.presets.in_use, Some(0));
}

/// A set is said once, by its name, its number or the default one's.
#[test]
fn a_set_is_said_when_it_changes() {
    let mut app = app();
    let shared = &mut app.shared;
    shared.config.add_preset(set("", "7K", 3.0));
    let said = crate::notify::exclusive(|| {
        shared.say_preset();
        shared.pick_preset(Some(0));
        shared.say_preset();
        shared.say_preset();
        shared.pick_preset(None);
        shared.say_preset();
        let mut said = Vec::new();
        crate::notify::drain(&mut said);
        said.into_iter().map(|(_, line)| line).collect::<Vec<_>>()
    });
    assert_eq!(said, ["preset: PRESET 1", "preset: DEFAULT"]);
}
