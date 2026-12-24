//! Starting the chart again in the middle of a run, without its result screen.
//!
//! The reference ends a run whose START and SELECT are held together for a second
//! (`BMSPlayer.java`, `ControlInputProcessor.java`) and starts a chart again only once it has
//! failed, START on a new layout and SELECT on the same one. Here the hold offers those same two
//! presses in the middle of a run: hold both, let go, and press one alone. The hold by itself throws
//! nothing away, since START with SELECT and the turntable is also how the lift is moved.
//!
//! Each of the two has a key of its own as well, for whoever binds one
//! ([`ControlAction::RestartNew`], [`ControlAction::RestartSame`]).

use std::time::{Duration, Instant};

use super::PlayState;
use crate::AppShared;
use crate::keyconfig::{ControlAction, KEY_INDEX_COUNT};
use crate::notify::{Level, notify_text};
use crate::stage::Transition;
use crate::text::notices::NoticeText;

/// How long START and SELECT have to be held together, with nothing else pressed.
const HOLD: Duration = Duration::from_millis(1_000);

/// How long after both came up one of them alone starts the chart again: about as long as the line
/// that offers it stays on the screen ([`crate::toast::TOAST_LIFETIME`]).
const OFFER: Duration = Duration::from_millis(3_000);

/// Which layout a chart is started again on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Restart {
    NewLayout,
    SameLayout,
}

impl Restart {
    /// The restart a control asks for, if it asks for one.
    pub(super) fn of(action: ControlAction) -> Option<Restart> {
        match action {
            ControlAction::RestartNew => Some(Restart::NewLayout),
            ControlAction::RestartSame => Some(Restart::SameLayout),
            _ => None,
        }
    }
}

/// What a frame of the two buttons came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Nothing,
    /// The hold is complete: the two presses are on offer.
    Offered,
    Restart(Restart),
}

/// The buttons as a frame finds them. `others` is whether any key of the chart is down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Buttons {
    start: bool,
    select: bool,
    others: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Phase {
    /// Neither button is down, or one is.
    #[default]
    Idle,
    /// Both have been down since then, with nothing else pressed.
    Holding(Instant),
    /// Something else was pressed under the two: they are moving the lift, until both are up.
    Taken,
    /// The hold is complete and a button is still down.
    LettingGo,
    /// Both are up: until then, one of them alone starts the chart again.
    Offering(Instant),
}

/// The hold of START and SELECT that offers a restart.
#[derive(Debug, Default)]
pub(super) struct RestartHold {
    phase: Phase,
}

impl RestartHold {
    fn step(&mut self, now: Instant, buttons: Buttons) -> Step {
        let Buttons { start, select, others } = buttons;
        let (phase, step) = match self.phase {
            Phase::Idle if start && select => (if others { Phase::Taken } else { Phase::Holding(now) }, Step::Nothing),
            Phase::Holding(_) if !start || !select => (if start || select { Phase::Taken } else { Phase::Idle }, Step::Nothing),
            Phase::Holding(_) if others => (Phase::Taken, Step::Nothing),
            Phase::Holding(since) if now.duration_since(since) >= HOLD => (Phase::LettingGo, Step::Offered),
            Phase::Taken if !start && !select => (Phase::Idle, Step::Nothing),
            Phase::LettingGo if !start && !select => (Phase::Offering(now + OFFER), Step::Nothing),
            Phase::Offering(until) if now >= until => (Phase::Idle, Step::Nothing),
            Phase::Offering(_) if start && select => (Phase::Taken, Step::Nothing),
            Phase::Offering(_) if start => (Phase::Idle, Step::Restart(Restart::NewLayout)),
            Phase::Offering(_) if select => (Phase::Idle, Step::Restart(Restart::SameLayout)),
            unchanged => (unchanged, Step::Nothing),
        };
        self.phase = phase;
        step
    }
}

impl PlayState {
    /// Whether the run may be started again from where it stands: one chart, played by hand to its
    /// end, that has started and is not closing.
    fn may_restart(&self, shared: &AppShared) -> bool {
        let underway = self.loads.is_none() && self.scene.as_ref().is_none_or(super::PlayScene::is_playing);
        underway && self.practice.is_none() && shared.course_run.is_none() && crate::app_result::offers_retry(shared)
    }

    /// Start the chart again when the player has asked for it, by a key of its own or by the hold.
    pub(super) fn restart_if_asked(&mut self, shared: &mut AppShared, now: Instant) -> Option<Transition> {
        let asked = self.restart_asked.take();
        if !self.may_restart(shared) {
            self.restart_hold = RestartHold::default();
            return None;
        }
        let others = (0..KEY_INDEX_COUNT).any(|index| shared.key_index_pressed(index));
        let step = self.restart_hold.step(now, Buttons { start: shared.start_pressed(), select: shared.select_pressed(), others });
        let held = match step {
            Step::Nothing => None,
            Step::Offered => {
                notify_text(Level::Info, NoticeText::RestartOffered, &[]);
                None
            }
            Step::Restart(restart) => Some(restart),
        };
        let restart = asked.or(held)?;
        shared.stop_chart_sounds(self.session.model());
        crate::app_result::restart_run(self, shared, restart == Restart::SameLayout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Buttons = Buttons { start: false, select: false, others: false };
    const START: Buttons = Buttons { start: true, ..NONE };
    const SELECT: Buttons = Buttons { select: true, ..NONE };
    const BOTH: Buttons = Buttons { start: true, select: true, others: false };
    const LIFTING: Buttons = Buttons { others: true, ..BOTH };

    /// Walk `frames`, each so many milliseconds in, and answer what every one came to.
    fn walk(frames: &[(u64, Buttons)]) -> Vec<Step> {
        let began = Instant::now();
        let mut hold = RestartHold::default();
        frames.iter().map(|(at, buttons)| hold.step(began + Duration::from_millis(*at), *buttons)).collect()
    }

    #[test]
    fn a_hold_of_both_offers_a_restart_on_either_layout() {
        for (press, restart) in [(START, Restart::NewLayout), (SELECT, Restart::SameLayout)] {
            let steps = walk(&[(0, START), (10, BOTH), (900, BOTH), (1_010, BOTH), (1_100, SELECT), (1_110, NONE), (1_500, press)]);
            assert_eq!(steps, [Step::Nothing, Step::Nothing, Step::Nothing, Step::Offered, Step::Nothing, Step::Nothing, Step::Restart(restart)]);
        }
    }

    #[test]
    fn a_hold_let_go_early_offers_nothing() {
        let steps = walk(&[(0, BOTH), (900, BOTH), (950, NONE), (1_000, START), (1_100, NONE), (1_200, SELECT)]);
        assert!(steps.iter().all(|step| *step == Step::Nothing), "{steps:?}");
    }

    /// START with SELECT and the turntable moves the lift, however long it is held.
    #[test]
    fn moving_the_lift_offers_nothing() {
        let steps = walk(&[(0, BOTH), (200, LIFTING), (300, BOTH), (3_000, BOTH), (3_100, NONE), (3_200, START)]);
        assert!(steps.iter().all(|step| *step == Step::Nothing), "{steps:?}");
    }

    #[test]
    fn an_offer_runs_out() {
        let steps = walk(&[(0, BOTH), (1_000, BOTH), (1_100, NONE), (4_100, NONE), (4_200, START)]);
        assert_eq!(steps[1], Step::Offered);
        assert!(steps[2..].iter().all(|step| *step == Step::Nothing), "{steps:?}");
    }

    /// Both pressed again inside the offer is not a choice of one.
    #[test]
    fn both_again_takes_the_offer_back() {
        let steps = walk(&[(0, BOTH), (1_000, BOTH), (1_100, NONE), (1_200, BOTH), (1_250, START), (1_300, NONE), (1_400, SELECT)]);
        assert_eq!(steps[1], Step::Offered);
        assert!(steps[2..].iter().all(|step| *step == Step::Nothing), "{steps:?}");
    }
}
