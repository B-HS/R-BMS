//! A part of a chart played over and over: the bars it is held to, the chart it is written out into,
//! what is under way where it begins, and how each time through is counted.

use rbms_model::Mode;

use super::*;

/// Two seconds a bar.
const BAR_US: i64 = 2_000_000;
const LANE: usize = 0;

/// Five bars at 120, one of them at 240 and so half as long, with a sound of the accompaniment in the
/// first and a note on every bar and halfway through the third.
fn chart() -> Model {
    let text =
        b"#BPM 120\n#TOTAL 200\n#WAV01 a.wav\n#WAV02 b.wav\n#00001:0102\n#00011:01\n#00111:01\n#00211:0101\n#00303:F0\n#00311:01\n#00403:78\n#00411:01\n";
    let source = rbms_parser::parse_with(text, Default::default());
    rbms_chart::to_model(&source, Mode::BEAT_7K)
}

fn note_times(model: &Model) -> Vec<i64> {
    model.timelines.iter().filter(|line| line.notes[LANE].is_some()).map(|line| line.time_us).collect()
}

#[test]
fn a_loop_is_held_to_the_bars_nearest_to_the_times_asked_for() {
    let bars = bar_lines(&chart());
    assert_eq!(bars[..5], [0, BAR_US, 2 * BAR_US, 3 * BAR_US, 3 * BAR_US + BAR_US / 2]);
    let nearest = |start_us, end_us| BarRange::nearest(&bars, start_us, end_us).map(|range| (range.first, range.last));
    assert_eq!(nearest(BAR_US + 100_000, 3 * BAR_US - 100_000), Some((1, 2)));
    assert_eq!(nearest(BAR_US, BAR_US + 1), Some((1, 1)), "never less than one bar");
    assert_eq!(nearest(i64::MAX / 2, i64::MAX / 2).map(|(first, last)| last - first), Some(0));
    assert_eq!(BarRange::nearest(&[], 0, BAR_US), None);
    assert_eq!(BarRange::nearest(&[0], 0, BAR_US), None);
}

#[test]
fn the_last_bar_is_as_long_as_the_one_before_it() {
    let source = rbms_parser::parse_with(b"#BPM 120\n#WAV01 a.wav\n#00011:01\n#00111:0101\n", Default::default());
    let bars = bar_lines(&rbms_chart::to_model(&source, Mode::BEAT_7K));
    assert_eq!(bars, [0, BAR_US, 2 * BAR_US]);
}

#[test]
fn a_part_written_out_runs_on_from_its_end_into_its_beginning() {
    let whole = chart();
    let bars = bar_lines(&whole);
    let looped = PracticeLoop { passes: 3, ..PracticeLoop::over(&bars, BarRange { first: 2, last: 3 }) };
    assert_eq!((looped.start_us, looped.length_us), (2 * BAR_US, BAR_US + BAR_US / 2));
    let mut part = whole.clone();
    part.timelines.retain(|line| (looped.start_us..looped.start_us + looped.length_us).contains(&line.time_us));
    let once = note_times(&part);
    let written = written_out(part, &whole, &looped);

    let expected: Vec<i64> = (0..3).flat_map(|pass| once.iter().map(move |at| at + pass * looped.length_us)).collect();
    assert_eq!(note_times(&written), expected);
    assert!(written.timelines.is_sorted_by(|one, next| one.time_us <= next.time_us && one.section <= next.section));
    let heads: Vec<f64> = written.timelines.iter().filter(|line| line.section_line && line.bpm == 120.0).map(|line| line.section).collect();
    assert_eq!(heads, [2.0, 4.0, 6.0], "two bars further on each time, however fast they are");
    assert_eq!(written.meta.total, whole.meta.total * 3.0);
    for line in &written.timelines {
        for note in line.notes.iter().flatten() {
            assert_eq!((note.time_us, note.section), (line.time_us, line.section));
        }
    }
}

#[test]
fn a_loop_ends_after_half_an_hour_or_when_it_is_as_long_as_a_chart_may_be() {
    let bars = [0, BAR_US];
    let looped = PracticeLoop::over(&bars, BarRange { first: 0, last: 0 });
    assert_eq!(looped.end_us(), LONGEST_US);
    assert_eq!(looped.held_to_rows(1), looped);
    assert_eq!(looped.held_to_rows(MOST_ROWS / 4).passes, 4);
    assert_eq!(looped.held_to_rows(MOST_ROWS * 2).passes, 1, "however long it is, it is played once");
}

#[test]
fn what_was_begun_before_the_part_is_carried_from_the_last_time_it_was() {
    let mut whole = chart();
    let carried = |whole: &Model, at_us| carried_sounds(whole, at_us).iter().map(|sound| (sound.wav, sound.from_us)).collect::<Vec<_>>();
    assert_eq!(carried(&whole, 2 * BAR_US), [(1, 2 * BAR_US), (2, 2 * BAR_US - BAR_US / 2)]);
    assert_eq!(carried(&whole, 0), [], "a sound begun with the part is the chart's to play");
    let again = whole.timelines.iter().position(|line| line.time_us == BAR_US).expect("the second bar has a row");
    whole.timelines[again].bgnotes.push(Note::normal(1, BAR_US, 1.0));
    assert_eq!(carried(&whole, 2 * BAR_US)[0], (1, BAR_US));
}

fn given(judge: Judge, note_us: i64, delta_us: i64) -> JudgedNote {
    JudgedNote { lane: LANE, judge, delta_us, note_us, combo: 0 }
}

#[test]
fn a_judgement_is_counted_in_the_time_through_its_note_is_in() {
    let looped = PracticeLoop { passes: 10, ..PracticeLoop::over(&[0, BAR_US], BarRange { first: 0, last: 0 }) };
    let mut run = LoopRun::new(looped, Vec::new());
    let mut judged = vec![given(Judge::PerfectGreat, 0, 10_000), given(Judge::Great, 1_000_000, -30_000)];
    run.follow(&judged, 1_500_000);
    let (number, tally) = run.current();
    assert_eq!((number, tally.average_ms(), tally.spread_ms(), tally.rate()), (1, Some(-10.0), Some(20.0), Some(0.75)));
    assert_eq!(run.finished().count(), 0);

    judged.extend([given(Judge::Poor, BAR_US - 1, -200_000), given(Judge::Miss, BAR_US + 1, 300_000)]);
    run.follow(&judged, BAR_US + 1_000);
    let (number, tally) = run.current();
    assert_eq!((number, tally.breaks, tally.average_ms(), tally.rate()), (2, 1, None, None), "a press at no note is no hit and no note");
    let finished: Vec<_> = run.finished().map(|(number, tally)| (number, tally.breaks, tally.average_ms())).collect();
    assert_eq!(finished, [(1, 1, Some(-10.0))], "a note let go at the end of a time through is that one's");

    run.follow(&judged, 9 * BAR_US);
    let numbers: Vec<usize> = run.finished().map(|(number, _)| number).collect();
    assert_eq!(numbers, [4, 5, 6, 7, 8, 9]);
}

#[test]
fn the_head_of_each_time_through_is_answered_once_as_the_booking_reaches_it() {
    let looped = PracticeLoop { passes: 3, ..PracticeLoop::over(&[BAR_US, 2 * BAR_US], BarRange { first: 0, last: 0 }) };
    let mut run = LoopRun::new(looped, Vec::new());
    assert_eq!(run.next_head(BAR_US - 1), None);
    assert_eq!((run.next_head(BAR_US), run.next_head(BAR_US)), (Some(BAR_US), None));
    let rest: Vec<i64> = std::iter::from_fn(|| run.next_head(i64::MAX)).collect();
    assert_eq!(rest, [2 * BAR_US, 3 * BAR_US], "and none past the last");
}
