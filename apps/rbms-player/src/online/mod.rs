//! ONLINE MATCH: the room or the queue the player is in, and the song it is playing.
//!
//! A thread holds the connection ([`link`]) and this module holds what is known: it takes in what
//! the server says once a frame ([`AppShared::poll_online`]), answers what needs no player to answer
//! -- which charts of a list the library has, more songs for a random match, whether the room's chart
//! is here -- and keeps the rest for the screens to show.
//!
//! The room outlives the screen that shows it, so a host can go back to the song list to pick a chart
//! and a player without the chart can get it there. A player who is neither in a room nor waiting for
//! a match and leaves the screen is disconnected.
//!
//! Nothing here reads the disk or waits: the one parse of a chart, for what a host tells the others of
//! the chart they pick, is of the chart under the host's cursor, which the song list reads just so.

mod follow;
mod link;
mod offer;
mod rules;
mod song;
#[cfg(test)]
pub(crate) mod tests;
mod words;

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use rbms_ir::ScoreServer;
use rbms_match::{
    ChartHold, ChartRef, ClientMessage, EndReason, FinalScore, KeyCount, LiveScore, LiveState, ResultRow, RoomCode, RoomKind, RoomPhase, RoomRules,
    RoomSummary, RoomView, ServerClock, ServerMessage,
};

pub(crate) use link::{Heard, Refusal};
pub(crate) use offer::{key_count, md5_of};
pub(crate) use song::{MatchSong, Rival, StartCue, Step};
pub(crate) use words::{error_text, refusal_text};

use crate::AppShared;
use crate::notify::{Level, notify_text};
use crate::text::online::OnlineNoticeText;
use link::{Introduction, Link};
use offer::Offer;
use rules::OwnSettings;

/// By how many percent a download moves on before the room is told.
const DOWNLOAD_TOLD_EVERY: u8 = 5;

/// How the connection stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum LinkState {
    #[default]
    Off,
    Connecting,
    Up,
    /// Gone, and being made again.
    Lost,
    /// Gone, and not made again until the player asks.
    Refused(Refusal),
}

/// The two ends of the thread that holds the connection.
struct Line {
    say: Sender<ClientMessage>,
    hears: Receiver<Heard>,
}

/// The wait for a random match.
#[derive(Debug, Clone)]
pub(crate) struct Queue {
    pub(crate) keys: KeyCount,
    pub(crate) scratch_auto: bool,
    pub(crate) since: Instant,
    offer: Offer,
}

/// How a song of the room ended.
#[derive(Debug, Clone)]
pub(crate) struct MatchResult {
    pub(crate) chart: ChartRef,
    pub(crate) rows: Vec<ResultRow>,
}

/// Everything known of the match server and the room.
pub(crate) struct OnlineMatch {
    line: Option<Line>,
    /// What the client's time is counted from.
    epoch: Instant,
    pub(crate) link: LinkState,
    /// The number the player goes by.
    pub(crate) me: u32,
    pub(crate) room: Option<RoomView>,
    /// The rooms anyone can enter, once they have been asked for.
    pub(crate) rooms: Option<Vec<RoomSummary>>,
    pub(crate) queue: Option<Queue>,
    clock: ServerClock,
    /// How many players are connected, and how many of them wait for a match.
    pub(crate) online: u32,
    pub(crate) waiting: u32,
    pub(crate) song: Option<MatchSong>,
    pub(crate) result: Option<MatchResult>,
    /// What the room was last told of its chart.
    told: Option<(String, ChartHold)>,
    /// What the player had where the room's rules are in force.
    own_settings: Option<OwnSettings>,
    /// The room's chart the player asked to be shown the way to, for the song list to take up.
    pub(crate) wanted_chart: Option<ChartRef>,
    /// Whether players were found for a random match since the screens last looked.
    found_players: bool,
    /// Whether a chart that arrived was taken into the library while the song list was not up.
    pub(crate) library_changed: bool,
}

impl Default for OnlineMatch {
    fn default() -> OnlineMatch {
        OnlineMatch {
            line: None,
            epoch: Instant::now(),
            link: LinkState::Off,
            me: 0,
            room: None,
            rooms: None,
            queue: None,
            clock: ServerClock::default(),
            online: 0,
            waiting: 0,
            song: None,
            result: None,
            told: None,
            own_settings: None,
            wanted_chart: None,
            found_players: false,
            library_changed: false,
        }
    }
}

impl OnlineMatch {
    /// Connect through `site`, unless a connection is there or being made.
    fn connect(&mut self, site: Arc<dyn ScoreServer>) {
        if self.line.is_some() {
            return;
        }
        let (say, commands) = channel();
        let (heard, hears) = channel();
        let introduction = Introduction { score_rule: rbms_store::SCORE_RULE_VERSION, parser: rbms_library::songdb::PARSER_VERSION };
        let link = Link { site, introduction, epoch: self.epoch, commands, heard };
        self.forget_the_room();
        self.link = match std::thread::Builder::new().name("rbms-match".into()).spawn(move || link.run()) {
            Ok(_) => LinkState::Connecting,
            Err(_) => LinkState::Refused(Refusal::Unreachable),
        };
        self.line = Some(Line { say, hears });
    }

    /// Let go of the connection, which the thread ends with a goodbye.
    pub(crate) fn disconnect(&mut self) {
        self.line = None;
        self.link = LinkState::Off;
        self.rooms = None;
        self.forget_the_room();
    }

    fn forget_the_room(&mut self) {
        self.room = None;
        self.queue = None;
        self.told = None;
        self.result = None;
        if self.song.as_ref().is_some_and(|song| !song.is_under_way()) {
            self.song = None;
        }
    }

    pub(crate) fn say(&self, message: ClientMessage) {
        if let Some(line) = &self.line {
            let _ = line.say.send(message);
        }
    }

    pub(crate) fn is_up(&self) -> bool {
        self.link == LinkState::Up
    }

    /// Whether the player is in a room or waits for a match, so that no song of their own is started.
    pub(crate) fn is_engaged(&self) -> bool {
        self.room.is_some() || self.queue.is_some()
    }

    /// Whether the player picks the room's chart now.
    pub(crate) fn picks_the_chart(&self) -> bool {
        self.room.as_ref().is_some_and(|room| room.host == self.me && room.kind != RoomKind::Random && room.phase == RoomPhase::Lobby)
    }

    /// Whether the run on screen is the song of a room.
    pub(crate) fn is_in_a_song(&self) -> bool {
        self.own_settings.is_some()
    }

    /// The song, while the player plays it.
    pub(crate) fn song_under_way(&self) -> Option<&MatchSong> {
        self.song.as_ref().filter(|song| song.is_under_way())
    }

    /// The name a player of the room goes by.
    pub(crate) fn name_of(&self, player: u32) -> &str {
        self.room.as_ref().and_then(|room| room.players.iter().find(|view| view.player == player)).map_or("", |view| view.name.as_str())
    }

    pub(crate) fn round_trip(&self) -> Option<Duration> {
        self.clock.round_trip_us().map(Duration::from_micros)
    }

    /// How long until the server's clock reads `server_us`.
    pub(crate) fn time_until(&self, server_us: u64) -> Option<Duration> {
        let at = self.epoch + Duration::from_micros(self.clock.client_us(server_us)?);
        Some(at.saturating_duration_since(Instant::now()))
    }

    pub(crate) fn list_rooms(&mut self) {
        self.say(ClientMessage::List);
    }

    pub(crate) fn make_room(&mut self, kind: RoomKind, rules: RoomRules) {
        self.say(ClientMessage::Create { kind, rules });
    }

    pub(crate) fn join(&mut self, code: RoomCode) {
        self.say(ClientMessage::Join { code });
    }

    /// Leave the room, or stop waiting for a match.
    pub(crate) fn leave(&mut self) {
        self.say(if self.queue.is_some() { ClientMessage::Dequeue } else { ClientMessage::Leave });
        self.forget_the_room();
    }

    /// When the song starts, for the scene that plays it.
    pub(crate) fn start_cue(&self) -> Option<StartCue> {
        self.song_under_way().map(|song| song.cue(&self.clock, self.epoch))
    }

    /// Keep how many notes the chart that is being loaded has, the ones SCRATCH AUTO plays included.
    pub(crate) fn chart_has(&mut self, notes: u32) {
        if let Some(song) = self.song.as_mut() {
            song.notes = notes;
        }
    }

    /// Tell the server that the chart is in and the screen waits for its time.
    pub(crate) fn chart_is_in(&mut self, scored_notes: u32, length: Duration, ready: Duration) {
        let Some(song) = self.song.as_mut().filter(|song| song.step == Step::Loading) else {
            return;
        };
        song.step = Step::Loaded;
        let whole_ms = |time: Duration| u32::try_from(time.as_millis()).unwrap_or(u32::MAX);
        let message = ClientMessage::Loaded {
            play: song.order.play,
            notes: song.notes.max(scored_notes),
            scored_notes,
            length_ms: whole_ms(length),
            ready_ms: whole_ms(ready),
        };
        self.say(message);
    }

    pub(crate) fn song_began(&mut self) {
        if let Some(song) = self.song.as_mut().filter(|song| song.step == Step::Loaded) {
            song.step = Step::Playing;
        }
    }

    pub(crate) fn played_on(&mut self, score: LiveScore, now: Instant) {
        if let Some(message) = self.song.as_mut().and_then(|song| song.played_on(score, now)) {
            self.say(message);
        }
    }

    /// The run ended: `score` is what it came to, or `None` when the player left it part-way.
    pub(crate) fn run_ended(&mut self, score: Option<FinalScore>) {
        let Some(song) = self.song.as_mut().filter(|song| song.is_under_way()) else {
            return;
        };
        let message = match score {
            Some(score) => song.finished_with(score),
            None => {
                song.step = Step::Out;
                ClientMessage::Forfeit { play: song.order.play }
            }
        };
        self.say(message);
    }

    /// The opponent to hold the run against, once there is word of one.
    pub(crate) fn rival(&self) -> Option<Rival> {
        self.song.as_ref().and_then(|song| song.rival(self.me))
    }

    /// The connection is there, with the player's seat kept or a new one given.
    fn came_up(&mut self, player: u32) {
        let kept_the_seat = player == self.me;
        self.link = LinkState::Up;
        self.me = player;
        self.told = None;
        if !kept_the_seat {
            self.room = None;
        }
        if let Some(message) = self.song.as_ref().filter(|_| kept_the_seat).and_then(MatchSong::said_at_the_end) {
            self.say(message);
        }
    }

    fn refused(&mut self, refusal: Refusal) {
        self.line = None;
        self.forget_the_room();
        self.link = LinkState::Refused(refusal);
        notify_text(Level::Warn, refusal_text(refusal), &[]);
    }

    /// Take in how the room stands.
    fn take_room(&mut self, room: RoomView) {
        self.found_players |= self.queue.take().is_some();
        let is_another = self.room.as_ref().is_none_or(|before| before.code != room.code);
        if is_another {
            self.result = None;
            self.told = None;
        }
        self.room = Some(room);
    }

    fn put_out(&mut self, reason: EndReason) {
        self.forget_the_room();
        match reason {
            EndReason::Kicked => notify_text(Level::Warn, OnlineNoticeText::PutOut, &[]),
            EndReason::Alone => notify_text(Level::Info, OnlineNoticeText::EveryoneLeft, &[]),
            EndReason::Left | EndReason::Other => {}
        }
    }

    /// Take in the result as far as it is known: the server sends it each time somebody is done. Who
    /// has played the song sees it from their own end of it on, and who has not once it is settled.
    fn take_result(&mut self, play: u32, rows: Vec<ResultRow>) {
        let Some(song) = self.song.as_ref().filter(|song| song.order.play == play) else {
            return;
        };
        let is_settled = !rows.iter().any(|row| matches!(row.state, LiveState::Playing | LiveState::Reconnecting));
        let is_read_on = song.step != Step::Out && !song.is_result_put_away;
        if is_settled || is_read_on {
            self.result = Some(MatchResult { chart: song.order.chart.clone(), rows });
        }
        if is_settled && !song.is_under_way() {
            self.song = None;
        }
    }

    /// Put the result away. One that is not settled comes back when it is.
    pub(crate) fn close_result(&mut self) {
        self.result = None;
        if let Some(song) = self.song.as_mut() {
            song.is_result_put_away = true;
        }
    }

    /// Everything the thread has heard since the last frame.
    fn hear(&self) -> Vec<Heard> {
        self.line.as_ref().map(|line| line.hears.try_iter().collect()).unwrap_or_default()
    }
}

impl AppShared {
    /// Connect to the match server, unless the player is connected or being connected.
    pub(crate) fn go_online(&mut self) {
        let site = self.server.clone();
        self.online.connect(site);
    }

    /// Wait for a random match in `keys`, offering what the song list stands on.
    pub(crate) fn queue_for_a_match(&mut self, keys: KeyCount) {
        let scratch_auto = self.config.play.scratch_auto;
        self.online.queue = Some(Queue { keys, scratch_auto, since: Instant::now(), offer: Offer::from_browser(self, keys) });
        self.say_queue();
    }

    fn say_queue(&mut self) {
        if let Some(queue) = self.online.queue.as_mut() {
            let message = ClientMessage::Queue { keys: queue.keys, scratch_auto: queue.scratch_auto, charts: queue.offer.next_batch() };
            self.online.say(message);
        }
    }

    /// One frame of the match: what the server said, and what it is told without being asked.
    pub(crate) fn poll_online(&mut self) {
        for heard in self.online.hear() {
            match heard {
                Heard::Up { player } => {
                    self.online.came_up(player);
                    if let Some(keys) = self.online.queue.as_ref().map(|queue| queue.keys) {
                        self.queue_for_a_match(keys);
                    }
                }
                Heard::Down => self.online.link = LinkState::Lost,
                Heard::Refused(refusal) => self.online.refused(refusal),
                Heard::Clock { clock, online, waiting } => {
                    self.online.clock = clock;
                    self.online.online = online;
                    self.online.waiting = waiting;
                }
                Heard::Said(message) => self.take_match_message(message),
            }
        }
        self.tell_chart_hold();
    }

    fn take_match_message(&mut self, message: ServerMessage) {
        let online = &mut self.online;
        match message {
            ServerMessage::Rooms { rooms } => online.rooms = Some(rooms),
            ServerMessage::Room { room } => online.take_room(room),
            ServerMessage::Left { reason } => online.put_out(reason),
            ServerMessage::OfferWanted => {
                let charts = online.queue.as_mut().map(|queue| queue.offer.next_batch()).unwrap_or_default();
                online.say(ClientMessage::Offer { charts });
            }
            ServerMessage::Asked { question, charts } => {
                let owned = offer::owned_of(&self.library, &charts);
                online.say(ClientMessage::Have { question, owned });
            }
            ServerMessage::PickThis { md5 } => {
                if let Some(chart) = self.library.indices_for_md5(&md5).first().copied().and_then(|index| self.chart_ref_at(index)) {
                    self.online.say(ClientMessage::Pick { chart });
                }
            }
            ServerMessage::Load { order } => {
                online.result = None;
                online.song = Some(MatchSong::of(order, online.me));
            }
            ServerMessage::StartAt { play, server_us } => {
                if let Some(song) = online.song.as_mut() {
                    song.starts_at(play, server_us);
                }
            }
            ServerMessage::Standings { play, rows } => {
                if let Some(song) = online.song.as_mut() {
                    song.stands(play, rows);
                }
            }
            ServerMessage::Result { play, rows } => online.take_result(play, rows),
            ServerMessage::Notice { code } => {
                if let Some(text) = words::notice_text(code) {
                    notify_text(Level::Info, text, &[]);
                }
            }
            ServerMessage::Error { code } => notify_text(Level::Warn, error_text(code), &[]),
            ServerMessage::Queued { .. } | ServerMessage::Welcome { .. } | ServerMessage::Pong { .. } | ServerMessage::Unknown => {}
        }
    }

    /// What the room is told of the chart the library has at `index`, read from its file.
    pub(crate) fn chart_ref_at(&self, index: usize) -> Option<ChartRef> {
        let song = self.library.songs().get(index)?;
        let keys = key_count(song.mode)?.keys();
        let detail = rbms_library::compute_chart_detail(&song.path, song.mode)?;
        let title = if song.subtitle.is_empty() { song.title.clone() } else { format!("{} {}", song.title, song.subtitle) };
        let chart = ChartRef {
            md5: md5_of(song)?,
            title,
            artist: song.artist.clone(),
            level: song.level.clone(),
            keys,
            notes: u32::try_from(detail.notes).ok()?,
            bpm: detail.bpm_max.round() as u32,
            length_ms: u32::try_from(detail.duration_us / 1_000).ok()?,
        };
        Some(chart.trimmed())
    }

    /// How the player stands with the chart `md5`.
    pub(crate) fn chart_hold(&self, md5: &str) -> ChartHold {
        if !self.library.indices_for_md5(md5).is_empty() {
            return ChartHold::Have;
        }
        let job = crate::download::status(self).filter(|job| job.is_running() && job.md5.eq_ignore_ascii_case(md5));
        job.map_or(ChartHold::Missing, |job| {
            let percent = job.expected.filter(|expected| *expected > 0).map_or(0, |expected| (job.received.saturating_mul(100) / expected).min(100));
            ChartHold::Downloading(percent as u8 / DOWNLOAD_TOLD_EVERY * DOWNLOAD_TOLD_EVERY)
        })
    }

    /// Tell the room how the player stands with its chart, when that is news to it.
    fn tell_chart_hold(&mut self) {
        let Some(md5) = self.online.room.as_ref().filter(|_| self.online.is_up()).and_then(|room| room.chart.as_ref()).map(|chart| chart.md5.clone()) else {
            return;
        };
        let news = Some((md5, self.chart_hold(self.online.room.as_ref().and_then(|room| room.chart.as_ref()).map_or("", |chart| chart.md5.as_str()))));
        if self.online.told != news {
            self.online.told = news;
            if let Some((md5, hold)) = self.online.told.clone() {
                self.online.say(ClientMessage::ChartState { md5, hold });
            }
        }
    }

    /// Pick the chart at `index` for the room, whose host the player is. Whether the room was told.
    pub(crate) fn pick_for_the_room(&mut self, index: usize) -> bool {
        let Some(chart) = self.chart_ref_at(index) else {
            notify_text(Level::Warn, OnlineNoticeText::ChartCannotBePlayedOnline, &[]);
            return false;
        };
        self.online.say(ClientMessage::Pick { chart });
        true
    }
}
