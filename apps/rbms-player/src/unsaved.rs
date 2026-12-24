//! The runs the player plays by hand of which nothing is kept or sent, whatever they came to.

use rbms_model::translations::Catalog;
use rbms_render::text::language;

use crate::practice::PLAYBACK_RATE_BLOCK_REASON;
use crate::text::menus::ir_outcome::AssistNoteText;

/// Why a run on the grade gauge is not sent, in the words the submission line is given it in.
pub(crate) const GRADE_GAUGE_BLOCK_REASON: &str = "grade gauge";

/// Why nothing of a run is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnsavedRun {
    /// It was played at this rate, in percent, and not at the chart's own speed (the player's decision
    /// of 2026-10-29).
    PlaybackRate(i32),
    /// It was played on a course's gauge ([`crate::grade_gauge`]), a clear on which is no lamp of the
    /// chart's.
    GradeGauge,
}

impl UnsavedRun {
    /// What the submission line gives as the reason ([`crate::ir_outcome::skip_reason_in`]).
    pub(crate) fn reason(self) -> &'static str {
        match self {
            UnsavedRun::PlaybackRate(_) => PLAYBACK_RATE_BLOCK_REASON,
            UnsavedRun::GradeGauge => GRADE_GAUGE_BLOCK_REASON,
        }
    }

    /// The rate the run was played at, when that is why.
    pub(crate) fn playback_percent(self) -> Option<i32> {
        match self {
            UnsavedRun::PlaybackRate(percent) => Some(percent),
            UnsavedRun::GradeGauge => None,
        }
    }

    /// What the result screen says of it, in a line no longer than a submission line.
    pub(crate) fn note(self) -> String {
        match self {
            UnsavedRun::PlaybackRate(percent) => AssistNoteText::PlaybackRate.fill(language(), &[&percent]),
            UnsavedRun::GradeGauge => AssistNoteText::GradeGauge.get(language()).to_owned(),
        }
    }
}
