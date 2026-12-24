//! Which instant the note field of a frame is drawn at.
//!
//! A frame is drawn when an image to draw into comes back from the display, and until 2026-12-24
//! its notes were put where the song was at the instant the drawing got to them. In a window, and
//! wherever else the system composes the screen itself, one frame is shown each refresh however
//! many are drawn, but the images come back a few milliseconds early or late against the refresh,
//! differently each time. Notes drawn at those instants stand 5 ms further on in one refresh and
//! 11 ms in the next, so a field that never misses a refresh still moves in jerks. A frame shown
//! straight to the display several times a refresh hides it, which is why full screen looked
//! smooth and a window did not (`docs/reference/frame-pacing.md`).
//!
//! [`DisplayClock`] finds the refresh in the instants the frames come at and gives each frame the
//! refresh it belongs to instead of its own instant, so the notes move by the same distance every
//! refresh and by two where one was missed. The refresh is followed at the middle of the instants
//! the frames come at, so the field stands on average exactly where it stood before, and no frame
//! is moved by more than half a refresh.
//!
//! Only where the notes are drawn goes by it. A key is judged at the instant it was pressed and a
//! sound is booked by the song clock, both untouched, and where the frames do not follow a refresh
//! (several a refresh, or a display that is not waited for) a frame is drawn at its own instant.

use std::time::{Duration, Instant};

/// How much of the way to a frame's instant the refresh is moved each time: small, so one late
/// frame hardly moves it, and enough to follow a display whose rate is a little off what the system
/// says it is.
const FOLLOW: f64 = 1.0 / 16.0;

/// How far off the refresh the frames may come, on average and as a share of it, for the refresh to
/// be taken as found.
const FOUND_WITHIN: f64 = 0.16;

/// How far off it they may drift before it is taken as lost. Frames that come at any instant at
/// all are a quarter of a refresh off on average, so this is under that.
const LOST_BEYOND: f64 = 0.21;

/// The average distance a search begins from, as a share of the refresh: the most a frame can be
/// off by, so the refresh is found only after enough frames have come close to it.
const UNKNOWN: f64 = 0.5;

/// How long without a frame that waited for the display until the refresh is searched for again.
const FORGOTTEN_AFTER: Duration = Duration::from_millis(250);

/// The shortest wait for an image that says the display was waited for. An image that was there
/// already says nothing about when the display gave it back.
const WAITED: Duration = Duration::from_micros(200);

/// Millihertz in one hertz.
const MILLIHERTZ: f64 = 1_000.0;

/// The refresh as far as it is known.
#[derive(Debug, Clone, Copy)]
struct Refresh {
    /// An instant a refresh was at.
    line: Instant,
    /// How far off a refresh the frames have come lately, as a share of it.
    spread: f64,
    found: bool,
    /// When a frame last waited for the display.
    seen: Instant,
}

/// Follows the display's refresh through the instants frames come at.
#[derive(Debug, Default)]
pub(crate) struct DisplayClock {
    /// How long one refresh lasts, once the monitor's rate is known.
    period: Option<Duration>,
    refresh: Option<Refresh>,
    /// The instant the last frame was drawn at: the field never runs back.
    drawn: Option<Instant>,
}

impl DisplayClock {
    /// Follow a monitor of `millihertz`, or none that is known. The search begins again when the
    /// rate is another one than before.
    pub(crate) fn follow_monitor(&mut self, millihertz: Option<u32>) {
        let period = millihertz.filter(|rate| *rate > 0).map(|rate| Duration::from_secs_f64(MILLIHERTZ / f64::from(rate)));
        if period != self.period {
            self.period = period;
            self.refresh = None;
        }
    }

    /// The instant the frame that began at `now` draws its notes at. `waited` is how long the
    /// display was waited for before the frame's image came.
    pub(crate) fn drawn_at(&mut self, now: Instant, waited: Duration) -> Instant {
        let at = self.refresh_of(now, waited).unwrap_or(now);
        let at = self.drawn.map_or(at, |last| at.max(last));
        self.drawn = Some(at);
        at
    }

    /// The refresh a frame that began at `now` belongs to, while one is found.
    fn refresh_of(&mut self, now: Instant, waited: Duration) -> Option<Instant> {
        let period = self.period?;
        if self.refresh.is_some_and(|refresh| now.saturating_duration_since(refresh.seen) > FORGOTTEN_AFTER) {
            self.refresh = None;
        }
        let was = match self.refresh {
            Some(refresh) => refresh,
            None if waited < WAITED => return None,
            None => Refresh { line: now, spread: UNKNOWN, found: false, seen: now },
        };
        let (nearest, off) = nearest_line(was.line, period, now);
        if waited < WAITED {
            return was.found.then_some(nearest);
        }
        let spread = was.spread + (off.abs() / period.as_secs_f64() - was.spread) * FOLLOW;
        let found = spread < if was.found { LOST_BEYOND } else { FOUND_WITHIN };
        let line = moved(nearest, off * FOLLOW);
        self.refresh = Some(Refresh { line, spread, found, seen: now });
        found.then_some(line)
    }
}

/// The line nearest `now` of those `period` apart that `line` is one of, and how far past it `now`
/// is, in seconds.
fn nearest_line(line: Instant, period: Duration, now: Instant) -> (Instant, f64) {
    let since = now.saturating_duration_since(line).as_secs_f64() - line.saturating_duration_since(now).as_secs_f64();
    let lines = (since / period.as_secs_f64()).round();
    let nearest = moved(line, lines * period.as_secs_f64());
    (nearest, since - lines * period.as_secs_f64())
}

/// `at`, moved by `seconds` either way.
fn moved(at: Instant, seconds: f64) -> Instant {
    let by = Duration::from_secs_f64(seconds.abs());
    if seconds < 0.0 { at.checked_sub(by).unwrap_or(at) } else { at + by }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HZ_120: u32 = 120_000;
    const REFRESH: Duration = Duration::from_nanos(8_333_333);
    const LONG_WAIT: Duration = Duration::from_millis(5);

    /// Frames enough for the refresh to be found and settled on.
    const SETTLED: usize = 200;

    /// How far off the refresh the images of a composed window come, in microseconds, as in the
    /// frame log of a window: early and late by turns, never twice alike.
    const JITTER_US: [i64; 7] = [-1_900, 700, -400, 2_100, -1_200, 1_500, 0];

    fn offset(at: Instant, micros: i64) -> Instant {
        moved(at, micros as f64 / 1_000_000.0)
    }

    fn clock(millihertz: u32) -> DisplayClock {
        let mut clock = DisplayClock::default();
        clock.follow_monitor(Some(millihertz));
        clock
    }

    /// The instants `frames` frames of a 120 Hz window begin at, one a refresh.
    fn composed(start: Instant, frames: usize) -> Vec<Instant> {
        (0..frames).map(|frame| offset(start + REFRESH * frame as u32, JITTER_US[frame % JITTER_US.len()])).collect()
    }

    fn steps_us(drawn: &[Instant]) -> Vec<i64> {
        drawn.windows(2).map(|pair| pair[1].duration_since(pair[0]).as_micros() as i64).collect()
    }

    /// The complaint this is for: one frame a refresh, begun early and late by turns. Drawn at their
    /// own instants the notes move 5 to 12 ms a refresh; drawn at the refresh they move the same
    /// distance every time, within what the eye can tell.
    #[test]
    fn a_composed_window_moves_the_field_by_one_refresh_a_frame() {
        const EVEN_WITHIN_US: i64 = 300;
        let begun = composed(Instant::now() + LONG_WAIT, SETTLED * 2);
        let mut clock = clock(HZ_120);
        let drawn: Vec<Instant> = begun.iter().map(|at| clock.drawn_at(*at, LONG_WAIT)).collect();
        let refresh_us = REFRESH.as_micros() as i64;
        let uneven = |instants: &[Instant]| steps_us(instants).iter().map(|step| (step - refresh_us).abs()).max().unwrap_or_default();
        assert!(uneven(&begun[SETTLED..]) > 3_000, "the frames did not come unevenly to begin with");
        assert!(uneven(&drawn[SETTLED..]) <= EVEN_WITHIN_US, "the field moved unevenly: {:?}", steps_us(&drawn[SETTLED..]));
    }

    /// The refresh is followed at the middle of the instants the frames begin at, so the field
    /// stands where it stood on average: nothing a player set an offset by has moved.
    #[test]
    fn the_field_stands_on_average_where_the_frames_begin() {
        const SAME_WITHIN_US: f64 = 250.0;
        let begun = composed(Instant::now() + LONG_WAIT, SETTLED + 70);
        let mut clock = clock(HZ_120);
        let moved_us: Vec<f64> = begun
            .iter()
            .map(|at| {
                let drawn = clock.drawn_at(*at, LONG_WAIT);
                drawn.saturating_duration_since(*at).as_secs_f64() * 1e6 - at.saturating_duration_since(drawn).as_secs_f64() * 1e6
            })
            .skip(SETTLED)
            .collect();
        let mean = moved_us.iter().sum::<f64>() / moved_us.len() as f64;
        assert!(mean.abs() < SAME_WITHIN_US, "the field moved by {mean} us on average");
        assert!(moved_us.iter().all(|by| by.abs() <= REFRESH.as_secs_f64() * 1e6 / 2.0));
    }

    /// A refresh that went by without a new frame is made up for by the next one: two refreshes on,
    /// not one and a bit.
    #[test]
    fn a_missed_refresh_is_two_refreshes_on() {
        let start = Instant::now() + LONG_WAIT;
        let mut clock = clock(HZ_120);
        for at in composed(start, SETTLED) {
            clock.drawn_at(at, LONG_WAIT);
        }
        let before = clock.drawn_at(start + REFRESH * SETTLED as u32, LONG_WAIT);
        let after = clock.drawn_at(offset(start + REFRESH * (SETTLED as u32 + 2), -900), LONG_WAIT);
        let refreshes = after.duration_since(before).as_secs_f64() / REFRESH.as_secs_f64();
        assert!((refreshes - 2.0).abs() < 0.05, "moved {refreshes} refreshes");
    }

    /// Several frames a refresh, as full screen shows them, are no refresh to follow: each is drawn
    /// at its own instant, as it always was.
    #[test]
    fn frames_faster_than_the_display_are_drawn_at_their_own_instant() {
        const FAST: Duration = Duration::from_micros(4_700);
        let start = Instant::now() + LONG_WAIT;
        let mut clock = clock(HZ_120);
        for frame in 0..SETTLED as u32 * 2 {
            let at = start + FAST * frame;
            assert_eq!(clock.drawn_at(at, LONG_WAIT), at);
        }
    }

    /// Images that are there without a wait say nothing about the display.
    #[test]
    fn a_display_that_is_not_waited_for_is_not_followed() {
        let mut clock = clock(HZ_120);
        for at in composed(Instant::now() + LONG_WAIT, SETTLED) {
            let last = clock.drawn;
            assert_eq!(clock.drawn_at(at, Duration::ZERO), last.map_or(at, |last| at.max(last)));
        }
    }

    /// A monitor whose rate the system does not say, and a rate of nothing, leave every frame at its
    /// own instant.
    #[test]
    fn an_unknown_monitor_leaves_every_frame_at_its_own_instant() {
        for rate in [None, Some(0)] {
            let mut clock = DisplayClock::default();
            clock.follow_monitor(rate);
            for at in composed(Instant::now() + LONG_WAIT, SETTLED) {
                assert_eq!(clock.drawn_at(at, LONG_WAIT), at);
            }
        }
    }

    /// A display a little off its nominal rate, 119.88 Hz called 120, is followed all the same.
    #[test]
    fn a_rate_a_little_off_the_nominal_one_is_followed() {
        const REAL: Duration = Duration::from_nanos(8_341_675);
        let start = Instant::now() + LONG_WAIT;
        let mut clock = clock(HZ_120);
        let drawn: Vec<Instant> = (0..SETTLED as u32 * 5).map(|frame| clock.drawn_at(start + REAL * frame, LONG_WAIT)).collect();
        assert!(steps_us(&drawn[SETTLED..]).iter().all(|step| (step - REAL.as_micros() as i64).abs() <= 1));
        assert!(clock.refresh.is_some_and(|refresh| refresh.found));
    }

    /// Whatever the frames do -- a stall, a change of pace, another monitor -- the field never runs
    /// back.
    #[test]
    fn the_field_never_runs_back() {
        const FAST: Duration = Duration::from_micros(4_100);
        const STALL: Duration = Duration::from_millis(400);
        const HZ_60: u32 = 60_000;
        let mut clock = clock(HZ_120);
        let mut at = Instant::now() + LONG_WAIT;
        let mut last = at;
        for part in 0..6_u32 {
            if part == 3 {
                at += STALL;
            }
            if part == 4 {
                clock.follow_monitor(Some(HZ_60));
            }
            for frame in 0..SETTLED {
                at += if part % 2 == 0 { REFRESH } else { FAST };
                let drawn = clock.drawn_at(offset(at, JITTER_US[frame % JITTER_US.len()]), LONG_WAIT);
                assert!(drawn >= last, "the field ran back in part {part}");
                last = drawn;
            }
        }
    }
}
