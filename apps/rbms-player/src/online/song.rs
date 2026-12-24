//! One song of a match, from the server's order to load it to its result.
//!
//! The song goes through the screens a song always goes through. What differs is told to them from
//! here: when everyone starts, how the others are doing, and that the run is reported.
//!
//! Two scores are only worth comparing at the same place in the song, and what the server passes on
//! of the others is a moment old. So the player's own EX SCORE is kept with where in the song it was
//! reached ([`Trail`]), and an opponent is compared with what the player had where the opponent was
//! when they said so.

use std::time::{Duration, Instant};

use rbms_match::{ClientMessage, FinalScore, LIVE_INTERVAL_MS, LiveScore, LiveState, LoadOrder, ServerClock, StandingRow};

/// How long before its start the song is handed to the sound device. The song stands at its
/// beginning until the start comes, so what is booked ahead sounds on time on any device.
const BOOKED_AHEAD: Duration = Duration::from_millis(200);

/// How far a player is with the song.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// The server has asked for the song and no screen has been opened for it yet.
    Ordered,
    /// The chart is being read and its files decoded.
    Loading,
    /// The server knows that the chart is in.
    Loaded,
    Playing,
    /// Played to the end, and the counts have been said.
    Finished,
    /// Not in the running: watching, could not load the chart, or gave up.
    Out,
}

/// The player's own EX SCORE at each place in the song it changed.
#[derive(Debug, Clone, Default)]
pub(crate) struct Trail {
    points: Vec<(i64, u32)>,
}

impl Trail {
    fn reached(&mut self, song_ms: i64, ex: u32) {
        if self.points.last().is_none_or(|(_, last)| *last != ex) {
            self.points.push((song_ms, ex));
        }
    }

    /// The EX SCORE the player had when the song was at `song_ms`.
    pub(crate) fn ex_at(&self, song_ms: i64) -> u32 {
        let after = self.points.partition_point(|(at, _)| *at <= song_ms);
        after.checked_sub(1).map_or(0, |at| self.points[at].1)
    }
}

/// When the scene that plays the song goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StartCue {
    /// Not known yet: wait for the server.
    Wait,
    /// The first beat sounds at this instant.
    At(Instant),
}

impl StartCue {
    /// When the scene shows READY for `ready` and then hands the song to the sound device, or
    /// `None` while the start is not known.
    pub(crate) fn scene_times(self, ready: Duration) -> Option<(Instant, Instant)> {
        let StartCue::At(start) = self else {
            return None;
        };
        let play_at = start.checked_sub(BOOKED_AHEAD).unwrap_or(start);
        Some((play_at.checked_sub(ready).unwrap_or(play_at), play_at))
    }
}

/// The song a room is playing.
#[derive(Debug, Clone)]
pub(crate) struct MatchSong {
    pub(crate) order: LoadOrder,
    pub(crate) step: Step,
    /// The notes of the chart as the room's rules count them, once it has been read.
    pub(super) notes: u32,
    /// When the first beat sounds, on the server's clock.
    start_us: Option<u64>,
    /// How everyone stands, the player included, as the server last said.
    pub(crate) rows: Vec<StandingRow>,
    trail: Trail,
    told_at: Option<Instant>,
    /// What was said at the end, kept to be said again should the connection have been gone.
    ended_with: Option<FinalScore>,
    /// The player has read the result as far as it was known, and waits for the rest elsewhere.
    pub(super) is_result_put_away: bool,
}

impl MatchSong {
    /// The song of `order` as `me` has it to do: play it, or watch it.
    pub(super) fn of(order: LoadOrder, me: u32) -> MatchSong {
        let step = if order.players.contains(&me) { Step::Ordered } else { Step::Out };
        MatchSong {
            order,
            step,
            notes: 0,
            start_us: None,
            rows: Vec::new(),
            trail: Trail::default(),
            told_at: None,
            ended_with: None,
            is_result_put_away: false,
        }
    }

    /// Whether the player has the song on their screens.
    pub(crate) fn is_under_way(&self) -> bool {
        matches!(self.step, Step::Loading | Step::Loaded | Step::Playing)
    }

    pub(super) fn starts_at(&mut self, play: u32, server_us: u64) {
        if play == self.order.play {
            self.start_us = Some(server_us);
        }
    }

    pub(super) fn stands(&mut self, play: u32, rows: Vec<StandingRow>) {
        if play == self.order.play {
            self.rows = rows;
        }
    }

    pub(super) fn cue(&self, clock: &ServerClock, epoch: Instant) -> StartCue {
        let start_us = self.start_us.and_then(|start_us| clock.client_us(start_us));
        start_us.map_or(StartCue::Wait, |start_us| StartCue::At(epoch + Duration::from_micros(start_us)))
    }

    /// Note where the run stands at `now` and answer what to tell the server of it, which is only
    /// something every [`LIVE_INTERVAL_MS`].
    pub(super) fn played_on(&mut self, score: LiveScore, now: Instant) -> Option<ClientMessage> {
        self.trail.reached(score.song_ms, score.ex);
        let is_due = self.told_at.is_none_or(|at| now.saturating_duration_since(at) >= Duration::from_millis(LIVE_INTERVAL_MS));
        if self.step != Step::Playing || !is_due {
            return None;
        }
        self.told_at = Some(now);
        Some(ClientMessage::Progress { play: self.order.play, score })
    }

    pub(super) fn finished_with(&mut self, score: FinalScore) -> ClientMessage {
        self.step = Step::Finished;
        self.ended_with = Some(score);
        ClientMessage::Finish { play: self.order.play, score }
    }

    /// What to say again once a lost connection is back.
    pub(super) fn said_at_the_end(&self) -> Option<ClientMessage> {
        self.ended_with.map(|score| ClientMessage::Finish { play: self.order.play, score })
    }

    /// The opponent ahead of the others, and how the player stood against them where they were:
    /// their EX SCORE, and the player's there. Whoever gave up is behind everyone who did not.
    pub(crate) fn rival(&self, me: u32) -> Option<Rival> {
        let others = self.rows.iter().filter(|row| row.player != me);
        let is_in = |row: &StandingRow| !matches!(row.state, LiveState::Forfeited | LiveState::Lost);
        others.max_by_key(|row| (is_in(row), row.score.ex)).map(|row| Rival {
            player: row.player,
            ex: row.score.ex,
            judged: row.score.judged,
            lead: self.lead_over(row),
        })
    }

    /// By how much the player's EX SCORE is over that of `row`, where that player was.
    pub(crate) fn lead_over(&self, row: &StandingRow) -> i64 {
        i64::from(self.trail.ex_at(row.score.song_ms)) - i64::from(row.score.ex)
    }
}

/// The opponent a run is held against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rival {
    pub(crate) player: u32,
    pub(crate) ex: u32,
    pub(crate) judged: u32,
    /// The player's EX SCORE over theirs, where they were.
    pub(crate) lead: i64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use rbms_match::{ChartRef, RoomRules};

    fn song() -> MatchSong {
        let order = LoadOrder { play: 3, chart: ChartRef::default(), rules: RoomRules::default(), seed: 1, players: vec![1, 2, 4] };
        MatchSong { step: Step::Playing, ..MatchSong::of(order, 1) }
    }

    fn live(song_ms: i64, ex: u32) -> LiveScore {
        LiveScore { song_ms, ex, ..LiveScore::default() }
    }

    fn row(player: u32, state: LiveState, song_ms: i64, ex: u32) -> StandingRow {
        StandingRow { player, rank: None, state, score: live(song_ms, ex) }
    }

    #[test]
    fn an_opponent_is_compared_where_they_were() {
        let mut song = song();
        let now = Instant::now();
        for (song_ms, ex) in [(1_000, 2), (1_500, 4), (2_000, 6)] {
            song.played_on(live(song_ms, ex), now);
        }
        assert_eq!(song.lead_over(&row(2, LiveState::Playing, 1_600, 5)), -1);
        assert_eq!(song.lead_over(&row(2, LiveState::Playing, 900, 0)), 0);
        assert_eq!(song.lead_over(&row(2, LiveState::Playing, 9_000, 0)), 6);
    }

    #[test]
    fn the_rival_is_the_best_of_those_still_in() {
        let mut song = song();
        assert_eq!(song.rival(1), None);
        song.stands(3, vec![row(1, LiveState::Playing, 0, 99), row(2, LiveState::Playing, 0, 10), row(4, LiveState::Forfeited, 0, 50)]);
        assert_eq!(song.rival(1).map(|rival| rival.player), Some(2));
        song.stands(2, Vec::new());
        assert_eq!(song.rows.len(), 3, "standings of another song are passed over");
    }

    #[test]
    fn the_score_is_told_at_intervals_and_only_while_playing() {
        let mut song = song();
        let began = Instant::now();
        let after = |ms| began + Duration::from_millis(ms);
        assert!(song.played_on(live(0, 0), began).is_some());
        assert!(song.played_on(live(100, 2), after(LIVE_INTERVAL_MS - 1)).is_none());
        assert!(song.played_on(live(200, 4), after(LIVE_INTERVAL_MS)).is_some());
        song.finished_with(FinalScore::default());
        assert!(song.played_on(live(400, 4), after(10 * LIVE_INTERVAL_MS)).is_none());
        assert!(matches!(song.said_at_the_end(), Some(ClientMessage::Finish { play: 3, .. })));
    }

    #[test]
    fn the_start_is_read_off_the_servers_clock() {
        let mut song = song();
        let epoch = Instant::now();
        let mut clock = ServerClock::default();
        clock.answered(1_000_000, 1_010_000, 9_005_000);
        assert_eq!(song.cue(&clock, epoch), StartCue::Wait);
        song.starts_at(2, 1);
        assert_eq!(song.cue(&clock, epoch), StartCue::Wait, "the start of another song is passed over");
        song.starts_at(3, 12_000_000);
        let start = epoch + Duration::from_micros(4_000_000);
        assert_eq!(song.cue(&clock, epoch), StartCue::At(start));
        let ready = Duration::from_millis(1_000);
        assert_eq!(StartCue::At(start).scene_times(ready), Some((start - BOOKED_AHEAD - ready, start - BOOKED_AHEAD)));
        assert_eq!(StartCue::Wait.scene_times(ready), None);
    }

    #[test]
    fn who_is_not_named_watches() {
        let order = LoadOrder { play: 1, chart: ChartRef::default(), rules: RoomRules::default(), seed: 0, players: vec![2, 4] };
        assert_eq!(MatchSong::of(order, 1).step, Step::Out);
    }
}
