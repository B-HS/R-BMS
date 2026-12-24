//! How early a press is taken for each judgement of a run, as the JUDGE AREA colours the lanes by.

use rbms_judge::JudgeWindows;
use rbms_play::PlaySession;
use rbms_render::skin_render::frame::{JUDGE_AREA_WINDOWS, JudgeArea, NoteDisplay};

use crate::stage::result::run_windows;

/// How early a key and a turntable may be pressed for each judgement of a run, best first, and which
/// of its lanes are turntables (`JudgeWindow.getTime(type, judge, true)`).
#[derive(Debug)]
pub(super) struct PressWindows {
    key_us: [i64; JUDGE_AREA_WINDOWS],
    scratch_us: [i64; JUDGE_AREA_WINDOWS],
    scratch_lanes: Vec<bool>,
}

/// The early bound of each judgement `windows` has, the last of them standing for the empty POOR of a
/// mode that has none, so nothing is coloured past where a press is taken.
fn early_bounds(windows: &JudgeWindows) -> [i64; JUDGE_AREA_WINDOWS] {
    let pairs = windows.pairs();
    std::array::from_fn(|judge| pairs.get(judge).or_else(|| pairs.last()).map_or(0, |(_, early)| *early))
}

impl PressWindows {
    /// The windows `session` judges in.
    pub(super) fn of(session: &PlaySession) -> PressWindows {
        let windows = run_windows(session);
        let mode = session.model().mode;
        PressWindows {
            key_us: early_bounds(&windows.note),
            scratch_us: early_bounds(&windows.scratch),
            scratch_lanes: (0..mode.key).map(|lane| mode.is_scratch(lane)).collect(),
        }
    }

    /// What the settings have the field draw over the chart: the BPM GUIDE and the JUDGE AREA.
    pub(super) fn shown_by(&self, play: &rbms_config::PlayOptions) -> NoteDisplay<'_> {
        let area = JudgeArea { key_us: self.key_us, scratch_us: self.scratch_us, scratch_lanes: &self.scratch_lanes };
        NoteDisplay { bpm_guide: play.bpm_guide, judge_area: play.judge_area.then_some(area), ..NoteDisplay::default() }
    }
}

#[cfg(test)]
mod tests {
    use rbms_play::SessionOptions;

    use super::*;

    /// The seven-key windows of the reference's EASY rank, in microseconds early.
    const EASY_KEY_EARLY_US: [i64; JUDGE_AREA_WINDOWS] = [20_000, 60_000, 150_000, 220_000, 500_000];

    #[test]
    fn the_area_is_shown_only_when_the_row_asks_and_as_wide_as_the_run_judges() {
        let model = crate::app_play::chart_model(b"#PLAYER 1\n#RANK 3\n#BPM 120\n#WAV01 a.wav\n#00111:01\n#00119:01\n", "chart.bms").expect("the chart reads");
        let windows = PressWindows::of(&PlaySession::new(model, SessionOptions::default()));
        let mut play = rbms_config::PlayOptions::default();
        assert!(windows.shown_by(&play).judge_area.is_none() && !windows.shown_by(&play).bpm_guide);
        play.judge_area = true;
        play.bpm_guide = true;
        let shown = windows.shown_by(&play);
        let area = shown.judge_area.expect("the area is on");
        assert_eq!((area.key_us, shown.bpm_guide), (EASY_KEY_EARLY_US, true));
        assert!(area.scratch_us.iter().zip(area.key_us).all(|(scratch, key)| *scratch >= key), "the turntable is judged narrower: {:?}", area.scratch_us);
        assert_eq!(area.scratch_lanes.iter().position(|scratch| *scratch), Some(7));
    }
}
