//! ONLINE MATCH as the application goes through it, with the test at the server's end of the line.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use rbms_config::{LaneOption, Preset, PresetChart, PresetValues};
use rbms_library::Library;
use rbms_match::{LiveScore, LiveState, LoadOrder, ServerMessage, StandingRow};

use super::*;
use crate::online::tests::{FarEnd, ME, OTHER, chart, md5 as made_up_md5, player, room};
use crate::online::{Heard, StartCue, Step};
use crate::stage::render_tests::{FRAME_DT, app};
use crate::stage::select::tests::entry;
use crate::stage::{HeadlessCanvas, PlayState, StageId};
use crate::{App, CH, CW};

/// A seven-key chart with two notes in its first key, at two and three seconds, and one in its sixth
/// and one on the turntable at two.
const CHART: &[u8] = b"#PLAYER 1\n#TITLE Match\n#ARTIST Fixture\n#BPM 120\n#PLAYLEVEL 7\n#WAV01 a.wav\n#00111:0101\n#00118:01\n#00116:01\n";
const NOTES: u32 = 4;

/// How far apart the frames of a walk are, and how many are given to a screen to come up.
const FRAME: Duration = Duration::from_millis(20);
const FRAMES_TO_COME_UP: usize = 400;

/// An app whose library holds the fixture chart, written to a folder of the test's own.
fn app_with_the_chart(tag: &str) -> (App, String) {
    let folder = std::env::temp_dir().join(format!("rbms-online-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder for the chart");
    let path: PathBuf = folder.join("match.bms");
    std::fs::write(&path, CHART).expect("the chart is written");
    let md5 = crate::app_play::decode_chart(CHART, "match.bms").expect("a chart").md5;
    let mut app = app();
    let mut song = entry("Match", "Fixture", "7");
    song.path = path;
    song.md5.clone_from(&md5);
    song.mode = rbms_model::Mode::BEAT_7K;
    app.shared.library = Library::from_songs(vec![song]);
    app.shared.rebuild_select_items();
    (app, md5)
}

fn load_order(md5: &str, rules: RoomRules, players: Vec<u32>) -> LoadOrder {
    LoadOrder { play: 9, chart: chart(md5), rules, seed: 77, players }
}

/// One frame of the application at `now`, on a canvas of the test's. A sound device the machine may
/// have is let go of, so the song runs on the clock the test stops.
fn frame(app: &mut App, pixels: &mut HeadlessCanvas, now: Instant) {
    app.shared.stop_clocks_at(now);
    app.shared.audio = None;
    app.shared.poll_online();
    let transition = app.stage.update(&mut FrameCtx { shared: &mut app.shared, now, dt: FRAME_DT });
    app.switch(transition);
    app.follow_match();
    app.shared.hot.clear();
    app.stage.draw(&mut FrameCtx { shared: &mut app.shared, now, dt: FRAME_DT }, &mut Canvas::Headless(pixels));
}

fn playing(app: &App) -> &PlayState {
    let Stage::Play(play) = &app.stage else {
        panic!("{:?} is up instead of the play screen", app.stage);
    };
    play
}

#[test]
fn the_room_is_told_once_whether_the_chart_is_here() {
    let (mut app, md5) = app_with_the_chart("hold");
    let far_end = FarEnd::of(&mut app);
    let players = || vec![player(ME, "ME"), player(OTHER, "OTHER")];
    far_end.say(&mut app, ServerMessage::Room { room: room(RoomKind::Private, OTHER, players(), Some(chart(&md5))) });
    assert_eq!(far_end.heard(), vec![ClientMessage::ChartState { md5: md5.clone(), hold: ChartHold::Have }]);
    far_end.say(&mut app, ServerMessage::Room { room: room(RoomKind::Private, OTHER, players(), Some(chart(&md5))) });
    assert!(far_end.heard().is_empty(), "nothing has changed");
    let another = made_up_md5(5);
    far_end.say(&mut app, ServerMessage::Room { room: room(RoomKind::Private, OTHER, players(), Some(chart(&another))) });
    assert_eq!(far_end.heard(), vec![ClientMessage::ChartState { md5: another, hold: ChartHold::Missing }]);
}

#[test]
fn a_question_about_charts_is_answered_by_the_library() {
    let (mut app, md5) = app_with_the_chart("asked");
    let far_end = FarEnd::of(&mut app);
    far_end.say(&mut app, ServerMessage::Asked { question: 4, charts: vec![made_up_md5(5), md5, made_up_md5(6)] });
    assert_eq!(far_end.heard(), vec![ClientMessage::Have { question: 4, owned: vec![1] }]);
}

#[test]
fn a_random_match_is_waited_for_with_the_songs_of_the_list() {
    let (mut app, md5) = app_with_the_chart("queue");
    let far_end = FarEnd::of(&mut app);
    app.shared.queue_for_a_match(KeyCount::Seven);
    assert_eq!(far_end.heard(), vec![ClientMessage::Queue { keys: KeyCount::Seven, scratch_auto: false, charts: vec![md5.clone()] }]);
    far_end.say(&mut app, ServerMessage::OfferWanted);
    assert_eq!(far_end.heard(), vec![ClientMessage::Offer { charts: Vec::new() }]);
    far_end.say(&mut app, ServerMessage::Room { room: room(RoomKind::Random, ME, vec![player(ME, "ME"), player(OTHER, "OTHER")], None) });
    assert!(app.shared.online.queue.is_none());
    app.follow_match();
    assert_eq!(app.stage.id(), StageId::Online, "the screen comes up when players are found");
    far_end.say(&mut app, ServerMessage::PickThis { md5: md5.clone() });
    let picked = far_end.heard();
    assert!(matches!(picked.as_slice(), [ClientMessage::Pick { chart }] if chart.md5 == md5 && chart.notes == NOTES && chart.keys == 7), "{picked:?}");
}

#[test]
fn a_wait_goes_on_after_a_lost_connection() {
    let (mut app, _) = app_with_the_chart("requeue");
    let far_end = FarEnd::of(&mut app);
    app.shared.queue_for_a_match(KeyCount::Seven);
    far_end.heard();
    far_end.tell(&mut app, Heard::Down);
    assert_eq!(app.shared.online.link, LinkState::Lost);
    far_end.tell(&mut app, Heard::Up { player: ME });
    assert!(matches!(far_end.heard().as_slice(), [ClientMessage::Queue { .. }]));
}

/// The whole of a song: everyone's chart is waited for, the first beat comes when the server said,
/// the score is told while it plays, and the player's settings are the player's again afterwards.
#[test]
fn a_song_starts_when_the_server_says_and_leaves_the_settings_as_they_were() {
    let (mut app, md5) = app_with_the_chart("song");
    app.shared.config.play.lane_option = LaneOption::Battle;
    app.shared.config.play.playback_percent = 80;
    app.shared.config.play.autoplay = true;
    let own = app.shared.config.play.clone();
    let far_end = FarEnd::of(&mut app);
    let players = vec![player(ME, "ME"), player(OTHER, "OTHER")];
    far_end.say(&mut app, ServerMessage::Room { room: room(RoomKind::Private, ME, players, Some(chart(&md5))) });
    far_end.heard();
    far_end.say(&mut app, ServerMessage::Load { order: load_order(&md5, RoomRules::default(), vec![ME, OTHER]) });

    let mut pixels = HeadlessCanvas::new(CW / 4, CH / 4);
    let mut now = Instant::now();
    let mut told = Vec::new();
    for _ in 0..FRAMES_TO_COME_UP {
        now += FRAME;
        frame(&mut app, &mut pixels, now);
        told.extend(far_end.heard());
        if !told.is_empty() {
            break;
        }
    }
    let [ClientMessage::Loaded { play: 9, notes: NOTES, scored_notes: NOTES, ready_ms, .. }] = told.as_slice() else {
        panic!("the server hears that the chart is in, and nothing else: {told:?}");
    };
    assert!(*ready_ms > 0);
    let play = &app.shared.config.play;
    assert_eq!((play.lane_option, play.playback_percent, play.autoplay), (LaneOption::Off, 100, false), "the room's rules are in force");
    assert_eq!(app.shared.settings_to_save().play, own, "the settings file keeps the player's own");

    for _ in 0..200 {
        now += FRAME;
        frame(&mut app, &mut pixels, now);
    }
    assert_eq!(playing(&app).chart_ms(), 0, "the song waits for the server");
    assert!(app.shared.online.start_cue() == Some(StartCue::Wait) && far_end.heard().is_empty());

    let start = now + Duration::from_millis(3_005);
    let start_us = app.shared.online.server_us_at(start);
    far_end.say(&mut app, ServerMessage::StartAt { play: 9, server_us: start_us });
    while now + FRAME < start + Duration::from_millis(1_000) {
        now += FRAME;
        frame(&mut app, &mut pixels, now);
        let played = now.saturating_duration_since(start).as_millis() as i64;
        assert!((playing(&app).chart_ms() - played).abs() <= 1, "the chart is at {} ms instead of {played}", playing(&app).chart_ms());
    }
    let heard = far_end.heard();
    assert!((5..=7).contains(&heard.len()) && heard.iter().all(|message| matches!(message, ClientMessage::Progress { play: 9, .. })), "{heard:?}");

    let rows = vec![StandingRow { player: OTHER, rank: Some(1), state: LiveState::Playing, score: LiveScore { song_ms: 900, ex: 0, ..LiveScore::default() } }];
    far_end.say(&mut app, ServerMessage::Standings { play: 9, rows });
    assert_eq!(app.shared.online.rival().map(|rival| (rival.player, rival.lead)), Some((OTHER, 0)));

    for _ in 0..FRAMES_TO_COME_UP * 2 {
        now += FRAME;
        frame(&mut app, &mut pixels, now);
        if app.stage.id() == StageId::Result {
            break;
        }
    }
    assert_eq!(app.stage.id(), StageId::Result, "an empty gauge does not end the song before its time");
    let heard = far_end.heard();
    let Some(ClientMessage::Finish { play: 9, score }) = heard.last() else {
        panic!("the counts are told at the end: {heard:?}");
    };
    assert_eq!((score.poor, score.ex()), (NOTES, 0));
    assert!(!crate::app_result::offers_retry(&app.shared), "the song of a match is played once");

    let back = app.shared.leave_play();
    app.switch(back);
    app.follow_match();
    assert_eq!(app.stage.id(), StageId::Online);
    assert_eq!(app.shared.config.play, own);
}

/// The song is played on the set the player has for its chart, and what the room rules out goes into
/// no set.
#[test]
fn a_song_takes_up_the_set_of_its_chart_and_leaves_the_rules_out_of_it() {
    let (mut app, md5) = app_with_the_chart("preset");
    let values = PresetValues { hispeed: 3.0, lane_option: LaneOption::Battle, ..PresetValues::default() };
    app.shared.config.add_preset(Preset { keys: "7K".to_owned(), values, ..Preset::default() });
    let far_end = FarEnd::of(&mut app);
    far_end.say(&mut app, ServerMessage::Room { room: room(RoomKind::Private, ME, vec![player(ME, "ME"), player(OTHER, "OTHER")], Some(chart(&md5))) });
    far_end.say(&mut app, ServerMessage::Load { order: load_order(&md5, RoomRules::default(), vec![ME, OTHER]) });
    let mut pixels = HeadlessCanvas::new(CW / 4, CH / 4);
    let mut now = Instant::now();
    while app.stage.id() != StageId::Play {
        now += FRAME;
        frame(&mut app, &mut pixels, now);
    }
    let play = &app.shared.config.play;
    assert_eq!((app.shared.config.presets.in_use, play.hispeed, play.lane_option), (Some(0), 3.0, LaneOption::Off));
    app.shared.follow_preset("another", &PresetChart { keys: "14K", bpm: 150.0, level: None });
    assert_eq!(app.shared.config.presets.in_use, Some(0), "the set stands for as long as the song does");
    app.switch(Transition::Back);
    app.follow_match();
    app.shared.config.use_preset(None);
    assert_eq!(app.shared.config.presets.sets[0].values, values);
}

#[test]
fn a_song_left_part_way_is_given_up() {
    let (mut app, md5) = app_with_the_chart("left");
    let far_end = FarEnd::of(&mut app);
    far_end.say(&mut app, ServerMessage::Room { room: room(RoomKind::Private, ME, vec![player(ME, "ME"), player(OTHER, "OTHER")], Some(chart(&md5))) });
    far_end.say(&mut app, ServerMessage::Load { order: load_order(&md5, RoomRules::default(), vec![ME, OTHER]) });
    let mut pixels = HeadlessCanvas::new(CW / 4, CH / 4);
    let mut now = Instant::now();
    while app.stage.id() != StageId::Play || app.shared.online.song.as_ref().is_none_or(|song| song.step != Step::Loaded) {
        now += FRAME;
        frame(&mut app, &mut pixels, now);
    }
    far_end.heard();
    app.switch(Transition::Back);
    app.follow_match();
    assert_eq!(far_end.heard(), vec![ClientMessage::Forfeit { play: 9 }]);
    assert!(!app.shared.online.is_in_a_song());
}

/// The server sends the result whenever somebody is done. Who has played the song reads it as it
/// grows and can put it away until it is settled, and who watches sees it once it is.
#[test]
fn a_result_is_read_as_it_grows_and_comes_back_when_it_is_settled() {
    let (mut app, md5) = app_with_the_chart("result");
    let far_end = FarEnd::of(&mut app);
    let playing_room = |phase| RoomView { phase, ..room(RoomKind::Private, OTHER, vec![player(ME, "ME"), player(OTHER, "OTHER")], Some(chart(&md5))) };
    let row = |player, state| rbms_match::ResultRow { player, name: String::new(), rank: Some(1), state, ex: 0, scored_notes: NOTES, score: None, wins: 0 };
    let growing = || ServerMessage::Result { play: 9, rows: vec![row(ME, LiveState::Finished), row(OTHER, LiveState::Playing)] };
    let settled = || ServerMessage::Result { play: 9, rows: vec![row(ME, LiveState::Finished), row(OTHER, LiveState::Finished)] };

    for (step, sees_it_grow) in [(Step::Finished, true), (Step::Out, false)] {
        far_end.say(&mut app, ServerMessage::Room { room: playing_room(RoomPhase::Playing) });
        far_end.say(&mut app, ServerMessage::Load { order: load_order(&md5, RoomRules::default(), vec![ME, OTHER]) });
        app.shared.online.song.as_mut().expect("a song").step = step;
        far_end.say(&mut app, growing());
        assert_eq!(View::of(&app.shared.online), if sees_it_grow { View::Result } else { View::Watching }, "{step:?}");
        app.shared.online.close_result();
        far_end.say(&mut app, growing());
        assert_eq!(View::of(&app.shared.online), View::Watching, "{step:?}");
        far_end.say(&mut app, settled());
        assert_eq!(View::of(&app.shared.online), View::Result, "{step:?}");
        far_end.say(&mut app, ServerMessage::Room { room: playing_room(RoomPhase::Lobby) });
        app.shared.online.close_result();
        assert_eq!(View::of(&app.shared.online), View::Room, "{step:?}");
        assert!(app.shared.online.song.is_none());
    }
}

#[test]
fn a_song_that_cannot_be_played_is_said_so_at_once() {
    let (mut app, _) = app_with_the_chart("cannot");
    let far_end = FarEnd::of(&mut app);
    far_end.say(&mut app, ServerMessage::Load { order: load_order(&made_up_md5(5), RoomRules::default(), vec![ME, OTHER]) });
    app.follow_match();
    assert_eq!(far_end.heard(), vec![ClientMessage::LoadFailed { play: 9 }]);
    assert_eq!(app.stage.id(), StageId::Select);
}

#[test]
fn a_song_somebody_else_plays_is_watched() {
    let (mut app, md5) = app_with_the_chart("watch");
    let far_end = FarEnd::of(&mut app);
    far_end.say(&mut app, ServerMessage::Load { order: load_order(&md5, RoomRules::default(), vec![OTHER, 3]) });
    app.follow_match();
    assert!(far_end.heard().is_empty());
    assert_eq!(app.stage.id(), StageId::Select);
}
