use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rusqlite::Connection;

use super::tests::play;
use super::*;
use crate::ScoreBook;

const MD5: &str = "0123456789abcdef0123456789abcdef";
const OTHER_MD5: &str = "fedcba9876543210fedcba9876543210";
const SHA256: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
const MODE_7K: i32 = 7;

/// A folder of the test's own, with a name that means something in an address.
fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rbms import 100% #{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the folder is writable");
    dir
}

/// An LR2 score database with one good row, one never played, one of a course and one with a BP of
/// none.
fn lr2_scores(path: &Path) {
    let conn = Connection::open(path).expect("creates");
    let course = MD5.repeat(4);
    conn.execute_batch(&format!(
        "CREATE TABLE score(hash TEXT primary key,clear INTEGER,perfect INTEGER,great INTEGER,good INTEGER,bad INTEGER,poor INTEGER,totalnotes INTEGER,\
         maxcombo INTEGER,minbp INTEGER,playcount INTEGER,clearcount INTEGER,failcount INTEGER,rank INTEGER,rate INTEGER,clear_db INTEGER,op_history INTEGER,\
         scorehash TEXT,ghost TEXT,clear_sd INTEGER,clear_ex INTEGER,op_best INTEGER,rseed INTEGER,complete INTEGER);\
         INSERT INTO score(hash,clear,perfect,great,good,bad,poor,totalnotes,maxcombo,minbp,playcount,clearcount) \
         VALUES('{upper}',4,700,200,50,10,40,1000,321,45,12,3),('{OTHER_MD5}',1,1,2,3,4,5,900,6,-1,1,0),('{course}',2,1,1,1,1,1,1,1,1,1,1),\
         ('{unplayed}',0,0,0,0,0,0,800,0,-1,0,0);",
        upper = MD5.to_uppercase(),
        unplayed = "a".repeat(32),
    ))
    .expect("fills");
}

fn beatoraja_scores(path: &Path) {
    let conn = Connection::open(path).expect("creates");
    conn.execute_batch(&format!(
        "CREATE TABLE score(sha256 TEXT NOT NULL,mode INTEGER,clear INTEGER,epg INTEGER,lpg INTEGER,egr INTEGER,lgr INTEGER,egd INTEGER,lgd INTEGER,\
         ebd INTEGER,lbd INTEGER,epr INTEGER,lpr INTEGER,ems INTEGER,lms INTEGER,notes INTEGER,combo INTEGER,minbp INTEGER,avgjudge INTEGER NOT NULL DEFAULT 2147483647,\
         playcount INTEGER,clearcount INTEGER,trophy TEXT,ghost TEXT,option INTEGER,seed INTEGER,random INTEGER,date INTEGER,state INTEGER,scorehash TEXT,\
         PRIMARY KEY(sha256, mode));\
         INSERT INTO score(sha256,mode,clear,epg,lpg,egr,lgr,egd,lgd,ebd,lbd,epr,lpr,ems,lms,notes,combo,minbp,playcount,clearcount,date) VALUES\
         ('{SHA256}',0,7,400,410,50,60,1,2,3,4,5,6,7,8,1000,900,33,9,8,1700000000),\
         ('{SHA256}',2,5,800,810,50,60,1,2,3,4,5,6,7,8,2000,100,2147483647,2,1,1700000001),\
         ('{SHA256}',10,5,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1),\
         ('{stranger}',0,5,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1);",
        stranger = "b".repeat(64),
    ))
    .expect("fills");
}

fn known() -> HashMap<String, KnownChart> {
    let chart = KnownChart { md5: MD5.to_owned(), mode: MODE_7K };
    HashMap::from([(MD5.to_owned(), chart.clone()), (SHA256.to_owned(), chart)])
}

#[test]
fn lr2s_scores_are_read_with_its_lamps() {
    let path = folder("lr2").join("한글 score.db");
    lr2_scores(&path);
    let before = std::fs::read(&path).expect("reads");
    let read = read_foreign_scores(&path, &known()).expect("the scores read");
    assert_eq!((read.source, read.bests.len(), read.unnamed), (ImportSource::Lr2, 2, 0));
    let best = read.bests.iter().find(|best| best.chart_key == MD5).expect("the chart is there in lower case");
    assert_eq!((best.clear, best.ex_score(), best.minbp, best.combo, best.notes, best.mode), (6, 1600, 45, 321, 1000, MODE_7K));
    let failed = read.bests.iter().find(|best| best.chart_key == OTHER_MD5).expect("a failed chart is there");
    assert_eq!((failed.clear, failed.minbp, failed.mode), (1, UNSET_MINIMUM, MODE_UNKNOWN));
    assert_eq!(std::fs::read(&path).expect("reads"), before, "the source was written to");
    assert_eq!(std::fs::read_dir(path.parent().expect("a folder")).expect("lists").count(), 1, "something was left beside the source");
}

#[test]
fn beatorajas_scores_are_named_by_the_library_or_by_its_own_song_database() {
    let root = folder("beatoraja");
    let player = root.join("player").join("player1");
    std::fs::create_dir_all(&player).expect("writable");
    let path = player.join("score.db");
    beatoraja_scores(&path);
    let read = read_foreign_scores(&path, &known()).expect("the scores read");
    assert_eq!((read.source, read.bests.len(), read.unnamed), (ImportSource::Beatoraja, 2, 1), "the course is no chart and the stranger has no name");
    let plain = read.bests.iter().find(|best| best.ln_mode == "LN").expect("the LN row");
    assert_eq!((plain.chart_key.as_str(), plain.clear, plain.ex_score(), plain.minbp, plain.date), (MD5, 7, 1730, 33, 1_700_000_000));
    assert_eq!(read.bests.iter().find(|best| best.ln_mode == "HCN").map(|best| best.minbp), Some(UNSET_MINIMUM));

    assert_eq!(read_foreign_scores(&path, &HashMap::new()).expect("reads").unnamed, 3);
    let songs = Connection::open(root.join("songdata.db")).expect("creates");
    songs
        .execute_batch(&format!("CREATE TABLE song(md5 TEXT, sha256 TEXT, mode INTEGER); INSERT INTO song VALUES('{MD5}','{SHA256}',7),('','',5);"))
        .expect("fills");
    drop(songs);
    let named = read_foreign_scores(&path, &HashMap::new()).expect("reads");
    assert_eq!((named.unnamed, named.bests), (1, read.bests));
}

#[test]
fn what_is_no_score_database_is_refused_and_one_in_use_says_so() {
    let dir = folder("refused");
    let (text, empty, busy) = (dir.join("text.db"), dir.join("empty.db"), dir.join("busy.db"));
    std::fs::write(&text, "not a database, and long enough to be looked at as one ".repeat(20)).expect("writes");
    Connection::open(&empty).and_then(|conn| conn.execute_batch("CREATE TABLE song(hash TEXT)")).expect("creates");
    assert!(matches!(read_foreign_scores(&text, &HashMap::new()), Err(ForeignScoreError::NotScores)));
    assert!(matches!(read_foreign_scores(&empty, &HashMap::new()), Err(ForeignScoreError::NotScores)));
    assert!(matches!(read_foreign_scores(&dir.join("gone.db"), &HashMap::new()), Err(ForeignScoreError::Sqlite(_))));
    lr2_scores(&busy);
    std::fs::write(dir.join("busy.db-journal"), b"half a write").expect("writes");
    assert!(matches!(read_foreign_scores(&busy, &HashMap::new()), Err(ForeignScoreError::InUse)));
}

fn brought_over(source: ImportSource, ln_mode: &str, clear: u8, perfect: u32) -> ImportedBest {
    ImportedBest {
        source,
        chart_key: MD5.to_owned(),
        mode: MODE_7K,
        ln_mode: ln_mode.to_owned(),
        clear,
        judge: JudgeCounts::all_late([perfect, 0, 0, 0, 0, 0]),
        notes: 1000,
        combo: 10,
        minbp: 20,
        playcount: 5,
        clearcount: 2,
        date: 100,
    }
}

fn database() -> ScoreDb {
    let mut db = ScoreDb::open_in_memory().expect("opens");
    db.migrate().expect("migrates");
    db
}

#[test]
fn bringing_the_same_scores_over_again_changes_nothing_and_better_ones_better_them() {
    let mut db = database();
    let first = brought_over(ImportSource::Beatoraja, "LN", 5, 400);
    let report = |added, bettered, unchanged| ImportReport { added, bettered, unchanged };
    assert_eq!(db.import_bests(std::slice::from_ref(&first)).expect("keeps"), report(1, 0, 0));
    assert_eq!(db.import_bests(std::slice::from_ref(&first)).expect("keeps"), report(0, 0, 1));
    let worse = ImportedBest { clear: 1, judge: JudgeCounts::default(), playcount: 0, ..first.clone() };
    assert_eq!(db.import_bests(&[worse]).expect("keeps"), report(0, 0, 1), "a poorer copy took something away");
    let better = ImportedBest { clear: 4, playcount: 9, ..brought_over(ImportSource::Beatoraja, "LN", 4, 500) };
    assert_eq!(db.import_bests(&[better]).expect("keeps"), report(0, 1, 0));
    let kept = db.imported_bests().expect("reads");
    assert_eq!((kept.len(), kept[0].clear, kept[0].ex_score(), kept[0].playcount), (1, 5, 1000, 9));
    assert_eq!((db.forget_imported().expect("forgets"), db.imported_bests().expect("reads").len()), (1, 0));
}

/// An imported best stands among the chart's bests and nowhere a play stands, and goes without a
/// trace.
#[test]
fn an_imported_best_counts_as_a_best_and_as_no_play() {
    let mut db = database();
    let mut own = play(MD5, 5, 300);
    own.mode = MODE_7K;
    db.record_play(&own, true).expect("records");
    let alone = db.best(MD5, MODE_7K).expect("reads").expect("a best");
    db.import_bests(&[brought_over(ImportSource::Beatoraja, "LN", 7, 450), brought_over(ImportSource::Lr2, "LN", 6, 480)]).expect("keeps");

    let best = db.best(MD5, MODE_7K).expect("reads").expect("a best");
    assert_eq!((best.clear, best.ex_score(), best.playcount), (7, 900, alone.playcount + 5), "LR2's is another rule's and is not mixed in");
    assert_eq!(best.replay_file, None, "the score of another program has no replay here");
    assert_eq!(db.play_count().expect("counts"), 1);
    assert_eq!(db.history(MD5, 10).expect("reads").len(), 1);
    assert_eq!(db.day_stats(0, i64::MAX).expect("reads").iter().map(|day| day.playcount).sum::<u32>(), 1);
    assert_eq!(db.best_in_ln_mode(MD5, MODE_7K, "CHART").expect("reads").map(|best| best.clear), Some(alone.clear), "it was written into the player's own");
    db.migrate().expect("folds the bests afresh");
    assert_eq!(db.best(MD5, MODE_7K).expect("reads"), Some(best));
    db.forget_imported().expect("forgets");
    assert_eq!(db.best(MD5, MODE_7K).expect("reads"), Some(alone));
}

#[test]
fn a_chart_never_played_here_has_the_best_that_was_brought_over() {
    let mut db = database();
    db.import_bests(&[ImportedBest { mode: MODE_UNKNOWN, ..brought_over(ImportSource::Lr2, "LN", 6, 480) }]).expect("keeps");
    let best = db.best(MD5, MODE_7K).expect("reads").expect("a best");
    assert_eq!((best.clear, best.ln_mode.as_str(), best.minbp), (6, "LR2/LN", 20));
    assert_eq!(db.best(OTHER_MD5, MODE_7K).expect("reads"), None);
}

#[test]
fn the_book_compares_an_imported_best_within_its_own_rule_and_long_notes() {
    let mut book = ScoreBook::default();
    book.set_imported(vec![
        brought_over(ImportSource::Lr2, "LN", 6, 480),
        brought_over(ImportSource::Beatoraja, "LN", 5, 450),
        brought_over(ImportSource::Beatoraja, "HCN", 4, 700),
    ]);
    let ex = |key: &str| book.best_ex_for_md5_in_ln_mode(&MD5.to_uppercase(), key);
    assert_eq!([ex("CHART"), ex("LN"), ex("CN"), ex("HCN")], [Some(900), Some(900), None, Some(1400)]);
    assert_eq!([ex("LR2/CHART"), ex("LR2/LN"), ex("LR2/HCN")], [Some(960), Some(960), None]);
    assert_eq!((book.best_ex_for_md5(MD5), book.best_clear_for_md5(MD5)), (Some(1400), Some(6)));
    assert_eq!((book.for_md5(MD5).len(), book.imported_charts()), (0, 1));
}

/// A database on a drive, in a home folder or on another machine is opened by an address that says so,
/// with everything in its name that means something there written as its number.
#[test]
fn a_database_is_opened_by_an_address_of_where_it_is() {
    let addresses = [
        ("/home/player/a b#1.db", "file:///home/player/a%20b%231.db?immutable=1"),
        ("C:\\LR2\\Score\\me.db", "file:///C:/LR2/Score/me.db?immutable=1"),
        ("\\\\nas\\lr2\\me.db", "file:////nas/lr2/me.db?immutable=1"),
    ];
    for (path, address) in addresses {
        assert_eq!(super::foreign::address_of(std::path::Path::new(path)), address);
    }
}
