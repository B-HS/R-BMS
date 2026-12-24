//! The bests brought over from another player's score database.
//!
//! They are kept in a table of their own (`imported_score`) and folded into a chart's bests only when
//! those are read. They are nobody's play here: no day, no history, no replay and no judgement by
//! this build stands behind them. So the history and the daily statistics do not have them, a score
//! server is never sent them, a refold of the bests from the plays does not lose them, and taking
//! them out again leaves the player's own records as they were.
//!
//! A best of LR2's was judged by LR2's rule, and is compared with the runs of that rule alone, as a run
//! judged by it here is ([`crate::record_key`]). beatoraja's rule is this application's own.

use rusqlite::{Connection, Row, params};

use super::rows::JUDGE_COLUMNS;
use super::schema::MODE_UNKNOWN;
use super::{BestScore, CLEAR_FAILED_ID, EX_WEIGHT_PGREAT, JudgeCounts, ScoreDb, ScoreDbError, UNSET_MINIMUM};
use crate::{RecordLamp, SCORE_LN_MODE_FROM_CHART, SCORE_RULE_VERSION, is_lr2_record_key, ln_mode_of_record_key, record_key};

/// Whose score database a best came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImportSource {
    Lr2,
    Beatoraja,
}

impl ImportSource {
    /// The program's name.
    pub fn name(self) -> &'static str {
        match self {
            ImportSource::Lr2 => "LR2",
            ImportSource::Beatoraja => "beatoraja",
        }
    }

    fn of_name(name: &str) -> Option<ImportSource> {
        [ImportSource::Lr2, ImportSource::Beatoraja].into_iter().find(|source| source.name() == name)
    }
}

/// The bests another program kept of one chart. Its lamp, its score, its combo and its fewest BAD and
/// POOR may each be of another play.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportedBest {
    pub source: ImportSource,
    /// The chart's MD5 in lower case, as [`BestScore::chart_key`] holds it.
    pub chart_key: String,
    /// Play mode id, or [`MODE_UNKNOWN`] when the program did not say and the library has no such
    /// chart.
    pub mode: i32,
    /// The LN MODE it was judged under. LN also stands for a chart that states its own flavour, since
    /// neither program tells the two apart.
    pub ln_mode: String,
    pub clear: u8,
    pub judge: JudgeCounts,
    pub notes: u32,
    pub combo: u32,
    /// [`UNSET_MINIMUM`] when there is none.
    pub minbp: i64,
    pub playcount: u32,
    pub clearcount: u32,
    /// Epoch second of the best, or 0 when the program did not say.
    pub date: i64,
}

/// What an import did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    /// Charts nothing had been brought over of.
    pub added: usize,
    /// Charts whose bests brought over before were bettered.
    pub bettered: usize,
    /// Charts that had nothing better.
    pub unchanged: usize,
}

const COLUMNS: &str = "source, chart_key, mode, ln_mode, clear, epg, lpg, egr, lgr, egd, lgd, ebd, lbd, epr, lpr, ems, lms, \
     notes, combo, minbp, playcount, clearcount, date";

impl ImportedBest {
    /// Whether anything was played: both programs also keep rows for charts that were only looked at.
    pub(super) fn was_played(&self) -> bool {
        self.clear >= CLEAR_FAILED_ID || self.judge.total() > 0
    }

    pub fn ex_score(&self) -> u32 {
        self.judge.ex_score()
    }

    /// The most EX the chart has.
    pub fn max_ex(&self) -> u32 {
        self.notes * EX_WEIGHT_PGREAT
    }

    /// The fewest BAD and POOR, when there is any.
    pub fn bad_poors(&self) -> Option<u32> {
        u32::try_from(self.minbp).ok().filter(|_| self.minbp < UNSET_MINIMUM)
    }

    /// The lamp as bests are compared. Neither program grades an assisted clear.
    pub fn lamp(&self) -> RecordLamp {
        RecordLamp { clear: self.clear, assist_grade: crate::ASSIST_GRADE_NONE }
    }

    /// Whether a run kept under `key` ([`record_key`]) is compared with it.
    pub fn is_comparable(&self, key: &str) -> bool {
        let ln_mode = ln_mode_of_record_key(key);
        let same_notes = ln_mode == self.ln_mode || (ln_mode == SCORE_LN_MODE_FROM_CHART && self.ln_mode == LONG_NOTE);
        is_lr2_record_key(key) == (self.source == ImportSource::Lr2) && same_notes
    }

    /// The best of the two in everything, the counts with the score they make.
    fn bettered_by(&self, other: &ImportedBest) -> ImportedBest {
        let scored = if other.ex_score() > self.ex_score() { other } else { self };
        ImportedBest {
            source: self.source,
            chart_key: self.chart_key.clone(),
            mode: if other.mode == MODE_UNKNOWN { self.mode } else { other.mode },
            ln_mode: self.ln_mode.clone(),
            clear: self.clear.max(other.clear),
            judge: scored.judge,
            notes: scored.notes,
            combo: self.combo.max(other.combo),
            minbp: self.minbp.min(other.minbp),
            playcount: self.playcount.max(other.playcount),
            clearcount: self.clearcount.max(other.clearcount),
            date: self.date.max(other.date),
        }
    }

    /// Folds it into `best`, which it is comparable with. The replay and the options stay those of the
    /// player's own run only while the score is.
    fn fold_into(&self, best: &mut BestScore) {
        best.clear = best.clear.max(self.clear);
        if best.clear > crate::LIGHT_ASSIST_CLEAR_ID {
            best.assist_grade = crate::ASSIST_GRADE_NONE;
        }
        if self.ex_score() > best.ex_score() {
            best.judge = self.judge;
            best.notes = self.notes;
            best.replay_file = None;
            best.rule_version = SCORE_RULE_VERSION;
        }
        best.combo = best.combo.max(self.combo);
        best.minbp = best.minbp.min(self.minbp);
        best.playcount += self.playcount;
        best.clearcount += self.clearcount;
        best.date = best.date.max(self.date);
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Option<ImportedBest>> {
        let Some(source) = ImportSource::of_name(&row.get::<_, String>("source")?) else {
            return Ok(None);
        };
        Ok(Some(ImportedBest {
            source,
            chart_key: row.get("chart_key")?,
            mode: row.get("mode")?,
            ln_mode: row.get("ln_mode")?,
            clear: row.get("clear")?,
            judge: JudgeCounts::from_row(row)?,
            notes: row.get("notes")?,
            combo: row.get("combo")?,
            minbp: row.get("minbp")?,
            playcount: row.get("playcount")?,
            clearcount: row.get("clearcount")?,
            date: row.get("date")?,
        }))
    }
}

/// The LN MODE of plain long notes.
const LONG_NOTE: &str = "LN";

/// The bests brought over of the chart `chart_key`, of play mode `mode` or of one that is not known.
fn read_for_chart(conn: &Connection, chart_key: &str, mode: i32) -> Result<Vec<ImportedBest>, ScoreDbError> {
    let sql = format!("SELECT {COLUMNS} FROM imported_score WHERE chart_key = ?1 AND mode IN (?2, ?3)");
    let mut rows = conn.prepare(&sql)?;
    let read = rows.query_map(params![chart_key, mode, MODE_UNKNOWN], ImportedBest::from_row)?;
    Ok(read.filter_map(Result::transpose).collect::<rusqlite::Result<Vec<_>>>()?)
}

/// Folds what was brought over of the chart into its own rows of play mode `mode`, each into the row it
/// is compared within, or into one of its own when the chart was never played that way here.
pub(super) fn fold_imported(conn: &Connection, chart_key: &str, mode: i32, mut own: Vec<BestScore>) -> Result<Vec<BestScore>, ScoreDbError> {
    for imported in read_for_chart(conn, chart_key, mode)? {
        match own.iter_mut().find(|best| imported.is_comparable(&best.ln_mode)) {
            Some(best) => imported.fold_into(best),
            None => {
                let key = record_key(imported.source == ImportSource::Lr2, &imported.ln_mode);
                let mut best = BestScore { md5: chart_key.to_owned(), ..BestScore::empty(chart_key, mode, &key) };
                imported.fold_into(&mut best);
                own.push(best);
            }
        }
    }
    Ok(own)
}

impl ScoreDb {
    /// Keeps `bests`, all of one source, each folded with what was brought over of its chart from there
    /// before. So the same database can be brought over again after more plays, and once more by mistake.
    pub fn import_bests(&mut self, bests: &[ImportedBest]) -> Result<ImportReport, ScoreDbError> {
        let tx = self.conn.transaction()?;
        let mut report = ImportReport::default();
        {
            let sql = format!("SELECT {COLUMNS} FROM imported_score WHERE source = ?1 AND chart_key = ?2 AND ln_mode = ?3");
            let mut find = tx.prepare(&sql)?;
            let judge = JUDGE_COLUMNS.iter().enumerate().map(|(index, _)| format!("?{}", index + 12)).collect::<Vec<_>>().join(", ");
            let mut keep = tx.prepare(&format!(
                "INSERT OR REPLACE INTO imported_score(source, chart_key, ln_mode, mode, clear, notes, combo, minbp, playcount, clearcount, date, {}) \
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, {judge})",
                JUDGE_COLUMNS.join(", ")
            ))?;
            for best in bests {
                let mut found = find.query(params![best.source.name(), best.chart_key, best.ln_mode])?;
                let before = found.next()?.map(ImportedBest::from_row).transpose()?.flatten();
                let after = before.as_ref().map_or_else(|| best.clone(), |before| before.bettered_by(best));
                match &before {
                    None => report.added += 1,
                    Some(before) if *before == after => {
                        report.unchanged += 1;
                        continue;
                    }
                    Some(_) => report.bettered += 1,
                }
                let counts = after.judge.columns();
                let mut values: Vec<&dyn rusqlite::ToSql> = Vec::new();
                let source = after.source.name();
                values.extend([&source as &dyn rusqlite::ToSql, &after.chart_key, &after.ln_mode, &after.mode, &after.clear, &after.notes]);
                values.extend([&after.combo as &dyn rusqlite::ToSql, &after.minbp, &after.playcount, &after.clearcount, &after.date]);
                values.extend(counts.iter().map(|count| count as &dyn rusqlite::ToSql));
                keep.execute(&values[..])?;
            }
        }
        tx.commit()?;
        Ok(report)
    }

    /// Every best that was brought over.
    pub fn imported_bests(&self) -> Result<Vec<ImportedBest>, ScoreDbError> {
        let mut rows = self.conn.prepare(&format!("SELECT {COLUMNS} FROM imported_score"))?;
        let read = rows.query_map([], ImportedBest::from_row)?;
        Ok(read.filter_map(Result::transpose).collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Takes every best that was brought over out again, answering how many there were. The player's own
    /// records are not touched.
    pub fn forget_imported(&mut self) -> Result<usize, ScoreDbError> {
        Ok(self.conn.execute("DELETE FROM imported_score", [])?)
    }
}
