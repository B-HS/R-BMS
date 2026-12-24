//! The messages themselves.

use serde::{Deserialize, Serialize};

use crate::rules::{KeyCount, RoomKind, RoomRules};
use crate::{MAX_CHART_TEXT_CHARS, RoomCode};

/// What a room says of the chart it is about to play. The file is known by its `md5`; the rest is for
/// the players who do not have it. Where to get it is never said here: each client looks that up in
/// its own difficulty tables and on the score server, so nobody can put a link on another's screen.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ChartRef {
    pub md5: String,
    pub title: String,
    pub artist: String,
    pub level: String,
    pub keys: u8,
    pub notes: u32,
    pub bpm: u32,
    pub length_ms: u32,
}

/// How many characters an md5 is written in.
const MD5_CHARS: usize = 32;

/// Whether `text` is an md5 as every side writes one: 32 lowercase hexadecimal digits.
pub fn is_md5(text: &str) -> bool {
    text.len() == MD5_CHARS && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// `text` on one line and no longer than a message may carry it.
fn shown(text: &str) -> String {
    text.chars().filter(|character| !character.is_control()).take(MAX_CHART_TEXT_CHARS).collect()
}

impl ChartRef {
    /// The chart with its texts cut to what a message may carry and freed of control characters.
    pub fn trimmed(self) -> ChartRef {
        ChartRef { title: shown(&self.title), artist: shown(&self.artist), level: shown(&self.level), ..self }
    }
}

/// Whether a player has the room's chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartHold {
    /// The player's client has not said yet.
    #[default]
    Unknown,
    Have,
    Missing,
    /// On its way, with how much of it has arrived in percent.
    Downloading(u8),
}

/// How a player's song stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveState {
    #[default]
    Playing,
    /// Played to the end, with the final counts in.
    Finished,
    /// The player's connection is gone and may come back.
    Reconnecting,
    /// Stopped by the player.
    Forfeited,
    /// Not back in time to hand the final counts in.
    Lost,
    #[serde(other)]
    Other,
}

/// A player's score while the song plays.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LiveScore {
    /// Where in the song the score was read.
    pub song_ms: i64,
    /// How many notes had been judged by then.
    pub judged: u32,
    pub ex: u32,
    pub combo: u32,
    pub gauge: f32,
    /// Whether the gauge has run out. The song goes on all the same.
    pub failed: bool,
}

/// A player's counts at the end of the song.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FinalScore {
    pub pgreat: u32,
    pub great: u32,
    pub good: u32,
    pub bad: u32,
    /// Notes that were missed.
    pub poor: u32,
    pub empty_poor: u32,
    pub max_combo: u32,
    /// The lamp, by the number the score server files it under.
    pub lamp: u8,
}

impl FinalScore {
    /// The EX SCORE the counts come to. The server ranks by this and takes no total from a client.
    pub fn ex(&self) -> u32 {
        self.pgreat.saturating_mul(2).saturating_add(self.great)
    }

    /// How many notes the counts judge. An empty POOR judges none.
    pub fn judged(&self) -> u32 {
        [self.pgreat, self.great, self.good, self.bad, self.poor].into_iter().fold(0, u32::saturating_add)
    }

    /// BAD and POOR together, the empty ones included.
    pub fn bp(&self) -> u32 {
        self.bad.saturating_add(self.poor).saturating_add(self.empty_poor)
    }
}

/// What a client says.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    /// The first message of a connection. `ticket` comes from the score server's site and is good
    /// for one connection; `resume` is the word of the connection this one takes the place of.
    Hello {
        protocol: u32,
        app_version: String,
        /// The generation of the judge and score rules. Players of different ones are not put together.
        score_rule: u32,
        /// The generation of the chart reader.
        parser: u32,
        ticket: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resume: Option<String>,
    },
    Ping {
        client_us: u64,
    },
    /// Ask for the rooms anyone can enter.
    List,
    Create {
        kind: RoomKind,
        rules: RoomRules,
    },
    Join {
        code: RoomCode,
    },
    Leave,
    /// Change the room's rules. The host's to say, between songs.
    SetRules {
        rules: RoomRules,
    },
    /// Put a player out of the room for good. The host's to say, between songs.
    Kick {
        player: u32,
    },
    /// Choose the next chart. The host's to say, between songs.
    Pick {
        chart: ChartRef,
    },
    /// Whether this player has the room's chart, which is named so an answer about the last one is not taken for this one.
    ChartState {
        md5: String,
        hold: ChartHold,
    },
    Ready {
        ready: bool,
    },
    /// Start the song. The host's to say. Players who are not ready watch it when `leave_behind` is set.
    Start {
        leave_behind: bool,
    },
    /// The chart is loaded and the screen that plays it is waiting for its time.
    Loaded {
        play: u32,
        /// The notes of the chart as the room's rules count them, the same for everyone.
        notes: u32,
        /// The notes that score, fewer than `notes` when SCRATCH AUTO plays some.
        scored_notes: u32,
        length_ms: u32,
        /// How long this player's skin shows READY for.
        ready_ms: u32,
    },
    LoadFailed {
        play: u32,
    },
    Progress {
        play: u32,
        score: LiveScore,
    },
    Finish {
        play: u32,
        score: FinalScore,
    },
    Forfeit {
        play: u32,
    },
    /// Wait for a match. `charts` are the md5s of the songs this player would like, the first one most.
    Queue {
        keys: KeyCount,
        scratch_auto: bool,
        charts: Vec<String>,
    },
    /// More songs this player would like, after [`ServerMessage::OfferWanted`]. Empty when there are no more.
    Offer {
        charts: Vec<String>,
    },
    /// Which of the charts of [`ServerMessage::Asked`] this player has, by their place in it.
    Have {
        question: u32,
        owned: Vec<u16>,
    },
    Dequeue,
    #[serde(other)]
    Unknown,
}

/// What a room is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomPhase {
    /// Between songs.
    #[default]
    Lobby,
    /// Everyone is loading the chart.
    Loading,
    Playing,
    #[serde(other)]
    Other,
}

/// One player as the room shows them.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerView {
    pub player: u32,
    pub name: String,
    pub hold: ChartHold,
    pub ready: bool,
    /// Whether the player's connection is up.
    pub online: bool,
    /// Whether the player sits the song that is loading or playing out.
    pub watching: bool,
    /// Whether the chart is loaded, while everyone is loading.
    pub loaded: bool,
    pub wins: u32,
}

/// The whole of a room, sent to everyone in it whenever anything in it changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomView {
    pub code: RoomCode,
    pub kind: RoomKind,
    pub phase: RoomPhase,
    pub rules: RoomRules,
    /// The player who picks the chart and starts the song. In a [`RoomKind::Random`] room, whose songs are played.
    pub host: u32,
    /// In the order they came in.
    pub players: Vec<PlayerView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chart: Option<ChartRef>,
    /// How many songs the room has finished.
    pub songs: u32,
    /// The server time until which the song cannot be started, right after a change of chart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked_until_us: Option<u64>,
    /// The server time at which the room goes on by itself, in a [`RoomKind::Random`] room.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts_at_us: Option<u64>,
}

/// One room of the list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomSummary {
    pub code: RoomCode,
    /// The name of the player who holds the room.
    pub host: String,
    pub players: u8,
    pub rules: RoomRules,
    pub phase: RoomPhase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chart: Option<ChartRef>,
}

/// The song everyone is to load.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoadOrder {
    /// The number of this song, which every message about it carries.
    pub play: u32,
    pub chart: ChartRef,
    pub rules: RoomRules,
    /// The seed RANDOM is laid out from when the rules share it.
    pub seed: u32,
    /// Who plays it. Everyone else watches.
    pub players: Vec<u32>,
}

/// A player's place while the song plays.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StandingRow {
    pub player: u32,
    /// `None` for a player who is out of the running.
    pub rank: Option<u8>,
    pub state: LiveState,
    pub score: LiveScore,
}

/// A player's place at the end.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResultRow {
    pub player: u32,
    pub name: String,
    /// `None` for a player whose score did not arrive.
    pub rank: Option<u8>,
    pub state: LiveState,
    pub ex: u32,
    pub scored_notes: u32,
    /// The final counts, once they have arrived.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<FinalScore>,
    pub wins: u32,
}

/// Why a player is in no room any more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndReason {
    /// The player left.
    Left,
    Kicked,
    /// The other players of a random match are gone.
    Alone,
    #[serde(other)]
    Other,
}

/// Something a room tells its players that needs no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeCode {
    /// The song did not start: fewer than two players could load it.
    NotEnoughPlayers,
    /// The song did not start: the players read the chart differently.
    ChartsDiffer,
    /// The server is about to restart and takes no new rooms. Songs under way are played to the end.
    Draining,
    /// The players of a random match have no chart in common, so they wait for others.
    NothingInCommon,
    #[serde(other)]
    Other,
}

/// Why something a client asked for was not done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// The ticket is not one the site signed, has run out or has been used.
    BadTicket,
    /// This client is too old for the server.
    UpdateNeeded,
    /// The room plays on another generation of the judge or the chart reader.
    DifferentVersion,
    /// The account is connected from somewhere else.
    AlreadyConnected,
    NoSuchRoom,
    RoomFull,
    /// The host put this player out of the room.
    PutOut,
    NotTheHost,
    /// Not now: a song is loading or playing, or the player is elsewhere.
    NotNow,
    TooManyTries,
    ServerFull,
    Draining,
    BadMessage,
    #[serde(other)]
    Other,
}

/// What the server says.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    /// The answer to [`ClientMessage::Hello`].
    Welcome {
        protocol: u32,
        /// The number this player goes by until the connection is given up.
        player: u32,
        /// The word that brings this player back after a lost connection.
        resume: String,
    },
    Pong {
        client_us: u64,
        server_us: u64,
        /// How many players are connected.
        online: u32,
        /// How many of them are waiting for a match.
        waiting: u32,
    },
    Rooms {
        rooms: Vec<RoomSummary>,
    },
    Room {
        room: RoomView,
    },
    Left {
        reason: EndReason,
    },
    /// The player is waiting for a match.
    Queued {
        keys: KeyCount,
        scratch_auto: bool,
    },
    /// None of the songs named so far will do: name others.
    OfferWanted,
    /// Which of these charts does the player have?
    Asked {
        question: u32,
        charts: Vec<String>,
    },
    /// The chart a random match settled on. Whose song it is answers with [`ClientMessage::Pick`].
    PickThis {
        md5: String,
    },
    Load {
        order: LoadOrder,
    },
    /// The first beat sounds when the server's clock reads `server_us`.
    StartAt {
        play: u32,
        server_us: u64,
    },
    Standings {
        play: u32,
        rows: Vec<StandingRow>,
    },
    Result {
        play: u32,
        rows: Vec<ResultRow>,
    },
    Notice {
        code: NoticeCode,
    },
    Error {
        code: ErrorCode,
    },
    #[serde(other)]
    Unknown,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_of_a_newer_side_reads_as_unknown() {
        assert_eq!(serde_json::from_str::<ServerMessage>("{\"type\":\"fireworks\",\"colour\":3}").unwrap(), ServerMessage::Unknown);
        assert_eq!(serde_json::from_str::<ClientMessage>("{\"type\":\"wave\"}").unwrap(), ClientMessage::Unknown);
    }

    #[test]
    fn a_field_or_a_word_of_a_newer_side_is_passed_over() {
        let pong: ServerMessage =
            serde_json::from_str("{\"type\":\"pong\",\"client_us\":1,\"server_us\":2,\"online\":3,\"waiting\":0,\"region\":\"icn\"}").unwrap();
        assert_eq!(pong, ServerMessage::Pong { client_us: 1, server_us: 2, online: 3, waiting: 0 });
        assert_eq!(
            serde_json::from_str::<ServerMessage>("{\"type\":\"error\",\"code\":\"moonphase\"}").unwrap(),
            ServerMessage::Error { code: ErrorCode::Other }
        );
    }

    #[test]
    fn the_ex_score_is_worked_out_from_the_counts() {
        let score = FinalScore { pgreat: 1_200, great: 271, good: 5, bad: 2, poor: 4, empty_poor: 9, max_combo: 812, lamp: 6 };
        assert_eq!((score.ex(), score.judged(), score.bp()), (2_671, 1_482, 15));
    }

    #[test]
    fn counts_no_song_has_do_not_overflow() {
        let score = FinalScore { pgreat: u32::MAX, great: u32::MAX, poor: 1, bad: u32::MAX, ..FinalScore::default() };
        assert_eq!((score.ex(), score.judged(), score.bp()), (u32::MAX, u32::MAX, u32::MAX));
    }

    #[test]
    fn a_chart_text_is_cut_and_kept_on_one_line() {
        let chart = ChartRef { title: format!("a\nb\u{1b}{}", "가".repeat(500)), ..ChartRef::default() }.trimmed();
        assert!(chart.title.starts_with("ab가"));
        assert_eq!(chart.title.chars().count(), MAX_CHART_TEXT_CHARS);
    }

    #[test]
    fn only_a_lowercase_md5_is_one() {
        assert!(is_md5("0123456789abcdef0123456789abcdef"));
        for text in ["", "0123456789ABCDEF0123456789abcdef", "0123456789abcdef0123456789abcde", "0123456789abcdef0123456789abcdeg"] {
            assert!(!is_md5(text), "{text}");
        }
    }
}
