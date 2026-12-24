//! A run that is the song of an ONLINE MATCH: what the match is told of it, when it starts, and the
//! opponent it is held against.

use std::time::{Duration, Instant};

use rbms_match::LiveScore;
use rbms_skin::timer::MICROS_PER_MILLI;

use super::PlayState;
use super::scene::{Cue, PlayTimes};
use crate::AppShared;
use crate::stage::Canvas;
use crate::target::{ResolvedTarget, max_ex};

/// How long READY is shown without a skin that says so.
const READY_WITHOUT_A_SKIN: Duration = Duration::from_millis(1_000);

/// How long READY is shown for: as long as the skin has it.
fn ready_time(times: PlayTimes) -> Duration {
    u64::try_from(times.playstart_ms).ok().filter(|ms| *ms > 0).map_or(READY_WITHOUT_A_SKIN, Duration::from_millis)
}

/// The EX SCORE a run that earned `ex` over `judged` notes ends on at that rate.
fn projected_ex(ex: u32, judged: u32, total_notes: u32) -> u32 {
    let ends_on = u64::from(ex) * u64::from(total_notes) / u64::from(judged.max(1));
    u32::try_from(ends_on).unwrap_or(u32::MAX).min(max_ex(total_notes))
}

impl PlayState {
    /// What the scene starts the chart on: the start of the match on the scene clock, or its own
    /// times for a run of the player's own.
    pub(super) fn cue(&self, shared: &AppShared, times: PlayTimes) -> Cue {
        let Some(cue) = shared.online.start_cue() else {
            return Cue::Own;
        };
        let (scene_us, now) = (shared.skin_now_us(), shared.scene_instant());
        let on_the_scene_clock = |at: Instant| {
            let ahead = at.saturating_duration_since(now).as_micros() as i64;
            scene_us + ahead - now.saturating_duration_since(at).as_micros() as i64
        };
        cue.scene_times(ready_time(times))
            .map_or(Cue::Awaited, |(ready, play)| Cue::At { ready_us: on_the_scene_clock(ready), play_us: on_the_scene_clock(play) })
    }

    /// Tell the match that the chart is in and this screen waits for its start.
    pub(super) fn report_loaded(&self, shared: &mut AppShared, times: PlayTimes) {
        let length = Duration::from_micros(u64::try_from(self.session.last_time_us()).unwrap_or_default());
        shared.online.chart_is_in(self.session.judge().total_notes(), length, ready_time(times));
    }

    /// Tell the match how the run stands, as often as it wants to hear it.
    pub(super) fn report_progress(&self, shared: &mut AppShared, now: Instant) {
        if shared.online.song_under_way().is_none() {
            return;
        }
        let judge = self.session.judge();
        let score = LiveScore {
            song_ms: self.song_us / MICROS_PER_MILLI,
            judged: judge.total_judged(),
            ex: judge.ex_score,
            combo: judge.combo,
            gauge: judge.gauge.value(),
            failed: judge.gauge.value() <= 0.0,
        };
        shared.online.played_on(score, now);
    }

    /// Hold the run against the opponent ahead of the others, in the place of the TARGET.
    ///
    /// What the server passes on of an opponent is a moment old, so where they stand now is taken as
    /// the player's EX SCORE less what the player led by where the opponent was. What they will end on
    /// is what they have earned so far, carried on at the same rate.
    pub(super) fn pace_against_the_rival(&mut self, shared: &AppShared) {
        let Some(rival) = shared.online.rival() else {
            return;
        };
        let judge = self.session.judge();
        let ends_on = projected_ex(rival.ex, rival.judged, judge.total_notes());
        self.rival_ex = Some(u32::try_from(i64::from(judge.ex_score) - rival.lead).unwrap_or_default());
        if let Some(target) = self.pace_target.as_mut() {
            *target = ResolvedTarget {
                name: shared.online.name_of(rival.player).to_owned(),
                ex: ends_on,
                asked: target.asked,
                used: target.asked,
                of_borrowed_replay: false,
            };
        }
        self.target_ghost = None;
    }

    /// The standings of the match over the screen, while there is one.
    pub(super) fn draw_match(&self, shared: &AppShared, canvas: &mut Canvas<'_>) {
        crate::stage::online::panel::draw(shared, canvas);
    }
}
