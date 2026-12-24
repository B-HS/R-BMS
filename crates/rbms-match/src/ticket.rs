//! What a ticket into the match server says.
//!
//! The score server's site signs one for a player who is signed in there, so the match server knows
//! who came without a password, a login token or a database of its own. A ticket reads
//! `<claims>.<signature>`: both in URL-safe base64 without padding, the claims being this structure as
//! JSON and the signature an Ed25519 one over the claims as they are written in the ticket. The client
//! passes it on as it got it and reads nothing in it.

use serde::{Deserialize, Serialize};

/// The generation of the claims a ticket carries.
pub const TICKET_VERSION: u32 = 1;

/// How long a ticket is good for, in seconds.
pub const TICKET_LIFETIME_S: u64 = 60;

/// Who a ticket lets in, and until when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TicketClaims {
    pub v: u32,
    /// The account on the score server.
    pub sub: String,
    /// The name the other players see.
    pub name: String,
    /// When it was signed and when it runs out, in seconds since 1970.
    pub iat: u64,
    pub exp: u64,
    /// A word no other ticket has, so each is used once.
    pub jti: String,
}
