//! Which judgements of a run are called FAST or SLOW.
//!
//! The reference calls every judgement but a perfect great by the way it went, cut to whole
//! milliseconds, and says nothing of a perfect great however far off it was
//! (`BooleanPropertyFactory`'s `OPTION_1P_EARLY` and `OPTION_1P_LATE`). A perfect great is twenty
//! milliseconds wide either way under the usual rules, so a player who hits every one of them on one
//! side is told of it by the average on the result screen and by nothing before it. FAST-SLOW KEYS
//! FROM and FAST-SLOW SCR FROM ask for more: from the milliseconds each names, a perfect great given
//! on a key or on a turntable is called too.
//!
//! What a judgement is called is what the play screen says of it. The counts a run keeps -- the FAST
//! and SLOW of its record, of its score and of the result screen -- leave perfect greats out as the
//! reference's do, whatever the two rows say, so a score reads the same whoever played it.

use rbms_config::{FAST_SLOW_FROM_OFF_MS, JudgeOptions};
use rbms_judge::Judge;

/// Microseconds in a millisecond, which is what a judgement's timing is cut to before it is called.
const MICROS_PER_MILLI: i64 = 1_000;

/// From how many whole milliseconds off a perfect great is called, on the keys and on the
/// turntables. Nothing asks for it by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct TimingCalls {
    key_from_ms: Option<i64>,
    scratch_from_ms: Option<i64>,
}

impl TimingCalls {
    /// What the two rows of the play menu ask for.
    pub(crate) fn of(judge: &JudgeOptions) -> TimingCalls {
        let asked = |from_ms: i32| (from_ms > FAST_SLOW_FROM_OFF_MS).then_some(i64::from(from_ms));
        TimingCalls { key_from_ms: asked(judge.fast_slow_key_ms), scratch_from_ms: asked(judge.fast_slow_scratch_ms) }
    }

    /// Whether a judgement given `fast_us` ahead of its note is called FAST or SLOW, on a turntable
    /// when `scratch` says so and on a key otherwise.
    pub(crate) fn calls(self, judge: Judge, fast_us: i64, scratch: bool) -> bool {
        let off_ms = (fast_us / MICROS_PER_MILLI).abs();
        match judge {
            Judge::PerfectGreat => {
                let from_ms = if scratch { self.scratch_from_ms } else { self.key_from_ms };
                from_ms.is_some_and(|from_ms| off_ms >= from_ms)
            }
            _ => off_ms > 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asking(key_ms: i32, scratch_ms: i32) -> TimingCalls {
        TimingCalls::of(&JudgeOptions { fast_slow_key_ms: key_ms, fast_slow_scratch_ms: scratch_ms, ..JudgeOptions::default() })
    }

    /// Off, which is how the rows ship, no perfect great is called and every other judgement is, from
    /// a whole millisecond off: what the player did before it had the rows.
    #[test]
    fn a_player_who_asks_for_nothing_is_told_what_the_reference_tells() {
        let calls = TimingCalls::of(&JudgeOptions::default());
        assert_eq!(calls, TimingCalls::default());
        for scratch in [false, true] {
            for fast_us in [-20_000, -999, 0, 999, 20_000] {
                assert!(!calls.calls(Judge::PerfectGreat, fast_us, scratch), "{fast_us} us, scratch {scratch}");
            }
            for judge in [Judge::Great, Judge::Good, Judge::Bad, Judge::Poor] {
                assert!(calls.calls(judge, 25_000, scratch) && calls.calls(judge, -1_000, scratch), "{judge:?}");
                assert!(!calls.calls(judge, 999, scratch) && !calls.calls(judge, -999, scratch), "{judge:?} within a millisecond is neither");
            }
        }
    }

    /// A perfect great is called from the milliseconds its own kind of lane asks for, both ways, and
    /// the other kind has no say in it.
    #[test]
    fn a_perfect_great_is_called_from_the_milliseconds_its_lane_asks_for() {
        let calls = asking(8, 12);
        for (fast_us, on_a_key, on_a_turntable) in
            [(7_999, false, false), (8_000, true, false), (-8_000, true, false), (11_999, true, false), (12_000, true, true), (-12_500, true, true)]
        {
            assert_eq!(calls.calls(Judge::PerfectGreat, fast_us, false), on_a_key, "{fast_us} us on a key");
            assert_eq!(calls.calls(Judge::PerfectGreat, fast_us, true), on_a_turntable, "{fast_us} us on a turntable");
        }
        assert!(asking(0, 1).calls(Judge::PerfectGreat, 1_000, true) && !asking(0, 1).calls(Judge::PerfectGreat, 20_000, false));
        assert!(asking(8, 12).calls(Judge::Great, 1_000, false), "a great is called whatever the rows say");
    }
}
