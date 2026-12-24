//! What a stretch of play came to -- a day of it, as the caller has a day: how much was played, and
//! which charts stand higher after it than before.
//!
//! It is read off `scorelog` rather than off `player_stat`, whose days are UTC's and tell nothing of a
//! chart. A lamp and an EX rise by the rules bests are kept by ([`super::merge_best`]): a run that may
//! set no best raises a lamp all the same, and a best brought over from another program before the
//! stretch began stands with the player's own.

use std::collections::HashMap;

use rusqlite::params;

use super::imported::ImportedBest;
use super::rows::{LOG_COLUMNS, log_from_row};
use super::{CLEAR_FAILED_ID, JUDGE_BAD, PlayLog, ScoreDb, ScoreDbError};
use crate::RecordLamp;

/// Where a chart stands: its best lamp and its best EX, each maybe of another run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Standing {
    pub lamp: RecordLamp,
    pub ex: u32,
}

impl Standing {
    fn with_play(self, play: &PlayLog) -> Standing {
        let sets_best = crate::sets_best(play.assist, play.rule_version);
        let raises_lamp = sets_best || !crate::is_stale_rule_version(play.rule_version);
        Standing {
            lamp: if raises_lamp { self.lamp.max(play.lamp()) } else { self.lamp },
            ex: if sets_best { self.ex.max(play.judge.ex_score()) } else { self.ex },
        }
    }

    fn with_imported(self, best: &ImportedBest) -> Standing {
        Standing { lamp: self.lamp.max(best.lamp()), ex: self.ex.max(best.ex_score()) }
    }
}

/// A chart played in the stretch, in one play mode and long-note flavour.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayedChart {
    pub chart_key: String,
    pub title: String,
    pub mode: i32,
    pub ln_mode: String,
    /// Where it stood when the stretch began: `None` when it had never been played.
    pub before: Option<Standing>,
    pub after: Standing,
    /// Epoch second it was last played in the stretch.
    pub last_played: i64,
}

impl PlayedChart {
    /// The lamp it had and the one it has now, when that is a higher one and a clear.
    pub fn lamp_raised(&self) -> Option<(RecordLamp, RecordLamp)> {
        let before = self.before.unwrap_or_default().lamp;
        (self.after.lamp > before && self.after.lamp.clear > CLEAR_FAILED_ID).then_some((before, self.after.lamp))
    }

    /// How much EX it gained and the EX it has now. What it had is `None` for a chart that had no score.
    pub fn score_raised(&self) -> Option<(Option<u32>, u32)> {
        let before = self.before.map(|standing| standing.ex).filter(|ex| *ex > 0);
        (self.after.ex > before.unwrap_or_default()).then_some((before, self.after.ex))
    }
}

/// What a stretch of play came to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayedStretch {
    pub plays: u32,
    pub clears: u32,
    /// Notes that were hit: PGREAT to BAD, as the reference counts what a player has played.
    pub notes: u64,
    pub playtime_ms: i64,
    /// The charts, the one played last first.
    pub charts: Vec<PlayedChart>,
}

impl ScoreDb {
    /// What was played from the epoch second `from` up to but not at `to`.
    pub fn played_between(&self, from: i64, to: i64) -> Result<PlayedStretch, ScoreDbError> {
        let sql = format!(
            "SELECT {LOG_COLUMNS} FROM scorelog WHERE date < ?2 AND chart_key IN (SELECT chart_key FROM scorelog WHERE date >= ?1 AND date < ?2) \
             ORDER BY date ASC, id ASC"
        );
        let mut rows = self.conn.prepare(&sql)?;
        let mut stretch = PlayedStretch::default();
        let mut places: HashMap<(String, i32, String), usize> = HashMap::new();
        let mut charts: Vec<PlayedChart> = Vec::new();
        for play in rows.query_map(params![from, to], log_from_row)? {
            let play = play?;
            let place = *places.entry((play.chart_key.clone(), play.mode, play.ln_mode.clone())).or_insert_with(|| {
                charts.push(PlayedChart {
                    chart_key: play.chart_key.clone(),
                    title: String::new(),
                    mode: play.mode,
                    ln_mode: play.ln_mode.clone(),
                    before: None,
                    after: Standing::default(),
                    last_played: i64::MIN,
                });
                charts.len() - 1
            });
            let chart = &mut charts[place];
            if !play.title.is_empty() {
                chart.title.clone_from(&play.title);
            }
            chart.after = chart.after.with_play(&play);
            if play.date < from {
                chart.before = Some(chart.after);
                continue;
            }
            chart.last_played = play.date;
            stretch.plays += 1;
            stretch.clears += u32::from(play.clear > CLEAR_FAILED_ID);
            stretch.notes += (0..=JUDGE_BAD).map(|tier| u64::from(play.judge.tier(tier))).sum::<u64>();
            stretch.playtime_ms += play.playtime_ms;
        }
        charts.retain(|chart| chart.last_played >= from);
        for best in self.imported_bests()?.iter().filter(|best| best.date < from) {
            for chart in charts.iter_mut().filter(|chart| chart.chart_key == best.chart_key && best.is_comparable(&chart.ln_mode)) {
                chart.before = Some(chart.before.unwrap_or_default().with_imported(best));
                chart.after = chart.after.with_imported(best);
            }
        }
        charts.sort_by_key(|chart| std::cmp::Reverse(chart.last_played));
        stretch.charts = charts;
        Ok(stretch)
    }

    /// The epoch second of the last play before `at`.
    pub fn last_play_before(&self, at: i64) -> Result<Option<i64>, ScoreDbError> {
        Ok(self.conn.query_row("SELECT MAX(date) FROM scorelog WHERE date < ?1", params![at], |row| row.get(0))?)
    }

    /// The epoch second of the first play at `at` or after it.
    pub fn first_play_from(&self, at: i64) -> Result<Option<i64>, ScoreDbError> {
        Ok(self.conn.query_row("SELECT MIN(date) FROM scorelog WHERE date >= ?1", params![at], |row| row.get(0))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SCORE_RULE_VERSION;
    use crate::scoredb::{ImportSource, JUDGE_TIER_COUNT, JudgeCounts, UNSET_MINIMUM};

    const DAY: i64 = 86_400;
    const EASY: u8 = 4;
    const CLEAR: u8 = 5;
    const HARD: u8 = 6;

    fn play(chart: &str, date: i64, clear: u8, great: u32) -> PlayLog {
        let mut counts = [0; JUDGE_TIER_COUNT];
        counts[super::super::JUDGE_GREAT] = great;
        counts[super::super::JUDGE_POOR] = 3;
        PlayLog {
            chart_key: chart.into(),
            md5: chart.into(),
            title: chart.to_uppercase(),
            mode: 7,
            ln_mode: "CHART".into(),
            clear,
            judge: JudgeCounts::all_late(counts),
            notes: 1_000,
            playtime_ms: 60_000,
            date,
            rule_version: SCORE_RULE_VERSION,
            ..PlayLog::default()
        }
    }

    fn db_of(plays: &[PlayLog]) -> ScoreDb {
        let mut db = ScoreDb::open_in_memory().expect("a database in memory");
        db.migrate().expect("the tables are made");
        for play in plays {
            db.record_play(play, crate::sets_best(play.assist, play.rule_version)).expect("the play is kept");
        }
        db
    }

    fn lamp(clear: u8) -> RecordLamp {
        RecordLamp { clear, assist_grade: crate::ASSIST_GRADE_NONE }
    }

    #[test]
    fn a_day_counts_its_own_plays_and_compares_each_chart_with_what_it_was_before() {
        let db = db_of(&[
            play("a", DAY - 1, EASY, 500),
            play("b", DAY - 5, HARD, 800),
            play("a", DAY, CLEAR_FAILED_ID, 450),
            play("a", DAY + 10, HARD, 520),
            play("b", DAY + 20, CLEAR, 700),
            play("new", DAY + 30, CLEAR_FAILED_ID, 100),
            play("a", 2 * DAY, HARD, 900),
        ]);
        let day = db.played_between(DAY, 2 * DAY).expect("the day is read");
        assert_eq!((day.plays, day.clears, day.notes, day.playtime_ms), (4, 2, 450 + 520 + 700 + 100, 240_000));
        assert_eq!(day.charts.iter().map(|chart| chart.title.as_str()).collect::<Vec<_>>(), ["NEW", "B", "A"], "the last played first");

        let of = |title: &str| day.charts.iter().find(|chart| chart.title == title).expect("the chart was played");
        assert_eq!((of("A").lamp_raised(), of("A").score_raised()), (Some((lamp(EASY), lamp(HARD))), Some((Some(500), 520))));
        assert_eq!((of("B").lamp_raised(), of("B").score_raised()), (None, None), "a day worse than the best raises nothing");
        assert_eq!((of("NEW").lamp_raised(), of("NEW").score_raised()), (None, Some((None, 100))), "a first failure is a first score and no lamp");
        assert_eq!(db.played_between(5 * DAY, 6 * DAY).expect("an empty day"), PlayedStretch::default());
    }

    #[test]
    fn a_run_that_may_set_no_best_raises_the_lamp_and_not_the_score() {
        let judged_wide = PlayLog { assist: 2, ..play("a", DAY + 1, CLEAR, 900) };
        let db = db_of(&[play("a", DAY - 1, EASY, 500), judged_wide]);
        let day = db.played_between(DAY, 2 * DAY).expect("the day is read");
        assert_eq!(day.charts[0].lamp_raised(), Some((lamp(EASY), lamp(CLEAR))));
        assert_eq!(day.charts[0].score_raised(), None);
        let best = db.best("a", 7).expect("the best is read").expect("the chart has one");
        assert_eq!((best.lamp(), best.ex_score()), (day.charts[0].after.lamp, day.charts[0].after.ex), "the day says what the bests say");
    }

    #[test]
    fn a_best_brought_over_from_another_program_stands_before_the_day() {
        let mut db = db_of(&[play("a", DAY + 1, CLEAR, 600)]);
        let mut counts = [0; JUDGE_TIER_COUNT];
        counts[super::super::JUDGE_GREAT] = 550;
        let brought = ImportedBest {
            source: ImportSource::Beatoraja,
            chart_key: "a".into(),
            mode: 7,
            ln_mode: "LN".into(),
            clear: HARD,
            judge: JudgeCounts::all_late(counts),
            notes: 1_000,
            combo: 0,
            minbp: UNSET_MINIMUM,
            playcount: 1,
            clearcount: 1,
            date: DAY - 100,
        };
        db.import_bests(&[brought]).expect("the best is brought over");
        let day = db.played_between(DAY, 2 * DAY).expect("the day is read");
        assert_eq!((day.charts[0].lamp_raised(), day.charts[0].score_raised()), (None, Some((Some(550), 600))));
        assert_eq!(day.plays, 1, "a best brought over is no play of the day");
    }

    #[test]
    fn the_nearest_plays_on_either_side_are_found() {
        let db = db_of(&[play("a", DAY, EASY, 1), play("a", 3 * DAY, EASY, 1)]);
        assert_eq!((db.last_play_before(DAY).expect("read"), db.last_play_before(DAY + 1).expect("read")), (None, Some(DAY)));
        assert_eq!((db.first_play_from(DAY + 1).expect("read"), db.first_play_from(3 * DAY + 1).expect("read")), (Some(3 * DAY), None));
    }
}
