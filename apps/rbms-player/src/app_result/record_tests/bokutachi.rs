//! Which of the runs the player plays go to Bokutachi: the ones it ranks, once the player has turned
//! it on and typed a key. A test reaches no such server, so what is sent is seen waiting.

use rbms_judge::gauge_tables::GaugeSetId;
use rbms_judge::rule::JudgeRule;

use super::*;

/// The recorded chart played by hand under LR2's judge with the gauge set `gauge_set`.
fn played_as_lr2(gauge_set: Option<GaugeSetId>) -> PlaySession {
    let model = recorded_model();
    let mut session = PlaySession::new(model.clone(), SessionOptions::default());
    session.set_judge_setup(rbms_play::JudgeSetup { rule: JudgeRule::Lr2, gauge_set, ..rbms_play::JudgeSetup::default() });
    replay_inputs(session, &inputs_by_hand(&model, &HAND_OFFSETS_US, false))
}

/// An app that sends its runs to Bokutachi.
fn sending(tag: &str) -> AppShared {
    let mut shared = signed_out(tag);
    shared.config.network.bokutachi_send = true;
    shared.config.network.bokutachi_token = Some("key-of-a-test".to_owned());
    shared
}

fn waiting(shared: &AppShared) -> Option<serde_json::Value> {
    let text = std::fs::read_to_string(shared.settings_path.with_file_name("bokutachi-waiting.json")).ok()?;
    Some(serde_json::from_str(&text).expect("the file is JSON"))
}

/// A run judged and gauged as LR2 does it is written down for Bokutachi as it went, with no score
/// server of the player's own needed.
#[test]
fn a_run_played_as_lr2_goes_to_bokutachi_as_it_went() {
    let mut shared = sending("bokutachi-lr2");
    let (_, summary) = end_run(&mut shared, played_as_lr2(Some(GaugeSetId::Lr2)));
    let kept = waiting(&shared).expect("the run is kept for Bokutachi");
    assert_eq!(kept.as_array().map(Vec::len), Some(1), "{kept}");
    assert_eq!((&kept[0]["game"], &kept[0]["score"]["score"]), (&"bms-7k".into(), &summary.ex_score.into()), "{kept}");
    let counted = |name: &str| kept[0]["score"]["judgements"][name].as_u64().unwrap_or_default();
    assert_eq!(counted("pgreat") * 2 + counted("great"), u64::from(summary.ex_score), "Bokutachi takes no score its judgements do not add up to");
}

/// The judge without the gauge is not how LR2 plays, and beatoraja's own is not either: neither goes,
/// and the player is told what is asked for once, not after every run.
#[test]
fn a_run_bokutachi_does_not_rank_stays_here_and_is_explained_once() {
    let mut shared = sending("bokutachi-unranked");
    let said = crate::notify::exclusive(|| {
        end_run(&mut shared, played_by_hand(&HAND_OFFSETS_US, false));
        end_run(&mut shared, played_as_lr2(None));
        let mut said = Vec::new();
        crate::notify::drain(&mut said);
        said
    });
    assert_eq!(waiting(&shared), None);
    assert_eq!(said.iter().filter(|(_, text)| text.contains("Bokutachi")).count(), 1, "{said:?}");
}

/// With the switch off, or on with no key typed, nothing is written down for anyone else.
#[test]
fn nothing_is_kept_for_bokutachi_before_the_player_asks_for_it() {
    for (tag, send, key) in [("bokutachi-off", false, Some("key-of-a-test")), ("bokutachi-no-key", true, None)] {
        let mut shared = signed_out(tag);
        shared.config.network.bokutachi_send = send;
        shared.config.network.bokutachi_token = key.map(str::to_owned);
        end_run(&mut shared, played_as_lr2(Some(GaugeSetId::Lr2)));
        assert_eq!(waiting(&shared), None, "{tag}");
    }
}
