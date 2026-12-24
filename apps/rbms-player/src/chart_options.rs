//! What a run does to its chart before it is played, beside the arrangement of its lanes: LANE
//! OPTION and NO MINE, and the BPM GUIDE, which changes nothing of the chart but is an assist of the
//! same kind.
//!
//! A run asks for these by its settings, or by the replay it plays back, and the chart decides
//! which of them mean anything ([`ChartOptions::put_on`]): FLIP needs a chart with two sides, BATTLE
//! one with one, NO MINE a chart with mines and the BPM GUIDE one whose tempo changes. What did
//! something is what the run is shown, recorded and demoted by, so an option left on costs nothing
//! on the charts it does nothing to (`BMSPlayer.java:202, 226-237, 239-258`).

use rbms_config::{LaneOption, PlayOptions};
use rbms_ir::mapping::RunAssists;
use rbms_model::{Mode, Model};
use rbms_store::{Replay, ReplayChartOptions};

/// LANE OPTION, NO MINE and the BPM GUIDE, as a run asks for them or as they came out on its chart.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ChartOptions {
    pub(crate) lane_option: LaneOption,
    pub(crate) no_mine: bool,
    pub(crate) bpm_guide: bool,
}

/// What `option` comes to on a chart of `mode`: FLIP on one with two sides, a battle on one that is
/// played on five or seven keys, and nothing anywhere else.
pub(crate) fn lane_option_on(option: LaneOption, mode: Mode) -> LaneOption {
    let applies = match option {
        LaneOption::Off => false,
        LaneOption::Flip => rbms_chart::sides::has_two_sides(mode),
        LaneOption::Battle | LaneOption::BattleAutoScratch => rbms_chart::sides::battle_mode(mode).is_some(),
    };
    if applies { option } else { LaneOption::Off }
}

/// Whether the tempo of `model` ever changes, the tempo it opens at counted
/// (`BMSModel.getMinBPM() < getMaxBPM()`).
fn tempo_changes(model: &Model) -> bool {
    model.timelines.iter().any(|timeline| timeline.bpm != model.init_bpm)
}

impl ChartOptions {
    /// The options a run played by `play` asks for.
    pub(crate) fn of_settings(play: &PlayOptions) -> ChartOptions {
        ChartOptions { lane_option: play.lane_option, no_mine: play.no_mine, bpm_guide: play.bpm_guide }
    }

    /// The options `replay` was recorded under.
    pub(crate) fn of_replay(replay: &Replay) -> ChartOptions {
        let ReplayChartOptions { lane_option, no_mine, bpm_guide } = &replay.chart_options;
        ChartOptions { lane_option: LaneOption::from_token(lane_option), no_mine: *no_mine, bpm_guide: *bpm_guide }
    }

    /// These options as a replay records them.
    pub(crate) fn recorded(self) -> ReplayChartOptions {
        ReplayChartOptions { lane_option: self.lane_option.token().to_string(), no_mine: self.no_mine, bpm_guide: self.bpm_guide }
    }

    /// Do to `model` what these options ask, and answer the ones that did something. A battle leaves
    /// the chart in its double mode.
    pub(crate) fn put_on(self, model: &mut Model) -> ChartOptions {
        let lane_option = lane_option_on(self.lane_option, model.mode);
        match lane_option {
            LaneOption::Off => {}
            LaneOption::Flip => {
                rbms_chart::sides::flip_sides(model);
            }
            LaneOption::Battle | LaneOption::BattleAutoScratch => {
                rbms_chart::sides::deal_to_both_sides(model);
            }
        }
        ChartOptions { lane_option, no_mine: self.no_mine && rbms_chart::sides::remove_mines(model), bpm_guide: self.bpm_guide && tempo_changes(model) }
    }

    /// Whether the turntables of the run play themselves whatever SCRATCH AUTO says.
    pub(crate) fn plays_the_turntables(self) -> bool {
        self.lane_option == LaneOption::BattleAutoScratch
    }

    /// The assists of a run these came out on, with whether its turntable played itself and whether
    /// it was judged wider than its chart asks.
    pub(crate) fn assists(self, scratch_auto: bool, custom_judge: bool) -> RunAssists {
        RunAssists { scratch_auto, custom_judge, battle: self.lane_option.is_assist(), bpm_guide: self.bpm_guide, no_mine: self.no_mine }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEMPO: &[u8] = b"#PLAYER 1\n#BPM 120\n#BPM01 240\n#WAV01 a.wav\n#00111:0101\n#00119:01\n#001D2:0A\n#00208:01\n#00211:01\n";
    const STEADY: &[u8] = b"#PLAYER 1\n#BPM 120\n#WAV01 a.wav\n#00111:0101\n#00119:01\n";
    const DOUBLE: &[u8] = b"#PLAYER 3\n#BPM 120\n#WAV01 a.wav\n#00111:01\n#00129:01\n";
    const ALL: ChartOptions = ChartOptions { lane_option: LaneOption::Battle, no_mine: true, bpm_guide: true };

    fn chart(bytes: &[u8]) -> Model {
        crate::app_play::chart_model(bytes, "chart.bms").expect("the chart reads")
    }

    #[test]
    fn options_that_do_nothing_to_a_chart_come_out_off() {
        let mut steady = chart(STEADY);
        assert_eq!(steady.mode, Mode::BEAT_7K);
        let flip = ChartOptions { lane_option: LaneOption::Flip, ..ALL };
        let came_out = flip.put_on(&mut steady);
        assert_eq!(came_out, ChartOptions::default(), "a single chart with no mine and one tempo took an option");
        assert_eq!(came_out.assists(false, false), RunAssists::NONE);
        let mut double = chart(DOUBLE);
        assert_eq!(ALL.put_on(&mut double).lane_option, LaneOption::Off, "a double chart was dealt out again");
        assert_eq!(flip.put_on(&mut double).lane_option, LaneOption::Flip);
    }

    #[test]
    fn options_that_do_something_are_assists_but_flip() {
        let mut model = chart(TEMPO);
        let came_out = ALL.put_on(&mut model);
        assert_eq!((came_out, model.mode), (ALL, Mode::BEAT_14K));
        let assists = came_out.assists(false, false);
        assert!(assists.battle && assists.no_mine && assists.bpm_guide && !assists.sets_best());
        assert_eq!(ChartOptions { lane_option: LaneOption::Flip, ..ChartOptions::default() }.assists(false, false), RunAssists::NONE);
    }

    #[test]
    fn a_replay_gives_back_the_options_it_was_recorded_under() {
        for lane_option in LaneOption::ALL {
            let options = ChartOptions { lane_option, ..ALL };
            let mut replay = crate::borrowed_layout::tests::watched_replay(rbms_chart::shuffle::NoteOption::Off);
            assert_eq!(ChartOptions::of_replay(&replay), ChartOptions::default(), "a replay that states none was played on the chart as it is");
            replay.chart_options = options.recorded();
            assert_eq!(ChartOptions::of_replay(&replay), options);
        }
    }
}
