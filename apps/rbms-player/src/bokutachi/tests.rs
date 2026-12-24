use std::cell::RefCell;
use std::time::{Duration, Instant};

use super::*;
use crate::{App, Config, LaunchOptions};

/// How long a test waits for the worker: far past what it takes to be refused by its own machine.
const PATIENCE: Duration = Duration::from_secs(60);

const AS_LR2: TachiRun = TachiRun { lr2_judge: true, lr2_gauge: true, native_gauge: false, charge_notes: false, by_controller: false, course_stage: false };

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rbms-bokutachi-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the folder is writable");
    dir
}

/// A score of the chart `md5`, whose EX tells it from the others.
fn waiting(md5: &str, ex: u32) -> WaitingScore {
    let submission = ScoreSubmission { ex_score: ex, ..crate::ir_ext::tests::submission() };
    let (game, score) = tachi_score(&submission, AS_LR2).expect("it is ranked");
    WaitingScore { game, md5: md5.to_owned(), score }
}

fn file_with(tag: &str, scores: &[WaitingScore]) -> PathBuf {
    let file = folder(tag).join(WAITING_FILE);
    for score in scores {
        add_waiting(&file, score.clone()).expect("it is kept");
    }
    file
}

fn left(file: &Path) -> Vec<u32> {
    read_waiting(file).expect("the file reads").iter().map(|waiting| waiting.score.score).collect()
}

fn taken(scores: &[TachiScore]) -> Result<TachiOutcome, IrError> {
    Ok(TachiOutcome { taken: scores.len(), ..TachiOutcome::default() })
}

/// Scores are handed over ranking by ranking, and the file is gone once every one was answered for.
#[test]
fn what_waits_is_handed_over_by_ranking_and_then_waits_no_more() {
    let double = WaitingScore { game: TachiGame::FourteenKeys, ..waiting("b", 2) };
    let file = file_with("sent", &[waiting("a", 1), double, waiting("c", 3)]);
    let handed = RefCell::new(Vec::new());
    let sent = send_waiting(&file, |_| false, &|game, scores| {
        handed.borrow_mut().push((game, scores.iter().map(|score| score.score).collect::<Vec<_>>()));
        taken(scores)
    });
    let sent = sent.expect("the file reads");
    assert_eq!(handed.into_inner(), [(TachiGame::SevenKeys, vec![1, 3]), (TachiGame::FourteenKeys, vec![2])]);
    assert_eq!((sent.taken, sent.waiting, sent.stopped.is_none()), (3, 0, true));
    assert!(!file.exists(), "nothing waits and the file is still there");
}

/// A server that is not reached, or a key it does not take, leaves the scores where they are.
#[test]
fn a_score_nobody_answered_for_goes_on_waiting() {
    for (tag, error) in
        [("offline", IrError::Network("no route".into())), ("key", IrError::Unauthorized("no such key".into())), ("moved", IrError::Server(307, String::new()))]
    {
        let file = file_with(tag, &[waiting("a", 1), waiting("b", 2)]);
        let error = RefCell::new(Some(error));
        let sent = send_waiting(&file, |_| false, &|_, _| Err(error.borrow_mut().take().expect("asked once"))).expect("the file reads");
        assert_eq!((sent.taken, sent.waiting, sent.stopped.is_some()), (0, 2, true), "{tag}");
        assert_eq!(left(&file), [1, 2], "{tag}");
    }
}

/// One score Tachi cannot read refuses the whole batch it is in; the others go without it, and it is
/// not tried again.
#[test]
fn one_bad_score_does_not_hold_up_the_others() {
    let file = file_with("bad", &[waiting("a", 1), waiting("b", 2), waiting("c", 3)]);
    let sent = send_waiting(&file, |_| false, &|_, scores| match scores.iter().any(|score| score.score == 2) {
        true => Err(IrError::Server(STATUS_BAD_REQUEST, "bad score".into())),
        false => taken(scores),
    })
    .expect("the file reads");
    assert_eq!((sent.taken, sent.refused.as_slice(), sent.waiting), (2, ["bad score".to_owned()].as_slice(), 0));
}

/// A chart that picks its notes at random has no place there, which only the library knows.
#[test]
fn a_chart_that_picks_its_notes_is_left_out() {
    let file = file_with("random", &[waiting("a", 1), waiting("b", 2)]);
    let sent = send_waiting(&file, |md5| md5 == "a", &|_, scores| taken(scores)).expect("the file reads");
    assert_eq!((sent.taken, sent.random_charts, sent.waiting), (1, true, 0));
}

/// A run recorded while the worker is out is not lost to what the worker takes out of the file.
#[test]
fn a_run_added_while_others_are_sent_goes_on_waiting() {
    let file = file_with("meanwhile", &[waiting("a", 1)]);
    let sent = send_waiting(&file, |_| false, &|_, scores| {
        add_waiting(&file, waiting("b", 2)).expect("it is kept");
        taken(scores)
    })
    .expect("the file reads");
    assert_eq!((sent.waiting, left(&file)), (1, vec![2]));
}

/// A file something else spoilt is said to be so and left for the player, not written over.
#[test]
fn a_file_that_does_not_read_is_not_written_over() {
    let file = folder("spoilt").join(WAITING_FILE);
    std::fs::write(&file, "not a list").expect("the fixture is written");
    assert!(add_waiting(&file, waiting("a", 1)).is_err());
    assert!(send_waiting(&file, |_| false, &|_, scores| taken(scores)).is_err());
    assert_eq!(std::fs::read_to_string(&file).expect("it is there"), "not a list");
}

/// What an earlier session left is sent for when the application starts, and stays when nobody answers.
#[test]
fn what_an_earlier_session_left_is_tried_again_at_the_start() {
    let file = file_with("start", &[waiting("a", 1)]);
    let mut config = Config::default();
    config.network.bokutachi_send = true;
    config.network.bokutachi_token = Some("key-of-a-test".to_owned());
    let mut app = App::new(String::new(), config, LaunchOptions::default(), file.with_file_name("settings.ron"));
    let said = crate::notify::exclusive(|| {
        let deadline = Instant::now() + PATIENCE;
        app.shared.poll_bokutachi();
        assert!(app.shared.bokutachi.answer.is_some(), "nothing was tried");
        while app.shared.bokutachi.answer.is_some() {
            assert!(Instant::now() < deadline, "the worker never answered");
            app.shared.poll_bokutachi();
            std::thread::yield_now();
        }
        let mut said = Vec::new();
        crate::notify::drain(&mut said);
        said
    });
    assert!(said.iter().any(|(_, text)| text.contains("Bokutachi not reached") && text.ends_with(": 1")), "{said:?}");
    assert_eq!(left(&file), [1]);
}
