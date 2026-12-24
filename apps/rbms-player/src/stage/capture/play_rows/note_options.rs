//! The default pack's play scene drawn with the options that change what a run is given or shown:
//! LANE OPTION and NO MINE, the BPM GUIDE and the JUDGE AREA.
//!
//! Two tests hold the pack to them on every machine: the BPM GUIDE and the JUDGE AREA each change
//! the frame of a chart they have something to say about, with nothing said against the document,
//! and a chart of one side dealt out by BATTLE is played on the field with two. One more draws the
//! scenes for a person to look at, only where [`CAPTURE_DIR_ENV`] names a folder.

use rbms_config::LaneOption;
use rbms_judge::JudgeRule;

use rbms_model::translations::Catalog;
use rbms_render::text::language;

use super::*;
use crate::chart_options::ChartOptions;
use crate::text::notices::NoticeText;

/// The tempo the charts of the BPM GUIDE change to and the length of their stops, and how many of
/// their measures begin with the change, the change back and a stop in turn.
const GUIDED_HEADERS: &str = "#BPM01 210\n#BPM02 140\n#STOP01 24\n";
const GUIDED_TURNS: [&str; 3] = ["08:01", "08:02", "09:01"];

/// The moment of the chart the scenes with something shown over their notes are kept at.
const GUIDED_SHOT_MS: i64 = 4_800;

/// What a run is given and shown in one capture.
#[derive(Clone, Copy, Default)]
struct Shown {
    lane_option: LaneOption,
    bpm_guide: bool,
    judge_area: bool,
    rule: JudgeRule,
}

const PLAIN: Shown = Shown { lane_option: LaneOption::Off, bpm_guide: false, judge_area: false, rule: JudgeRule::Beatoraja };
const GUIDE: Shown = Shown { bpm_guide: true, ..PLAIN };
const AREA: Shown = Shown { judge_area: true, ..PLAIN };
const LR2_AREA: Shown = Shown { rule: JudgeRule::Lr2, ..AREA };
const FLIP: Shown = Shown { lane_option: LaneOption::Flip, ..PLAIN };
const BATTLE: Shown = Shown { lane_option: LaneOption::Battle, ..PLAIN };

/// The scenes kept for a person to look at, each by the name it is saved under.
const SHOTS: [(&str, &RowMode, Shown); 8] = [
    ("seven-plain", &SEVEN, PLAIN),
    ("seven-guide", &SEVEN, GUIDE),
    ("seven-area", &SEVEN, AREA),
    ("seven-area-lr2", &SEVEN, LR2_AREA),
    ("seven-both", &SEVEN, Shown { judge_area: true, ..GUIDE }),
    ("seven-battle", &SEVEN, BATTLE),
    ("fourteen-plain", &FOURTEEN, PLAIN),
    ("fourteen-flip", &FOURTEEN, FLIP),
];

/// The chart of `mode` with its tempo changed, changed back and stopped, one measure after another.
fn guided_chart(mode: &RowMode) -> String {
    let mut chart = mode_chart(mode.title, mode.sides);
    chart.push_str(GUIDED_HEADERS);
    for (measure, turn) in (0..MODE_CHART_MEASURES).zip(GUIDED_TURNS.iter().cycle()).skip(1) {
        chart.push_str(&format!("#{measure:03}{turn}\n"));
    }
    chart
}

/// Enter the play scene for the chart of `mode` with `shown` put on it, and play it to
/// [`GUIDED_SHOT_MS`].
fn played(tag: &str, mode: &RowMode, shown: Shown, size: Option<(u32, u32)>) -> Result<RowsRun, String> {
    let name = format!("{tag}.bms");
    let mut model = chart_model(&guided_chart(mode), &name, mode.mode);
    let asked = ChartOptions { lane_option: shown.lane_option, no_mine: false, bpm_guide: shown.bpm_guide };
    let came_out = asked.put_on(&mut model);
    let chart = settings_of(&format!("{tag}-chart")).with_file_name(&name);
    let judge = rbms_play::JudgeSetup { rule: shown.rule, ..rbms_play::JudgeSetup::default() };
    let start = RunStart { judge: Some(judge), ..RunStart::default() };
    let mut entered = enter_play_scene_started(&default_pack(), tag, &chart, model, PlayEnding::StillPlaying, 0, &start)?;
    let play = &mut entered.app.shared.config.play;
    (play.lane_option, play.bpm_guide, play.judge_area) = (shown.lane_option, shown.bpm_guide, shown.judge_area);
    entered.app.shared.run_options = came_out;
    let mut run = RowsRun::settle(entered, &[], &[], size, false)?;
    run.open(|_, _| {})?;
    run.play_to(GUIDED_SHOT_MS)?;
    run.assert_clean(tag);
    Ok(run)
}

/// The pixels of the lanes of the frame a run was left at, and nothing of the readouts around them,
/// which name the options whether or not anything of them is drawn.
fn lane_pixels(run: &RowsRun) -> Vec<u8> {
    let (width, height) = run.authored();
    let across = |at: i32| at as u32 * run.size.0 / width as u32;
    let down = |at: i32| (height - at) as u32 * run.size.1 / height as u32;
    let rgba = run.pixels.rgba();
    let row_of = |y: u32, lane: &Placed| {
        let at = |x: u32| ((y * run.size.0 + x) as usize) * size_of::<u32>();
        rgba[at(across(lane.x))..at(across(lane.x + lane.w))].to_vec()
    };
    run.lanes().iter().flat_map(|lane| (down(lane.y + lane.h)..down(lane.y)).flat_map(move |y| row_of(y, lane))).collect()
}

/// The BPM GUIDE and the JUDGE AREA are each drawn over the field of every key mode of the pack.
#[test]
fn the_default_pack_draws_the_bpm_guide_and_the_judge_area_in_every_key_mode() {
    for mode in ROW_MODES {
        let frame = |tag: &str, shown: Shown| {
            let tag = format!("note-options-{}-{tag}", mode.name);
            lane_pixels(&played(&tag, mode, shown, Some(HELD_ROWS_SIZE)).unwrap_or_else(|reason| panic!("{tag}: {reason}")))
        };
        let plain = frame("plain", PLAIN);
        assert!(frame("guide", GUIDE) != plain, "{}: the BPM guide drew nothing over the lanes", mode.name);
        let area = frame("area", AREA);
        assert!(area != plain, "{}: the judge area drew nothing over the lanes", mode.name);
        assert!(frame("lr2", LR2_AREA) != area, "{}: the judge area is not of the rule the run is judged by", mode.name);
    }
}

/// A chart of seven keys dealt out by BATTLE is played on the field of fourteen.
#[test]
fn a_battle_of_seven_keys_is_played_on_the_field_of_fourteen() {
    let run = played("note-options-battle", &SEVEN, BATTLE, Some(HELD_ROWS_SIZE)).unwrap_or_else(|reason| panic!("{reason}"));
    assert_eq!(run.app.shared.mode, rbms_model::Mode::BEAT_14K);
    assert_eq!(run.lanes().len(), rbms_model::Mode::BEAT_14K.key);
}

/// Captures the scenes of [`SHOTS`] for a person to look at: without [`CAPTURE_DIR_ENV`] this passes
/// without drawing anything.
#[test]
fn the_play_scene_of_the_default_pack_is_captured_with_its_note_options_on() {
    if std::env::var_os(CAPTURE_DIR_ENV).is_none() {
        return;
    }
    for (name, mode, shown) in SHOTS {
        let run = played(&format!("note-options-{name}"), mode, shown, None).unwrap_or_else(|reason| panic!("{name}: {reason}"));
        save(&format!("note-options-{name}"), CAPTURE_EXTENSION, run.size, run.pixels.rgba());
    }
}

/// Captures a run in the middle with the lines of a restart and of a saved picture over it: without
/// [`CAPTURE_DIR_ENV`] this passes without drawing anything.
#[test]
fn the_play_scene_of_the_default_pack_is_captured_offering_a_restart() {
    if std::env::var_os(CAPTURE_DIR_ENV).is_none() {
        return;
    }
    const PICTURE: &str = "Pictures/R-BMS/20261224-153012.png";
    let mut run = played("restart-offered", &SEVEN, PLAIN, None).unwrap_or_else(|reason| panic!("{reason}"));
    let now = Instant::now();
    let toasts = &mut run.app.shared.toasts;
    toasts.push(rbms_render::ToastLevel::Info, NoticeText::ScreenshotSaved.fill(language(), &[&PICTURE]), now);
    toasts.push(rbms_render::ToastLevel::Info, NoticeText::RestartOffered.get(language()).to_owned(), now);
    crate::toast::draw(&run.app.shared.toasts, crate::stage::StageId::Play, &mut Canvas::Headless(&mut run.pixels));
    save("restart-offered", CAPTURE_EXTENSION, run.size, run.pixels.rgba());
}
