//! What the player is told of the charts a rival took, and that each is told once: across answers,
//! across starts of the game, and to one account alone.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use rbms_ir::{
    ChartId, CourseSubmission, OvertakenChart, OvertakingPlayer, PlayerProfile, ReplayData, ScoreRecord, ScoreServer, ScoreSubmission, ServerInfo,
    SubmitResponse,
};

use super::*;
use crate::ir_session::AccountSession;
use crate::{App, Config, LaunchOptions};

const SERVER: &str = "https://ir.invalid/api";
const PLAYER: &str = "me";

/// How long a test waits for an answer of its own server.
const ANSWER_WAIT: Duration = Duration::from_secs(10);

fn overtake(chart: &str, at: i64) -> RivalOvertake {
    RivalOvertake {
        player: OvertakingPlayer { id: "friend".into(), name: "Friend\n".into() },
        chart: OvertakenChart { md5: String::new(), sha256: chart.into(), title: format!("Song {chart}"), artist: String::new() },
        ex_score: 1_512,
        your_ex_score: 1_500,
        scratch_auto: false,
        overtaken_at: at,
    }
}

/// A score server that tells the same overtakes each time and counts how often it is asked.
struct OvertakeServer {
    overtakes: Vec<RivalOvertake>,
    asks: AtomicUsize,
}

impl ScoreServer for OvertakeServer {
    fn health(&self) -> Result<ServerInfo, IrError> {
        Err(IrError::Unsupported)
    }
    fn submit_score(&self, _sub: &ScoreSubmission) -> Result<SubmitResponse, IrError> {
        Err(IrError::Unsupported)
    }
    fn chart_ranking(&self, _chart: &ChartId, _limit: u32) -> Result<Vec<ScoreRecord>, IrError> {
        Err(IrError::Unsupported)
    }
    fn player_best(&self, _chart: &ChartId, _player: &PlayerId) -> Result<Option<ScoreRecord>, IrError> {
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
    fn rival_overtakes(&self, player: &PlayerId) -> Result<RivalOvertakeList, IrError> {
        assert_eq!(player.id, PLAYER, "the overtakes asked for are the signed-in player's");
        self.asks.fetch_add(1, Ordering::SeqCst);
        Ok(RivalOvertakeList { overtakes: self.overtakes.clone() })
    }
}

/// An app in a folder of this test's own, signed in to `server`, with one rival.
fn signed_in(tag: &str, server: &Arc<OvertakeServer>) -> App {
    let folder = std::env::temp_dir().join(format!("rbms-rival-overtakes-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let mut app = App::new(String::new(), Config::default(), LaunchOptions::default(), folder.join("settings.ron"));
    app.shared.config.network.server_url = Some(SERVER.into());
    app.shared.config.network.rivals = vec!["friend".into()];
    app.shared.server = server.clone();
    app.shared.session = AccountSession::restored(Some("token".into()), Some(PLAYER.into()));
    app
}

fn a_server(overtakes: Vec<RivalOvertake>) -> Arc<OvertakeServer> {
    Arc::new(OvertakeServer { overtakes, asks: AtomicUsize::new(0) })
}

/// Run the frames of the song select standing at `now` until the answer that is out has been taken.
fn land(app: &mut App, now: Instant) {
    let deadline = Instant::now() + ANSWER_WAIT;
    follow(&mut app.shared, now);
    while app.shared.rival_overtakes.asked.is_some() {
        assert!(Instant::now() < deadline, "the server never answered");
        std::thread::yield_now();
        follow(&mut app.shared, now);
    }
}

#[test]
fn one_overtake_is_told_whole_and_several_by_their_number_and_the_latest() {
    let (one, two) = (overtake("b", 20), overtake("a", 10));
    assert_eq!(line_of(&[]), None);
    assert_eq!(line_of(&[&one]), Some((NoticeText::RivalPassedYou, ["Friend".into(), "Song b".into(), "12".into()])));
    assert_eq!(line_of(&[&one, &two]), Some((NoticeText::RivalsPassedYou, ["2".into(), "Friend".into(), "Song b".into()])));
    let unnamed = RivalOvertake { player: OvertakingPlayer { id: "friend".into(), name: " ".into() }, ..one };
    assert_eq!(line_of(&[&unnamed]).expect("it is told").1[0], "friend");
}

#[test]
fn an_overtake_is_told_once_until_the_player_takes_the_chart_back_and_loses_it_again() {
    let app = signed_in("once", &a_server(Vec::new()));
    let path = &app.shared.settings_path;
    let account = FolderAccount::of(&app.shared).expect("the player is signed in");
    let list = |overtakes: Vec<RivalOvertake>| RivalOvertakeList { overtakes };
    assert_eq!(take(path, &account, &list(vec![overtake("a", 10)])).expect("news").0, NoticeText::RivalPassedYou);
    assert_eq!(take(path, &account, &list(vec![overtake("a", 10)])), None, "the same answer again");
    let line = take(path, &account, &list(vec![overtake("b", 20), overtake("a", 10)])).expect("news");
    assert_eq!((line.0, line.1[1].as_str()), (NoticeText::RivalPassedYou, "Song b"), "the new one alone");
    assert_eq!(take(path, &account, &list(vec![overtake("b", 20)])), None, "the player took a chart back");
    assert_eq!(take(path, &account, &list(vec![overtake("a", 30), overtake("b", 20)])).expect("news").1[1], "Song a", "and lost it again");
}

#[test]
fn the_server_is_asked_again_only_after_a_while_and_not_without_rivals() {
    let server = a_server(vec![overtake("a", 10)]);
    let mut app = signed_in("asks", &server);
    let start = Instant::now();
    land(&mut app, start);
    land(&mut app, start + ASK_EVERY - Duration::from_millis(1));
    assert_eq!(server.asks.load(Ordering::SeqCst), 1);
    land(&mut app, start + ASK_EVERY);
    assert_eq!(server.asks.load(Ordering::SeqCst), 2);
    app.shared.config.network.rivals.clear();
    land(&mut app, start + ASK_EVERY * 3);
    assert_eq!(server.asks.load(Ordering::SeqCst), 2, "a player with no rivals has nobody to be passed by");
}

#[test]
fn signing_out_forgets_what_was_told() {
    let server = a_server(vec![overtake("a", 10)]);
    let mut app = signed_in("sign-out", &server);
    let now = Instant::now();
    land(&mut app, now);
    let kept = told_path(&app.shared.settings_path);
    assert!(kept.exists());
    app.shared.session = AccountSession::restored(None, None);
    follow(&mut app.shared, now);
    assert!(!kept.exists());
}
