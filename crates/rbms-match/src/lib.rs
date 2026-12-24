//! What an ONLINE MATCH client and the match server say to each other: the messages, the room codes,
//! the rules a room holds, and the clock a match starts on.
//!
//! The crate is the one thing the two sides share. It holds plain data and arithmetic only: no
//! socket, no clock of its own and no room logic, which is the server's. The server lives in a
//! repository of its own and takes this crate at a fixed commit, so a message is written once and a
//! change to it shows on both sides as a build error instead of a broken match.
//!
//! Every message is one JSON object with a `type`. A field a side does not know is passed over and a
//! `type` it does not know reads as `Unknown`, so a newer side may add to a protocol generation
//! without breaking the older one. Changing or removing anything raises [`PROTOCOL_VERSION`].

#![forbid(unsafe_code)]

pub mod clock;
pub mod code;
pub mod message;
pub mod rules;
pub mod ticket;

#[cfg(test)]
mod contract_tests;

pub use clock::ServerClock;
pub use code::RoomCode;
pub use message::{
    ChartHold, ChartRef, ClientMessage, EndReason, ErrorCode, FinalScore, LiveScore, LiveState, LoadOrder, NoticeCode, PlayerView, ResultRow, RoomPhase,
    RoomSummary, RoomView, ServerMessage, StandingRow, is_md5,
};
pub use rules::{JudgeRule, KeyCount, LongNoteRule, RoomKind, RoomRules};
pub use ticket::{TICKET_LIFETIME_S, TICKET_VERSION, TicketClaims};

/// The generation of the messages this build speaks.
pub const PROTOCOL_VERSION: u32 = 1;

/// The most players a room can seat.
pub const MAX_PLAYERS: u8 = 8;

/// The fewest players a room can be made for, and the fewest a song starts with.
pub const MIN_PLAYERS: u8 = 2;

/// The longest message the server takes, in bytes. A client that sends more is disconnected. What the
/// server says can be longer: a full list of rooms is.
pub const MAX_MESSAGE_BYTES: usize = 16 * 1024;

/// How often a player sends their score while a song plays, in milliseconds, and how often the
/// server sends everyone's back.
pub const LIVE_INTERVAL_MS: u64 = 200;

/// How often a client asks the server's time while it is connected, in milliseconds. The question
/// also keeps the connection from being taken for a dead one.
pub const PING_INTERVAL_MS: u64 = 2_000;

/// The most charts a player names in one [`ClientMessage::Queue`] or [`ClientMessage::Offer`].
pub const MAX_OFFERED_CHARTS: usize = 64;

/// The longest text of a [`ChartRef`] field, in characters. Anything longer is cut by the sender.
pub const MAX_CHART_TEXT_CHARS: usize = 120;
