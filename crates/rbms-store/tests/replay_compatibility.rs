//! Replays written by older builds, and by newer ones, still open.
//!
//! The files here are what each build wrote, cut down to a few inputs: a build that cannot read one
//! of them any more would leave the replays its players kept unable to play.

use rbms_store::{REPLAY_CHART_TOTAL, REPLAY_EVENT_CLOCK, REPLAY_LEGACY_ALGORITHM, REPLAY_LEGACY_CLOCK, REPLAY_LEGACY_LN_MODE, Replay, ReplayEvent};

/// The first form of the file: no gauge, no SCRATCH AUTO and no JUDGE rows, and inputs with no
/// direction.
const FIRST_FORM: &str = r#"(
    chart_path: "/songs/a.bms",
    md5: "9e107d9d372bb6826bd81d3542a419d6",
    mode: "BEAT_7K",
    random: "RANDOM",
    seed: 1748649600000000000,
    offset_ms: -4,
    events: [
        (t: 1960000, lane: 0, press: true),
        (t: 1980000, lane: 0, press: false),
    ],
)"#;

/// v0.1.0: the JUDGE rows, without the clock and the TOTAL.
const V0_1_0: &str = r#"(
    chart_path: "/songs/a.bms",
    md5: "9e107d9d372bb6826bd81d3542a419d6",
    mode: "BEAT_7K",
    random: "S-RANDOM",
    seed: 18446744073709551615,
    offset_ms: 12,
    scratch_auto: true,
    gauge: "HARD",
    judge: (
        algorithm: "Combo",
        judge_rate_key: (100, 100, 100),
        judge_rate_scratch: (100, 100, 100),
        longnote_margin_rate: 100,
        ln_mode: "CN",
        gauge_set: "AUTO",
        gauge_auto_shift: "BESTCLEAR",
        bottom_shiftable_gauge: "assist",
        offset_steps: [(from_event: 0, offset_ms: 11), (from_event: 1, offset_ms: 12)],
    ),
    events: [
        (t: 1960000, lane: 7, press: true, backward: true),
        (t: 1980000, lane: 7, press: false, backward: true),
    ],
)"#;

/// v0.1.4 to v1.0.0: the form this build writes.
const V1_0_0: &str = r#"(
    chart_path: "/songs/a.bms",
    md5: "9e107d9d372bb6826bd81d3542a419d6",
    mode: "BEAT_7K",
    random: "OFF",
    seed: 7,
    offset_ms: 0,
    scratch_auto: false,
    gauge: "NORMAL",
    judge: (
        algorithm: "Combo",
        judge_rate_key: (100, 100, 100),
        judge_rate_scratch: (100, 100, 100),
        longnote_margin_rate: 100,
        ln_mode: "LN",
        gauge_set: "AUTO",
        gauge_auto_shift: "NONE",
        bottom_shiftable_gauge: "assist",
        offset_steps: [],
        clock: "EVENT",
        total_override: 0.0,
    ),
    events: [
        (t: 1960000, lane: 0, press: true, backward: false),
        (t: 1980000, lane: 0, press: false, backward: false),
    ],
)"#;

/// A build to come that writes down more than this one knows, in every part of the file.
const FROM_A_LATER_BUILD: &str = r#"(
    chart_path: "/songs/a.bms",
    md5: "9e107d9d372bb6826bd81d3542a419d6",
    mode: "BEAT_7K",
    random: "OFF",
    seed: 7,
    offset_ms: 0,
    client: Some("2.0.0"),
    judge: (algorithm: "Combo", clock: "EVENT", windows: [(20, 60), (150, 280)]),
    events: [(t: 1960000, lane: 0, press: true, velocity: 0.5)],
)"#;

fn opened(text: &str) -> Replay {
    let path = std::env::temp_dir().join(format!("rbms-replay-compatibility-{}-{}.ron", std::process::id(), text.len()));
    std::fs::write(&path, text).expect("the fixture is written");
    let replay = Replay::load(&path).unwrap_or_else(|error| panic!("the replay no longer opens: {error}"));
    std::fs::remove_file(&path).ok();
    replay
}

#[test]
fn a_replay_of_the_first_form_opens_and_reads_as_it_was_played() {
    let replay = opened(FIRST_FORM);
    assert_eq!((replay.random.as_str(), replay.seed, replay.offset_ms), ("RANDOM", 1_748_649_600_000_000_000, -4));
    assert_eq!((replay.judge.algorithm.as_str(), replay.judge.ln_mode.as_str()), (REPLAY_LEGACY_ALGORITHM, REPLAY_LEGACY_LN_MODE));
    assert_eq!(replay.judge.clock, REPLAY_LEGACY_CLOCK);
    assert_eq!(replay.events[0], ReplayEvent { t: 1_960_000, lane: 0, press: true, backward: false });
}

#[test]
fn a_replay_of_the_first_release_keeps_its_judge_rows_and_every_seed() {
    let replay = opened(V0_1_0);
    assert_eq!(replay.seed, u64::MAX);
    assert_eq!((replay.judge.ln_mode.as_str(), replay.judge.gauge_auto_shift.as_str()), ("CN", "BESTCLEAR"));
    assert_eq!((replay.judge.offset_steps.len(), replay.judge.total_override), (2, REPLAY_CHART_TOTAL));
    assert_eq!(replay.judge.clock, REPLAY_LEGACY_CLOCK);
    assert!(replay.events[0].backward);
}

#[test]
fn a_replay_of_v1_0_0_opens_and_is_written_back_the_same() {
    let replay = opened(V1_0_0);
    assert_eq!(replay.judge.clock, REPLAY_EVENT_CLOCK);
    let again = opened(&replay.to_ron().expect("the replay writes"));
    assert_eq!((again.judge, again.events, again.seed), (replay.judge, replay.events, replay.seed));
}

/// Going back a version, or reading a file a friend's newer build wrote: what this build does not
/// know is passed over and the run plays.
#[test]
fn a_replay_that_says_more_than_this_build_knows_still_opens() {
    let replay = opened(FROM_A_LATER_BUILD);
    assert_eq!(replay.judge.clock, REPLAY_EVENT_CLOCK);
    assert_eq!(replay.events, [ReplayEvent { t: 1_960_000, lane: 0, press: true, backward: false }]);
}
