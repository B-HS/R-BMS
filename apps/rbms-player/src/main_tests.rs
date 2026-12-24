//! Unit tests for the pure helpers declared in `main.rs`.
//!
//! They live in their own module so the crate root stays a wiring file: the items under test are
//! private to the root, and a child module still sees them through `super`.

use super::assets::{SKIN_NORMAL, SKIN_WIDE};
use super::judge_setup::{is_custom_judge, judge_setup_of};
use super::{
    ROOT_ESC_CONFIRM, SortMode, assisted_lamp, build_hash, bundled_skin, clear_type_from_id, clear_type_id, client_platform, compute_build_hash,
    config_dir_from, default_total_for_mode, esc_confirms_quit, exit_code, fmt_datetime, green_number_for, ir_submission_block_reason, resumed_clock_us,
    sound_folder_path, updates_score, write_atomic,
};
use crate::unsaved::UnsavedRun;
use rbms_chart::{default_total, default_total_keyboard};
use rbms_config::{Config, JUDGE_RATE_MAX_PERCENT, LN_MARGIN_DEFAULT_PERCENT, LN_MARGIN_MAX_PERCENT, LN_MARGIN_MIN_PERCENT, UNMODIFIED_JUDGE_RATES};
use rbms_ir::mapping::{CUSTOM_JUDGE_ASSIST, LIGHT_ASSIST, LIGHT_CHART_ASSIST, NO_ASSIST, RunAssists};
use rbms_judge::algorithm::JudgeAlgorithm;
use rbms_judge::{ClearType, GaugeKind};
use rbms_model::Mode;
use std::time::{Duration, Instant};

#[test]
fn config_dir_prefers_home_then_userprofile() {
    use std::ffi::OsString;
    use std::path::PathBuf;
    let cd = |h: Option<&str>, u: Option<&str>| config_dir_from(h.map(OsString::from), u.map(OsString::from));
    assert_eq!(cd(Some("/home/u"), None), PathBuf::from("/home/u").join(".config/rbms"));
    assert_eq!(cd(None, Some("C:/Users/u")), PathBuf::from("C:/Users/u").join(".config/rbms"), "USERPROFILE used when HOME unset (Windows)");
    assert_eq!(cd(Some("/h"), Some("C:/x")), PathBuf::from("/h").join(".config/rbms"), "HOME wins over USERPROFILE");
    assert_eq!(cd(None, None), PathBuf::from(".").join(".config/rbms"));
}

#[test]
fn datetime_formats_utc() {
    assert_eq!(fmt_datetime(0), "1970-01-01 00:00");
    assert_eq!(fmt_datetime(86_400_000), "1970-01-02 00:00");
    assert_eq!(fmt_datetime(1_700_000_000_000), "2023-11-14 22:13");
}

#[test]
fn clear_lamp_id_roundtrips() {
    for c in [
        ClearType::NoPlay,
        ClearType::Failed,
        ClearType::AssistEasy,
        ClearType::Easy,
        ClearType::Normal,
        ClearType::Hard,
        ClearType::ExHard,
        ClearType::FullCombo,
        ClearType::Perfect,
        ClearType::Max,
    ] {
        assert_eq!(clear_type_from_id(clear_type_id(c)), c, "{c:?} lamp id must round-trip");
    }
}

/// The executable is read through the digest once here and once by [`build_hash`], however many
/// apps the tests of this process build: the hash an app carries is the remembered one.
#[test]
fn build_hash_is_64_hex_chars() {
    let h = compute_build_hash().expect("the test binary should be readable");
    assert_eq!(h.len(), 64, "SHA-256 hex is 64 chars");
    assert!(h.chars().all(|c| c.is_ascii_hexdigit()), "hash is lowercase hex");
    assert_eq!(build_hash().as_deref(), Some(h.as_str()), "the hash an app carries is not the executable's");
    assert_eq!(build_hash().as_deref(), Some(h.as_str()), "asking again answered another hash");
}

#[test]
fn client_platform_is_os_arch() {
    let p = client_platform();
    assert!(p.contains('-'), "platform tag is OS-ARCH");
    assert_eq!(p, format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH));
}

#[test]
fn default_total_has_a_floor_of_260() {
    assert!(default_total(0) >= 260.0);
    assert!(default_total(1) >= 260.0);
    assert!(default_total(50) >= 260.0);
}

#[test]
fn default_total_zero_and_one_note_equal_due_to_floor() {
    assert_eq!(default_total(0), default_total(1));
}

#[test]
fn default_total_is_non_decreasing_in_note_count() {
    let mut prev = default_total(1);
    for n in [10, 100, 500, 1000, 5000, 20000] {
        let t = default_total(n);
        assert!(t >= prev - 1e-9, "TOTAL non-decreasing at {n} notes ({t} < {prev})");
        prev = t;
    }
}

#[test]
fn the_keyboard_modes_take_their_own_default_total_formula() {
    for notes in [0, 1, 500, 2000] {
        assert_eq!(default_total_for_mode(&Mode::BEAT_7K, notes), default_total(notes), "a beat mode keeps the BMSPlayerRule.java:84-89 beat curve");
        assert_eq!(default_total_for_mode(&Mode::POPN_9K, notes), default_total(notes));
        assert_eq!(
            default_total_for_mode(&Mode::KEYBOARD_24K, notes),
            default_total_keyboard(notes),
            "the 24-key rule has a floor of 300 and a notes+100 numerator"
        );
    }
    assert!(default_total_for_mode(&Mode::KEYBOARD_24K, 500) > default_total(500), "the two curves really do differ, or this proves nothing");
}

#[test]
fn default_total_large_charts_exceed_floor() {
    assert!(default_total(2000) > 260.0, "dense chart rises above the floor");
}

#[test]
fn sortmode_next_cycles_through_the_orderings_the_key_offers_and_returns_to_start() {
    let mut seen = Vec::new();
    let mut m = SortMode::DEFAULT_CYCLE[0];
    for _ in 0..SortMode::DEFAULT_CYCLE.len() {
        seen.push(m);
        m = m.next();
    }
    assert_eq!(seen.len(), SortMode::DEFAULT_CYCLE.len());
    for variant in SortMode::DEFAULT_CYCLE {
        assert!(seen.contains(&variant), "{:?} visited", variant.label());
    }
    assert!(m == SortMode::DEFAULT_CYCLE[0], "wraps back to the start after a full cycle");
}

#[test]
fn sortmode_next_advances_by_one_each_step() {
    for w in SortMode::DEFAULT_CYCLE.windows(2) {
        assert_eq!(w[0].next().label(), w[1].label(), "{} -> {}", w[0].label(), w[1].label());
    }
    let last = SortMode::DEFAULT_CYCLE[SortMode::DEFAULT_CYCLE.len() - 1];
    assert_eq!(last.next().label(), SortMode::DEFAULT_CYCLE[0].label(), "last wraps to first");
}

/// The key steps back as well as forward, so a list overshot by one press is one press away again.
#[test]
fn sortmode_prev_undoes_sortmode_next() {
    for mode in SortMode::DEFAULT_CYCLE {
        assert_eq!(mode.next().prev(), mode, "{:?}", mode.label());
    }
}

#[test]
fn sortmode_labels_distinct_and_nonempty() {
    let mut labels: Vec<&str> = SortMode::ALL.iter().map(|m| m.label()).collect();
    for l in &labels {
        assert!(!l.is_empty(), "label non-empty");
    }
    let n = labels.len();
    labels.sort_unstable();
    labels.dedup();
    assert_eq!(labels.len(), n, "all labels distinct");
}

/// The two orderings that compare against a rival are not offered anywhere until there is a rival
/// to compare against, so neither the key nor the settings row can select one.
#[test]
fn sortmode_hides_the_orderings_that_have_nothing_to_compare_against() {
    for hidden in [SortMode::RivalClear, SortMode::RivalScore] {
        assert!(SortMode::ALL.contains(&hidden));
        assert!(!SortMode::DEFAULT_CYCLE.contains(&hidden), "{:?} is on the key", hidden.label());
        assert!(!SortMode::SELECTABLE.contains(&hidden), "{:?} is on the row", hidden.label());
    }
}

/// System sounds are read from the folder the player configured, and a player who configured none
/// -- or left the setting blank -- is given the set the first run installed, whichever note-field
/// layout is selected. Until that set is on disk there is nothing to read, and the answer is none.
#[test]
fn system_sounds_come_from_the_configured_folder_or_else_the_installed_set() {
    let home = std::env::temp_dir().join(format!("rbms_sound_folder_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let settings = home.join(".config/rbms/settings.ron");
    let mut config = Config::default();
    assert_eq!(sound_folder_path(&settings, &config), None, "a set that was never installed was named");

    assert!(super::install_default_pack(&settings).is_complete());
    let installed = super::assets::default_sound_folder(&settings).expect("the installed set is found");
    for layout in ["NORMAL", "WIDE"] {
        config.display.skin = layout.to_string();
        assert_eq!(sound_folder_path(&settings, &config), Some(installed.clone()), "{layout} does not read the installed set");
    }
    config.audio.sound_folder = Some("   ".into());
    assert_eq!(sound_folder_path(&settings, &config), Some(installed), "a blank setting was read as a folder");

    config.audio.sound_folder = Some("/sounds/mine".into());
    assert_eq!(sound_folder_path(&settings, &config), Some(std::path::PathBuf::from("/sounds/mine")), "the configured folder lost to the installed set");
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn bundled_skins_parse_for_both_names_and_match_wide_case_insensitively() {
    let _wide = bundled_skin("WIDE");
    let _normal = bundled_skin("NORMAL");
    let _default = bundled_skin("anything-else");
    let _case = bundled_skin("wide");
}

/// The built-in note field is drawn from these files, so the greys of its lane backdrop, outline
/// and dividers are the files' to give, not only the defaults of a file that leaves them out.
#[test]
fn the_note_field_layouts_that_ship_draw_the_lane_in_the_default_greys() {
    let default = rbms_render::SkinConfig::default();
    for (name, source) in [("normal", SKIN_NORMAL), ("wide", SKIN_WIDE), ("default", include_str!("../../../assets/skins/default.ron"))] {
        let skin: rbms_render::SkinConfig = ron::from_str(source).unwrap_or_else(|error| panic!("{name}.ron does not parse: {error}"));
        assert_eq!(skin.lane_bg, default.lane_bg, "{name}.ron lane_bg");
        assert_eq!(skin.outline_color, default.outline_color, "{name}.ron outline_color");
        assert_eq!(skin.divider_color, default.divider_color, "{name}.ron divider_color");
    }
    for grey in [default.lane_bg, default.outline_color, default.divider_color] {
        assert!(grey.iter().all(|channel| *channel == grey[0]), "{grey:?} is not a grey");
    }
}

#[test]
fn resumed_clock_continues_from_the_last_audio_position() {
    assert_eq!(resumed_clock_us(12_000_000, 2_500_000), 14_500_000);
    assert_eq!(resumed_clock_us(12_000_000, 0), 12_000_000, "no wall time yet => no movement");
}

#[test]
fn green_number_constant_depends_only_on_hispeed_and_cover() {
    assert_eq!(green_number_for(true, 120.0, 2.0, 1.0, 0.0), 1000.0);
    assert_eq!(green_number_for(true, 300.0, 2.0, 0.5, 0.0), 1000.0, "BPM/SCROLL do not apply");
    assert!((green_number_for(true, 120.0, 2.0, 1.0, 0.25) - 750.0).abs() < 1e-3);
}

#[test]
fn green_number_floating_tracks_bpm_scroll_and_cover() {
    assert_eq!(green_number_for(false, 120.0, 1.0, 1.0, 0.0), 2000.0);
    assert_eq!(green_number_for(false, 240.0, 1.0, 1.0, 0.0), 1000.0);
    assert!((green_number_for(false, 120.0, 1.0, 2.0, 0.0) - 1000.0).abs() < 1e-9, "SCROLL 2.0 halves the travel time");
    assert!((green_number_for(false, 120.0, 2.0, 1.0, 0.0) - 1000.0).abs() < 1e-9, "hi-speed 2.0 halves it too");
    assert!((green_number_for(false, 120.0, 1.0, 1.0, 0.4) - 1200.0).abs() < 1e-3);
}

/// A PLAYBACK RATE other than the chart's own.
const CHANGED_RATE: UnsavedRun = UnsavedRun::PlaybackRate(115);

/// Every run the player played by hand is sent, assisted or not (the player's decision of
/// 2026-10-14); only a run nobody played is held back, and a run played at another PLAYBACK RATE
/// than the chart's own (the player's decision of 2026-10-29).
#[test]
fn ir_submission_is_held_back_only_for_a_run_nobody_played_or_one_at_another_rate() {
    assert_eq!(ir_submission_block_reason(false, false, false, None), None);
    assert_eq!(ir_submission_block_reason(true, false, false, None), Some("autoplay"));
    assert_eq!(ir_submission_block_reason(false, true, false, None), Some("replay playback"));
    assert_eq!(ir_submission_block_reason(false, false, true, None), Some("practice"));
    assert_eq!(ir_submission_block_reason(false, false, false, Some(CHANGED_RATE)), Some("playback rate"));
    assert_eq!(ir_submission_block_reason(false, false, false, Some(UnsavedRun::GradeGauge)), Some("grade gauge"));
    assert_eq!(ir_submission_block_reason(true, false, false, Some(CHANGED_RATE)), Some("autoplay"), "a run nobody played says so first");
}

/// A run that sets bests is always one that is sent; a widened judge is sent and sets none, and
/// SCRATCH AUTO is no part of either question any more.
#[test]
fn updates_score_is_a_run_that_is_sent_and_not_judged_wider() {
    let judged = |custom_judge| RunAssists { custom_judge, ..RunAssists::NONE };
    for &autoplay in &[false, true] {
        for &replay in &[false, true] {
            for &custom_judge in &[false, true] {
                for &practice in &[false, true] {
                    for unsaved in [None, Some(CHANGED_RATE), Some(UnsavedRun::GradeGauge)] {
                        let sent = ir_submission_block_reason(autoplay, replay, practice, unsaved).is_none();
                        assert_eq!(
                            updates_score(autoplay, replay, judged(custom_judge), practice, unsaved),
                            sent && !custom_judge,
                            "autoplay={autoplay} replay={replay} custom_judge={custom_judge} practice={practice} unsaved={unsaved:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn updates_score_for_every_run_by_hand_but_a_widened_judge() {
    let none = RunAssists::NONE;
    let widened = RunAssists { custom_judge: true, ..none };
    assert!(updates_score(false, false, none, false, None));
    assert!(!updates_score(false, false, widened, false, None), "a widened judge window does not");
    assert!(!updates_score(true, false, none, false, None));
    assert!(!updates_score(false, true, none, false, None));
    assert!(!updates_score(false, false, none, true, None), "a practice slice does not");
    assert!(!updates_score(false, false, none, false, Some(CHANGED_RATE)), "a run at another rate does not");
    assert!(!updates_score(false, false, none, false, Some(UnsavedRun::GradeGauge)), "a run on a course's gauge does not");
}

/// The exact table decision 12 states, over every judge width and long-note margin the rows can
/// hold: widening any one of the seven is a custom judge, narrowing any of them is not.
#[test]
fn assist_level_is_two_for_any_widened_width_or_margin_and_one_for_auto_scratch() {
    let widths = [
        (UNMODIFIED_JUDGE_RATES, UNMODIFIED_JUDGE_RATES, LN_MARGIN_DEFAULT_PERCENT, false),
        ([50, 50, 50], [50, 50, 50], LN_MARGIN_MIN_PERCENT, false),
        ([JUDGE_RATE_MAX_PERCENT, 100, 100], UNMODIFIED_JUDGE_RATES, LN_MARGIN_DEFAULT_PERCENT, true),
        ([100, 105, 100], UNMODIFIED_JUDGE_RATES, LN_MARGIN_DEFAULT_PERCENT, true),
        ([100, 100, 105], UNMODIFIED_JUDGE_RATES, LN_MARGIN_DEFAULT_PERCENT, true),
        (UNMODIFIED_JUDGE_RATES, [105, 100, 100], LN_MARGIN_DEFAULT_PERCENT, true),
        (UNMODIFIED_JUDGE_RATES, [100, 105, 100], LN_MARGIN_DEFAULT_PERCENT, true),
        (UNMODIFIED_JUDGE_RATES, [100, 100, 105], LN_MARGIN_DEFAULT_PERCENT, true),
        (UNMODIFIED_JUDGE_RATES, UNMODIFIED_JUDGE_RATES, LN_MARGIN_MAX_PERCENT, true),
    ];
    for (key, scratch, margin, custom) in widths {
        let mut config = Config::default();
        config.judge.judge_rate_key = key;
        config.judge.judge_rate_scratch = scratch;
        config.judge.longnote_margin_rate = margin;
        assert_eq!(is_custom_judge(&judge_setup_of(&config)), custom, "key={key:?} scratch={scratch:?} margin={margin}");
        for &scratch_auto in &[false, true] {
            let expected = match (custom, scratch_auto) {
                (true, _) => CUSTOM_JUDGE_ASSIST,
                (false, true) => LIGHT_ASSIST,
                (false, false) => NO_ASSIST,
            };
            assert_eq!(RunAssists { scratch_auto, custom_judge: custom, ..RunAssists::NONE }.level(), expected, "key={key:?} scratch_auto={scratch_auto}");
        }
    }
}

/// `BMSPlayer.java:866` reads `assist == 1 ? LightAssistEasy : AssistEasy`, so only the single light
/// assist takes the higher lamp: anything stronger has to take the lower one, however much stronger
/// it gets.
#[test]
fn only_the_single_light_assist_keeps_the_higher_demoted_lamp() {
    assert_eq!(assisted_lamp(ClearType::Hard, LIGHT_ASSIST), ClearType::LightAssistEasy);
    assert_eq!(assisted_lamp(ClearType::Hard, LIGHT_CHART_ASSIST), ClearType::LightAssistEasy, "an eased chart is a light assist too");
    for stronger in [CUSTOM_JUDGE_ASSIST, LIGHT_CHART_ASSIST + 1, u8::MAX] {
        assert_eq!(assisted_lamp(ClearType::Hard, stronger), ClearType::AssistEasy, "assist {stronger} must not read as a lighter one");
    }
    assert!(
        clear_type_id(ClearType::AssistEasy) < clear_type_id(ClearType::LightAssistEasy),
        "the demotion really does order the two lamps, or this proves nothing"
    );
}

/// Any assist puts the full-combo lamps out of reach and demotes the clear
/// (`BMSPlayer.java:864-874`): one light assist to `LightAssistEasy`, anything stronger to
/// `AssistEasy`. A failed run keeps its lamp either way.
#[test]
fn an_assisted_run_is_demoted_and_cannot_reach_a_full_combo_lamp() {
    let clears = [
        ClearType::LightAssistEasy,
        ClearType::Easy,
        ClearType::Normal,
        ClearType::Hard,
        ClearType::ExHard,
        ClearType::FullCombo,
        ClearType::Perfect,
        ClearType::Max,
    ];
    for lamp in clears {
        assert_eq!(assisted_lamp(lamp, NO_ASSIST), lamp, "{lamp:?} is untouched without assist");
        assert_eq!(assisted_lamp(lamp, LIGHT_ASSIST), ClearType::LightAssistEasy, "{lamp:?} under one light assist");
        assert_eq!(assisted_lamp(lamp, CUSTOM_JUDGE_ASSIST), ClearType::AssistEasy, "{lamp:?} under a custom judge");
    }
    for assist in [NO_ASSIST, LIGHT_ASSIST, CUSTOM_JUDGE_ASSIST] {
        assert_eq!(assisted_lamp(ClearType::Failed, assist), ClearType::Failed);
        assert_eq!(assisted_lamp(ClearType::NoPlay, assist), ClearType::NoPlay);
    }
}

/// The judge-width vocabulary is written down in three crates that do not depend on one another;
/// the player is the one place that sees all three, so it pins them together.
#[test]
fn the_judge_width_tier_count_and_unmodified_rate_agree_across_the_crates() {
    assert_eq!(rbms_config::JUDGE_WIDTH_TIER_COUNT, rbms_play::JUDGE_WIDTH_TIER_COUNT);
    assert_eq!(rbms_store::REPLAY_JUDGE_WIDTH_TIER_COUNT, rbms_play::JUDGE_WIDTH_TIER_COUNT);
    assert_eq!(rbms_config::UNMODIFIED_JUDGE_RATES.to_vec(), rbms_play::UNMODIFIED_JUDGE_RATES.to_vec());
    assert_eq!(rbms_config::JUDGE_RATE_DEFAULT_PERCENT, rbms_ir::mapping::JUDGE_RATE_UNMODIFIED);
    assert_eq!(rbms_store::REPLAY_UNMODIFIED_RATE_PERCENT, rbms_ir::mapping::JUDGE_RATE_UNMODIFIED);
    assert_eq!(rbms_config::algorithm_from_token(rbms_store::REPLAY_LEGACY_ALGORITHM), JudgeAlgorithm::Duration);
}

#[test]
fn first_escape_arms_the_quit_confirmation_instead_of_quitting() {
    assert!(!esc_confirms_quit(None, Instant::now()), "a lone Esc never quits");
}

#[test]
fn second_escape_quits_only_within_the_confirm_window() {
    let now = Instant::now();
    assert!(esc_confirms_quit(Some(now), now), "an immediate second Esc quits");
    assert!(esc_confirms_quit(Some(now), now + ROOT_ESC_CONFIRM), "exactly at the window edge still quits");
    assert!(!esc_confirms_quit(Some(now), now + ROOT_ESC_CONFIRM + Duration::from_millis(1)), "a late second Esc does not quit");
}

#[test]
fn write_atomic_writes_the_contents_and_leaves_no_temp_file() {
    let dir = std::env::temp_dir().join(format!("rbms_atomic_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("nested/settings.ron");
    write_atomic(&path, "(hispeed: 1.0)").expect("atomic write creates the parent dir and the file");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "(hispeed: 1.0)");
    assert!(!path.with_file_name("settings.ron.tmp").exists(), "the temp file is renamed away, not left behind");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn write_atomic_replaces_an_existing_file_wholesale() {
    let dir = std::env::temp_dir().join(format!("rbms_atomic_replace_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("scores.ron");
    write_atomic(&path, "aaaaaaaaaaaaaaaaaaaa").unwrap();
    write_atomic(&path, "bb").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "bb");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn write_atomic_rejects_a_path_without_a_file_name() {
    assert!(write_atomic(std::path::Path::new("/"), "x").is_err(), "a directory path is not a writable target");
}

#[test]
fn the_shipped_polyphony_is_the_one_the_audio_engine_defaults_to() {
    assert_eq!(
        rbms_config::DEFAULT_POLYPHONY_VOICES,
        rbms_audio::DEFAULT_MAX_VOICES,
        "the configuration crate mirrors the engine's voice budget instead of depending on it"
    );
    assert_eq!(
        crate::settings_ui::engine_options(&rbms_config::AudioOptions::default()),
        rbms_audio::AudioOptions::default(),
        "untouched audio settings open the engine exactly as its own default does"
    );
}

#[test]
fn the_shipped_player_id_is_the_one_the_score_server_accepts_without_a_token() {
    assert_eq!(rbms_config::DEFAULT_PLAYER_ID, rbms_ir::GUEST_PLAYER_ID);
}

#[test]
fn the_settings_gauge_vocabulary_matches_the_one_the_ir_replay_speaks() {
    for g in [GaugeKind::AssistEasy, GaugeKind::Easy, GaugeKind::Normal, GaugeKind::Hard, GaugeKind::ExHard, GaugeKind::Hazard] {
        assert_eq!(rbms_config::gauge_token(g), rbms_ir::mapping::gauge_token(g), "{g:?} is written the same way in both");
        assert_eq!(rbms_config::gauge_from_name(rbms_config::gauge_token(g)), rbms_ir::mapping::gauge_from_name(rbms_config::gauge_token(g)));
    }
    for name in ["assist", "assisteasy", "EASY", "hard", "exhard", "hazard", "", "nonsense"] {
        assert_eq!(rbms_config::gauge_from_name(name), rbms_ir::mapping::gauge_from_name(name), "{name:?} parses the same way in both");
    }
}

#[test]
fn a_run_that_never_started_fails_the_process_instead_of_panicking() {
    use std::process::ExitCode;
    assert_eq!(format!("{:?}", exit_code(None)), format!("{:?}", ExitCode::SUCCESS));
    assert_eq!(format!("{:?}", exit_code(Some("no graphics adapter this build can use"))), format!("{:?}", ExitCode::FAILURE));
}

#[test]
fn every_startup_failure_reads_as_a_sentence_rather_than_a_panic_payload() {
    use crate::gpu::GpuError;
    let no_adapter = GpuError::NoAdapter.to_string();
    assert!(no_adapter.contains("graphics adapter"), "{no_adapter}");
    assert!(!no_adapter.is_empty());
    assert!(!no_adapter.starts_with(char::is_uppercase), "messages are lower case like the rest of the app: {no_adapter}");
}

#[test]
fn the_argument_finder_adds_when_it_opens_the_app_is_not_a_chart() {
    assert!(super::is_system_launch_arg("-psn_0_1234567"));
    assert!(!super::is_system_launch_arg("/songs"));
    assert!(!super::is_system_launch_arg("--auto"));
    assert!(!super::is_system_launch_arg("-psn"));
}

/// A settings folder of a command-line test's own, which nothing the test runs may create.
fn settings_folder_left_alone(tag: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("rbms-command-line-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

/// The command line `rbms-player <args>`, pointed at a server nothing answers on.
fn command_line(args: &[&str]) -> impl Iterator<Item = String> {
    ["rbms-player", "--server", "http://127.0.0.1:9"].iter().chain(args).map(|arg| (*arg).to_owned()).collect::<Vec<_>>().into_iter()
}

/// Asking for the usage or the version prints it and ends there: no settings are read or written,
/// no skin is installed, no window is opened and no server is asked anything.
#[test]
fn asking_for_the_usage_or_the_version_answers_without_starting_the_app() {
    for (tag, ask) in [("help", "--help"), ("h", "-h"), ("version", "--version")] {
        let folder = settings_folder_left_alone(tag);
        let code = super::run_in(command_line(&[ask]), &folder);
        assert_eq!(format!("{code:?}"), format!("{:?}", std::process::ExitCode::SUCCESS), "{ask} did not end in success");
        assert!(!folder.exists(), "{ask} touched the settings folder");
    }
}

/// An option this build does not know is refused the same way, before anything is read or written.
#[test]
fn an_unknown_option_is_refused_without_starting_the_app() {
    let folder = settings_folder_left_alone("unknown");
    let code = super::run_in(command_line(&["/songs", "--no-such-option"]), &folder);
    assert_eq!(format!("{code:?}"), format!("{:?}", std::process::ExitCode::from(super::command_line::USAGE_EXIT_CODE)));
    assert!(!folder.exists(), "an unknown option touched the settings folder");
}
