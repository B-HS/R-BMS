//! Reading the score database of LR2 or of beatoraja, to bring its bests over
//! ([`ScoreDb::import_bests`](super::ScoreDb::import_bests)).
//!
//! The file is another program's and is only ever read: it is opened so that SQLite takes no lock on
//! it, writes nothing beside it and trusts it not to change meanwhile. A program that is in the
//! middle of writing leaves a journal beside its database, and the answer then is to close it first.
//!
//! LR2 keeps one row for a chart, by its MD5, and names neither the mode nor the day. beatoraja keeps
//! one for a chart and each LN MODE, by its SHA-256, so its MD5 is looked up: among the charts the
//! caller knows, and in the song database beatoraja keeps some folders above the scores.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, Row};

use super::imported::{ImportSource, ImportedBest};
use super::schema::MODE_UNKNOWN;
use super::{JUDGE_TIER_COUNT, JudgeCounts, UNSET_MINIMUM};

/// The lamp each of LR2's is, by its number: not played, failed, EASY, NORMAL, HARD, FULL COMBO and
/// PERFECT (`ScoreDataImporter.importFromLR2ScoreDatabase`).
const LAMP_OF_LR2_CLEAR: [u8; 7] = [0, 1, 4, 5, 6, 8, 9];

/// The highest lamp there is, which is as high as a number out of a file is believed.
const HIGHEST_LAMP: i64 = 10;

/// How long an MD5 and a SHA-256 are written out. A longer one is a course's.
const MD5_DIGITS: usize = 32;
const SHA256_DIGITS: usize = 64;

/// The LN MODE each of beatoraja's score modes is. The ones past them are courses.
const LN_MODES: [&str; 3] = ["LN", "CN", "HCN"];

/// The song database beatoraja keeps, and how many folders above the scores it is looked for in.
const SONG_DATABASE: &str = "songdata.db";
const SONG_DATABASE_ABOVE: usize = 4;

/// What stands beside a database that is being written.
const JOURNAL_SUFFIXES: [&str; 2] = ["-journal", "-wal"];

/// Why a file's scores were not read.
#[derive(Debug, thiserror::Error)]
pub enum ForeignScoreError {
    /// It is a database of something else, or no database.
    #[error("not a score database of LR2 or beatoraja")]
    NotScores,
    /// The program it belongs to is writing to it.
    #[error("the program these scores belong to is still running")]
    InUse,
    #[error("{0}")]
    Sqlite(#[from] rusqlite::Error),
}

/// A chart as the player's own library knows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KnownChart {
    pub md5: String,
    /// Play mode id ([`super::mode_id`]).
    pub mode: i32,
}

/// What was read out of another program's score database.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForeignScores {
    pub source: ImportSource,
    pub bests: Vec<ImportedBest>,
    /// How many scores are of a chart whose MD5 nothing told, and could not be brought over.
    pub unnamed: usize,
}

/// Reads the scores in the database at `path`, whichever of the two programs' it is. `known` finds a
/// chart by its MD5 or its SHA-256, in lower case.
pub fn read_foreign_scores(path: &Path, known: &HashMap<String, KnownChart>) -> Result<ForeignScores, ForeignScoreError> {
    let conn = open_untouched(path)?;
    match source_of(&conn) {
        Some(ImportSource::Lr2) => read_lr2(&conn, known),
        Some(ImportSource::Beatoraja) => read_beatoraja(&conn, path, known),
        None => Err(ForeignScoreError::NotScores),
    }
}

/// Opens a database for reading alone, taking no lock and writing nothing beside it.
fn open_untouched(path: &Path) -> Result<Connection, ForeignScoreError> {
    let beside = |suffix: &str| {
        let mut name = path.as_os_str().to_os_string();
        name.push(suffix);
        std::fs::metadata(PathBuf::from(name)).is_ok_and(|file| file.len() > 0)
    };
    if JOURNAL_SUFFIXES.into_iter().any(beside) {
        return Err(ForeignScoreError::InUse);
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    Ok(Connection::open_with_flags(address_of(path), flags)?)
}

/// `path` as the address SQLite opens a file by when it is told something of it, every byte that
/// means something there written as its number.
pub(super) fn address_of(path: &Path) -> String {
    let path = path.to_string_lossy().replace('\\', "/");
    let mut address = String::from(if path.starts_with('/') { "file://" } else { "file:///" });
    for byte in path.bytes() {
        match byte {
            b'/' | b':' | b'.' | b'-' | b'_' => address.push(char::from(byte)),
            byte if byte.is_ascii_alphanumeric() => address.push(char::from(byte)),
            byte => address.push_str(&format!("%{byte:02X}")),
        }
    }
    address.push_str("?immutable=1");
    address
}

/// Whose scores a database holds, by the columns of its `score` table.
fn source_of(conn: &Connection) -> Option<ImportSource> {
    let mut columns = conn.prepare("SELECT name FROM pragma_table_info('score')").ok()?;
    let names = columns.query_map([], |row| row.get::<_, String>(0)).ok()?.collect::<Result<Vec<_>, _>>().ok()?;
    let has = |wanted: &[&str]| wanted.iter().all(|wanted| names.iter().any(|name| name == wanted));
    if has(&["hash", "perfect", "minbp"]) {
        Some(ImportSource::Lr2)
    } else if has(&["sha256", "mode", "epg", "minbp"]) {
        Some(ImportSource::Beatoraja)
    } else {
        None
    }
}

/// A count out of a file this application did not write: nothing for one that is missing, below
/// nothing or not a number.
fn count(row: &Row<'_>, column: &str) -> rusqlite::Result<u32> {
    Ok(number(row, column)?.and_then(|value| u32::try_from(value).ok()).unwrap_or(0))
}

fn number(row: &Row<'_>, column: &str) -> rusqlite::Result<Option<i64>> {
    Ok(match row.get_ref(column)? {
        rusqlite::types::ValueRef::Integer(value) => Some(value),
        rusqlite::types::ValueRef::Text(text) => std::str::from_utf8(text).ok().and_then(|text| text.trim().parse().ok()),
        _ => None,
    })
}

/// The fewest BAD and POOR, which both programs write a number of their own for when there is none.
fn fewest(row: &Row<'_>) -> rusqlite::Result<i64> {
    Ok(number(row, "minbp")?.filter(|value| (0..UNSET_MINIMUM).contains(value)).unwrap_or(UNSET_MINIMUM))
}

/// A chart's hash in lower case, or `None` for one that is not `digits` long: a course's, or none.
fn hash(row: &Row<'_>, column: &str, digits: usize) -> rusqlite::Result<Option<String>> {
    let text = row.get_ref(column)?.as_str_or_null().ok().flatten().map(str::to_ascii_lowercase);
    Ok(text.filter(|text| text.len() == digits && text.bytes().all(|byte| byte.is_ascii_hexdigit())))
}

fn read_lr2(conn: &Connection, known: &HashMap<String, KnownChart>) -> Result<ForeignScores, ForeignScoreError> {
    let mut rows = conn.prepare("SELECT hash, clear, perfect, great, good, bad, poor, totalnotes, maxcombo, minbp, playcount, clearcount FROM score")?;
    let read = rows.query_map([], |row| {
        let Some(md5) = hash(row, "hash", MD5_DIGITS)? else {
            return Ok(None);
        };
        let clear = usize::try_from(count(row, "clear")?).ok().and_then(|clear| LAMP_OF_LR2_CLEAR.get(clear)).copied().unwrap_or(0);
        let mut counts = [0; JUDGE_TIER_COUNT];
        for (tier, column) in ["perfect", "great", "good", "bad", "poor"].into_iter().enumerate() {
            counts[tier] = count(row, column)?;
        }
        Ok(Some(ImportedBest {
            source: ImportSource::Lr2,
            mode: known.get(&md5).map_or(MODE_UNKNOWN, |chart| chart.mode),
            chart_key: md5,
            ln_mode: LN_MODES[0].to_owned(),
            clear,
            judge: JudgeCounts::all_late(counts),
            notes: count(row, "totalnotes")?,
            combo: count(row, "maxcombo")?,
            minbp: fewest(row)?,
            playcount: count(row, "playcount")?,
            clearcount: count(row, "clearcount")?,
            date: 0,
        }))
    })?;
    let bests = read.filter_map(Result::transpose).collect::<Result<Vec<_>, _>>()?;
    Ok(ForeignScores { source: ImportSource::Lr2, bests: bests.into_iter().filter(ImportedBest::was_played).collect(), unnamed: 0 })
}

fn read_beatoraja(conn: &Connection, path: &Path, known: &HashMap<String, KnownChart>) -> Result<ForeignScores, ForeignScoreError> {
    let mut rows = conn.prepare(
        "SELECT sha256, mode, clear, epg, lpg, egr, lgr, egd, lgd, ebd, lbd, epr, lpr, ems, lms, notes, combo, minbp, playcount, clearcount, date FROM score",
    )?;
    let read = rows.query_map([], |row| {
        let Some(sha256) = hash(row, "sha256", SHA256_DIGITS)? else {
            return Ok(None);
        };
        let Some(ln_mode) = usize::try_from(count(row, "mode")?).ok().and_then(|mode| LN_MODES.get(mode)) else {
            return Ok(None);
        };
        let mut judge = JudgeCounts::default();
        for (tier, name) in ["pg", "gr", "gd", "bd", "pr", "ms"].into_iter().enumerate() {
            judge.early[tier] = count(row, &format!("e{name}"))?;
            judge.late[tier] = count(row, &format!("l{name}"))?;
        }
        Ok(Some(ImportedBest {
            source: ImportSource::Beatoraja,
            chart_key: sha256,
            mode: MODE_UNKNOWN,
            ln_mode: (*ln_mode).to_owned(),
            clear: number(row, "clear")?.unwrap_or(0).clamp(0, HIGHEST_LAMP) as u8,
            judge,
            notes: count(row, "notes")?,
            combo: count(row, "combo")?,
            minbp: fewest(row)?,
            playcount: count(row, "playcount")?,
            clearcount: count(row, "clearcount")?,
            date: number(row, "date")?.unwrap_or(0).max(0),
        }))
    })?;
    let played = read.filter_map(Result::transpose).collect::<Result<Vec<_>, _>>()?.into_iter().filter(ImportedBest::was_played).collect::<Vec<_>>();
    let theirs = if played.iter().all(|best| known.contains_key(&best.chart_key)) { HashMap::new() } else { charts_beside(path) };
    let total = played.len();
    let bests: Vec<ImportedBest> = played
        .into_iter()
        .filter_map(|best| {
            let chart = known.get(&best.chart_key).or_else(|| theirs.get(&best.chart_key))?;
            Some(ImportedBest { chart_key: chart.md5.to_ascii_lowercase(), mode: chart.mode, ..best })
        })
        .collect();
    Ok(ForeignScores { source: ImportSource::Beatoraja, unnamed: total - bests.len(), bests })
}

/// The charts of the song database beatoraja keeps above the scores at `path`, by their SHA-256.
/// None when there is no such database, or none that can be read.
fn charts_beside(path: &Path) -> HashMap<String, KnownChart> {
    let database = path.ancestors().skip(1).take(SONG_DATABASE_ABOVE).map(|folder| folder.join(SONG_DATABASE)).find(|database| database.is_file());
    database.and_then(|database| read_charts(&database).ok()).unwrap_or_default()
}

fn read_charts(database: &Path) -> Result<HashMap<String, KnownChart>, ForeignScoreError> {
    let conn = open_untouched(database)?;
    let mut rows = conn.prepare("SELECT md5, sha256, mode FROM song")?;
    let read = rows.query_map([], |row| {
        let (md5, sha256) = (hash(row, "md5", MD5_DIGITS)?, hash(row, "sha256", SHA256_DIGITS)?);
        let mode = number(row, "mode")?.and_then(|mode| i32::try_from(mode).ok()).unwrap_or(MODE_UNKNOWN);
        Ok(md5.zip(sha256).map(|(md5, sha256)| (sha256, KnownChart { md5, mode })))
    })?;
    Ok(read.filter_map(Result::transpose).collect::<Result<HashMap<_, _>, _>>()?)
}
