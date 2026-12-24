//! The stored run a run is held against, judged again from its replay: what it adds up to note by
//! note, and every way a replay can fail to be the run its record is of.

use std::sync::atomic::AtomicUsize;

use rbms_config::ScoreTarget;
use rbms_ir::{
    ChartId, CourseSubmission, IrError, PlayerId, PlayerProfile, ReplayData, ScoreRecord as ServerRecord, ScoreSubmission, ServerInfo, SubmitResponse,
};
use rbms_judge::Judge;
use rbms_store::SCORE_LN_MODE_FROM_CHART;

use super::*;
use crate::app_result::record_tests::{HAND_OFFSETS_US, end_run, played_by_hand, recorded_model};
use crate::ir_ranking::RankingBoard;
use crate::ir_replay::to_ir_replay;
use crate::{App, Config, LaunchOptions};

/// The hash of a chart other than the recorded one.
const OTHER_CHART_MD5: &str = "00000000000000000000000000000000";

/// An app in a folder of this test's own, with nobody signed in and the TARGET row on `target`.
fn app(tag: &str, target: ScoreTarget) -> App {
    let dir = std::env::temp_dir().join(format!("rbms-ghost-tests-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut config = Config::default();
    config.play.autoplay = false;
    config.judge.target = target;
    let mut app = App::new(String::new(), config, LaunchOptions::default(), dir.join("settings.ron"));
    app.shared.replay = None;
    app
}

/// The job that judges again the record runs of the recorded chart in `app`.
fn job_of(app: &App) -> GhostJob {
    let model = recorded_model();
    GhostJob {
        md5: model.md5.clone(),
        model,
        bmson: None,
        replay_dir: app.shared.replay_dir.clone(),
        sources: ghost_sources(&app.shared, &recorded_model().md5, SCORE_LN_MODE_FROM_CHART),
        server: app.shared.server.clone(),
        fetched: app.shared.fetched_replay.clone(),
        settled: app.shared.saves.settled(),
    }
}

/// The best run of `job`, which the test has just stored.
fn best_of(job: &GhostJob) -> GhostSource {
    job.sources.best.clone().expect("the run just stored is the best, and it kept its replay")
}

#[test]
fn a_ghost_adds_two_for_a_pgreat_and_one_for_a_great() {
    let pace = GhostPace::of_judges(&[Judge::PerfectGreat, Judge::Great, Judge::Good, Judge::Bad, Judge::Poor, Judge::PerfectGreat], 6);
    let every: Vec<u32> = (0..=6).map(|judged| pace.ex_after(judged)).collect();
    assert_eq!(every, [0, 2, 3, 3, 3, 3, 5]);
    assert_eq!((pace.total_notes(), pace.final_ex()), (6, 5));
    assert_eq!(pace.ex_after(7), 5, "past the last note the run stands at its final score");
}

#[test]
fn a_run_that_ended_early_is_padded_with_poors() {
    let pace = GhostPace::of_judges(&[Judge::PerfectGreat, Judge::Great], 5);
    let every: Vec<u32> = (0..=5).map(|judged| pace.ex_after(judged)).collect();
    assert_eq!(every, [0, 2, 3, 3, 3, 3], "the notes the run never reached are POORs");
    assert_eq!(pace.total_notes(), 5);
}

/// A run stored with its replay, judged again, adds up note by note to what the run itself
/// consumed, and so does the thread that judges it: the replay is the run.
#[test]
fn a_ghost_is_the_saved_run_judged_again() {
    let mut app = app("saved-run", ScoreTarget::LocalBest);
    let session = played_by_hand(&HAND_OFFSETS_US, false);
    let played = GhostPace::of_judges(session.judge().vanished(), session.judge().total_notes());
    assert!(played.final_ex() > 0 && played.final_ex() < 2 * played.total_notes(), "the run must be neither nothing nor everything");
    end_run(&mut app.shared, session);

    let job = job_of(&app);
    assert_eq!(rejudge(&job, &best_of(&job)), Ok(played.clone()));
    assert!(job.sources.account.is_none(), "the TARGET row does not ask for the account's best");
    let ghosts = job.spawn().rx.recv().expect("the thread answers");
    assert_eq!(ghosts.best.as_deref(), Some(&played));
    assert!(ghosts.account.is_none());
}

/// A replay that is not the run its record is of is no ghost, whichever way it is not: another
/// chart, another note count, another PGREAT or GREAT tally, the frame-by-frame clock of an old
/// replay, no file, or a file that does not read.
#[test]
fn a_replay_of_another_chart_or_count_is_not_a_ghost() {
    let mut app = app("not-a-ghost", ScoreTarget::LocalBest);
    end_run(&mut app.shared, played_by_hand(&HAND_OFFSETS_US, false));
    let job = job_of(&app);
    let best = best_of(&job);
    assert!(rejudge(&job, &best).is_ok(), "the run as it was stored is a ghost");

    let other_chart = GhostJob { md5: OTHER_CHART_MD5.to_string(), ..job_of(&app) };
    assert!(rejudge(&other_chart, &best).is_err(), "a replay of another chart");
    assert!(rejudge(&job, &GhostSource { total_notes: best.total_notes + 1, ..best.clone() }).is_err(), "another note count");
    assert!(rejudge(&job, &GhostSource { pgreat: best.pgreat + 1, ..best.clone() }).is_err(), "another PGREAT tally");
    assert!(rejudge(&job, &GhostSource { great: best.great + 1, ..best.clone() }).is_err(), "another GREAT tally");
    assert!(rejudge(&job, &GhostSource { origin: ReplayOrigin::File("missing.ron".to_string()), ..best.clone() }).is_err(), "no replay");
    let stored_file = app.shared.scores.for_md5(&job.md5)[0].replay_file.clone().expect("the run kept its replay");
    let mut framed = Replay::load(&app.shared.replay_dir.join(&stored_file)).expect("the stored replay reads");
    framed.judge.clock = rbms_store::REPLAY_LEGACY_CLOCK.to_string();
    let framed_file = "framed.ron";
    std::fs::write(app.shared.replay_dir.join(framed_file), framed.to_ron().expect("the replay writes")).expect("the replay folder is writable");
    assert!(rejudge(&job, &GhostSource { origin: ReplayOrigin::File(framed_file.to_string()), ..best.clone() }).is_err(), "a replay judged frame by frame");
    let broken = "broken.ron";
    std::fs::write(app.shared.replay_dir.join(broken), "(not a replay").expect("the replay folder is writable");
    assert!(rejudge(&job, &GhostSource { origin: ReplayOrigin::File(broken.to_string()), ..best }).is_err(), "a replay that does not read");
}

/// The account's best on the score server is judged again from this machine's run of the same
/// second and the same EX, and from nothing when no run here is that one.
#[test]
fn the_account_best_is_the_local_run_played_at_the_same_second() {
    let mut app = app("account-best", ScoreTarget::IrBest);
    end_run(&mut app.shared, played_by_hand(&HAND_OFFSETS_US, false));
    let md5 = recorded_model().md5;
    let stored = app.shared.scores.for_md5(&md5)[0].clone();
    let row = |played_at: i64, ex_score: u32| RankingRow {
        rank: None,
        player: "tester".to_string(),
        ex_score,
        record_lamp: rbms_store::RecordLamp::default(),
        lamp: "CLEAR",
        lamp_color: rbms_render::Color::GREEN,
        fast_slow: None,
        replay_id: None,
        played_at,
        ..Default::default()
    };
    let account_with = |app: &mut App, you: RankingRow| {
        app.shared
            .ranking_cache
            .insert(md5.clone(), RankingState::Ready(Box::new(RankingBoard { rows: Vec::new(), you: Some(you), rivals: Vec::new(), ..Default::default() })));
        ghost_sources(&app.shared, &md5, SCORE_LN_MODE_FROM_CHART).account
    };
    let same_second = stored.played_at + MILLIS_PER_SECOND - 1;
    assert_eq!(account_with(&mut app, row(same_second, stored.ex_score)), GhostSource::of(&stored), "the same run, sent with its milliseconds");
    assert_eq!(account_with(&mut app, row(stored.played_at + MILLIS_PER_SECOND, stored.ex_score)), None, "a run of another second");
    assert_eq!(account_with(&mut app, row(stored.played_at, stored.ex_score + 1)), None, "a run of another score");
}

/// The rival of the tests, the rows they have on the recorded chart, and the replay of the run.
const RIVAL: &str = "friend";
const RIVAL_REPLAY: &str = "rp_friend";

/// A score server that has one replay and counts how often it is asked for it.
#[derive(Default)]
struct ReplayServer {
    replay: ReplayData,
    asks: AtomicUsize,
}

impl ScoreServer for ReplayServer {
    fn health(&self) -> Result<ServerInfo, IrError> {
        Err(IrError::Unsupported)
    }
    fn submit_score(&self, _sub: &ScoreSubmission) -> Result<SubmitResponse, IrError> {
        Err(IrError::Unsupported)
    }
    fn chart_ranking(&self, _chart: &ChartId, _limit: u32) -> Result<Vec<ServerRecord>, IrError> {
        Err(IrError::Unsupported)
    }
    fn player_best(&self, _chart: &ChartId, _player: &PlayerId) -> Result<Option<ServerRecord>, IrError> {
        Err(IrError::Unsupported)
    }
    fn player_profile(&self, _player: &PlayerId) -> Result<PlayerProfile, IrError> {
        Err(IrError::Unsupported)
    }
    fn rivals(&self, _player: &PlayerId) -> Result<Vec<PlayerProfile>, IrError> {
        Err(IrError::Unsupported)
    }
    fn submit_course(&self, _sub: &CourseSubmission) -> Result<SubmitResponse, IrError> {
        Err(IrError::Unsupported)
    }
    fn upload_replay(&self, _chart: &ChartId, _replay: &ReplayData) -> Result<String, IrError> {
        Err(IrError::Unsupported)
    }
    fn download_replay(&self, replay_id: &str) -> Result<ReplayData, IrError> {
        self.asks.fetch_add(1, Ordering::SeqCst);
        if replay_id == RIVAL_REPLAY { Ok(self.replay.clone()) } else { Err(IrError::NotFound("no such replay".into())) }
    }
}

/// A rival's best on the recorded chart as the app of a test knows it.
pub(crate) struct RivalRun {
    /// The run note by note, as it was played.
    pub(crate) pace: GhostPace,
    server: Arc<ReplayServer>,
    row: RankingRow,
}

/// How many machines rivals have played on, which tells the folder of one from another's: tests run
/// side by side, and two on one folder would take each other's database away while it is open.
static RIVAL_MACHINES: AtomicUsize = AtomicUsize::new(0);

/// Have [`RIVAL`] play the recorded chart, on a machine of their own, and put their best on the
/// board `app` holds, with the replay the score server got of it when it `has_replay`.
pub(crate) fn a_rival_played(app: &mut App, has_replay: bool) -> RivalRun {
    let mut machine = self::app(&format!("rival-machine-{}", RIVAL_MACHINES.fetch_add(1, Ordering::Relaxed)), ScoreTarget::LocalBest);
    let session = played_by_hand(&HAND_OFFSETS_US, false);
    let pace = GhostPace::of_judges(session.judge().vanished(), session.judge().total_notes());
    end_run(&mut machine.shared, session);
    if let Some(settled) = machine.shared.saves.settled() {
        let _ = settled.recv();
    }
    let md5 = recorded_model().md5;
    let stored = machine.shared.scores.for_md5(&md5)[0].clone();
    let local = Replay::load(&machine.shared.replay_dir.join(stored.replay_file.as_ref().expect("the run kept its replay"))).expect("the replay reads");
    let replay = to_ir_replay(&local, &ChartId { md5: md5.clone(), sha256: String::new() }, false, 0, None);
    let server = Arc::new(ReplayServer { replay, asks: AtomicUsize::new(0) });
    let row = RankingRow {
        player: RIVAL.to_string(),
        ex_score: stored.ex_score,
        pgreat_great: Some((stored.counts[PGREAT_TIER], stored.counts[GREAT_TIER])),
        replay_id: has_replay.then(|| RIVAL_REPLAY.to_string()),
        total_notes: stored.total_notes,
        ..Default::default()
    };
    app.shared.server = server.clone();
    put_on_the_board(app, row.clone());
    RivalRun { pace, server, row }
}

/// Make `row` the best of [`RIVAL`] on the board `app` holds, beside a rival who has not played.
fn put_on_the_board(app: &mut App, row: RankingRow) {
    let board = RankingBoard { rivals: vec![("quiet".into(), None), (RIVAL.into(), Some(row))], ..Default::default() };
    app.shared.ranking_cache.insert(recorded_model().md5, RankingState::Ready(Box::new(board)));
}

/// The rival's run comes back from the score server and is judged again to what the rival's row
/// says, note by note as it was played; and starting the chart over does not fetch it again.
#[test]
fn a_rivals_run_is_judged_again_from_the_replay_of_the_score_server() {
    let mut app = app("rival", ScoreTarget::Rival);
    let rival = a_rival_played(&mut app, true);
    for _ in 0..2 {
        let ghosts = job_of(&app).spawn().rx.recv().expect("the thread answers");
        assert_eq!(ghosts.rival.as_deref(), Some(&rival.pace));
        assert!(ghosts.best.is_none() && ghosts.account.is_none());
    }
    assert_eq!(rival.server.asks.load(Ordering::SeqCst), 1);
}

/// Every way a rival's run is paced evenly: another target, a rival with no replay or no tally, a
/// replay that does not come to what the row says, one of another chart, and one the server does not
/// have.
#[test]
fn a_rivals_run_that_cannot_be_told_note_by_note_is_no_ghost() {
    let mut app = app("rival-even", ScoreTarget::Rival);
    let rival = a_rival_played(&mut app, true);
    let ghost_with = |app: &mut App, row: RankingRow| {
        put_on_the_board(app, row);
        job_of(app).spawn().rx.recv().expect("the thread answers").rival
    };
    assert!(ghost_with(&mut app, RankingRow { replay_id: None, ..rival.row.clone() }).is_none(), "no replay");
    assert!(ghost_with(&mut app, RankingRow { pgreat_great: None, ..rival.row.clone() }).is_none(), "no tally");
    let (pgreat, great) = rival.row.pgreat_great.expect("the row says what the run came to");
    assert!(ghost_with(&mut app, RankingRow { pgreat_great: Some((pgreat, great + 1)), ..rival.row.clone() }).is_none(), "another tally");
    assert!(ghost_with(&mut app, RankingRow { total_notes: rival.row.total_notes + 1, ..rival.row.clone() }).is_none(), "another note count");
    assert!(ghost_with(&mut app, RankingRow { replay_id: Some("rp_gone".into()), ..rival.row.clone() }).is_none(), "a replay the server lost");
    assert!(ghost_with(&mut app, rival.row.clone()).is_some(), "the row as it is");

    let source = GhostSource::of_row(&rival.row).expect("the row names its replay");
    let other_chart = GhostJob { md5: OTHER_CHART_MD5.to_string(), ..job_of(&app) };
    assert!(rejudge(&other_chart, &source).is_err(), "a replay of another chart");

    app.shared.config.judge.target = ScoreTarget::LocalBest;
    assert!(job_of(&app).sources.rival.is_none(), "the TARGET row does not ask for a rival");
}
