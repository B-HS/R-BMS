//! Fixtures the contract tests post to the mock server: the chart and player they address, a fully
//! populated score and course submission, and the same course played with an assist. Kept beside
//! the tests so the request bodies the assertions read are built in one place.

use crate::API_VERSION;
use crate::dto::*;

pub(crate) fn chart() -> ChartId {
    ChartId { md5: "9f8e7d6c5b4a39281706f5e4d3c2b1a0".into(), sha256: "0a1b2c3d".repeat(8) }
}

pub(crate) fn player() -> PlayerId {
    PlayerId { id: "gkn".into() }
}

pub(crate) fn submission() -> ScoreSubmission {
    ScoreSubmission {
        api_version: API_VERSION,
        chart: chart().into(),
        player: player(),
        mode: "BEAT_7K".into(),
        clear: ClearLamp::Hard,
        ex_score: 1488,
        max_ex_score: 1624,
        judge: JudgeBreakdown { pgreat: 712, great: 64, epg: 400, lpg: 312, ..Default::default() },
        max_combo: 540,
        total_notes: 812,
        passnotes: 812,
        minbp: 7,
        gauge_value: 86.0,
        options: PlayOptions {
            gauge: GaugeType::Hard,
            random: RandomOption::Random,
            random_p2: None,
            scratch_auto: false,
            lntype: 1,
            input_device: "keyboard".into(),
            assist: vec![],
            option: 0,
            judge_rate: 100,
            offset_ms: 0,
            constant: false,
            hispeed: 3.0,
            lift: 0.0,
            lane_cover: 0.0,
            total_override: 0.0,
            autoplay: false,
            auto_offset: false,
            scratch_left: false,
            green_number: 310.0,
        },
        played_at: 1_700_000_000_000,
        client: "rbms/0.1".into(),
        replay_id: None,
        seed: 42,
        judge_algorithm: "Combo".into(),
        rule: String::new(),
        skin: "NORMAL".into(),
        client_build_sha256: None,
        client_platform: Some("macos-aarch64".into()),
        extra: Default::default(),
    }
}

pub(crate) fn course_submission() -> CourseSubmission {
    CourseSubmission {
        rule: String::new(),
        api_version: API_VERSION,
        course_hash: "course-1".into(),
        player: player(),
        clear: ClearLamp::Normal,
        ex_score: 4800,
        judge: JudgeBreakdown::default(),
        max_combo: 900,
        gauge_value: 51.0,
        charts: vec![chart()],
        played_at: 1_700_000_000_000,
        lntype: 1,
        max_ex_score: 6000,
        minbp: 12,
        trophy: Some("bronzemedal".into()),
        scratch_auto: false,
        assist: vec![],
        gauge: None,
        course_gauge: None,
        stages: Vec::new(),
        extra: Default::default(),
    }
}

/// [`course_submission`] as a course with a stage played on SCRATCH AUTO and none judged wider
/// sends it: lamp demoted to LIGHT ASSIST, and only the scratch assist reported.
pub(crate) fn scratch_auto_course_submission() -> CourseSubmission {
    CourseSubmission { clear: ClearLamp::LightAssistEasy, scratch_auto: true, assist: vec!["AUTO_SCRATCH".into()], ..course_submission() }
}

/// [`course_submission`] as a course with a stage played on SCRATCH AUTO and one judged wider sends
/// it: lamp demoted, and the course-wide assist fields set.
pub(crate) fn assisted_course_submission() -> CourseSubmission {
    CourseSubmission { clear: ClearLamp::AssistEasy, scratch_auto: true, assist: vec!["AUTO_SCRATCH".into(), "CUSTOM_JUDGE".into()], ..course_submission() }
}
