//! Course submissions to the score server: building the submission from a finished run, folding
//! the per-stage block reasons into one course-level verdict, and gathering what the submission
//! states of how each stage was played ([`CourseFacts`]).
//!
//! A course reaches the IR only when every stage was a real interactive play: one autoplayed or
//! watched stage keeps the whole course out (`MusicResult.java:82`, applied per stage). A stage
//! played with an assist does not: the course is sent like any other and says which assists its
//! stages had ([`RunAssists`]), as a single chart's submission does, and the server decides what
//! that costs it (the player's decision of 2026-10-14). A course whose file marks it as not for
//! release is kept out as well (`CourseResult.java:96`).
//!
//! Nothing here implements a server trait: [`rbms_ir`] is the network branch's, and this module only
//! consumes its public types.

use rbms_course::CourseRun;
use rbms_ir::mapping::{RunAssists, ir_clear, ir_course_gauge};
use rbms_ir::{API_VERSION, ChartId, CourseStagePlay, JudgeBreakdown, PlayerId};
use rbms_judge::gauge_tables::CourseGaugeMode;
use rbms_judge::{JudgeRule, clear_type_from_id};

use crate::judge_setup::submitted_rule;

/// Reason a course whose file is not marked for release is never submitted
/// (`CourseResult.java:96`). The caller adds it to the per-stage reasons it hands
/// [`course_block_reason`].
pub(crate) const UNRELEASED_COURSE_REASON: &str = "unreleased course";

/// The `lntype` a course reports when its constraint set does not state one and no stage was
/// played to say which flavour the course ran under.
const DEFAULT_LNTYPE: i32 = 0;

/// What a course submission states of how the course was played beyond its totals: the COURSE
/// GAUGE rule it was played under, and every stage played, in order, as that stage's own score
/// submission states it ([`CourseStagePlay::of`]). A course starts with no stage, on the rule the
/// settings held when it started ([`CourseFacts::starting`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct CourseFacts {
    pub(crate) gauge_rule: CourseGaugeMode,
    pub(crate) stages: Vec<CourseStagePlay>,
    /// The rule the stages were judged by: LR2's once one of them was.
    pub(crate) judge_rule: JudgeRule,
}

impl CourseFacts {
    /// A course about to be played under `gauge_rule`, with no stage played yet.
    pub(crate) fn starting(gauge_rule: CourseGaugeMode) -> CourseFacts {
        CourseFacts { gauge_rule, ..CourseFacts::default() }
    }

    /// Add the stage just played, as its own score submission states it, judged by `rule`.
    pub(crate) fn push_stage(&mut self, stage: CourseStagePlay, rule: JudgeRule) {
        if rule != JudgeRule::default() {
            self.judge_rule = rule;
        }
        self.stages.push(stage);
    }
}

/// Whether a finished course may set the course best: every stage was one that is sent, and none
/// was judged wider ([`RunAssists::sets_best`]).
pub(crate) fn course_updates_score(stage_reasons: &[Option<String>], assist: RunAssists) -> bool {
    course_block_reason(stage_reasons).is_none() && assist.sets_best()
}

/// Turn a finished course run into the submission the score server takes.
///
/// The judgment breakdown carries what a course accumulates — the six judge counts, the empty
/// poors, the fast/slow tallies and the combo breaks. The early/late split and the mean timing
/// error are per-chart analysis figures that a course does not sum, and stay at their defaults.
///
/// `lntype` is read off the course's own long-note constraint, which every stage is played under; a
/// course that states none reports the flavour its first stage was played in ([`course_lntype`]).
///
/// `assist` is what the stages were played with, stated the way a single chart's submission states
/// it: SCRATCH AUTO, and the assist tags ([`assist_flags`]). A course with none sends neither field.
///
/// `facts` says how the stages were played: the course states the gauge it finished on (its last
/// stage's), the COURSE GAUGE rule, the judge rule where it is not the reference's, and every stage
/// played, in order.
pub(crate) fn build_course_submission(run: &CourseRun, player: &str, assist: RunAssists, facts: &CourseFacts) -> rbms_ir::dto::CourseSubmission {
    let totals = run.totals;
    let counts = totals.counts;
    let played_at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    let mut sub = rbms_ir::dto::CourseSubmission {
        api_version: API_VERSION,
        course_hash: run.course.hash(),
        player: PlayerId { id: player.to_string() },
        clear: ir_clear(clear_type_from_id(run.clear)),
        ex_score: totals.ex,
        judge: JudgeBreakdown {
            pgreat: counts[0],
            great: counts[1],
            good: counts[2],
            bad: counts[3],
            poor: counts[4],
            miss: counts[5],
            fast: totals.fast,
            slow: totals.slow,
            combobreak: totals.combo_breaks,
            empty_poor: totals.empty_poor,
            ..Default::default()
        },
        max_combo: totals.max_combo,
        gauge_value: run.carry_gauge,
        charts: run.course.charts.iter().map(|c| ChartId { md5: c.md5.clone(), sha256: c.sha256.clone() }).collect(),
        played_at,
        lntype: course_lntype(run, facts),
        max_ex_score: totals.max_ex,
        minbp: totals.min_bp(),
        trophy: run.trophy().map(|t| t.name.clone()),
        scratch_auto: assist.scratch_auto,
        assist: assist.tags(),
        rule: submitted_rule(facts.judge_rule),
        gauge: facts.stages.last().map(|stage| stage.gauge),
        course_gauge: Some(ir_course_gauge(facts.gauge_rule)),
        stages: facts.stages.clone(),
        extra: Default::default(),
    };
    sub.clamp_to_server_bounds();
    sub
}

/// Fold the per-stage block reasons into one course-level verdict: a course is submittable only
/// when every stage was.
///
/// The caller builds the list from the same predicate a single chart uses, one entry per stage, and
/// adds [`UNRELEASED_COURSE_REASON`] when the course file is not marked for release.
pub(crate) fn course_block_reason(stage_reasons: &[Option<String>]) -> Option<String> {
    stage_reasons.iter().flatten().next().cloned()
}

/// The long-note flavour the course reports (0 LN, 1 CN, 2 HCN): the one its constraint demands,
/// which every stage is played under, or, when it demands none, the one its first stage was played
/// in, and [`DEFAULT_LNTYPE`] when no stage was.
fn course_lntype(run: &CourseRun, facts: &CourseFacts) -> i32 {
    use rbms_course::CourseConstraint;
    match run.course.constraint_in_group(LN_CONSTRAINT_GROUP) {
        Some(CourseConstraint::Ln) => 0,
        Some(CourseConstraint::Cn) => 1,
        Some(CourseConstraint::Hcn) => 2,
        _ => facts.stages.first().map_or(DEFAULT_LNTYPE, |stage| stage.lntype),
    }
}

/// Exclusive group the long-note constraints sit in.
const LN_CONSTRAINT_GROUP: u8 = 4;

#[cfg(test)]
mod tests;
