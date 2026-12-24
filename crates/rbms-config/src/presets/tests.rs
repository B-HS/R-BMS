use super::*;

const TEMPO: f64 = 150.0;

fn chart(keys: &str) -> PresetChart<'_> {
    PresetChart { keys, bpm: TEMPO, level: Some(10) }
}

fn named(name: &str, keys: &str, hispeed: f64) -> Preset {
    Preset { name: name.to_owned(), keys: keys.to_owned(), values: PresetValues { hispeed, ..PresetValues::default() }, ..Preset::default() }
}

/// A player with a set for seven keys and one for fourteen, whose own speed is 2.
fn with_sets() -> Config {
    let mut config = Config::default();
    config.play.hispeed = 2.0;
    assert_eq!(config.add_preset(named("SP", "7K", 3.0)), Some(0));
    assert_eq!(config.add_preset(named("DP", "14K", 4.0)), Some(1));
    config
}

/// A chart takes up its set, what is moved then is that set's, and the default set has what it had when
/// a chart no set is for comes up.
#[test]
fn a_chart_takes_up_its_set_and_what_is_moved_stays_in_it() {
    let mut config = with_sets();
    assert!(config.use_preset_for(&chart("7K")));
    assert_eq!(config.play.hispeed, 3.0);
    config.play.hispeed = 3.5;
    config.play.gauge = GaugeKind::Hard;
    assert!(!config.use_preset_for(&chart("7K")), "the set in use was taken up again");
    assert_eq!(config.play.hispeed, 3.5);

    assert!(config.use_preset_for(&chart("14K")));
    assert_eq!((config.play.hispeed, config.play.gauge), (4.0, GaugeKind::Normal));
    assert!(config.use_preset_for(&chart("9K")));
    assert_eq!((config.presets.in_use, config.play.hispeed), (None, 2.0));
    config.use_preset_for(&chart("7K"));
    assert_eq!((config.play.hispeed, config.play.gauge), (3.5, GaugeKind::Hard));
    assert_eq!(config.preset_values(None).hispeed, 2.0);
    assert_eq!(config.preset_values(Some(0)).hispeed, 3.5);
}

/// Every condition has to be met, a range that reaches its end has none, and a set that asks for nothing
/// is no chart's.
#[test]
fn a_set_is_for_the_charts_that_meet_all_it_asks_for() {
    let slow = Preset { bpm_to: 140, ..named("SLOW", "7K", 1.0) };
    let hard = Preset { level_from: 12, ..Preset::default() };
    let at = |keys, bpm, level| PresetChart { keys, bpm, level };
    assert!(slow.is_for(&at("7K", 140.0, None)));
    assert!(!slow.is_for(&at("7K", 140.5, None)) && !slow.is_for(&at("5K", 120.0, None)));
    assert!(hard.is_for(&at("5K", 1200.0, Some(12))) && hard.is_for(&at("5K", 150.0, Some(120))));
    assert!(!hard.is_for(&at("5K", 150.0, Some(11))) && !hard.is_for(&at("5K", 150.0, None)));
    assert!(!Preset::default().is_for(&chart("7K")));
}

/// The first set in the list wins, and a chart none is for goes to the fallback.
#[test]
fn the_first_set_wins_and_the_fallback_takes_the_rest() {
    let mut config = with_sets();
    config.add_preset(named("ALL SP", "7K", 5.0));
    assert_eq!(config.presets.set_for(&chart("7K")), Some(0));
    assert_eq!(config.move_preset(2, false), 1);
    assert_eq!(config.move_preset(1, false), 0);
    assert_eq!(config.presets.set_for(&chart("7K")), Some(0));
    assert_eq!(config.presets.sets[0].name, "ALL SP");
    config.presets.fallback = Some(2);
    assert_eq!(config.presets.set_for(&chart("9K")), Some(2));
    assert_eq!((config.move_preset(0, false), config.move_preset(2, true)), (0, 2), "the ends move nowhere");
}

/// Moving and deleting sets keeps the ones in use and in reserve, and a player whose set is deleted goes
/// on with the fallback's settings.
#[test]
fn a_set_moved_or_deleted_leaves_the_others_where_they_are() {
    let mut config = with_sets();
    config.presets.fallback = Some(1);
    config.use_preset(Some(0));
    assert_eq!(config.move_preset(0, true), 1);
    assert_eq!((config.presets.in_use, config.presets.fallback), (Some(1), Some(0)));
    config.remove_preset(1);
    assert_eq!((config.presets.in_use, config.presets.fallback, config.play.hispeed), (Some(0), Some(0), 4.0));
    config.remove_preset(0);
    assert_eq!((config.presets.in_use, config.presets.fallback, config.play.hispeed), (None, None, 2.0));
    config.remove_preset(0);
}

/// The list has an end, and a file by hand is held to what the program can make.
#[test]
fn a_list_and_a_file_are_held_to_their_ranges() {
    let mut config = Config::default();
    (0..PRESET_COUNT_MAX).for_each(|_| assert!(config.add_preset(Preset::default()).is_some()));
    assert_eq!(config.add_preset(Preset::default()), None);
    let long = "x".repeat(PRESET_NAME_CHARS + 5);
    let mut odd = PresetOptions { sets: vec![Preset { bpm_from: 500, bpm_to: 200, level_to: 9999, ..named(&long, "11K", 900.0) }], ..Default::default() };
    odd.in_use = Some(7);
    odd.sanitise();
    let set = &odd.sets[0];
    assert_eq!((odd.in_use, set.name.len(), set.keys.as_str()), (None, PRESET_NAME_CHARS, ""));
    assert_eq!((set.bpm_from, set.bpm_to, set.level_to, set.values.hispeed), (200, 200, PRESET_LEVEL_MAX, HISPEED_MAX));
}

/// Options from somewhere that knows nothing of sets become the default set's, and no set loses its own.
#[test]
fn the_sets_outlive_options_that_know_nothing_of_them() {
    let mut config = with_sets();
    config.use_preset(Some(0));
    config.play.hispeed = 3.5;
    let kept = config.presets_without_the_options();
    assert_eq!((kept.in_use, kept.sets[0].values.hispeed), (None, 3.5));
}

/// A set comes back from its code as it was, whatever its name is written in, and the format does not
/// move: a code handed out by an earlier build is read for as long as there are codes.
#[test]
fn a_code_spells_its_set() {
    let mut set = Preset { bpm_from: 1, bpm_to: 140, level_from: 3, level_to: 12, ..named("느린 곡", "7K", 3.25) };
    set.values = PresetValues {
        hispeed: 3.25,
        constant_speed: true,
        fix_hispeed: FixHiSpeed::MainBpm,
        keep_green_number: true,
        duration_ms: 500,
        cover: 0.325,
        enable_cover: false,
        lift: 0.08,
        enable_lift: true,
        hidden: 0.001,
        enable_hidden: true,
        gauge: GaugeKind::ExHard,
        random: NoteOption::SRandom,
        lane_option: LaneOption::Flip,
    };
    let code = set.code(set.values);
    assert_eq!(preset_from_code(&code), Ok(set.clone()));
    assert_eq!(preset_from_code(&format!("  {} \n", code.to_lowercase())), Ok(set));
    assert_eq!(preset_from_code(SHIPPED_CODE).map(|set| (set.name, set.keys)), Ok(("SP".to_owned(), "7K".to_owned())));
    assert_eq!(named("SP", "7K", 3.0).code(named("SP", "7K", 3.0).values), SHIPPED_CODE);
}

/// The code of a set named SP for seven keys at a speed of 3, as the first build that had codes wrote it.
const SHIPPED_CODE: &str = "RBMS1-080EE1R0CEP05X030000010308000MTGTMD0";

/// Text that is no code, a code cut short and a code with a letter changed are told apart from a set.
#[test]
fn a_damaged_code_is_no_set() {
    let code = named("SP", "7K", 3.0).code(PresetValues::default());
    assert_eq!(preset_from_code("hello"), Err(PresetCodeError::NotACode));
    assert_eq!(preset_from_code("RBMS2-0000"), Err(PresetCodeError::NotACode));
    assert_eq!(preset_from_code("느린 곡 설정"), Err(PresetCodeError::NotACode));
    assert_eq!(preset_from_code("RBMS1-"), Err(PresetCodeError::Damaged));
    assert_eq!(preset_from_code(&code[..code.len() - 3]), Err(PresetCodeError::Damaged));
    assert_eq!(preset_from_code(&code.replacen("0", "Z", 1)), Err(PresetCodeError::Damaged));
}
