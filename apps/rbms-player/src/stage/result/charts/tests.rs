//! What the second page of graphs is measured to say, on lists of judgements written by hand.

use rbms_model::Mode;

use super::*;

const SCRATCH_LANE: usize = 7;
const KEY_LANE: usize = 0;
const SECOND_US: i64 = 1_000_000;

fn given(judge: Judge, note_us: i64, delta_us: i64) -> JudgedNote {
    JudgedNote { lane: KEY_LANE, judge, delta_us, note_us, combo: 0 }
}

/// A note a second, judged as `judges` say.
fn a_second_apart(judges: &[Judge]) -> Vec<JudgedNote> {
    judges.iter().zip(1..).map(|(judge, second)| given(*judge, second * SECOND_US, 0)).collect()
}

fn leads(points: &[PacePoint]) -> Vec<i32> {
    points.iter().map(|point| point.lead).collect()
}

#[test]
fn a_run_stands_against_a_run_known_note_by_note_where_that_run_was_after_as_many_notes() {
    use Judge::{Great, Miss, PerfectGreat, Poor};
    let ghost = GhostPace::of_judges(&[PerfectGreat, Poor, PerfectGreat, PerfectGreat], 4);
    let mine = a_second_apart(&[Great, PerfectGreat, Miss, Poor, PerfectGreat]);
    let points = pace_points(&mine, PacedBy::Run(&ghost), 4);
    assert_eq!(leads(&points), [-1, 1, -1, -1], "a press at no note moves neither side");
    assert_eq!(points[2].at_us, 4 * SECOND_US);
}

#[test]
fn a_target_known_by_its_final_score_alone_is_earned_evenly() {
    let mine = a_second_apart(&[Judge::PerfectGreat, Judge::PerfectGreat, Judge::Poor, Judge::Poor]);
    assert_eq!(leads(&pace_points(&mine, PacedBy::Evenly(4), 4)), [1, 2, 1, 0]);
}

#[test]
fn a_note_judged_after_a_later_one_is_not_put_before_it() {
    let mine = [given(Judge::Great, 2 * SECOND_US, 0), given(Judge::Great, SECOND_US, -20_000)];
    let points = pace_points(&mine, PacedBy::Evenly(0), 2);
    assert_eq!(points.iter().map(|point| point.at_us).collect::<Vec<_>>(), [2 * SECOND_US, 2 * SECOND_US]);
}

#[test]
fn the_stretch_that_lost_the_most_is_the_deepest_fall_inside_the_span() {
    let at = |second: i64, lead: i32| PacePoint { at_us: second * SECOND_US, lead };
    let points = [at(1, 4), at(2, 3), at(3, 5), at(4, 1), at(5, 0), at(6, 2), at(20, -4)];
    let loss = |span: i64| greatest_loss(&points, span * SECOND_US);
    assert_eq!(loss(2), Some(PaceLoss { from_us: 3 * SECOND_US, to_us: 5 * SECOND_US, points: 5 }));
    assert_eq!(loss(1), Some(PaceLoss { from_us: 3 * SECOND_US, to_us: 4 * SECOND_US, points: 4 }));
    assert_eq!(loss(20), Some(PaceLoss { from_us: 3 * SECOND_US, to_us: 20 * SECOND_US, points: 9 }));
    assert_eq!(greatest_loss(&[at(1, 0), at(2, 1)], SECOND_US), None, "a run that only gained lost nothing");
    assert_eq!(greatest_loss(&[], SECOND_US), None);
    assert_eq!(greatest_loss(&[at(1, -2)], SECOND_US).map(|loss| loss.from_us), Some(0), "a run starts level");
}

#[test]
fn a_note_let_go_has_no_timing_and_a_press_at_no_note_is_no_dot() {
    let mine = [
        given(Judge::Great, SECOND_US, 30_000),
        JudgedNote { lane: SCRATCH_LANE, ..given(Judge::Good, SECOND_US, -80_000) },
        given(Judge::Miss, SECOND_US, -300_000),
        given(Judge::Poor, 2 * SECOND_US, -210_000),
    ];
    let dots = timing_dots(&mine, Mode::BEAT_7K);
    let kept: Vec<_> = dots.iter().map(|dot| (dot.early_us, dot.judgement, dot.turntable)).collect();
    assert_eq!(kept, [(Some(30_000), 1, false), (Some(-80_000), 2, true), (None, 4, false)]);
    assert_eq!((lean(&dots, false), lean(&dots, true)), (Some(3_000), Some(-8_000)));
    assert_eq!(lean(&dots[..1], true), None, "a turntable nobody touched leans nowhere");
}

#[test]
fn the_scale_reaches_over_all_but_a_few_strays_in_whole_steps() {
    let hits = |off_us: &[i64]| -> Vec<TimingDot> {
        off_us.iter().map(|early_us| TimingDot { at_us: 0, early_us: Some(*early_us), judgement: 0, turntable: false }).collect()
    };
    assert_eq!(reach_ms(&[]), LEAST_REACH_MS as i32);
    assert_eq!(reach_ms(&hits(&[3_000, -2_000])), LEAST_REACH_MS as i32);
    assert_eq!(reach_ms(&hits(&[-40_001, 5_000])), 50);
    assert_eq!(reach_ms(&hits(&[400_000])), MOST_REACH_MS as i32);
    let mut run = vec![30_000; 99];
    run.push(-190_000);
    assert_eq!(reach_ms(&hits(&run)), 30, "one stray in a hundred stands on the end of the scale");
}
