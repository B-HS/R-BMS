//! A part of a chart played over and over without a stop: which bars it is, the chart it is played
//! from, what of the accompaniment is under way where it begins, and how each time through went.
//!
//! The part is made into one long chart, the bars written out as many times as they will be played
//! ([`written_out`]), rather than the clock being put back at their end. Everything a run is judged,
//! drawn and heard by moves forward along one clock and cannot be put back: a note judged once stays
//! judged, and a sound booked ahead of the end of the part would already be the start of the next.
//! Written out, the last note of one time through and the first of the next are two notes of a
//! chart, and the field shows the one coming behind the other.
//!
//! The part is held to whole bars ([`BarRange::nearest`]), because only between bars does the end
//! of a part run into its beginning in time.
//!
//! Nothing here is a record: a run over a loop is a practice slice, which keeps nothing.

use std::collections::BTreeMap;

use rbms_judge::Judge;
use rbms_judge::matcher::JudgedNote;
use rbms_model::{Micros, Model, Note, TimeLine};

use crate::ghost::judgment_ex;

/// The longest a loop runs before it ends as a slice does, in microseconds of the chart, and the most
/// rows of a chart it is written out into, which is what bounds the memory it takes.
const LONGEST_US: i64 = 30 * 60 * 1_000_000;
const MOST_ROWS: usize = 60_000;

/// How many times through are kept to be shown beside the one being played.
pub(crate) const PASSES_SHOWN: usize = 6;

/// Microseconds in a millisecond, and in a whole note at one beat per minute.
const MICROS_PER_MILLI: f64 = 1_000.0;
const WHOLE_NOTE_US: f64 = 240_000_000.0;

/// What a perfect run of one note is worth.
const MAX_NOTE_EX: f64 = 2.0;

/// Where the bars of a chart begin, in microseconds, and where the last one ends.
///
/// The last bar is taken to be as long as the one before it: a chart says where a bar begins and not
/// how the last of them ends.
pub(crate) fn bar_lines(model: &Model) -> Vec<i64> {
    let mut bars: Vec<i64> = model.timelines.iter().filter(|line| line.section_line).map(|line| line.time_us).collect();
    bars.dedup();
    if let [.., before, last] = bars[..]
        && model.timelines.last().is_some_and(|line| line.time_us > last)
    {
        bars.push(last + (last - before));
    }
    bars
}

/// A run of whole bars: from the beginning of `first` to the end of `last`, both counted from
/// nought as a chart counts its measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BarRange {
    pub(crate) first: usize,
    pub(crate) last: usize,
}

impl BarRange {
    /// The bars nearest to a part of a chart from `start_us` to `end_us`, never fewer than one, or
    /// `None` for a chart with no whole bar in it.
    pub(crate) fn nearest(bars: &[i64], start_us: i64, end_us: i64) -> Option<BarRange> {
        let nearest = |at_us: i64, among: std::ops::Range<usize>| among.min_by_key(|index| (bars[*index] - at_us).unsigned_abs());
        let first = nearest(start_us, 0..bars.len().checked_sub(1)?)?;
        let end = nearest(end_us, first + 1..bars.len())?;
        Some(BarRange { first, last: end - 1 })
    }
}

/// The part of a chart a loop repeats and how often.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PracticeLoop {
    pub(crate) bars: BarRange,
    pub(crate) start_us: i64,
    /// How long one time through is.
    pub(crate) length_us: i64,
    pub(crate) passes: i64,
}

impl PracticeLoop {
    /// The loop over `range` of a chart whose bars begin at `bars`, as often as [`LONGEST_US`] has
    /// room for.
    pub(crate) fn over(bars: &[i64], range: BarRange) -> PracticeLoop {
        let (start_us, end_us) = (bars[range.first], bars[range.last + 1]);
        let length_us = (end_us - start_us).max(1);
        PracticeLoop { bars: range, start_us, length_us, passes: (LONGEST_US / length_us).max(1) }
    }

    /// The same loop repeated no oftener than [`MOST_ROWS`] has room for when once through it is
    /// `rows` rows of the chart.
    pub(crate) fn held_to_rows(self, rows: usize) -> PracticeLoop {
        let room = (MOST_ROWS / rows.max(1)).max(1) as i64;
        PracticeLoop { passes: self.passes.min(room), ..self }
    }

    /// Where the last time through ends.
    pub(crate) fn end_us(&self) -> i64 {
        self.start_us + self.length_us * self.passes
    }

    /// Where the time through numbered `pass`, from nought, begins.
    pub(crate) fn pass_start_us(&self, pass: i64) -> i64 {
        self.start_us + self.length_us * pass
    }

    /// Which time through the moment `at_us` is in.
    pub(crate) fn pass_at(&self, at_us: i64) -> i64 {
        ((at_us - self.start_us).max(0) / self.length_us).min(self.passes - 1)
    }

    /// How far through its bars the moment `at_us` is, from nothing (0) to all of them (1).
    pub(crate) fn progress(&self, at_us: i64) -> f32 {
        let into = at_us - self.pass_start_us(self.pass_at(at_us));
        (into as f64 / self.length_us as f64).clamp(0.0, 1.0) as f32
    }
}

/// How far into a chart, in measures of four beats, the moment `at_us` is: as far as the row before
/// it and on from there at that row's tempo, once any stop on it is over.
fn section_at(timelines: &[TimeLine], at_us: Micros) -> f64 {
    let Some(before) = timelines.iter().rev().find(|line| line.time_us <= at_us) else {
        return 0.0;
    };
    let moved_us = (at_us - before.time_us - before.stop_us).max(0);
    before.section + moved_us as f64 * before.bpm / WHOLE_NOTE_US
}

/// Move `note`, and the sounds layered under it, `later_us` and `further` measures on.
fn move_on(note: &mut Note, later_us: i64, further: f64) {
    note.time_us += later_us;
    note.section += further;
    note.layered.iter_mut().for_each(|layer| move_on(layer, later_us, further));
}

/// `part`, which is once through `looped` cut out of `whole` and laid out as it is to be played,
/// written out as many times as it is played.
///
/// TOTAL is written out with it: a gauge gains by the note what TOTAL leaves for each, and a part
/// played ten times over is worth ten times the part.
pub(crate) fn written_out(part: Model, whole: &Model, looped: &PracticeLoop) -> Model {
    let (from, to) = (section_at(&whole.timelines, looped.start_us), section_at(&whole.timelines, looped.start_us + looped.length_us));
    let moved = |line: &TimeLine, pass: i64| {
        let (later_us, further) = (looped.length_us * pass, (to - from) * pass as f64);
        let mut line = line.clone();
        line.time_us += later_us;
        line.section += further;
        line.notes.iter_mut().chain(&mut line.hidden).flatten().chain(&mut line.bgnotes).for_each(|note| move_on(note, later_us, further));
        line
    };
    let timelines = (0..looped.passes).flat_map(|pass| part.timelines.iter().map(move |line| moved(line, pass))).collect();
    let mut written = part;
    written.meta.total *= looped.passes as f64;
    written.timelines = timelines;
    written
}

/// A sound of the accompaniment that began before the part and may still be sounding where it
/// begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CarriedSound {
    pub(crate) wav: u32,
    /// How far into the sound the part begins.
    pub(crate) from_us: i64,
}

/// The accompaniment `whole` has begun by `at_us`: the last time each of its sounds was, since a
/// sound begun again ends the one before it.
pub(crate) fn carried_sounds(whole: &Model, at_us: Micros) -> Vec<CarriedSound> {
    let before = whole.timelines.iter().take_while(|line| line.time_us < at_us);
    let begun: BTreeMap<u32, i64> =
        before.flat_map(|line| line.bgnotes.iter().map(|note| (note.wav, line.time_us))).filter_map(|(wav, at)| Some((u32::try_from(wav).ok()?, at))).collect();
    begun.into_iter().map(|(wav, began_us)| CarriedSound { wav, from_us: at_us - began_us }).collect()
}

/// How one time through the part went.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct PassTally {
    /// How many notes were hit, and the sum of their timing errors and of the squares of those, in
    /// milliseconds, early positive.
    hits: u32,
    sum_ms: f64,
    squares: f64,
    ex: u32,
    /// How many notes were judged, let go or hit.
    notes: u32,
    /// Bads, notes let go and presses at no note.
    pub(crate) breaks: u32,
}

impl PassTally {
    fn count(&mut self, given: &JudgedNote) {
        if given.judge != Judge::Miss {
            self.notes += 1;
        }
        if given.judge as usize >= Judge::Bad as usize {
            self.breaks += 1;
        }
        self.ex += judgment_ex(given.judge);
        if (given.judge as usize) < Judge::Poor as usize {
            let off_ms = given.delta_us as f64 / MICROS_PER_MILLI;
            self.hits += 1;
            self.sum_ms += off_ms;
            self.squares += off_ms * off_ms;
        }
    }

    /// The mean timing error in milliseconds, early positive, once a note was hit.
    pub(crate) fn average_ms(&self) -> Option<f64> {
        (self.hits > 0).then(|| self.sum_ms / f64::from(self.hits))
    }

    /// The standard deviation of the timing errors in milliseconds.
    pub(crate) fn spread_ms(&self) -> Option<f64> {
        let average = self.average_ms()?;
        Some((self.squares / f64::from(self.hits) - average * average).max(0.0).sqrt())
    }

    /// The share of the EX score the notes judged so far were worth, from nothing to one.
    pub(crate) fn rate(&self) -> Option<f64> {
        (self.notes > 0).then(|| f64::from(self.ex) / (f64::from(self.notes) * MAX_NOTE_EX))
    }
}

/// A loop being played: how each time through has gone, what of the accompaniment is to be put back
/// at the head of each, and how far that has been booked.
#[derive(Debug, Clone)]
pub(crate) struct LoopRun {
    pub(crate) looped: PracticeLoop,
    carried: Vec<CarriedSound>,
    /// The first time through whose head has not been booked.
    unbooked: i64,
    /// How many of the run's judgements have been counted.
    counted: usize,
    /// Every time through so far, the one being played last.
    passes: Vec<PassTally>,
}

impl LoopRun {
    pub(crate) fn new(looped: PracticeLoop, carried: Vec<CarriedSound>) -> LoopRun {
        LoopRun { looped, carried, unbooked: 0, counted: 0, passes: vec![PassTally::default()] }
    }

    pub(crate) fn carried(&self) -> &[CarriedSound] {
        &self.carried
    }

    /// The head of the next time through, once `booked_to_us` has reached it: what is booked up to it
    /// has to be booked before the jump there is. Each is answered once.
    pub(crate) fn next_head(&mut self, booked_to_us: i64) -> Option<i64> {
        let head_us = self.looped.pass_start_us(self.unbooked);
        if self.unbooked >= self.looped.passes || head_us > booked_to_us {
            return None;
        }
        self.unbooked += 1;
        Some(head_us)
    }

    /// Count what `judged`, every judgement of the run so far, has gained since the last call. A
    /// judgement belongs to the time through its note is in, so a note let go at the end of one is not
    /// charged to the next.
    pub(crate) fn follow(&mut self, judged: &[JudgedNote], now_us: i64) {
        let reached = self.looped.pass_at(now_us) as usize;
        if self.passes.len() <= reached {
            self.passes.resize(reached + 1, PassTally::default());
        }
        for given in judged.get(self.counted..).unwrap_or_default() {
            let pass = (self.looped.pass_at(given.note_us) as usize).min(self.passes.len() - 1);
            self.passes[pass].count(given);
        }
        self.counted = judged.len();
    }

    /// Which time through is being played, counted from one, and how it is going.
    pub(crate) fn current(&self) -> (usize, PassTally) {
        (self.passes.len(), self.passes.last().copied().unwrap_or_default())
    }

    /// The latest finished times through with their numbers, oldest first.
    pub(crate) fn finished(&self) -> impl Iterator<Item = (usize, PassTally)> + '_ {
        let done = self.passes.len() - 1;
        (done.saturating_sub(PASSES_SHOWN)..done).map(|index| (index + 1, self.passes[index]))
    }
}

#[cfg(test)]
mod tests;
