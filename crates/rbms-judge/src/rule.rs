//! Whose judgement a run is judged by: the reference implementation's own, or Lunatic Rave 2's.
//!
//! The two differ in the width of every window, in how `#RANK` narrows them and in three habits of a
//! press and a release, all of which LR2oraja gathers under one rule. A mode chooses its row only
//! under the reference's: LR2 judges every key mode alike.

use rbms_model::Mode;
use serde::{Deserialize, Serialize};

use crate::windows::{JUDGE_WIDTH_TIER_COUNT, JudgeProperty, JudgeWindowRule, JudgeWindowSet, JudgeWindows, MissCondition, PERCENT_DENOMINATOR, w4, w5};

/// The rule a run is judged by.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum JudgeRule {
    /// The mode's own row of the reference's `JudgeProperty`.
    #[default]
    Beatoraja,
    /// LR2's windows for every mode (LR2oraja `JudgeProperty.LR2`), with what LR2 does to the notes
    /// a press passes over and to the ends of a long note.
    Lr2,
}

impl JudgeRule {
    /// Both rules, in the order a settings row goes round them.
    pub const ALL: [JudgeRule; 2] = [JudgeRule::Beatoraja, JudgeRule::Lr2];

    /// The timing tables and the per-judge policy `mode` is judged with.
    pub fn property(self, mode: &Mode) -> JudgeProperty {
        match self {
            JudgeRule::Beatoraja => JudgeProperty::for_mode(mode),
            JudgeRule::Lr2 => JudgeProperty::LR2,
        }
    }

    /// How a judgerank narrows those tables.
    pub fn window_rule(self, mode: &Mode) -> JudgeWindowRule {
        match self {
            JudgeRule::Beatoraja => JudgeWindowRule::for_mode(mode),
            JudgeRule::Lr2 => JudgeWindowRule::Lr2,
        }
    }

    /// The tables a chart of `mode` is judged against at `judgerank` and the user's JUDGE WIDTH rates.
    pub fn window_set(
        self,
        mode: &Mode,
        judgerank: i32,
        key_rates: [i32; JUDGE_WIDTH_TIER_COUNT],
        scratch_rates: [i32; JUDGE_WIDTH_TIER_COUNT],
    ) -> JudgeWindowSet {
        self.property(mode).window_set(self.window_rule(mode), judgerank, key_rates, scratch_rates)
    }
}

/// How many tiers of an LR2 table a judgerank narrows: PG, GR and GD. BAD and the 空POOR band stay.
const LR2_SCALED_TIERS: usize = 3;

/// The judgeranks [`LR2_SCALING`] tabulates are this far apart, from 0 to 100.
const LR2_RANK_STEP: i64 = 25;

/// How many judgeranks the table has.
const LR2_RANK_COLUMNS: usize = 5;

/// What a bound of the width of the last column comes to at judgerank 0, 25, 50, 75 and 100, in
/// microseconds: nothing, then LR2's PGREAT, GREAT and GOOD at VERY HARD, HARD, NORMAL and EASY
/// (LR2oraja `JudgeWindowRule.LR2_SCALING`).
const LR2_SCALING: [[i64; LR2_RANK_COLUMNS]; LR2_SCALED_TIERS + 1] =
    [[0, 0, 0, 0, 0], [0, 8_000, 15_000, 18_000, 21_000], [0, 24_000, 30_000, 40_000, 60_000], [0, 40_000, 60_000, 100_000, 120_000]];

/// One bound of `base_us` microseconds at `judgerank` (LR2oraja `JudgeWindowRule.lr2JudgeScaling`):
/// read between the two rows of [`LR2_SCALING`] its width lies between and the two columns its
/// judgerank does, and in proportion for a bound past the last row or a judgerank from 100 up.
fn lr2_bound(base_us: i64, judgerank: i64) -> i64 {
    let (width, sign) = (base_us.abs(), base_us.signum());
    let last = LR2_RANK_COLUMNS - 1;
    if judgerank >= PERCENT_DENOMINATOR {
        return sign * (width * judgerank / PERCENT_DENOMINATOR);
    }
    let column = (judgerank / LR2_RANK_STEP) as usize;
    let into_column = judgerank % LR2_RANK_STEP;
    let above = LR2_SCALING.iter().position(|row| width < row[last]);
    let (span, at): (i64, [i64; 2]) = match above {
        Some(row) => {
            let (low, high) = (LR2_SCALING[row - 1], LR2_SCALING[row]);
            let (over, span) = (width - low[last], high[last] - low[last]);
            (span, [column, column + 1].map(|at| span * low[at] + over * (high[at] - low[at])))
        }
        None => {
            let widest = LR2_SCALING[LR2_SCALED_TIERS];
            (widest[last], [column, column + 1].map(|at| width * widest[at]))
        }
    };
    sign * ((at[0] + into_column * (at[1] - at[0]) / LR2_RANK_STEP) / span)
}

/// The table `org` at `judgerank` under LR2's rule, before any JUDGE WIDTH: PG, GR and GD each read
/// off [`LR2_SCALING`] and held inside the tier after them, BAD and the 空POOR band as they are.
pub(crate) fn lr2_windows(org: &JudgeWindows, judgerank: i32) -> JudgeWindows {
    let judgerank = i64::from(judgerank.max(0));
    let scaled = |pair: (i64, i64), outer: (i64, i64)| {
        let within = |bound: i64, limit: i64| if bound.abs() > limit.abs() { limit } else { bound };
        (within(lr2_bound(pair.0, judgerank), outer.0), within(lr2_bound(pair.1, judgerank), outer.1))
    };
    let gd = scaled(org.gd, org.bd);
    let gr = scaled(org.gr, gd);
    JudgeWindows { pg: scaled(org.pg, gr), gr, gd, bd: org.bd, ms: org.ms }
}

impl JudgeProperty {
    /// LR2oraja's `JudgeProperty.LR2`: ±21, ±60, ±120 and ±200 ms, a 空POOR up to a second early and
    /// never late, and long-note ends as wide as a GOOD in every tier over it.
    pub const LR2: JudgeProperty = JudgeProperty {
        note: LR2_NOTE,
        scratch: LR2_NOTE,
        ln_end: LR2_LN_END,
        ln_scratch_end: LR2_LN_END,
        longnote_margin: 0,
        longscratch_margin: 0,
        combo: [true, true, true, false, false, true],
        judge_vanish: [true, true, true, true, true, false],
        miss_condition: MissCondition::Always,
    };
}

const LR2_NOTE: JudgeWindows = w5((-21_000, 21_000), (-60_000, 60_000), (-120_000, 120_000), (-200_000, 200_000), (0, 1_000_000));
const LR2_LN_END: JudgeWindows = w4((-120_000, 120_000), (-120_000, 120_000), (-120_000, 120_000), (-200_000, 200_000));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::windows::UNMODIFIED_JUDGE_WIDTH_RATES;

    fn note_at(rank: i32) -> JudgeWindows {
        let judgerank = JudgeWindowRule::Lr2.judgerank_for_rank(rank);
        JudgeRule::Lr2.window_set(&Mode::BEAT_7K, judgerank, UNMODIFIED_JUDGE_WIDTH_RATES, UNMODIFIED_JUDGE_WIDTH_RATES).note
    }

    /// The widths LR2 has for each `#RANK`: VERY HARD, HARD, NORMAL, EASY, and VERY EASY, which LR2
    /// does not know and judges as NORMAL.
    #[test]
    fn each_rank_has_lr2s_own_widths() {
        let widths = [(0, 8, 24, 40), (1, 15, 30, 60), (2, 18, 40, 100), (3, 21, 60, 120), (4, 18, 40, 100)];
        for (rank, pg, gr, gd) in widths {
            let ms = |width: i64| (-width * 1_000, width * 1_000);
            let expected = JudgeWindows { pg: ms(pg), gr: ms(gr), gd: ms(gd), bd: ms(200), ms: Some((0, 1_000_000)) };
            assert_eq!(note_at(rank), expected, "#RANK {rank}");
        }
    }

    /// Between two of those ranks the widths are read between theirs, and past EASY they grow in
    /// proportion until they meet BAD.
    #[test]
    fn a_rank_between_two_is_read_between_them_and_one_past_easy_in_proportion() {
        let between = lr2_windows(&LR2_NOTE, 60);
        assert_eq!((between.pg.1, between.gr.1, between.gd.1), (16_200, 34_000, 76_000));
        let wide = lr2_windows(&LR2_NOTE, 200);
        assert_eq!((wide.pg, wide.gr, wide.gd, wide.bd), ((-42_000, 42_000), (-120_000, 120_000), (-200_000, 200_000), (-200_000, 200_000)));
        let none = lr2_windows(&LR2_NOTE, 0);
        assert_eq!((none.pg, none.gr, none.gd, none.bd), ((0, 0), (0, 0), (0, 0), (-200_000, 200_000)));
    }

    /// A width between two rows of the table is read between them, and one past the last in
    /// proportion to it: JUDGE WIDTH aside, a long-note end is as wide as a GOOD at every rank.
    #[test]
    fn a_width_between_two_rows_is_read_between_them() {
        assert_eq!(lr2_bound(40_500, 75), 29_000, "half way from 21 to 60 ms is half way from 18 to 40");
        assert_eq!(lr2_bound(-240_000, 50), -120_000, "twice the GOOD of EASY is twice the GOOD of HARD");
        assert_eq!(lr2_windows(&LR2_LN_END, 75).pg, (-100_000, 100_000));
    }

    /// LR2 judges every mode by one row; the reference's rule leaves each mode its own.
    #[test]
    fn the_reference_rule_keeps_each_modes_row_and_lr2_has_one_for_all() {
        for mode in [Mode::BEAT_5K, Mode::BEAT_7K, Mode::BEAT_10K, Mode::BEAT_14K, Mode::POPN_9K, Mode::KEYBOARD_24K] {
            assert_eq!(JudgeRule::Beatoraja.property(&mode).note, JudgeProperty::for_mode(&mode).note, "{}", mode.name);
            assert_eq!(JudgeRule::Beatoraja.window_rule(&mode), JudgeWindowRule::for_mode(&mode), "{}", mode.name);
            assert_eq!((JudgeRule::Lr2.property(&mode).note, JudgeRule::Lr2.window_rule(&mode)), (LR2_NOTE, JudgeWindowRule::Lr2), "{}", mode.name);
        }
    }
}
