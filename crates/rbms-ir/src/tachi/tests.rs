use super::*;
use crate::contract_tests::fixtures::submission;
use crate::mock_http::{TestServer, ok, response};

const KEY: &str = "0123456789abcdef";
const QUEUED: &str = r#"{"success":true,"description":"queued","body":{"url":"https://elsewhere.test/steal","importID":"abc123"}}"#;
const ONGOING: &str = r#"{"success":true,"description":"ongoing","body":{"importStatus":"ongoing","progress":{"description":"Importing scores."}}}"#;

const AS_LR2: TachiRun = TachiRun { lr2_judge: true, lr2_gauge: true, native_gauge: false, charge_notes: false, by_controller: false, course_stage: false };
const AS_BEATORAJA: TachiRun = TachiRun { lr2_judge: false, lr2_gauge: false, native_gauge: true, ..AS_LR2 };

fn of_mode(mode: &str) -> ScoreSubmission {
    ScoreSubmission { mode: mode.into(), ..submission() }
}

fn server(answers: &TestServer) -> TachiServer {
    TachiServer { poll_every: Duration::ZERO, ..TachiServer::try_new(&format!("{}/", answers.base), &format!(" {KEY} ")).expect("the client builds") }
}

fn one_score() -> Vec<TachiScore> {
    vec![tachi_score(&submission(), AS_LR2).expect("it is ranked").1]
}

/// The score is written as BATCH-MANUAL has it, every name of it Tachi's.
#[test]
fn a_run_is_written_down_the_way_tachi_reads_scores() {
    let mut run = submission();
    run.judge =
        crate::JudgeBreakdown { pgreat: 700, great: 88, good: 9, bad: 3, poor: 4, miss: 5, fast: 40, slow: 60, epr: 1, lpr: 3, ems: 2, lms: 3, ..run.judge };
    let (game, score) = tachi_score(&run, AS_LR2).expect("it is ranked");
    assert_eq!(game, TachiGame::SevenKeys);
    let written = serde_json::to_value(&score).expect("it is written");
    let expected = serde_json::json!({
        "score": 1488,
        "lamp": "HARD CLEAR",
        "matchType": "bmsChartHash",
        "identifier": "0a1b2c3d".repeat(8),
        "timeAchieved": 1_700_000_000_000_i64,
        "judgements": { "pgreat": 700, "great": 88, "good": 9, "bad": 3, "poor": 9 },
        "optional": {
            "bp": 7, "gauge": 86.0, "fast": 40, "slow": 60, "epg": 400, "lpg": 312, "egr": 0, "lgr": 0, "egd": 0, "lgd": 0, "ebd": 0, "lbd": 0,
            "epr": 3, "lpr": 6
        },
        "scoreMeta": { "random": "RANDOM", "gauge": "HARD" }
    });
    assert_eq!(written, expected);
    assert_eq!(serde_json::from_value::<TachiScore>(written).expect("it is read back"), score, "a score that waits is the one that was made");
}

/// 14KEYS states an arrangement for each side, 9KEYS calls PGREAT by its own name and keeps the
/// controller and the keyboard apart, and an arrangement or a gauge Tachi has no name for is left out.
#[test]
fn each_key_mode_is_written_its_own_way() {
    let (game, score) = tachi_score(&of_mode("BEAT_14K"), AS_LR2).expect("it is ranked");
    assert_eq!((game, score.score_meta.random), (TachiGame::FourteenKeys, Some(TachiRandom::Sides(["RANDOM".into(), "RANDOM".into()]))));

    let (game, score) = tachi_score(&of_mode("POPN_9K"), AS_BEATORAJA).expect("it is ranked");
    assert_eq!(game, TachiGame::NineButtonKeyboard);
    assert!(score.judgements.contains_key("cool") && !score.judgements.contains_key("pgreat"));
    let (game, _) = tachi_score(&of_mode("POPN_9K"), TachiRun { by_controller: true, ..AS_BEATORAJA }).expect("it is ranked");
    assert_eq!(game, TachiGame::NineButtonController);

    let mut odd = submission();
    odd.options.random = RandomOption::Spiral;
    odd.options.gauge = GaugeType::Hazard;
    let (_, score) = tachi_score(&odd, AS_LR2).expect("it is ranked");
    assert_eq!(serde_json::to_value(&score.score_meta).expect("written"), serde_json::json!({}));
}

/// The stage of a course is sent for its score alone, since it was on the course's gauge.
#[test]
fn a_course_stage_claims_no_lamp() {
    let (_, score) = tachi_score(&submission(), TachiRun { course_stage: true, ..AS_LR2 }).expect("it is ranked");
    assert_eq!((score.lamp.as_str(), score.score_meta.gauge), ("NO PLAY", None));
}

#[test]
fn a_run_bokutachi_does_not_rank_is_not_sent_and_says_why() {
    let refusal = |submission: &ScoreSubmission, run: TachiRun| tachi_score(submission, run).expect_err("it is not ranked");
    assert_eq!(refusal(&of_mode("BEAT_5K"), AS_LR2), TachiRefusal::KeyMode);
    assert_eq!(refusal(&submission(), AS_BEATORAJA), TachiRefusal::NotAsLr2);
    assert_eq!(refusal(&submission(), TachiRun { lr2_gauge: false, ..AS_LR2 }), TachiRefusal::NotAsLr2);
    assert_eq!(refusal(&of_mode("POPN_9K"), AS_LR2), TachiRefusal::NotAsBeatoraja);
    assert_eq!(refusal(&submission(), TachiRun { charge_notes: true, ..AS_LR2 }), TachiRefusal::ChargeNotes);
    let mut assisted = submission();
    assisted.options.assist = vec!["NO_MINE".into()];
    assert_eq!(refusal(&assisted, AS_LR2), TachiRefusal::Assisted);
    let mut constant = submission();
    constant.options.constant = true;
    assert_eq!(refusal(&constant, AS_LR2), TachiRefusal::Assisted);
}

/// The key goes in the header, the scores in the body, and the outcome is asked for at the address
/// the import's number makes there, not at one the answer names.
#[test]
fn an_import_is_handed_in_and_its_outcome_waited_for() {
    let done = r#"{"success":true,"description":"done","body":{"importStatus":"completed","import":{"scoreIDs":["T1"],
        "errors":[{"type":"SongOrChartNotFound","message":"no chart"},{"type":"InvalidDatapoint","message":"too good"}]}}}"#;
    let answers = TestServer::spawn(vec![response("202 Accepted", QUEUED), ok(ONGOING), ok(done)]);
    let outcome = server(&answers).import(TachiGame::SevenKeys, &one_score()).expect("it is taken");
    assert_eq!(outcome, TachiOutcome { taken: 1, held: 1, refused: vec!["too good".into()], still_working: false });

    let sent = answers.next_request();
    assert!(sent.starts_with("POST /ir/direct-manual/import HTTP/1.1"), "{sent}");
    assert!(sent.to_ascii_lowercase().contains(&format!("authorization: bearer {KEY}\r\n")), "{sent}");
    let body: serde_json::Value = serde_json::from_str(sent.split("\r\n\r\n").nth(1).expect("it has a body")).expect("the body is JSON");
    assert_eq!(body["meta"], serde_json::json!({ "game": "bms-7k", "service": "R-BMS" }));
    assert_eq!(body["scores"].as_array().map(Vec::len), Some(1));
    assert!(answers.next_request().starts_with("GET /api/v1/imports/abc123/poll-status HTTP/1.1"));
}

#[test]
fn an_import_that_takes_too_long_is_left_to_tachi() {
    let answers = TestServer::spawn(std::iter::once(response("202 Accepted", QUEUED)).chain((0..POLL_TIMES).map(|_| ok(ONGOING))).collect());
    let outcome = server(&answers).import(TachiGame::SevenKeys, &one_score()).expect("it is handed in");
    assert!(outcome.still_working);
}

/// What Tachi says of a refusal is what the player is told, and a key it does not take is told apart
/// from scores it does not take.
#[test]
fn a_refused_import_says_what_tachi_said() {
    let refused = |status: &str, description: &str| {
        let answers = TestServer::spawn(vec![response(status, &format!(r#"{{"success":false,"description":"{description}"}}"#))]);
        server(&answers).import(TachiGame::SevenKeys, &one_score()).expect_err("it is refused")
    };
    let error = refused("401 Unauthorized", "This API key is invalid.");
    assert!(error.is_auth_failure());
    assert_eq!(error.detail(), "This API key is invalid.");
    let error = refused("400 Bad Request", "Invalid BATCH-MANUAL");
    assert!(!error.is_retryable() && !error.is_auth_failure());
}

/// The key is not carried on to where an answer points.
#[test]
fn a_redirect_is_not_followed() {
    let elsewhere = TestServer::spawn(vec![response("202 Accepted", QUEUED)]);
    let moved =
        format!("HTTP/1.1 307 Temporary Redirect\r\nLocation: {}/ir/direct-manual/import\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", elsewhere.base);
    let answers = TestServer::spawn(vec![moved]);
    assert!(server(&answers).import(TachiGame::SevenKeys, &one_score()).is_err());
}
