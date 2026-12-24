//! The thread that holds the connection to the match server: `rbms-match`.
//!
//! It asks the score server's site for a ticket, opens the web socket, says who the player is and
//! then passes messages both ways. The server's time is asked for here as well, so the clock a song
//! starts on is read the moment an answer comes in rather than when a frame gets to it.
//!
//! A connection that is lost is made again with a growing wait, with the word that brings the player
//! back to their seat, until [`GIVE_UP_AFTER`] has gone by. One the server turns away for a reason a
//! second try would not change is not made again.
//!
//! The socket does not block once the greeting is over. The thread looks for something to read, then
//! waits for the frame thread's next word for a moment, and for a shorter one while an answer about
//! the time is out.

use std::io;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::time::{Duration, Instant};

use rbms_ir::{IrError, ScoreServer};
use rbms_match::{ClientMessage, ErrorCode, PING_INTERVAL_MS, PROTOCOL_VERSION, ServerClock, ServerMessage};
use tungstenite::client::IntoClientRequest;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

/// How long finding the server, opening the socket and the greeting may take, each.
const REACHED_WITHIN: Duration = Duration::from_secs(6);

/// How long the server may say nothing. It answers a question about the time every
/// [`PING_INTERVAL_MS`].
const SILENT_FOR: Duration = Duration::from_secs(9);

/// How long the thread waits for the frame thread between two looks at the socket, and how long
/// while an answer about the time is out.
const LOOK_EVERY: Duration = Duration::from_millis(8);
const LOOK_EVERY_FOR_THE_TIME: Duration = Duration::from_millis(1);

/// How many questions about the time follow each other quickly at first, so the clock is good by the
/// time a song starts, and how far apart they are.
const QUICK_PINGS: u32 = 6;
const QUICK_PING_INTERVAL: Duration = Duration::from_millis(150);

/// The wait before a lost connection is made again: the first one, and the longest it doubles to.
const RETRY_FIRST: Duration = Duration::from_millis(500);
const RETRY_LONGEST: Duration = Duration::from_secs(8);

/// How long a lost connection is made again for. The server keeps a seat for two minutes.
const GIVE_UP_AFTER: Duration = Duration::from_secs(150);

/// The longest message taken from the server, in bytes: a full list of rooms and room to spare.
const LONGEST_MESSAGE: usize = 256 * 1024;

/// What the socket keeps for reading ahead, in bytes. Messages are small.
const READ_AHEAD: usize = 16 * 1024;

/// What a connection introduces the player with besides the ticket.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Introduction {
    pub(crate) score_rule: u32,
    pub(crate) parser: u32,
}

/// Why the player is not connected and will not be without doing something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// Nobody is signed in to the score server, or not any more.
    SignIn,
    /// The score server has no match server.
    NoServer,
    /// The server could not be reached for a long time.
    Unreachable,
    /// The server said no.
    Said(ErrorCode),
}

/// What the thread tells the frame thread.
#[derive(Debug, Clone)]
pub(crate) enum Heard {
    /// The server knows the player, as `player`.
    Up {
        player: u32,
    },
    /// The connection is gone and is being made again.
    Down,
    /// The connection is gone and stays gone.
    Refused(Refusal),
    Said(ServerMessage),
    /// The server's clock as it is known now, with how many players are connected and waiting.
    Clock {
        clock: ServerClock,
        online: u32,
        waiting: u32,
    },
}

/// How one connection ended.
enum End {
    /// The frame thread wants no connection any more.
    Unwanted,
    Lost,
    Refused(Refusal),
}

type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

/// What one connection is made with and what it leaves for the next.
pub(super) struct Link {
    pub(super) site: Arc<dyn ScoreServer>,
    pub(super) introduction: Introduction,
    /// What the client's time is counted from.
    pub(super) epoch: Instant,
    pub(super) commands: Receiver<ClientMessage>,
    pub(super) heard: Sender<Heard>,
}

/// What to do about a ticket the site did not give.
fn ticket_refusal(error: &IrError) -> Option<Refusal> {
    match error {
        IrError::Unauthorized(_) | IrError::Forbidden(_) => Some(Refusal::SignIn),
        IrError::NotConfigured | IrError::Unsupported | IrError::NotFound(_) => Some(Refusal::NoServer),
        IrError::Server(status, _) if *status == SERVICE_NOT_CONFIGURED => Some(Refusal::NoServer),
        _ => None,
    }
}

/// The status a site without a match server answers with.
const SERVICE_NOT_CONFIGURED: u16 = 503;

/// Whether an answer to the greeting is worth another try: a ticket can run out on a slow line, and
/// a server that restarts takes players again when it is back.
fn is_worth_another_try(code: ErrorCode) -> bool {
    matches!(code, ErrorCode::BadTicket | ErrorCode::Draining)
}

/// Whether an error of the socket only says that there is nothing to do yet.
fn is_not_yet(error: &tungstenite::Error) -> bool {
    matches!(error, tungstenite::Error::Io(error) if matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted))
}

fn tcp_of(socket: &Socket) -> Option<&TcpStream> {
    match socket.get_ref() {
        MaybeTlsStream::Plain(stream) => Some(stream),
        MaybeTlsStream::Rustls(stream) => Some(&stream.sock),
        _ => None,
    }
}

/// Open the web socket at `url`, trying each address its host has.
fn open(url: &str) -> Option<Socket> {
    let request = url.into_client_request().ok()?;
    let host = request.uri().host()?.trim_matches(['[', ']']).to_string();
    let port = request.uri().port_u16().unwrap_or(if request.uri().scheme_str() == Some("wss") { 443 } else { 80 });
    let stream = (host.as_str(), port).to_socket_addrs().ok()?.find_map(|address| TcpStream::connect_timeout(&address, REACHED_WITHIN).ok())?;
    stream.set_nodelay(true).ok()?;
    stream.set_read_timeout(Some(REACHED_WITHIN)).ok()?;
    stream.set_write_timeout(Some(REACHED_WITHIN)).ok()?;
    let config = WebSocketConfig::default().read_buffer_size(READ_AHEAD).max_message_size(Some(LONGEST_MESSAGE)).max_frame_size(Some(LONGEST_MESSAGE));
    tungstenite::client_tls_with_config(request, stream, Some(config), None).ok().map(|(socket, _)| socket)
}

fn say(socket: &mut Socket, message: &ClientMessage) -> Result<(), tungstenite::Error> {
    let text = serde_json::to_string(message).unwrap_or_default();
    match socket.send(Message::text(text)) {
        Err(error) if is_not_yet(&error) => Ok(()),
        sent => sent,
    }
}

/// The next message of the server, `None` when there is none yet. One that cannot be read is passed over.
fn hear(socket: &mut Socket) -> Result<Option<ServerMessage>, tungstenite::Error> {
    loop {
        match socket.read() {
            Ok(Message::Text(text)) => {
                if let Ok(message) = serde_json::from_str(&text) {
                    return Ok(Some(message));
                }
            }
            Ok(Message::Close(_)) => return Err(tungstenite::Error::ConnectionClosed),
            Ok(_) => {}
            Err(error) if is_not_yet(&error) => return Ok(None),
            Err(error) => return Err(error),
        }
    }
}

impl Link {
    /// Keep the player connected until the frame thread lets go or there is no point in going on.
    pub(super) fn run(self) {
        let mut resume = None;
        let mut wait = RETRY_FIRST;
        let mut lost_at = Instant::now();
        loop {
            let end = self.connect(&mut resume, &mut lost_at, &mut wait);
            match end {
                End::Unwanted => return,
                End::Refused(refusal) => {
                    let _ = self.heard.send(Heard::Refused(refusal));
                    return;
                }
                End::Lost if lost_at.elapsed() >= GIVE_UP_AFTER => {
                    let _ = self.heard.send(Heard::Refused(Refusal::Unreachable));
                    return;
                }
                End::Lost => {
                    if self.heard.send(Heard::Down).is_err() || !self.sit_out(wait) {
                        return;
                    }
                    wait = (wait * 2).min(RETRY_LONGEST);
                }
            }
        }
    }

    /// Wait before the next try, letting go of what is said meanwhile: it was meant for a
    /// connection that is gone. Whether the connection is still wanted.
    fn sit_out(&self, wait: Duration) -> bool {
        let until = Instant::now() + wait;
        loop {
            match self.commands.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => return true,
                Err(RecvTimeoutError::Disconnected) => return false,
            }
        }
    }

    fn connect(&self, resume: &mut Option<String>, lost_at: &mut Instant, wait: &mut Duration) -> End {
        let ticket = match self.site.match_ticket() {
            Ok(ticket) => ticket,
            Err(error) => return ticket_refusal(&error).map_or(End::Lost, End::Refused),
        };
        let Some(mut socket) = open(&ticket.url) else {
            return End::Lost;
        };
        let hello = ClientMessage::Hello {
            protocol: PROTOCOL_VERSION,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            score_rule: self.introduction.score_rule,
            parser: self.introduction.parser,
            ticket: ticket.ticket,
            resume: resume.clone(),
        };
        if say(&mut socket, &hello).is_err() {
            return End::Lost;
        }
        match hear(&mut socket) {
            Ok(Some(ServerMessage::Welcome { player, resume: word, .. })) => {
                *resume = Some(word);
                *wait = RETRY_FIRST;
                if self.heard.send(Heard::Up { player }).is_err() {
                    return End::Unwanted;
                }
            }
            Ok(Some(ServerMessage::Error { code })) if !is_worth_another_try(code) => return End::Refused(Refusal::Said(code)),
            _ => return End::Lost,
        }
        if tcp_of(&socket).is_none_or(|stream| stream.set_nonblocking(true).is_err()) {
            return End::Lost;
        }
        let end = self.pass_messages(&mut socket);
        *lost_at = Instant::now();
        end
    }

    fn now_us(&self) -> u64 {
        self.epoch.elapsed().as_micros() as u64
    }

    fn pass_messages(&self, socket: &mut Socket) -> End {
        let mut clock = ServerClock::default();
        let mut asked = 0_u32;
        let mut ask_at = Instant::now();
        let mut is_waiting_for_the_time = false;
        let mut heard_at = Instant::now();
        loop {
            loop {
                match hear(socket) {
                    Ok(Some(message)) => {
                        heard_at = Instant::now();
                        let heard = match message {
                            ServerMessage::Pong { client_us, server_us, online, waiting } => {
                                clock.answered(client_us, self.now_us(), server_us);
                                is_waiting_for_the_time = false;
                                Heard::Clock { clock: clock.clone(), online, waiting }
                            }
                            ServerMessage::Error { code } if code == ErrorCode::AlreadyConnected => return End::Refused(Refusal::Said(code)),
                            message => Heard::Said(message),
                        };
                        if self.heard.send(heard).is_err() {
                            return self.part(socket);
                        }
                    }
                    Ok(None) => break,
                    Err(_) => return End::Lost,
                }
            }
            if heard_at.elapsed() >= SILENT_FOR {
                return End::Lost;
            }
            if Instant::now() >= ask_at {
                asked += 1;
                ask_at = Instant::now() + if asked < QUICK_PINGS { QUICK_PING_INTERVAL } else { Duration::from_millis(PING_INTERVAL_MS) };
                is_waiting_for_the_time = true;
                if say(socket, &ClientMessage::Ping { client_us: self.now_us() }).is_err() {
                    return End::Lost;
                }
            }
            let look_again_in = if is_waiting_for_the_time { LOOK_EVERY_FOR_THE_TIME } else { LOOK_EVERY };
            let mut next = self.commands.recv_timeout(look_again_in);
            loop {
                match next {
                    Ok(message) => {
                        if say(socket, &message).is_err() {
                            return End::Lost;
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return self.part(socket),
                }
                next = self.commands.try_recv().map_err(|error| match error {
                    TryRecvError::Empty => RecvTimeoutError::Timeout,
                    TryRecvError::Disconnected => RecvTimeoutError::Disconnected,
                });
            }
            match socket.flush() {
                Err(error) if !is_not_yet(&error) => return End::Lost,
                _ => {}
            }
        }
    }

    /// Say goodbye, so the server does not keep a seat for someone who left on purpose.
    fn part(&self, socket: &mut Socket) -> End {
        if let Some(stream) = tcp_of(socket) {
            let _ = stream.set_nonblocking(false);
        }
        let _ = say(socket, &ClientMessage::Leave);
        let _ = socket.close(None);
        let _ = socket.flush();
        End::Unwanted
    }
}

#[cfg(test)]
mod tests {
    use std::net::{TcpListener, TcpStream};
    use std::sync::mpsc::{Receiver, Sender, channel};

    use rbms_ir::{ChartId, CourseSubmission, PlayerId, PlayerProfile, ReplayData, ScoreRecord, ScoreSubmission, ServerInfo, SubmitResponse};
    use rbms_ir::{MatchTicket, NullScoreServer};

    use super::*;

    /// How long a test waits for the thread.
    const PATIENCE: Duration = Duration::from_secs(10);

    type TicketAnswer = Box<dyn Fn() -> Result<MatchTicket, IrError> + Send + Sync>;

    /// A site that knows how to answer for a ticket and nothing else.
    struct TicketSite(TicketAnswer);

    impl ScoreServer for TicketSite {
        fn health(&self) -> Result<ServerInfo, IrError> {
            NullScoreServer.health()
        }
        fn submit_score(&self, sub: &ScoreSubmission) -> Result<SubmitResponse, IrError> {
            NullScoreServer.submit_score(sub)
        }
        fn chart_ranking(&self, chart: &ChartId, limit: u32) -> Result<Vec<ScoreRecord>, IrError> {
            NullScoreServer.chart_ranking(chart, limit)
        }
        fn player_best(&self, chart: &ChartId, player: &PlayerId) -> Result<Option<ScoreRecord>, IrError> {
            NullScoreServer.player_best(chart, player)
        }
        fn player_profile(&self, player: &PlayerId) -> Result<PlayerProfile, IrError> {
            NullScoreServer.player_profile(player)
        }
        fn rivals(&self, player: &PlayerId) -> Result<Vec<PlayerProfile>, IrError> {
            NullScoreServer.rivals(player)
        }
        fn submit_course(&self, sub: &CourseSubmission) -> Result<SubmitResponse, IrError> {
            NullScoreServer.submit_course(sub)
        }
        fn upload_replay(&self, chart: &ChartId, replay: &ReplayData) -> Result<String, IrError> {
            NullScoreServer.upload_replay(chart, replay)
        }
        fn match_ticket(&self) -> Result<MatchTicket, IrError> {
            (self.0)()
        }
    }

    fn connect(site: impl Fn() -> Result<MatchTicket, IrError> + Send + Sync + 'static) -> (Sender<ClientMessage>, Receiver<Heard>) {
        let (say, commands) = channel();
        let (heard, hears) = channel();
        let site: Arc<dyn ScoreServer> = Arc::new(TicketSite(Box::new(site)));
        let link = Link { site, introduction: Introduction { score_rule: 4, parser: 5 }, epoch: Instant::now(), commands, heard };
        std::thread::spawn(move || link.run());
        (say, hears)
    }

    /// The server's end of the next connection, after its greeting.
    fn admit(listener: &TcpListener) -> (WebSocket<TcpStream>, ClientMessage) {
        let (stream, _) = listener.accept().expect("a connection");
        stream.set_read_timeout(Some(PATIENCE)).expect("a timeout");
        let mut socket = tungstenite::accept(stream).expect("a web socket");
        let hello = listen(&mut socket);
        (socket, hello)
    }

    fn listen(socket: &mut WebSocket<TcpStream>) -> ClientMessage {
        let text = socket.read().expect("a message").into_text().expect("a text");
        serde_json::from_str(&text).expect("a message of the protocol")
    }

    fn answer(socket: &mut WebSocket<TcpStream>, message: &ServerMessage) {
        socket.send(Message::text(serde_json::to_string(message).expect("json"))).expect("sent");
    }

    fn welcome(resume: &str) -> ServerMessage {
        ServerMessage::Welcome { protocol: PROTOCOL_VERSION, player: 7, resume: resume.into() }
    }

    fn server() -> (TcpListener, impl Fn() -> Result<MatchTicket, IrError> + Send + Sync + 'static) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let url = format!("ws://{}/ws", listener.local_addr().expect("an address"));
        (listener, move || Ok(MatchTicket { ticket: "claims.signature".into(), url: url.clone() }))
    }

    fn next(hears: &Receiver<Heard>) -> Heard {
        hears.recv_timeout(PATIENCE).expect("word from the thread")
    }

    #[test]
    fn a_player_is_introduced_and_messages_go_both_ways() {
        let (listener, site) = server();
        let (say, hears) = connect(site);
        let (mut socket, hello) = admit(&listener);
        assert!(
            matches!(&hello, ClientMessage::Hello { protocol: PROTOCOL_VERSION, score_rule: 4, parser: 5, ticket, resume: None, .. } if ticket == "claims.signature")
        );
        answer(&mut socket, &welcome("word"));
        assert!(matches!(next(&hears), Heard::Up { player: 7 }));

        let ClientMessage::Ping { client_us } = listen(&mut socket) else {
            panic!("the time is asked for first");
        };
        answer(&mut socket, &ServerMessage::Pong { client_us, server_us: client_us + 5_000_000, online: 3, waiting: 1 });
        let Heard::Clock { clock, online: 3, waiting: 1 } = next(&hears) else {
            panic!("the clock is passed on");
        };
        assert!(clock.client_us(client_us + 5_000_000).unwrap().abs_diff(client_us) <= clock.error_us().unwrap());

        say.send(ClientMessage::List).unwrap();
        while listen(&mut socket) != ClientMessage::List {}
        answer(&mut socket, &ServerMessage::Rooms { rooms: Vec::new() });
        assert!(matches!(next(&hears), Heard::Said(ServerMessage::Rooms { .. })));

        drop(say);
        while listen(&mut socket) != ClientMessage::Leave {}
    }

    #[test]
    fn a_lost_connection_is_made_again_with_the_word_that_brings_the_seat_back() {
        let (listener, site) = server();
        let (_say, hears) = connect(site);
        let (mut socket, _) = admit(&listener);
        answer(&mut socket, &welcome("first word"));
        assert!(matches!(next(&hears), Heard::Up { .. }));
        drop(socket);
        assert!(matches!(next(&hears), Heard::Down));
        let (mut socket, hello) = admit(&listener);
        assert!(matches!(hello, ClientMessage::Hello { resume: Some(word), .. } if word == "first word"));
        answer(&mut socket, &welcome("second word"));
        assert!(matches!(next(&hears), Heard::Up { .. }));
    }

    #[test]
    fn a_no_that_another_try_would_not_change_is_final() {
        let (listener, site) = server();
        let (_say, hears) = connect(site);
        let (mut socket, _) = admit(&listener);
        answer(&mut socket, &ServerMessage::Error { code: ErrorCode::UpdateNeeded });
        assert!(matches!(next(&hears), Heard::Refused(Refusal::Said(ErrorCode::UpdateNeeded))));
        assert!(hears.recv_timeout(PATIENCE).is_err(), "the thread has ended");
    }

    #[test]
    fn a_ticket_that_ran_out_is_asked_for_again() {
        let (listener, site) = server();
        let (_say, hears) = connect(site);
        let (mut socket, _) = admit(&listener);
        answer(&mut socket, &ServerMessage::Error { code: ErrorCode::BadTicket });
        assert!(matches!(next(&hears), Heard::Down));
        let (mut socket, _) = admit(&listener);
        answer(&mut socket, &welcome("word"));
        assert!(matches!(next(&hears), Heard::Up { .. }));
    }

    #[test]
    fn what_the_site_says_of_a_ticket_decides_whether_to_go_on() {
        let refused = |error: fn() -> IrError| match next(&connect(move || Err(error())).1) {
            Heard::Refused(refusal) => Some(refusal),
            _ => None,
        };
        assert_eq!(refused(|| IrError::Unauthorized(String::new())), Some(Refusal::SignIn));
        assert_eq!(refused(|| IrError::Server(503, String::new())), Some(Refusal::NoServer));
        assert_eq!(refused(|| IrError::NotFound(String::new())), Some(Refusal::NoServer));
        assert_eq!(refused(|| IrError::Unsupported), Some(Refusal::NoServer));
        assert_eq!(refused(|| IrError::Network(String::new())), None, "a line that is down may be up in a moment");
    }

    /// The TLS library asks the build which cryptography to use and ends the thread when the answer
    /// is not clear, which only a real `wss` address brings out.
    #[test]
    fn a_secure_address_that_is_no_tls_server_is_only_a_lost_connection() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let port = listener.local_addr().expect("an address").port();
        let far_end = std::thread::spawn(move || {
            use std::io::Write;
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n");
            }
        });
        assert!(open(&format!("wss://localhost:{port}/ws")).is_none());
        far_end.join().expect("the far end");
    }
}
