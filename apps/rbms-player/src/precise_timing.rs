//! Asking the system to keep this process's clocks and sleeps on time while the game is open.
//!
//! macOS puts the timers of an ordinary application off to wake the processor less often, and
//! naps one whose window is covered. Game Mode lifts that, but only for a game in full screen: in
//! a window the thread that spaces the frames ([`crate::gpu`]) slept a quarter longer than it
//! asked to, and other work of the system came before it. An activity marked latency critical is
//! what the system offers a program that times sound and pictures itself, and it holds in a window
//! as it does in full screen.
//!
//! The machine may still go to sleep when it is left alone, as it could before.

/// Holds the system to precise timing until it is dropped.
pub(crate) struct PreciseTiming {
    #[cfg(target_os = "macos")]
    _activity: Box<dyn std::any::Any>,
}

impl PreciseTiming {
    /// Begin the activity. The system ends it when the token it answers with is let go of.
    #[cfg(target_os = "macos")]
    pub(crate) fn begin() -> PreciseTiming {
        use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};

        /// What the activity is called in the system's own tools (`pmset -g assertions`).
        const REASON: &str = "Timing notes and sounds";

        let options = NSActivityOptions::UserInitiatedAllowingIdleSystemSleep | NSActivityOptions::LatencyCritical;
        let activity = NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, &NSString::from_str(REASON));
        PreciseTiming { _activity: Box::new(activity) }
    }

    /// The other systems put no timers off for a window, or offer no such request without unsafe
    /// code; the worker watches the clock for the end of its waits there.
    #[cfg(not(target_os = "macos"))]
    pub(crate) fn begin() -> PreciseTiming {
        PreciseTiming {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The request is accepted by the system the tests run on, and letting it go again is safe.
    #[test]
    fn precise_timing_is_begun_and_let_go() {
        let _held = PreciseTiming::begin();
    }
}
