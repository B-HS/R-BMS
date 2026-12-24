//! What the judgement indicator of a run knows: how closely the run is being played, which decides
//! how many windows are on its scale, and the hits it still marks.
//!
//! The scale has three levels. It opens with every window on it, up to the bad one; the next ends
//! at the good one and the last at the great one. A run moves up a level by hits in a row that stay
//! well inside the scale, and back down one by judgements in a row that land off the end of it, a
//! note let go by among them. How many it takes to fall is more on a stricter chart, whose windows
//! are left more easily. A press that took no note says nothing of how the run is played and counts
//! for neither.
//!
//! The rules are the game's own, from the user's design of 2026-12-24: 15 in a row at a good or
//! better, then 25 in a row at a great or better; and 3, 5 or 7 in a row past the end.
//!
//! The drawing is the renderer's ([`rbms_render::IndicatorScale`]).

use rbms_judge::Judge;
use rbms_render::skin_render::graphs::{MARK_SHOWN_US, TIMING_JUDGE_AREAS};
use rbms_render::{IndicatorHit, IndicatorScale};

/// How many windows are on the scale at each level, first level first.
const WINDOWS_AT: [usize; 3] = [4, 3, 2];

/// What it takes to move up from each level but the last: how many hits in a row, and the worst
/// judgement that is one of them.
const CLIMB: [(u32, Judge); WINDOWS_AT.len() - 1] = [(15, Judge::Good), (25, Judge::Great)];

/// How many judgements in a row past the end of the scale move it down a level, by how wide the
/// chart's windows are: the lowest judge rank, in percent, each count is for. A chart below them all
/// is a very hard one.
const FALL_BY_RANK: [(i32, u32); 2] = [(70, 3), (50, 5)];
const FALL_ON_THE_STRICTEST: u32 = 7;

/// How long the scale takes from one level to another, in microseconds.
const ZOOM_US: i64 = 350_000;

/// The power the zoom slows down by as it arrives.
const ZOOM_EASE: i32 = 3;

/// How many hits are kept at most. More of them than this inside [`MARK_SHOWN_US`] are past telling
/// apart.
const HITS_KEPT: usize = 64;

/// The indicator of one run.
#[derive(Debug)]
pub(crate) struct JudgeIndicator {
    level: usize,
    /// How many hits in a row counted towards the next level.
    climbing: u32,
    /// How many judgements in a row landed past the end of the scale.
    falling: u32,
    /// How many of those move the scale down.
    falls_after: u32,
    /// How many windows were on the scale when it last changed, and when that was.
    zoomed_from: f32,
    zoomed_at_us: Option<i64>,
    hits: Vec<IndicatorHit>,
}

impl JudgeIndicator {
    /// The indicator of a run whose chart is judged at `judgerank` percent.
    pub(crate) fn new(judgerank: i32) -> JudgeIndicator {
        let falls_after = FALL_BY_RANK.iter().find(|(from, _)| judgerank >= *from).map_or(FALL_ON_THE_STRICTEST, |(_, count)| *count);
        JudgeIndicator {
            level: 0,
            climbing: 0,
            falling: 0,
            falls_after,
            zoomed_from: WINDOWS_AT[0] as f32,
            zoomed_at_us: None,
            hits: Vec::with_capacity(HITS_KEPT),
        }
    }

    /// Take in one judgement of `region`, given at `now_us` on the frame clock for an input
    /// `early_us` early.
    pub(crate) fn judged(&mut self, now_us: i64, region: usize, judge: Judge, early_us: i64) {
        if judge == Judge::Miss {
            return;
        }
        let judgement = judge as usize;
        if judgement < Judge::Poor as usize {
            self.hits.retain(|hit| now_us - hit.at_us < MARK_SHOWN_US);
            if self.hits.len() == HITS_KEPT {
                self.hits.remove(0);
            }
            self.hits.push(IndicatorHit { at_us: now_us, early_us, judgement, region });
        }

        let climb = CLIMB.get(self.level);
        self.climbing = if climb.is_some_and(|(_, worst)| judgement <= *worst as usize) { self.climbing + 1 } else { 0 };
        self.falling = if judgement >= WINDOWS_AT[self.level] { self.falling + 1 } else { 0 };
        if climb.is_some_and(|(count, _)| self.climbing >= *count) {
            self.move_to(self.level + 1, now_us);
        } else if self.falling >= self.falls_after && self.level > 0 {
            self.move_to(self.level - 1, now_us);
        }
    }

    /// Put the scale on another level, zooming from wherever it is.
    fn move_to(&mut self, level: usize, now_us: i64) {
        self.zoomed_from = self.shown(now_us);
        self.zoomed_at_us = Some(now_us);
        self.level = level;
        self.climbing = 0;
        self.falling = 0;
    }

    /// How many windows are on the scale at `now_us`, between two whole numbers while it zooms.
    fn shown(&self, now_us: i64) -> f32 {
        let to = WINDOWS_AT[self.level] as f32;
        let Some(since_us) = self.zoomed_at_us.map(|at_us| now_us - at_us) else {
            return to;
        };
        let left = 1.0 - (since_us as f32 / ZOOM_US as f32).clamp(0.0, 1.0);
        to + (self.zoomed_from - to) * left.powi(ZOOM_EASE)
    }

    /// Forget the hits, for a run put somewhere else in its chart. The level stays: the run is the
    /// same player's.
    pub(crate) fn seeked(&mut self) {
        self.hits.clear();
        self.climbing = 0;
        self.falling = 0;
    }

    /// What the indicator shows at `now_us`, for hits judged in the windows of `judge_area`.
    pub(crate) fn scale(&self, now_us: i64, judge_area: [[i32; 2]; TIMING_JUDGE_AREAS]) -> IndicatorScale<'_> {
        IndicatorScale { shown: self.shown(now_us), hits: &self.hits, judge_area }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A judge rank that falls after three: a normal chart's.
    const NORMAL: i32 = 75;
    const NO_WINDOWS: [[i32; 2]; TIMING_JUDGE_AREAS] = [[0; 2]; TIMING_JUDGE_AREAS];

    /// Give `indicator` the same judgement `count` times, a millisecond apart, and answer the level.
    fn give(indicator: &mut JudgeIndicator, judge: Judge, count: u32) -> usize {
        (0..count).for_each(|_| indicator.judged(0, 0, judge, 0));
        indicator.level
    }

    #[test]
    fn a_scale_opens_with_every_window_and_closes_in_as_the_run_is_played_closely() {
        let mut indicator = JudgeIndicator::new(NORMAL);
        assert_eq!(indicator.shown(0), rbms_render::skin_render::graphs::INDICATOR_WINDOWS as f32);
        assert_eq!(give(&mut indicator, Judge::Good, 14), 0);
        assert_eq!(give(&mut indicator, Judge::PerfectGreat, 1), 1, "the fifteenth good or better in a row");
        assert_eq!(give(&mut indicator, Judge::Great, 24), 1, "the hits that brought it here were counted again");
        assert_eq!(give(&mut indicator, Judge::PerfectGreat, 1), 2, "the twenty-fifth great or better in a row");
        assert_eq!(give(&mut indicator, Judge::PerfectGreat, 100), 2, "there is no level past the last");
    }

    #[test]
    fn a_hit_short_of_what_a_level_asks_starts_the_count_again() {
        let mut indicator = JudgeIndicator::new(NORMAL);
        give(&mut indicator, Judge::Great, 14);
        give(&mut indicator, Judge::Bad, 1);
        assert_eq!(give(&mut indicator, Judge::Great, 14), 0);
        assert_eq!(give(&mut indicator, Judge::Great, 1), 1);
        give(&mut indicator, Judge::Great, 24);
        give(&mut indicator, Judge::Good, 1);
        assert_eq!(give(&mut indicator, Judge::Great, 24), 1, "a good is not one of the twenty-five");
    }

    #[test]
    fn a_scale_opens_out_again_after_enough_in_a_row_past_its_end() {
        for (judgerank, falls_after) in [(125, 3), (100, 3), (NORMAL, 3), (50, 5), (25, 7)] {
            let mut indicator = JudgeIndicator::new(judgerank);
            give(&mut indicator, Judge::PerfectGreat, 40);
            assert_eq!(indicator.level, 2);
            assert_eq!(give(&mut indicator, Judge::Great, 20), 2, "a great is on the last scale");
            give(&mut indicator, Judge::Good, falls_after - 1);
            assert_eq!(give(&mut indicator, Judge::PerfectGreat, 1), 2, "at {judgerank}%, one short of the count moved it");
            assert_eq!(give(&mut indicator, Judge::Good, falls_after), 1, "at {judgerank}%");
            assert_eq!(give(&mut indicator, Judge::Good, falls_after), 1, "a good is on the middle scale");
            assert_eq!(give(&mut indicator, Judge::Poor, falls_after), 0, "a note let go by is past every end");
            assert_eq!(give(&mut indicator, Judge::Poor, 50), 0, "there is no level before the first");
        }
    }

    #[test]
    fn a_press_that_took_no_note_counts_for_nothing() {
        let mut indicator = JudgeIndicator::new(NORMAL);
        give(&mut indicator, Judge::Great, 14);
        give(&mut indicator, Judge::Miss, 10);
        assert_eq!(give(&mut indicator, Judge::Great, 1), 1, "an empty press broke the row");
        assert_eq!(indicator.hits.len(), 15, "an empty press or a note let go by is marked");
    }

    #[test]
    fn a_change_of_level_zooms_from_where_the_scale_is() {
        let mut indicator = JudgeIndicator::new(NORMAL);
        give(&mut indicator, Judge::PerfectGreat, 15);
        assert_eq!(indicator.shown(0), 4.0);
        let halfway = indicator.shown(ZOOM_US / 2);
        assert!(halfway > 3.0 && halfway < 4.0, "{halfway}");
        assert!(indicator.shown(ZOOM_US / 4) > halfway);
        assert_eq!(indicator.shown(ZOOM_US), 3.0);
        assert_eq!(indicator.shown(ZOOM_US * 10), 3.0);
        indicator.move_to(0, ZOOM_US / 2);
        assert_eq!(indicator.shown(ZOOM_US / 2), halfway, "a change in the middle of another jumps");
    }

    #[test]
    fn only_the_hits_still_on_show_are_kept_and_a_seek_clears_them() {
        let mut indicator = JudgeIndicator::new(NORMAL);
        indicator.judged(0, 1, Judge::Great, 21_000);
        indicator.judged(MARK_SHOWN_US, 0, Judge::PerfectGreat, -3_000);
        let kept = [IndicatorHit { at_us: MARK_SHOWN_US, early_us: -3_000, judgement: 0, region: 0 }];
        assert_eq!(indicator.scale(MARK_SHOWN_US, NO_WINDOWS).hits, kept);
        (0..1_000).for_each(|_| indicator.judged(MARK_SHOWN_US, 0, Judge::PerfectGreat, 0));
        assert_eq!(indicator.hits.len(), HITS_KEPT);
        let level = indicator.level;
        indicator.seeked();
        assert!(indicator.hits.is_empty());
        assert_eq!(indicator.level, level, "a seek put the scale back");
    }
}
