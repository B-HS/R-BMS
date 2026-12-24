//! Every message as it goes over the wire, held against the files of `contract/match/`.
//!
//! The match server's own tests read the same files at the commit it takes this crate from, and the
//! generation before is read here for as long as the server still speaks it. A test that fails here
//! means a build in players' hands would no longer be understood: raise [`crate::PROTOCOL_VERSION`]
//! or put the message back. `RBMS_UPDATE_CONTRACT=1` writes the files instead, for a message added.

use std::path::PathBuf;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::*;

const UPDATE_ENV: &str = "RBMS_UPDATE_CONTRACT";

const MD5: &str = "0123456789abcdef0123456789abcdef";
const OTHER_MD5: &str = "fedcba9876543210fedcba9876543210";

fn code() -> RoomCode {
    "K7MQ4R".parse().unwrap()
}

fn chart() -> ChartRef {
    ChartRef {
        md5: MD5.into(),
        title: "Aurora [ANOTHER]".into(),
        artist: "Capture Artist".into(),
        level: "12".into(),
        keys: 7,
        notes: 1_482,
        bpm: 178,
        length_ms: 124_000,
    }
}

fn live(ex: u32) -> LiveScore {
    LiveScore { song_ms: 48_200, judged: 611, ex, combo: 87, gauge: 82.5, failed: false }
}

fn final_score() -> FinalScore {
    FinalScore { pgreat: 1_200, great: 271, good: 5, bad: 2, poor: 4, empty_poor: 9, max_combo: 812, lamp: 6 }
}

fn client_messages() -> Vec<ClientMessage> {
    vec![
        ClientMessage::Hello {
            protocol: PROTOCOL_VERSION,
            app_version: "1.1.0".into(),
            score_rule: 4,
            parser: 5,
            ticket: "claims.signature".into(),
            resume: None,
        },
        ClientMessage::Hello {
            protocol: PROTOCOL_VERSION,
            app_version: "1.1.0".into(),
            score_rule: 4,
            parser: 5,
            ticket: "claims.signature".into(),
            resume: Some("a1b2c3".into()),
        },
        ClientMessage::Ping { client_us: 1_000_000 },
        ClientMessage::List,
        ClientMessage::Create { kind: RoomKind::Public, rules: RoomRules::default() },
        ClientMessage::Join { code: code() },
        ClientMessage::Leave,
        ClientMessage::SetRules {
            rules: RoomRules { long_notes: LongNoteRule::Cn, judge: JudgeRule::Lr2, shared_random: true, scratch_auto: true, max_players: 4 },
        },
        ClientMessage::Kick { player: 3 },
        ClientMessage::Pick { chart: chart() },
        ClientMessage::ChartState { md5: MD5.into(), hold: ChartHold::Have },
        ClientMessage::ChartState { md5: MD5.into(), hold: ChartHold::Downloading(64) },
        ClientMessage::Ready { ready: true },
        ClientMessage::Start { leave_behind: false },
        ClientMessage::Loaded { play: 7, notes: 1_482, scored_notes: 1_482, length_ms: 124_000, ready_ms: 1_500 },
        ClientMessage::LoadFailed { play: 7 },
        ClientMessage::Progress { play: 7, score: live(1_130) },
        ClientMessage::Finish { play: 7, score: final_score() },
        ClientMessage::Forfeit { play: 7 },
        ClientMessage::Queue { keys: KeyCount::Seven, scratch_auto: true, charts: vec![MD5.into(), OTHER_MD5.into()] },
        ClientMessage::Offer { charts: vec![OTHER_MD5.into()] },
        ClientMessage::Have { question: 2, owned: vec![0, 5] },
        ClientMessage::Dequeue,
    ]
}

fn server_messages() -> Vec<ServerMessage> {
    let player = PlayerView { player: 2, name: "RIN".into(), hold: ChartHold::Missing, ready: false, online: true, watching: false, loaded: false, wins: 1 };
    let room = RoomView {
        code: code(),
        kind: RoomKind::Private,
        phase: RoomPhase::Lobby,
        rules: RoomRules::default(),
        host: 1,
        players: vec![player],
        chart: Some(chart()),
        songs: 3,
        locked_until_us: Some(12_000_000),
        starts_at_us: None,
    };
    let summary = RoomSummary { code: code(), host: "MIRAE".into(), players: 3, rules: RoomRules::default(), phase: RoomPhase::Playing, chart: None };
    let order = LoadOrder { play: 7, chart: chart(), rules: RoomRules::default(), seed: 4_000_000_000, players: vec![1, 2] };
    let result = |rank, state, score: Option<FinalScore>| ResultRow {
        player: 2,
        name: "RIN".into(),
        rank,
        state,
        ex: score.map_or(1_120, |score| score.ex()),
        scored_notes: 1_482,
        score,
        wins: 2,
    };
    vec![
        ServerMessage::Welcome { protocol: PROTOCOL_VERSION, player: 2, resume: "a1b2c3".into() },
        ServerMessage::Pong { client_us: 1_000_000, server_us: 9_000_000, online: 41, waiting: 2 },
        ServerMessage::Rooms { rooms: vec![summary] },
        ServerMessage::Room { room },
        ServerMessage::Left { reason: EndReason::Kicked },
        ServerMessage::Queued { keys: KeyCount::Fourteen, scratch_auto: false },
        ServerMessage::OfferWanted,
        ServerMessage::Asked { question: 2, charts: vec![MD5.into()] },
        ServerMessage::PickThis { md5: MD5.into() },
        ServerMessage::Load { order },
        ServerMessage::StartAt { play: 7, server_us: 15_000_000 },
        ServerMessage::Standings {
            play: 7,
            rows: vec![
                StandingRow { player: 2, rank: Some(1), state: LiveState::Playing, score: live(1_130) },
                StandingRow { player: 4, rank: None, state: LiveState::Forfeited, score: live(61) },
            ],
        },
        ServerMessage::Result { play: 7, rows: vec![result(Some(1), LiveState::Finished, Some(final_score())), result(None, LiveState::Lost, None)] },
        ServerMessage::Notice { code: NoticeCode::Draining },
        ServerMessage::Error { code: ErrorCode::NoSuchRoom },
    ]
}

fn hold_against<M: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(file: &str, messages: Vec<M>) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../contract/match").join(file);
    if std::env::var(UPDATE_ENV).is_ok_and(|value| value == "1") {
        std::fs::write(&path, format!("{}\n", serde_json::to_string_pretty(&messages).unwrap())).unwrap();
    }
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let kept: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
    assert_eq!(kept.len(), messages.len(), "{file} names every message once");
    for (kept, message) in kept.into_iter().zip(messages) {
        assert_eq!(serde_json::to_value(&message).unwrap(), kept, "what is sent");
        assert_eq!(serde_json::from_value::<M>(kept).unwrap(), message, "what is read");
    }
}

#[test]
fn what_a_client_says_is_what_the_contract_holds() {
    hold_against("client-messages.json", client_messages());
}

#[test]
fn what_the_server_says_is_what_the_contract_holds() {
    hold_against("server-messages.json", server_messages());
}

/// The site signs `ticket.json` in its own tests and the match server checks it in its own; what is
/// held here is that both speak of these claims.
#[test]
fn the_claims_of_the_model_ticket_are_the_ones_of_this_crate() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../contract/match/ticket.json");
    let model: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let claims: TicketClaims = serde_json::from_value(model["claims"].clone()).unwrap();
    assert_eq!(serde_json::to_value(&claims).unwrap(), model["claims"]);
    assert_eq!((claims.v, claims.exp - claims.iat), (TICKET_VERSION, TICKET_LIFETIME_S));
}
