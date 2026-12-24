//! Sending runs to Bokutachi, another BMS ranking, beside the player's own score server
//! ([`rbms_ir::tachi`]). It is off until the player turns SEND TO BOKUTACHI on and types the API key
//! they made there.
//!
//! A run Bokutachi ranks is written into a file of the scores that wait ([`WAITING_FILE`]) the moment
//! it is recorded, and a worker sends what waits. A score leaves the file once Bokutachi has answered
//! for it, so one played offline, one the application was closed over and one a wrong key held up go
//! with the next run, at the next start or when the key is typed. Bokutachi knows a score it has been
//! sent before, so one it answered for unheard does no harm the second time.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Mutex, MutexGuard, PoisonError};

use rbms_ir::tachi::{BOKUTACHI_URL, TachiGame, TachiOutcome, TachiRefusal, TachiRun, TachiScore, TachiServer, tachi_score};
use rbms_ir::{IrError, ScoreSubmission};
use rbms_judge::gauge_tables::GaugeSetId;
use rbms_judge::rule::JudgeRule;
use rbms_library::songdb::FEATURE_RANDOM;
use rbms_model::{LnKind, NoteKind};
use rbms_play::PlaySession;
use serde::{Deserialize, Serialize};

use crate::AppShared;
use crate::library::open_song_db;
use crate::notify::{Level, notify_text};
use crate::text::notices::NoticeText;

/// The scores that wait to be sent, in the folder of the settings.
const WAITING_FILE: &str = "bokutachi-waiting.json";

/// Where the scores go. A test reaches nothing outside its own machine.
const ADDRESS: &str = if cfg!(test) { "http://127.0.0.1:1" } else { BOKUTACHI_URL };

/// The most scores handed over at once.
const MOST_AT_ONCE: usize = 100;

/// The status Tachi answers a batch with when it cannot read a score of it.
const STATUS_BAD_REQUEST: u16 = 400;

/// Held over every reading and writing of [`WAITING_FILE`], which a run adds to while a worker takes
/// out of it.
static WAITING: Mutex<()> = Mutex::new(());

/// Hands scores of one ranking in and answers what became of them ([`TachiServer::import`]).
type Import<'a> = dyn Fn(TachiGame, &[TachiScore]) -> Result<TachiOutcome, IrError> + 'a;

/// A score that waits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct WaitingScore {
    game: TachiGame,
    /// What the song library knows the chart by.
    md5: String,
    score: TachiScore,
}

/// What a sending came to.
#[derive(Debug, Default)]
struct Sent {
    taken: usize,
    held: usize,
    refused: Vec<String>,
    /// Some were of charts that pick their notes at random, which Bokutachi has no place for.
    random_charts: bool,
    /// What stopped it, with the rest left waiting.
    stopped: Option<IrError>,
    /// How many wait after it.
    waiting: usize,
}

/// The runs on their way to Bokutachi.
#[derive(Default)]
pub(crate) struct Bokutachi {
    answer: Option<Receiver<std::io::Result<Sent>>>,
    /// A run was added after the worker had read what waits.
    again: bool,
    /// Whether what an earlier session left was looked at.
    begun: bool,
    /// The reasons for not sending a run the player was told this session, each once.
    told: HashSet<NoticeText>,
}

/// How a run was played, in what Bokutachi asks of it. The gauge of a course is the course's, and says
/// nothing against a stage's score.
pub(crate) fn played_as(play: &PlaySession, by_controller: bool, course_stage: bool) -> TachiRun {
    let gauge_set = play.judge_setup().gauge_set;
    let notes = play.model().timelines.iter().flat_map(|line| line.notes.iter().flatten());
    TachiRun {
        lr2_judge: play.judge().rule() == JudgeRule::Lr2,
        lr2_gauge: course_stage || gauge_set == Some(GaugeSetId::Lr2),
        native_gauge: course_stage || matches!(gauge_set, None | Some(GaugeSetId::Pms)),
        charge_notes: notes.into_iter().any(|note| matches!(note.kind, NoteKind::LongStart { ln: LnKind::Cn | LnKind::Hcn })),
        by_controller,
        course_stage,
    }
}

fn reason(refusal: TachiRefusal) -> NoticeText {
    match refusal {
        TachiRefusal::KeyMode => NoticeText::BokutachiLeavesOutKeyMode,
        TachiRefusal::Assisted => NoticeText::BokutachiLeavesOutAssists,
        TachiRefusal::NotAsLr2 => NoticeText::BokutachiWantsLr2,
        TachiRefusal::NotAsBeatoraja => NoticeText::BokutachiWantsBeatoraja,
        TachiRefusal::ChargeNotes => NoticeText::BokutachiLeavesOutChargeNotes,
    }
}

fn hold_waiting() -> MutexGuard<'static, ()> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The scores in the file. None when there is no file; a file that cannot be read is an error, so it
/// is never written over.
fn read_waiting(file: &Path) -> std::io::Result<Vec<WaitingScore>> {
    match std::fs::read_to_string(file) {
        Ok(text) => serde_json::from_str(&text).map_err(std::io::Error::from),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

fn write_waiting(file: &Path, waiting: &[WaitingScore]) -> std::io::Result<()> {
    if waiting.is_empty() {
        return match std::fs::remove_file(file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    rbms_store::write_atomic(file, &serde_json::to_string(waiting)?)
}

fn add_waiting(file: &Path, score: WaitingScore) -> std::io::Result<()> {
    let _held = hold_waiting();
    let mut waiting = read_waiting(file)?;
    waiting.push(score);
    write_waiting(file, &waiting)
}

/// Takes the scores that were answered for out of the file, answering how many are left.
fn take_out(file: &Path, answered: &[WaitingScore]) -> std::io::Result<usize> {
    let _held = hold_waiting();
    let mut waiting = read_waiting(file)?;
    waiting.retain(|score| !answered.contains(score));
    write_waiting(file, &waiting)?;
    Ok(waiting.len())
}

/// Hands `scores` in through `import`. A batch Tachi cannot read is handed in one by one, so the score
/// it stumbled over does not hold up the others; that one is refused.
fn hand_in(scores: &[WaitingScore], import: &Import<'_>, sent: &mut Sent) -> Vec<WaitingScore> {
    let Some(first) = scores.first() else {
        return Vec::new();
    };
    let batch: Vec<TachiScore> = scores.iter().map(|waiting| waiting.score.clone()).collect();
    match import(first.game, &batch) {
        Ok(outcome) => {
            sent.taken += outcome.taken;
            sent.held += outcome.held;
            sent.refused.extend(outcome.refused);
            if outcome.still_working {
                sent.taken += scores.len();
            }
            scores.to_vec()
        }
        Err(error) if error.status() == Some(STATUS_BAD_REQUEST) && scores.len() > 1 => {
            let mut answered = Vec::new();
            for score in scores {
                answered.extend(hand_in(std::slice::from_ref(score), import, sent));
                if sent.stopped.is_some() {
                    break;
                }
            }
            answered
        }
        Err(error) if error.status() == Some(STATUS_BAD_REQUEST) => {
            sent.refused.push(error.detail().to_owned());
            scores.to_vec()
        }
        Err(error) => {
            sent.stopped = Some(error);
            Vec::new()
        }
    }
}

/// Sends what waits in `file`, game by game, until something stops it.
fn send_waiting(file: &Path, picks_notes: impl Fn(&str) -> bool, import: &Import<'_>) -> std::io::Result<Sent> {
    let waiting = {
        let _held = hold_waiting();
        read_waiting(file)?
    };
    let mut sent = Sent::default();
    let (random, mut ranked): (Vec<_>, Vec<_>) = waiting.into_iter().partition(|score| picks_notes(&score.md5));
    sent.random_charts = !random.is_empty();
    sent.waiting = take_out(file, &random)?;
    ranked.sort_by_key(|score| score.game);
    for scores in ranked.chunk_by(|one, next| one.game == next.game).flat_map(|scores| scores.chunks(MOST_AT_ONCE)) {
        let answered = hand_in(scores, import, &mut sent);
        sent.waiting = take_out(file, &answered)?;
        if sent.stopped.is_some() {
            break;
        }
    }
    Ok(sent)
}

/// Whether the library has the chart as one that picks its notes at random.
fn picks_notes_in(song_db: &Path) -> impl Fn(&str) -> bool {
    let songs = open_song_db(song_db);
    move |md5| songs.as_ref().and_then(|songs| songs.by_md5(md5).ok()).is_some_and(|rows| rows.iter().any(|song| song.feature & FEATURE_RANDOM != 0))
}

impl AppShared {
    fn bokutachi_waiting_file(&self) -> PathBuf {
        self.settings_path.with_file_name(WAITING_FILE)
    }

    /// Whether runs go to Bokutachi.
    fn bokutachi_key(&self) -> Option<&str> {
        let network = &self.config.network;
        network.bokutachi_token.as_deref().filter(|_| network.bokutachi_send)
    }

    /// Sends a run that was just recorded to Bokutachi, if the player has runs sent there and it ranks
    /// it. Why it does not is said once a session.
    pub(crate) fn send_to_bokutachi(&mut self, submission: &ScoreSubmission, run: TachiRun) {
        if self.bokutachi_key().is_none() {
            return;
        }
        let (game, score) = match tachi_score(submission, run) {
            Ok(ranked) => ranked,
            Err(refusal) => return self.tell_once(reason(refusal)),
        };
        match add_waiting(&self.bokutachi_waiting_file(), WaitingScore { game, md5: submission.chart.id.md5.clone(), score }) {
            Ok(()) => self.start_bokutachi_send(),
            Err(error) => notify_text(Level::Error, NoticeText::BokutachiNotKept, &[&error]),
        }
    }

    fn tell_once(&mut self, notice: NoticeText) {
        if self.bokutachi.told.insert(notice) {
            notify_text(Level::Info, notice, &[]);
        }
    }

    /// Sends what waits, once the sending that is under way is over. With the switch on and no key it
    /// says that one is needed.
    pub(crate) fn start_bokutachi_send(&mut self) {
        let Some(key) = self.bokutachi_key().map(str::to_owned) else {
            if self.config.network.bokutachi_send {
                notify_text(Level::Info, NoticeText::BokutachiNeedsKey, &[]);
            }
            return;
        };
        if self.bokutachi.answer.is_some() {
            self.bokutachi.again = true;
            return;
        }
        let file = self.bokutachi_waiting_file();
        if !file.exists() {
            return;
        }
        let song_db = crate::songdb_path(&self.settings_path);
        let (tx, answer) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let server = TachiServer::try_new(ADDRESS, &key);
            let import = |game: TachiGame, scores: &[TachiScore]| match &server {
                Ok(server) => server.import(game, scores),
                Err(error) => Err(IrError::Network(error.to_string())),
            };
            let _ = tx.send(send_waiting(&file, picks_notes_in(&song_db), &import));
        });
        self.bokutachi.answer = Some(answer);
    }

    /// Says what a sending came to, and sends what an earlier session left. Called once a frame.
    pub(crate) fn poll_bokutachi(&mut self) {
        if !std::mem::replace(&mut self.bokutachi.begun, true) && self.bokutachi_key().is_some() {
            self.start_bokutachi_send();
        }
        let Some(answer) = self.bokutachi.answer.take() else {
            return;
        };
        match answer.try_recv() {
            Err(TryRecvError::Empty) => {
                self.bokutachi.answer = Some(answer);
                return;
            }
            Err(TryRecvError::Disconnected) => {}
            Ok(Ok(sent)) => self.say_what_was_sent(&sent),
            Ok(Err(error)) => notify_text(Level::Error, NoticeText::BokutachiNotKept, &[&error]),
        }
        if std::mem::take(&mut self.bokutachi.again) {
            self.start_bokutachi_send();
        }
    }

    fn say_what_was_sent(&mut self, sent: &Sent) {
        if sent.random_charts {
            self.tell_once(NoticeText::BokutachiLeavesOutRandomCharts);
        }
        if sent.taken > 0 {
            notify_text(Level::Info, NoticeText::BokutachiTook, &[&sent.taken]);
        }
        if sent.held > 0 {
            notify_text(Level::Info, NoticeText::BokutachiHolds, &[&sent.held]);
        }
        for refused in &sent.refused {
            notify_text(Level::Warn, NoticeText::BokutachiRefused, &[refused]);
        }
        match &sent.stopped {
            Some(error) if error.is_auth_failure() => notify_text(Level::Warn, NoticeText::BokutachiKeyRefused, &[]),
            Some(_) => notify_text(Level::Warn, NoticeText::BokutachiNotReached, &[&sent.waiting]),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests;
