use serde::{Deserialize, Serialize};

/// What lets a signed-in player into the ONLINE MATCH server (`POST /match/ticket`): a ticket the
/// site signed, good for one connection within a minute, and where the server is. The client reads
/// nothing in the ticket and never keeps it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchTicket {
    pub ticket: String,
    /// The address of the server's web socket.
    pub url: String,
}

/// The ticket is let into no log: whoever has it is the player for as long as it is good.
impl std::fmt::Debug for MatchTicket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MatchTicket").field("url", &self.url).finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ticket_does_not_show_in_a_debug_line() {
        let line = format!("{:?}", MatchTicket { ticket: "secret-word".into(), url: "wss://match.test/ws".into() });
        assert!(line.contains("wss://match.test/ws") && !line.contains("secret-word"), "{line}");
    }
}
