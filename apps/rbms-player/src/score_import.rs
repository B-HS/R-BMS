//! Bringing the lamps and scores of LR2 or beatoraja over, from the IMPORT SCORES row of the settings
//! screen.
//!
//! The player picks the program's score database. A worker reads it, looks its charts up and keeps
//! their bests ([`ScoreDb::import_bests`]) through a connection of its own, so the screen keeps drawing
//! over a database of tens of thousands of charts; the book the screens read is given the result when
//! it is done. What is brought over counts among a chart's bests and is no play: it is not in the
//! history, and no score server is sent it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use rbms_store::scoredb::{ForeignScoreError, ImportReport, ImportSource, ImportedBest, KnownChart, ScoreDb, ScoreDbError, read_foreign_scores};

use crate::AppShared;
use crate::library::open_song_db;
use crate::notify::{Level, notify_text};
use crate::scoredb_store::score_paths;
use crate::text::notices::NoticeText;

/// What an import brought.
struct Brought {
    source: ImportSource,
    report: ImportReport,
    /// Scores of charts nothing told the MD5 of.
    unnamed: usize,
    /// Every best brought over so far, for the book.
    bests: Vec<ImportedBest>,
}

/// Why an import brought nothing.
enum ImportFailure {
    Read(ForeignScoreError),
    Keep(ScoreDbError),
}

/// An import that is running.
pub(crate) struct ScoreImport {
    answer: Receiver<Result<Brought, ImportFailure>>,
}

/// The charts of the library by their MD5 and by their SHA-256.
fn known_charts(song_db: &Path) -> HashMap<String, KnownChart> {
    let songs = open_song_db(song_db).and_then(|db| db.all_songs().ok()).unwrap_or_default();
    let mut known = HashMap::with_capacity(songs.len() * 2);
    for song in songs {
        let chart = KnownChart { md5: song.md5.to_ascii_lowercase(), mode: song.mode };
        known.insert(song.sha256.to_ascii_lowercase(), chart.clone());
        known.insert(chart.md5.clone(), chart);
    }
    known.remove("");
    known
}

fn bring_over(from: &Path, song_db: &Path, score_db: &Path) -> Result<Brought, ImportFailure> {
    let read = read_foreign_scores(from, &known_charts(song_db)).map_err(ImportFailure::Read)?;
    let mut db = ScoreDb::open(score_db).map_err(ImportFailure::Keep)?;
    let report = db.import_bests(&read.bests).map_err(ImportFailure::Keep)?;
    let bests = db.imported_bests().map_err(ImportFailure::Keep)?;
    Ok(Brought { source: read.source, report, unnamed: read.unnamed, bests })
}

impl AppShared {
    /// Begins to bring over the scores in the database at `from`. One import runs at a time, and none
    /// without a score database to keep them in.
    pub(crate) fn start_score_import(&mut self, from: PathBuf) {
        if self.score_import.is_some() {
            return;
        }
        if self.scoredb.is_none() {
            notify_text(Level::Error, NoticeText::ScoresNotKept, &[&self.settings_path.display()]);
            return;
        }
        let song_db = crate::songdb_path(&self.settings_path);
        let (score_db, _, _) = score_paths(self.settings_path.parent().unwrap_or(Path::new(".")));
        let (tx, answer) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(bring_over(&from, &song_db, &score_db));
        });
        self.score_import = Some(ScoreImport { answer });
        notify_text(Level::Info, NoticeText::ScoresBeingImported, &[]);
    }

    /// Takes the answer of a running import and says what it brought. Called once a frame.
    pub(crate) fn poll_score_import(&mut self) {
        let Some(import) = self.score_import.take() else {
            return;
        };
        match import.answer.try_recv() {
            Err(TryRecvError::Empty) => self.score_import = Some(import),
            Err(TryRecvError::Disconnected) => {}
            Ok(Ok(brought)) => {
                let ImportReport { added, bettered, unchanged } = brought.report;
                notify_text(Level::Info, NoticeText::ScoresImported, &[&brought.source.name(), &added, &bettered, &unchanged]);
                if brought.unnamed > 0 {
                    notify_text(Level::Warn, NoticeText::ScoresOfUnknownCharts, &[&brought.unnamed]);
                }
                self.show_imported(brought.bests);
            }
            Ok(Err(ImportFailure::Read(ForeignScoreError::InUse))) => notify_text(Level::Warn, NoticeText::ScoresInUse, &[]),
            Ok(Err(ImportFailure::Read(ForeignScoreError::NotScores))) => notify_text(Level::Warn, NoticeText::ScoresNotRecognised, &[]),
            Ok(Err(ImportFailure::Read(ForeignScoreError::Sqlite(error)))) => notify_text(Level::Error, NoticeText::ScoresNotRead, &[&error]),
            Ok(Err(ImportFailure::Keep(error))) => notify_text(Level::Error, NoticeText::ScoresNotKept, &[&error]),
        }
    }

    /// Takes every score that was brought over out again. The player's own records stay.
    pub(crate) fn forget_imported_scores(&mut self) {
        match self.scoredb.as_mut().map(ScoreDb::forget_imported) {
            Some(Ok(forgotten)) => {
                notify_text(Level::Info, NoticeText::ImportedScoresRemoved, &[&forgotten]);
                self.show_imported(Vec::new());
            }
            Some(Err(error)) => notify_text(Level::Error, NoticeText::ScoresNotKept, &[&error]),
            None => {}
        }
    }

    /// Gives the book the bests brought over and draws the song list afresh with them.
    fn show_imported(&mut self, bests: Vec<ImportedBest>) {
        self.scores.set_imported(bests);
        self.imported_changed = true;
        self.rebuild_select_items();
    }
}

#[cfg(test)]
mod tests;
