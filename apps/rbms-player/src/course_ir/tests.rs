use rbms_course::{Course, CourseChart, CourseConstraint, CourseRun, StageResult};
use rbms_ir::mapping::RunAssists;
use rbms_ir::{
    ChartId, ChartRankingQuery, ClearLamp, CourseGaugeType, CourseStagePlay, CourseSubmission, GaugeType, IrError, PlayerId, PlayerProfile, RandomOption,
    ReplayData, ScoreRecord, ScoreServer, ScoreSubmission, ServerInfo, SubmitResponse,
};
use rbms_judge::JudgeRule;
use rbms_judge::gauge_tables::CourseGaugeMode;

use super::{CourseFacts, UNRELEASED_COURSE_REASON, build_course_submission, course_block_reason, course_updates_score};
use crate::record_sync::{SKIPPED_NO_COURSE_ENDPOINT, ScoreOutcome, course_outcome};

/// A stage whose turntable played itself, and one judged wider than its chart asks.
const SCRATCH_AUTO: RunAssists = RunAssists { scratch_auto: true, ..RunAssists::NONE };
const CUSTOM_JUDGE: RunAssists = RunAssists { custom_judge: true, ..RunAssists::NONE };

const TEST_PLAYER: &str = "gkn";
const TEST_NOTES: u32 = 1_000;
const TEST_EX: u32 = 1_400;
const TEST_LAMP_HARD: u8 = 6;

fn chart(md5: &str, sha256: &str) -> CourseChart {
    CourseChart { md5: md5.to_string(), sha256: sha256.to_string(), title: "Stage".to_string() }
}

fn stage(ex: u32, gauge: f32, survived: bool) -> StageResult {
    StageResult {
        ex_score: ex,
        max_ex_score: TEST_NOTES * 2,
        notes: TEST_NOTES,
        counts: [500, 400, 70, 10, 15, 5],
        empty_poor: 4,
        fast: 120,
        slow: 140,
        combo_breaks: 25,
        max_combo: 620,
        combo_at_end: 33,
        gauge_value: gauge,
        clear: if survived { TEST_LAMP_HARD } else { rbms_course::CLEAR_FAILED },
        survived,
    }
}

fn two_stage_run(constraints: Vec<CourseConstraint>) -> CourseRun {
    let course = Course { name: "Grade".to_string(), charts: vec![chart("aa", "11"), chart("bb", "22")], constraints, ..Course::default() };
    let mut run = CourseRun::new(course, 100.0);
    run.advance(&stage(TEST_EX, 70.0, true));
    run.advance(&stage(TEST_EX, 64.0, true));
    run
}

/// A server that answers `submit_course` with whatever the test wants and nothing else.
struct CourseOnlyServer {
    answer: fn() -> Result<SubmitResponse, IrError>,
}

impl ScoreServer for CourseOnlyServer {
    fn health(&self) -> Result<ServerInfo, IrError> {
        Err(IrError::NotConfigured)
    }
    fn submit_score(&self, _sub: &ScoreSubmission) -> Result<SubmitResponse, IrError> {
        Err(IrError::NotConfigured)
    }
    fn chart_ranking(&self, _chart: &ChartId, _limit: u32) -> Result<Vec<ScoreRecord>, IrError> {
        Err(IrError::NotConfigured)
    }
    fn player_best(&self, _chart: &ChartId, _player: &PlayerId) -> Result<Option<ScoreRecord>, IrError> {
        Err(IrError::NotConfigured)
    }
    fn player_profile(&self, _player: &PlayerId) -> Result<PlayerProfile, IrError> {
        Err(IrError::NotConfigured)
    }
    fn rivals(&self, _player: &PlayerId) -> Result<Vec<PlayerProfile>, IrError> {
        Err(IrError::NotConfigured)
    }
    fn submit_course(&self, _sub: &CourseSubmission) -> Result<SubmitResponse, IrError> {
        (self.answer)()
    }
    fn upload_replay(&self, _chart: &ChartId, _replay: &ReplayData) -> Result<String, IrError> {
        Err(IrError::NotConfigured)
    }
    fn course_ranking_page(&self, _course_hash: &str, _query: &ChartRankingQuery) -> Result<Vec<ScoreRecord>, IrError> {
        Err(IrError::Unsupported)
    }
}

#[test]
fn a_submission_carries_the_course_totals_and_every_chart() {
    let run = two_stage_run(vec![]);
    let sub = build_course_submission(&run, TEST_PLAYER, RunAssists::NONE, &CourseFacts::default());

    assert_eq!(sub.api_version, rbms_ir::API_VERSION);
    assert_eq!(sub.course_hash, run.course.hash());
    assert_eq!(sub.player, PlayerId { id: TEST_PLAYER.to_string() });
    assert_eq!(sub.clear, ClearLamp::Hard, "the lamp the course finished on");
    assert_eq!(sub.ex_score, TEST_EX * 2);
    assert_eq!(sub.max_ex_score, TEST_NOTES * 4);
    assert_eq!(sub.max_combo, 620, "the best combo over the whole course");
    assert_eq!(sub.minbp, 60, "bad plus poor plus miss, over both stages");
    assert_eq!(sub.gauge_value, 64.0, "the gauge the course ended on");
    assert_eq!(sub.charts, vec![ChartId { md5: "aa".to_string(), sha256: "11".to_string() }, ChartId { md5: "bb".to_string(), sha256: "22".to_string() },]);
    assert!(sub.played_at > 0, "a real clock reading");
    assert_eq!(sub.trophy, None, "the course declares no trophies");
}

#[test]
fn the_judgment_breakdown_sums_every_stage() {
    let sub = build_course_submission(&two_stage_run(vec![]), TEST_PLAYER, RunAssists::NONE, &CourseFacts::default());
    assert_eq!(sub.judge.pgreat, 1000);
    assert_eq!(sub.judge.great, 800);
    assert_eq!(sub.judge.good, 140);
    assert_eq!(sub.judge.bad, 20);
    assert_eq!(sub.judge.poor, 30);
    assert_eq!(sub.judge.miss, 10);
    assert_eq!(sub.judge.fast, 240);
    assert_eq!(sub.judge.slow, 280);
    assert_eq!(sub.judge.combobreak, 50, "the caller's per-stage count, summed");
    assert_eq!(sub.judge.empty_poor, 8);
    assert_eq!(sub.judge.epg, 0, "the early/late split is per chart and is not summed");
    assert_eq!(sub.judge.avgjudge, 0);
}

#[test]
fn the_long_note_constraint_decides_the_reported_lntype() {
    assert_eq!(
        build_course_submission(&two_stage_run(vec![]), TEST_PLAYER, RunAssists::NONE, &CourseFacts::default()).lntype,
        0,
        "no constraint reports the default"
    );
    assert_eq!(build_course_submission(&two_stage_run(vec![CourseConstraint::Ln]), TEST_PLAYER, RunAssists::NONE, &CourseFacts::default()).lntype, 0);
    assert_eq!(build_course_submission(&two_stage_run(vec![CourseConstraint::Cn]), TEST_PLAYER, RunAssists::NONE, &CourseFacts::default()).lntype, 1);
    assert_eq!(build_course_submission(&two_stage_run(vec![CourseConstraint::Hcn]), TEST_PLAYER, RunAssists::NONE, &CourseFacts::default()).lntype, 2);
}

#[test]
fn a_failed_run_submits_the_failed_lamp_and_the_partial_totals() {
    let course = Course { name: "Grade".to_string(), charts: vec![chart("aa", "11"), chart("bb", "22")], ..Course::default() };
    let mut run = CourseRun::new(course, 100.0);
    run.advance(&stage(TEST_EX, 40.0, true));
    run.advance(&stage(200, 0.0, false));

    let sub = build_course_submission(&run, TEST_PLAYER, RunAssists::NONE, &CourseFacts::default());
    assert_eq!(sub.clear, ClearLamp::Failed);
    assert_eq!(sub.ex_score, TEST_EX + 200);
    assert_eq!(sub.gauge_value, 0.0);
}

#[test]
fn a_non_finite_gauge_is_clamped_before_it_leaves_the_client() {
    let course = Course { name: "Grade".to_string(), charts: vec![chart("aa", "11")], ..Course::default() };
    let mut run = CourseRun::new(course, 100.0);
    let mut only = stage(TEST_EX, 0.0, true);
    only.gauge_value = f32::NAN;
    run.advance(&only);

    let sub = build_course_submission(&run, TEST_PLAYER, RunAssists::NONE, &CourseFacts::default());
    assert!(sub.gauge_value.is_finite(), "a NaN gauge would serialise to null and be rejected");
}

#[test]
fn a_course_is_submittable_only_when_every_stage_was() {
    assert_eq!(course_block_reason(&[None, None, None]), None);
    assert_eq!(course_block_reason(&[]), None, "a course with no stages recorded blocks nothing by itself");
    assert_eq!(course_block_reason(&[None, Some("autoplay".to_string()), None]), Some("autoplay".to_string()));
    assert_eq!(
        course_block_reason(&[Some("replay playback".to_string()), Some("autoplay".to_string())]),
        Some("replay playback".to_string()),
        "the first stage that blocked is the reason reported"
    );
    assert_eq!(
        course_block_reason(&[None, Some(UNRELEASED_COURSE_REASON.to_string())]),
        Some(UNRELEASED_COURSE_REASON.to_string()),
        "the caller folds the release flag in as one more reason"
    );
}

/// What the main server answers a finished course decides whether it is sent again: an IR that
/// predates courses neither refuses nor holds it, and a course is sent again until one holds it.
#[test]
fn a_server_without_a_course_endpoint_is_not_a_refusal() {
    let server = CourseOnlyServer { answer: || Err(IrError::Unsupported) };
    let sub = build_course_submission(&two_stage_run(vec![]), TEST_PLAYER, RunAssists::NONE, &CourseFacts::default());
    let outcome = course_outcome(&server.submit_course(&sub));
    assert_eq!(outcome, ScoreOutcome::Skipped { code: SKIPPED_NO_COURSE_ENDPOINT, reason: "server takes no courses" }, "nothing was stored or refused");
}

#[test]
fn a_real_submission_failure_is_sent_again_later() {
    let server = CourseOnlyServer { answer: || Err(IrError::NotConfigured) };
    let sub = build_course_submission(&two_stage_run(vec![]), TEST_PLAYER, RunAssists::NONE, &CourseFacts::default());
    assert!(matches!(course_outcome(&server.submit_course(&sub)), ScoreOutcome::Retry { .. }));
    let refused = CourseOnlyServer { answer: || Err(IrError::Forbidden("{}".into())) };
    assert!(matches!(course_outcome(&refused.submit_course(&sub)), ScoreOutcome::Rejected(_)), "a refusal is the course's own");
}

#[test]
fn an_accepted_submission_is_held_by_the_server() {
    let server = CourseOnlyServer { answer: || Ok(SubmitResponse { accepted: true, rank: Some(3), score_id: Some("cs_1".into()), ..Default::default() }) };
    let sub = build_course_submission(&two_stage_run(vec![]), TEST_PLAYER, RunAssists::NONE, &CourseFacts::default());
    let outcome = course_outcome(&server.submit_course(&sub));
    assert!(matches!(outcome, ScoreOutcome::Accepted { ref score_id, already: false, .. } if score_id.as_deref() == Some("cs_1")), "got {outcome:?}");
}

#[test]
fn a_course_without_an_assist_states_none() {
    let sub = build_course_submission(&two_stage_run(vec![]), TEST_PLAYER, RunAssists::NONE, &CourseFacts::default());
    assert!(!sub.scratch_auto && sub.assist.is_empty());
}

#[test]
fn an_assisted_course_states_its_assists_as_a_chart_does() {
    let scratch = RunAssists::NONE.with_stage(RunAssists::NONE).with_stage(SCRATCH_AUTO);
    let sub = build_course_submission(&two_stage_run(vec![]), TEST_PLAYER, scratch, &CourseFacts::default());
    assert!(sub.scratch_auto, "one SCRATCH AUTO stage makes it a SCRATCH AUTO course");
    assert_eq!(sub.assist, vec![rbms_ir::mapping::AUTO_SCRATCH_FLAG.to_string()]);

    let widened = scratch.with_stage(CUSTOM_JUDGE);
    let sub = build_course_submission(&two_stage_run(vec![]), TEST_PLAYER, widened, &CourseFacts::default());
    assert_eq!(sub.assist, widened.tags(), "both tags, once each, in the chart's order");
}

#[test]
fn a_course_sets_a_best_by_the_single_charts_rule() {
    let sent = [None, None];
    assert!(course_updates_score(&sent, RunAssists::NONE));
    assert!(course_updates_score(&sent, RunAssists::NONE.with_stage(SCRATCH_AUTO)), "a SCRATCH AUTO stage sets bests like any other");
    assert!(!course_updates_score(&sent, RunAssists::NONE.with_stage(CUSTOM_JUDGE)), "a stage judged wider sets none");
    assert!(!course_updates_score(&[None, Some("autoplay".to_string())], RunAssists::NONE), "a stage that is not sent sets none");
}

/// A stage as its score submission states it, played on `gauge` with no arrangement, in the
/// long-note flavour `lntype`.
fn played_on(gauge: GaugeType, lntype: i32) -> CourseStagePlay {
    CourseStagePlay { gauge, random: RandomOption::Off, lntype }
}

/// What a course played under `rule` states of `stages`.
fn facts_of(rule: CourseGaugeMode, stages: &[CourseStagePlay]) -> CourseFacts {
    let mut facts = CourseFacts::starting(rule);
    for stage in stages {
        facts.push_stage(*stage, JudgeRule::default());
    }
    facts
}

#[test]
fn a_course_submission_states_its_finished_gauge_and_gauge_rule() {
    let facts = facts_of(CourseGaugeMode::Iidx, &[played_on(GaugeType::Class, 0), played_on(GaugeType::ExClass, 0)]);
    let sub = build_course_submission(&two_stage_run(vec![]), TEST_PLAYER, RunAssists::NONE, &facts);
    assert_eq!(sub.gauge, Some(GaugeType::ExClass), "the last stage's gauge");
    assert_eq!(sub.course_gauge, Some(CourseGaugeType::Iidx));
}

#[test]
fn a_course_submission_lists_every_stage_played_in_order() {
    let course = Course { name: "Grade".to_string(), charts: vec![chart("aa", "11"), chart("bb", "22"), chart("cc", "33")], ..Course::default() };
    let mut run = CourseRun::new(course, 100.0);
    run.advance(&stage(TEST_EX, 40.0, true));
    run.advance(&stage(200, 0.0, false));
    let played = [played_on(GaugeType::ExClass, 0), played_on(GaugeType::Class, 1)];
    let sub = build_course_submission(&run, TEST_PLAYER, RunAssists::NONE, &facts_of(CourseGaugeMode::Lr2, &played));
    assert_eq!(sub.stages, played.to_vec(), "the two stages played, the third never reached");
    assert_eq!(sub.gauge, Some(GaugeType::Class));
}

#[test]
fn a_course_without_an_ln_constraint_reports_the_lntype_its_first_stage_played() {
    let facts = facts_of(CourseGaugeMode::Lr2, &[played_on(GaugeType::Class, 1), played_on(GaugeType::Class, 2)]);
    assert_eq!(build_course_submission(&two_stage_run(vec![]), TEST_PLAYER, RunAssists::NONE, &facts).lntype, 1);
    let constrained = build_course_submission(&two_stage_run(vec![CourseConstraint::Hcn]), TEST_PLAYER, RunAssists::NONE, &facts);
    assert_eq!(constrained.lntype, 2, "a constraint is what every stage was played under");
}

#[test]
fn a_course_without_a_stage_states_no_gauge_and_no_stage() {
    let sub = build_course_submission(&two_stage_run(vec![]), TEST_PLAYER, RunAssists::NONE, &CourseFacts::default());
    assert_eq!(sub.gauge, None);
    assert!(sub.stages.is_empty());
    assert_eq!(sub.course_gauge, Some(CourseGaugeType::Lr2), "the rule is the default one");
}
