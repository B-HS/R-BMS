//! Persistence for the player's local play history and replays.
//!
//! Owns the on-disk shape of `scores.ron` and `replays/*.ron`, the durable-write helper every
//! other store file goes through, and the judging-rule generation stamped on each record. The
//! crate deliberately depends on serde/RON only: lamps and judgments travel as numeric ids so the
//! judging engine stays out of the persistence layer.

#![forbid(unsafe_code)]

mod atomic;
mod error;
mod replay;
mod score;
pub mod scoredb;

#[cfg(test)]
mod tests;

pub use atomic::{StagedWrite, restrict_to_owner, write_atomic, write_atomic_private};
pub use error::StoreError;
pub use replay::{
    REPLAY_CHART_TOTAL, REPLAY_EVENT_CLOCK, REPLAY_JUDGE_WIDTH_TIER_COUNT, REPLAY_LEGACY_ALGORITHM, REPLAY_LEGACY_BOTTOM_SHIFTABLE_GAUGE, REPLAY_LEGACY_CLOCK,
    REPLAY_LEGACY_GAUGE_AUTO_SHIFT, REPLAY_LEGACY_GAUGE_SET, REPLAY_LEGACY_LN_MODE, REPLAY_LEGACY_RULE, REPLAY_NO_LANE_OPTION, REPLAY_UNMODIFIED_RATE_PERCENT,
    Replay, ReplayChartOptions, ReplayEvent, ReplayJudge, ReplayOffsetStep,
};
pub use score::{
    ASSIST_GRADE_CLEAR, ASSIST_GRADE_COUNT, ASSIST_GRADE_EASY, ASSIST_GRADE_EXHARD, ASSIST_GRADE_HARD, ASSIST_GRADE_NONE, LIGHT_ASSIST_CLEAR_ID,
    REFERENCE_RECORD_RULE_VERSION, RecordLamp, SCORE_LN_MODE_FROM_CHART, SCORE_RULE_VERSION, SCRATCH_AUTO_ASSIST,
    SCRATCH_AUTO_LEAVES_THE_TURNTABLE_RULE_VERSION, ScoreBook, ScoreRecord, assist_grade_of, is_lr2_record_key, is_stale_rule_version, ln_mode_of_record_key,
    record_key, sets_best, split_assist_grade,
};
