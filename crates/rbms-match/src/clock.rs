//! What the server's clock reads now, worked out from the answers to pings.
//!
//! A ping carries the client's time and comes back with the server's. The answer that came back
//! fastest says the most, since the server's reading was taken somewhere between the two ends of the
//! round trip and the middle is off by half of it at most.

use std::collections::VecDeque;

/// How many of the latest answers the fastest is picked from. Older ones are let go of, so two
/// clocks that run at slightly different speeds do not drift apart over a long session.
const KEPT_ANSWERS: usize = 8;

/// One answered ping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Answer {
    round_trip_us: u64,
    /// The server's clock less the client's, at the middle of the round trip.
    offset_us: i64,
}

/// The server's clock as a client knows it.
#[derive(Debug, Clone, Default)]
pub struct ServerClock {
    answers: VecDeque<Answer>,
}

impl ServerClock {
    /// Take in the answer to the ping sent at `sent_us` and answered at `received_us` on the client's
    /// clock, the server's having read `server_us`. An answer from before its question is passed over.
    pub fn answered(&mut self, sent_us: u64, received_us: u64, server_us: u64) {
        let Some(round_trip_us) = received_us.checked_sub(sent_us) else {
            return;
        };
        let middle_us = sent_us + round_trip_us / 2;
        if self.answers.len() == KEPT_ANSWERS {
            self.answers.pop_front();
        }
        self.answers.push_back(Answer { round_trip_us, offset_us: server_us as i64 - middle_us as i64 });
    }

    fn best(&self) -> Option<Answer> {
        self.answers.iter().copied().min_by_key(|answer| answer.round_trip_us)
    }

    /// The client's time at which the server's clock reads `server_us`, or `None` before the first
    /// answer. A time before the client's clock began reads as its beginning.
    pub fn client_us(&self, server_us: u64) -> Option<u64> {
        self.best().map(|answer| (server_us as i64 - answer.offset_us).max(0) as u64)
    }

    /// The round trip of the latest answer, for the connection's reading on screen.
    pub fn round_trip_us(&self) -> Option<u64> {
        self.answers.back().map(|answer| answer.round_trip_us)
    }

    /// How far off [`Self::client_us`] can be at most.
    pub fn error_us(&self) -> Option<u64> {
        self.best().map(|answer| answer.round_trip_us.div_ceil(2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SERVER_AHEAD_US: u64 = 5_000_000;

    fn ask(clock: &mut ServerClock, sent_us: u64, out_us: u64, back_us: u64) {
        clock.answered(sent_us, sent_us + out_us + back_us, sent_us + out_us + SERVER_AHEAD_US);
    }

    #[test]
    fn nothing_is_known_before_the_first_answer() {
        let clock = ServerClock::default();
        assert_eq!((clock.client_us(1), clock.round_trip_us(), clock.error_us()), (None, None, None));
    }

    #[test]
    fn an_even_round_trip_is_read_exactly() {
        let mut clock = ServerClock::default();
        ask(&mut clock, 1_000_000, 9_000, 9_000);
        assert_eq!(clock.client_us(SERVER_AHEAD_US + 2_000_000), Some(2_000_000));
    }

    #[test]
    fn the_fastest_answer_is_believed_and_is_off_by_half_its_trip_at_most() {
        let mut clock = ServerClock::default();
        ask(&mut clock, 1_000_000, 200_000, 3_000);
        ask(&mut clock, 3_000_000, 4_000, 6_000);
        ask(&mut clock, 5_000_000, 80_000, 90_000);
        let read = clock.client_us(SERVER_AHEAD_US + 9_000_000).unwrap();
        assert_eq!(clock.error_us(), Some(5_000));
        assert!(read.abs_diff(9_000_000) <= 5_000, "{read}");
        assert_eq!(clock.round_trip_us(), Some(170_000));
    }

    #[test]
    fn an_old_fast_answer_is_let_go_of() {
        let mut clock = ServerClock::default();
        ask(&mut clock, 0, 1, 1);
        for turn in 1..=KEPT_ANSWERS as u64 {
            ask(&mut clock, turn * 2_000_000, 10_000, 10_000);
        }
        assert_eq!(clock.error_us(), Some(10_000));
    }

    #[test]
    fn a_server_whose_clock_is_behind_is_read_too() {
        let mut clock = ServerClock::default();
        clock.answered(10_000_000, 10_020_000, 5_000);
        assert_eq!(clock.client_us(1_005_000), Some(11_010_000));
        assert_eq!(clock.client_us(0), Some(10_005_000));
    }

    #[test]
    fn an_answer_from_before_its_question_is_passed_over() {
        let mut clock = ServerClock::default();
        clock.answered(10, 9, 100);
        assert_eq!(clock.client_us(100), None);
    }
}
