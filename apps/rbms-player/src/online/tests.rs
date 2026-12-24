//! The server's end of the line, for the tests of what the application does with a match.

use std::sync::mpsc::{Receiver, Sender, channel};

use rbms_match::PlayerView;

use super::*;
use crate::App;

/// How far the server's clock is ahead of the client's.
pub(crate) const SERVER_AHEAD_US: u64 = 5_000_000;

pub(crate) const ME: u32 = 1;
pub(crate) const OTHER: u32 = 2;

/// The server's end of the line.
pub(crate) struct FarEnd {
    pub(crate) hears: Receiver<ClientMessage>,
    say: Sender<Heard>,
}

impl FarEnd {
    /// Put `app` on a line whose other end the test has, connected as [`ME`].
    pub(crate) fn of(app: &mut App) -> FarEnd {
        let (say_to_server, hears) = channel();
        let (say, heard) = channel();
        app.shared.online.line = Some(Line { say: say_to_server, hears: heard });
        let far_end = FarEnd { hears, say };
        far_end.tell(app, Heard::Up { player: ME });
        let mut clock = ServerClock::default();
        clock.answered(0, 0, SERVER_AHEAD_US);
        far_end.tell(app, Heard::Clock { clock, online: 12, waiting: 3 });
        far_end
    }

    pub(crate) fn tell(&self, app: &mut App, heard: Heard) {
        self.say.send(heard).expect("the line is up");
        app.shared.poll_online();
    }

    pub(crate) fn say(&self, app: &mut App, message: ServerMessage) {
        self.tell(app, Heard::Said(message));
    }

    /// Everything the client has said since the last look.
    pub(crate) fn heard(&self) -> Vec<ClientMessage> {
        self.hears.try_iter().collect()
    }
}

pub(crate) fn md5(number: u32) -> String {
    format!("{number:032x}")
}

pub(crate) fn player(player: u32, name: &str) -> PlayerView {
    PlayerView { player, name: name.into(), hold: ChartHold::Have, online: true, ..PlayerView::default() }
}

pub(crate) fn chart(md5: &str) -> ChartRef {
    ChartRef {
        md5: md5.into(),
        title: "Aurora [ANOTHER]".into(),
        artist: "Capture Artist".into(),
        level: "12".into(),
        keys: 7,
        notes: 1_482,
        bpm: 178,
        length_ms: 124_000,
    }
}

pub(crate) fn room(kind: RoomKind, host: u32, players: Vec<PlayerView>, chart: Option<ChartRef>) -> RoomView {
    RoomView {
        code: "K7MQ4R".parse().expect("a code"),
        kind,
        phase: RoomPhase::Lobby,
        rules: RoomRules::default(),
        host,
        players,
        chart,
        songs: 0,
        locked_until_us: None,
        starts_at_us: None,
    }
}

impl OnlineMatch {
    /// What the server's clock reads at `at`, as [`FarEnd`] has it.
    pub(crate) fn server_us_at(&self, at: Instant) -> u64 {
        at.duration_since(self.epoch).as_micros() as u64 + SERVER_AHEAD_US
    }
}

/// The names of a full room, the player's own among them.
pub(crate) const NAMES: [&str; 8] = ["SEOK", "MIRAE", "KAZE", "NOVA", "HARU", "ORBIT", "LUMEN", "PIXEL"];

/// The players [`NAMES`] names, numbered from one, [`ME`] first.
pub(crate) fn full_room() -> Vec<PlayerView> {
    (1_u32..).zip(NAMES).map(|(number, name)| player(number, name)).collect()
}

/// Where everyone of [`full_room`] stands part of the way through a song: one is making the connection
/// again and one has given up.
pub(crate) fn full_standings(song_ms: i64) -> Vec<rbms_match::StandingRow> {
    use rbms_match::LiveState;
    let scores = [
        (2, LiveState::Playing, 612, 92.0),
        (ME, LiveState::Playing, 597, 84.0),
        (5, LiveState::Playing, 588, 61.0),
        (3, LiveState::Playing, 540, 100.0),
        (6, LiveState::Reconnecting, 502, 48.0),
        (7, LiveState::Playing, 477, 0.0),
        (8, LiveState::Playing, 391, 22.0),
        (4, LiveState::Forfeited, 120, 0.0),
    ];
    (1_u8..)
        .zip(scores)
        .map(|(rank, (player, state, ex, gauge))| {
            let score = LiveScore { song_ms, judged: 340, ex, combo: 40, gauge, failed: gauge <= 0.0 };
            rbms_match::StandingRow { player, rank: Some(rank), state, score }
        })
        .collect()
}

/// How the song ended for everyone of [`full_room`]: one finished without a word and one gave up.
pub(crate) fn full_result() -> Vec<ResultRow> {
    use rbms_match::LiveState;
    let ended = [
        (2, LiveState::Finished, [1_247, 184, 21, 5, 9, 4], 812, 6, 3),
        (ME, LiveState::Finished, [1_214, 226, 28, 3, 11, 7], 640, 6, 2),
        (5, LiveState::Finished, [1_120, 290, 48, 9, 15, 12], 511, 5, 0),
        (3, LiveState::Finished, [1_066, 312, 71, 12, 21, 9], 388, 4, 1),
        (6, LiveState::Finished, [990, 344, 88, 21, 39, 30], 302, 1, 0),
        (7, LiveState::Finished, [871, 402, 120, 33, 56, 41], 240, 3, 0),
        (4, LiveState::Forfeited, [80, 40, 6, 2, 1, 0], 61, 1, 0),
        (8, LiveState::Lost, [0; 6], 0, 0, 0),
    ];
    (1_u8..)
        .zip(ended)
        .map(|(rank, (player, state, [pgreat, great, good, bad, poor, empty_poor], max_combo, lamp, wins))| {
            let score = FinalScore { pgreat, great, good, bad, poor, empty_poor, max_combo, lamp };
            let is_lost = state == LiveState::Lost;
            let name = NAMES[player as usize - 1].to_owned();
            ResultRow {
                player,
                name,
                rank: (!is_lost).then_some(rank),
                state,
                ex: score.ex(),
                scored_notes: 1_482,
                score: (state == LiveState::Finished).then_some(score),
                wins,
            }
        })
        .collect()
}

/// Have `online` be in the middle of a song of [`full_room`].
pub(crate) fn play_a_song_in(online: &mut OnlineMatch, song_ms: i64) {
    let players = full_room();
    let order = rbms_match::LoadOrder {
        play: 1,
        chart: chart(&md5(1)),
        rules: RoomRules::default(),
        seed: 1,
        players: players.iter().map(|player| player.player).collect(),
    };
    let mut song = MatchSong::of(order, ME);
    song.step = Step::Playing;
    song.played_on(LiveScore { song_ms: 0, ex: 597, ..LiveScore::default() }, Instant::now());
    song.stands(1, full_standings(song_ms));
    online.me = ME;
    online.room = Some(room(RoomKind::Private, 2, players, Some(chart(&md5(1)))));
    online.song = Some(song);
}
