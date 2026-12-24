//! ONLINE MATCH as a player sees it: every face of its screen, and the standings over a run the
//! default pack draws.
//!
//! What is held on every machine is that each face draws, that none of them is another one, and that
//! the standings leave the note field alone. The frames themselves are for a person to look at, where
//! [`CAPTURE_DIR_ENV`] names a folder.

use rbms_match::{ChartHold, KeyCount, RoomKind, RoomPhase, RoomRules, RoomSummary, ServerMessage};
use rbms_model::Language;

use super::*;
use crate::online::tests::{FarEnd, ME, OTHER, chart, full_result, full_room, full_standings, md5, play_a_song_in, player, room};
use crate::stage::online::OnlineState;
use crate::text::settings::InstalledLanguage;

/// The size the faces are drawn at.
const SIZE: (u32, u32) = (1_920, 1_080);

/// When a run is far enough in for the standings to be worth looking at, in milliseconds.
const INTO_THE_SONG_MS: i64 = 9_000;

/// The columns of the default pack's note field, at the size the pack is authored at, as a share of
/// the width.
const FIELD_ENDS: f32 = 0.35;

fn summary(code: &str, host: &str, players: u8, phase: RoomPhase, title: &str) -> RoomSummary {
    let chart = (!title.is_empty()).then(|| rbms_match::ChartRef { title: title.into(), ..chart(&md5(2)) });
    RoomSummary { code: code.parse().expect("a code"), host: host.into(), players, rules: RoomRules::default(), phase, chart }
}

/// Put the match of `app` in one state after another, each under the name its frame is saved under.
type Face = (&'static str, fn(&FarEnd, &mut App));

const FACES: [Face; 8] = [
    ("lobby", |far_end, app| {
        let rooms = vec![
            summary("K7MQ4R", "MIRAE", 5, RoomPhase::Lobby, "Aurora [ANOTHER]"),
            summary("P3XW9T", "KAZE", 2, RoomPhase::Lobby, ""),
            summary("H8NC2V", "ORBIT", 7, RoomPhase::Playing, "Seventh Horizon [HYPER]"),
        ];
        far_end.say(app, ServerMessage::Rooms { rooms });
    }),
    ("waiting", |_, app| app.shared.queue_for_a_match(KeyCount::Seven)),
    ("room-host", |far_end, app| {
        let mut players = full_room();
        players.truncate(6);
        for (at, seat) in players.iter_mut().enumerate() {
            seat.ready = at % 2 == 1;
        }
        players[2].hold = ChartHold::Downloading(64);
        players[4].hold = ChartHold::Missing;
        players[1].wins = 2;
        players[0].wins = 1;
        far_end.say(app, ServerMessage::Room { room: room(RoomKind::Private, ME, players, Some(chart(&md5(1)))) });
    }),
    ("room-missing", |far_end, app| {
        let mut players = full_room();
        players.truncate(4);
        players[0].hold = ChartHold::Missing;
        players[2].ready = true;
        far_end.say(app, ServerMessage::Room { room: room(RoomKind::Public, OTHER, players, Some(chart(&md5(1)))) });
    }),
    ("random", |far_end, app| {
        let players = vec![player(ME, "SEOK"), player(OTHER, "MIRAE")];
        far_end.say(app, ServerMessage::Room { room: room(RoomKind::Random, OTHER, players, Some(chart(&md5(1)))) });
    }),
    ("loading", |far_end, app| {
        let mut players = full_room();
        players.iter_mut().for_each(|seat| seat.loaded = seat.player % 3 != 0);
        players[0].watching = true;
        let room = rbms_match::RoomView { phase: RoomPhase::Loading, ..room(RoomKind::Private, OTHER, players, Some(chart(&md5(1)))) };
        far_end.say(app, ServerMessage::Room { room });
    }),
    ("watching", |far_end, app| {
        let room = rbms_match::RoomView { phase: RoomPhase::Playing, ..room(RoomKind::Private, OTHER, full_room(), Some(chart(&md5(1)))) };
        far_end.say(app, ServerMessage::Room { room });
        let order = rbms_match::LoadOrder { play: 1, chart: chart(&md5(1)), rules: RoomRules::default(), seed: 1, players: vec![2, 3, 4, 5, 6, 7, 8] };
        far_end.say(app, ServerMessage::Load { order });
        let playing = full_standings(INTO_THE_SONG_MS).into_iter().filter(|row| row.player != ME);
        let rows = (1..).zip(playing).map(|(rank, row)| rbms_match::StandingRow { rank: Some(rank), ..row }).collect();
        far_end.say(app, ServerMessage::Standings { play: 1, rows });
    }),
    ("result", |far_end, app| {
        far_end.say(app, ServerMessage::Room { room: room(RoomKind::Private, OTHER, full_room(), Some(chart(&md5(1)))) });
        let order = rbms_match::LoadOrder { play: 1, chart: chart(&md5(1)), rules: RoomRules::default(), seed: 1, players: vec![2] };
        far_end.say(app, ServerMessage::Load { order });
        far_end.say(app, ServerMessage::Result { play: 1, rows: full_result() });
    }),
];

#[test]
fn every_face_of_the_online_match_screen_is_drawn_in_every_language() {
    for language in Language::ALL {
        let _installed = InstalledLanguage::new(language);
        let mut drawn: Vec<Vec<u8>> = Vec::new();
        for (name, put) in FACES {
            let mut app = app();
            let far_end = FarEnd::of(&mut app);
            put(&far_end, &mut app);
            let name = format!("online-{name}-{language:?}").to_lowercase();
            let shot = Shot { name: &name, size: SIZE, scene_us: SCENE_START_US, document: None };
            let pixels = shot.take(&mut app, OnlineState::stage).expect("a built-in screen is always drawn");
            let frame = pixels.rgba().to_vec();
            assert!(!drawn.contains(&frame), "{name} is drawn as another face");
            drawn.push(frame);
        }
    }
}

/// The standings of a full room over a run of the default pack: none of them is drawn on the note
/// field. The run is paced against whoever leads either way, and the pack may write that difference on
/// the field, so what is laid beside the full room is a room of the two who lead it.
#[test]
fn the_standings_of_a_full_room_leave_the_note_field_of_the_default_pack_alone() {
    const LEADING: usize = 2;
    let text = mode_chart("Aurora [ANOTHER]", &[SEVEN_KEYS_FIRST]);
    let run = enter_play_scene(&default_pack(), "online-play", Path::new("aurora.bms"), chart_model(&text, "aurora.bms", None), PlayEnding::StillPlaying);
    let EnteredPlay { mut app, screen, size, arrived, _keysounds, .. } = run.expect("the default pack plays seven keys");
    let mut pixels = HeadlessCanvas::new(size.0, size.1);
    wait_for_scene_document(&mut app, screen, &mut Canvas::Headless(&mut pixels)).expect("the document compiles");
    let play = &app.shared.skins.document(screen).expect("the document is there").play;
    let times = (i64::from(play.loadend), i64::from(play.playstart));
    let mut clocks = PlayClocks::default();
    clocks.open(&mut app, &mut pixels, &arrived, times, |_, _, _, _| Ok(())).expect("the chart begins");
    clocks.play_on(&mut app, INTO_THE_SONG_MS, &mut Canvas::Headless(&mut pixels)).expect("the chart plays");

    play_a_song_in(&mut app.shared.online, INTO_THE_SONG_MS);
    let mut frame_of = |seen: usize| {
        app.shared.online.song.as_mut().expect("a song is on").rows.truncate(seen);
        clocks.frame_after(&mut app, 0, Some(&mut Canvas::Headless(&mut pixels))).expect("the chart plays");
        pixels.rgba().to_vec()
    };
    let full = frame_of(usize::from(rbms_match::MAX_PLAYERS));
    let of_two = frame_of(LEADING);
    save("online-play", CAPTURE_EXTENSION, size, &full);
    let field_ends = (size.0 as f32 * FIELD_ENDS) as usize;
    let field = |rgba: &[u8]| rgba.chunks(size.0 as usize * 4).flat_map(|row| row[..field_ends * 4].to_vec()).collect::<Vec<u8>>();
    assert!(full != of_two, "the standings are not drawn");
    assert!(field(&full) == field(&of_two), "the standings are drawn over the note field");
}
