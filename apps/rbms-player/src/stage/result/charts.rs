//! What the second page of a result skin's graphs is drawn from: how the run stood against its target
//! note by note, and how far off each of its notes was hit.
//!
//! The target of a run stands after as many notes as the run has judged where it did on the play
//! screen ([`crate::stage::play::PlayState::paced_by`]): where the run it is stood then, when that run
//! is one kept here with its replay, and at an even share of its final score otherwise. A score of the
//! ranking says only what it came to, so a run held against one is always held against the even share.
//! The screen says which of the two it was, because the line says something else then: where the run
//! was better and worse than itself, and not where the other player was better than it.

use std::collections::VecDeque;

use rbms_judge::Judge;
use rbms_judge::matcher::JudgedNote;
use rbms_model::Mode;
use rbms_play::PlaySession;
use rbms_render::{PaceLoss, PacePoint, TimingDot};

use crate::ghost::{GhostPace, judgment_ex};
use crate::stage::play::pace_ex_at;

/// The stretch that lost the most is looked for over this share of the chart: long enough to be a
/// passage and not a slip, short enough to be found again in practice.
const LOSS_SHARE: i64 = 8;

/// One hit in this many may be further off than the scale of the dots reaches. The few that are stand
/// on its ends, so that one stray hit does not press all the others into the middle.
const STRAY_SHARE: usize = 50;

/// What the scale reaches to is a whole number of these, in milliseconds, and never less than the
/// one or more than the other of these.
const REACH_STEP_MS: i64 = 10;
const LEAST_REACH_MS: i64 = 20;
const MOST_REACH_MS: i64 = 200;

const MICROS_PER_MILLI: i64 = 1_000;

/// The unit an average lean is given in: hundredths of a millisecond, in microseconds.
const MICROS_PER_HUNDREDTH_MILLI: i64 = 10;

/// What a run was paced against.
#[derive(Debug, Clone, Copy)]
pub(crate) enum PacedBy<'a> {
    /// A run known note by note.
    Run(&'a GhostPace),
    /// A final EX score, earned evenly.
    Evenly(u32),
}

impl PacedBy<'_> {
    /// The EX it stands at after `judged` of `total` notes.
    fn ex_after(self, judged: u32, total: u32) -> i64 {
        match self {
            PacedBy::Run(run) => i64::from(run.ex_after(judged)),
            PacedBy::Evenly(ex) => pace_ex_at(ex, judged, total),
        }
    }
}

/// The two graphs of a finished run, and how far it leaned on its keys and on its turntables.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RunCharts {
    pub(crate) pace: Vec<PacePoint>,
    pub(crate) loss: Option<PaceLoss>,
    /// Whether the target was known by its final score alone.
    pub(crate) paced_evenly: bool,
    pub(crate) dots: Vec<TimingDot>,
    pub(crate) reach_ms: i32,
    /// The mean error of the hits on each kind of lane in hundredths of a millisecond, positive when
    /// early, or `None` where there was no hit.
    pub(crate) key_lean: Option<i32>,
    pub(crate) turntable_lean: Option<i32>,
}

impl RunCharts {
    /// The graphs of the run `session` finished, paced by `target`, on a chart `length_us` long.
    pub(crate) fn of(session: &PlaySession, target: PacedBy<'_>, length_us: i64) -> RunCharts {
        let judge = session.judge();
        let mode = session.model().mode;
        let pace = pace_points(judge.judged(), target, judge.total_notes());
        let dots = timing_dots(judge.judged(), mode);
        RunCharts {
            loss: greatest_loss(&pace, length_us / LOSS_SHARE),
            pace,
            paced_evenly: matches!(target, PacedBy::Evenly(_)),
            reach_ms: reach_ms(&dots),
            key_lean: lean(&dots, false),
            turntable_lean: lean(&dots, true),
            dots,
        }
    }
}

/// Where the run stood after each note it consumed. A judgement of a press at no note consumes none
/// and moves neither side.
///
/// The notes come in the order they were judged, which two notes a few milliseconds apart need not
/// be in the chart, so one is never put before the last.
fn pace_points(judged: &[JudgedNote], target: PacedBy<'_>, total_notes: u32) -> Vec<PacePoint> {
    let (mut consumed, mut ex, mut at_us) = (0u32, 0i64, 0i64);
    let notes = judged.iter().filter(|given| given.judge != Judge::Miss);
    notes
        .map(|given| {
            consumed += 1;
            ex += i64::from(judgment_ex(given.judge));
            at_us = at_us.max(given.note_us);
            PacePoint { at_us, lead: i32::try_from(ex - target.ex_after(consumed, total_notes)).unwrap_or_default() }
        })
        .collect()
}

/// The most the run fell from where it stood within `span_us`, from the note it stood highest at to
/// the one it had fallen the furthest by, or `None` for a run that never lost a point to its target.
fn greatest_loss(points: &[PacePoint], span_us: i64) -> Option<PaceLoss> {
    let mut highest: VecDeque<PacePoint> = VecDeque::new();
    let mut worst: Option<PaceLoss> = None;
    for point in std::iter::once(&PacePoint { at_us: 0, lead: 0 }).chain(points) {
        while highest.back().is_some_and(|earlier| earlier.lead <= point.lead) {
            highest.pop_back();
        }
        highest.push_back(*point);
        while highest.front().is_some_and(|earlier| point.at_us - earlier.at_us > span_us) {
            highest.pop_front();
        }
        let from = highest.front().copied().unwrap_or(*point);
        let lost = from.lead - point.lead;
        if lost > worst.map_or(0, |loss| loss.points) {
            worst = Some(PaceLoss { from_us: from.at_us, to_us: point.at_us, points: lost });
        }
    }
    worst
}

/// Every judgement a note was given: a hit where it landed, and a note let go with no timing.
fn timing_dots(judged: &[JudgedNote], mode: Mode) -> Vec<TimingDot> {
    let notes = judged.iter().filter(|given| given.judge != Judge::Miss);
    notes
        .map(|given| TimingDot {
            at_us: given.note_us,
            early_us: (given.judge != Judge::Poor).then_some(given.delta_us),
            judgement: given.judge as usize,
            turntable: mode.is_scratch(given.lane),
        })
        .collect()
}

/// How far the scale of `dots` reaches, in milliseconds.
fn reach_ms(dots: &[TimingDot]) -> i32 {
    let mut off: Vec<i64> = dots.iter().filter_map(|dot| dot.early_us).map(i64::abs).collect();
    off.sort_unstable();
    let furthest = off.iter().rev().nth(off.len() / STRAY_SHARE).copied().unwrap_or_default();
    let step_us = REACH_STEP_MS * MICROS_PER_MILLI;
    ((furthest + step_us - 1) / step_us * REACH_STEP_MS).clamp(LEAST_REACH_MS, MOST_REACH_MS) as i32
}

/// The mean error of the hits on the turntables, or on the keys.
fn lean(dots: &[TimingDot], turntable: bool) -> Option<i32> {
    let (sum_us, count) = dots
        .iter()
        .filter(|dot| dot.turntable == turntable)
        .filter_map(|dot| dot.early_us)
        .fold((0, 0), |(sum_us, count), early_us| (sum_us + early_us, count + 1));
    (count > 0).then(|| i32::try_from(sum_us / count / MICROS_PER_HUNDREDTH_MILLI).unwrap_or_default())
}

#[cfg(test)]
mod tests;
