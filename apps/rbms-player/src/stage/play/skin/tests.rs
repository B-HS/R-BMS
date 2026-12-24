//! What a skin's timers are told of a judgement: which way it went, and of which judgements that is
//! said.

use rbms_config::JudgeOptions;
use rbms_play::{NullSink, SessionClock, SessionOptions};

use super::*;

/// The frame step a run is driven at.
const FRAME_US: i64 = 10_000;

/// A key note at 2 seconds and a scratch note at 3.
const KEY_THEN_SCRATCH: &[u8] = b"#BPM 120\r\n#RANK 3\r\n#WAV01 a.wav\r\n#00111:01000000\r\n#00116:00000100\r\n";
const KEY_US: i64 = 2_000_000;
const SCRATCH_US: i64 = 3_000_000;
const KEY_LANE: usize = 0;
const SCRATCH_LANE: usize = 7;

/// How far off the note both presses are: inside the PGREAT window.
const OFF_US: i64 = 10_000;

/// Which of the two timers that say which way a judgement went are on after each of the two notes is
/// hit [`OFF_US`] off, the key early and the scratch late, by a player with `options`.
fn called(options: &JudgeOptions) -> [(bool, bool); 2] {
    let model = rbms_chart::to_model(&rbms_parser::parse(KEY_THEN_SCRATCH), rbms_model::Mode::BEAT_7K);
    let mut session = PlaySession::new(model, SessionOptions::default());
    let mut feed = SkinFeed::new(&session, false);
    let mut timers = TimerState::default();
    feed.call(TimingCalls::of(options));
    let standing = |now_us| Standing { now_us, best_score: 0, target_score: 0, paced_now: PacedScores::EVEN, carried_combo: 0 };
    feed.pump(&mut timers, &session, standing(0));
    let mut frame_us = 0;
    [(KEY_LANE, KEY_US - OFF_US), (SCRATCH_LANE, SCRATCH_US + OFF_US)].map(|(lane, hit_us)| {
        while frame_us < hit_us {
            session.tick(SessionClock::at(frame_us), &mut NullSink);
            frame_us += FRAME_US;
        }
        session.press(lane, hit_us, &mut NullSink);
        session.release(lane, hit_us);
        feed.pump(&mut timers, &session, standing(hit_us));
        assert_eq!(session.judge().judged().last().map(|last| last.judge), Some(Judge::PerfectGreat));
        let on = [RBMS_TIMER_EARLY_FIRST, RBMS_TIMER_LATE_FIRST].map(|first| timers.is_on(region_timer(first, 0)));
        [RBMS_TIMER_EARLY_FIRST, RBMS_TIMER_LATE_FIRST].into_iter().for_each(|first| timers.off(region_timer(first, 0)));
        (on[0], on[1])
    })
}

/// As the rows ship nothing is said of a perfect great, however far off it is, and each row speaks
/// for the lanes it names.
#[test]
fn a_perfect_great_switches_the_fast_and_slow_timers_only_when_its_lane_asks() {
    let asking = |fast_slow_key_ms, fast_slow_scratch_ms| JudgeOptions { fast_slow_key_ms, fast_slow_scratch_ms, ..JudgeOptions::default() };
    assert_eq!(called(&JudgeOptions::default()), [(false, false), (false, false)]);
    assert_eq!(called(&asking(8, 0)), [(true, false), (false, false)]);
    assert_eq!(called(&asking(0, 8)), [(false, false), (false, true)]);
    assert_eq!(
        called(&asking(10, 11)),
        [(true, false), (false, false)],
        "a perfect great at the milliseconds asked for is called, and one short of them is not"
    );
}
