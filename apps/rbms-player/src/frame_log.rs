//! Where each frame's time went, kept for every frame and written out as the app closes.
//!
//! The debug overlay shows the last second as two numbers and the soak log writes one row a
//! minute. Neither says which frames were late or what they were waiting for. With
//! [`FRAME_LOG_ENV`] naming a path, every frame leaves one row: when it began, how long after the
//! one before, how long the presenter's thread waited for its image and how long showing the frame
//! before it took, how long the event loop took to start the frame once the image had come, and
//! how long the update, the draw and the render took.
//!
//! Rows are held in memory, in a ring sized once, so logging adds no file write and no allocation
//! to a frame. The file is written when the app closes ([`FrameLog::write`]).

use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::timing::env_path;

/// Environment variable holding the frame-log path. Unset means the frame log is off.
pub(crate) const FRAME_LOG_ENV: &str = "RBMS_FRAME_LOG";

/// How many of the latest frames the log keeps: about three quarters of an hour at 360 frames a
/// second.
const FRAME_LOG_ROWS: usize = 1 << 20;

/// Column header of the frame log.
pub(crate) const FRAME_LOG_HEADER: &str = "at_us,stage,interval_us,image_wait_us,show_us,wake_us,update_us,draw_us,render_us,quads";

/// What one frame spent, in microseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FrameRow {
    /// When the frame began, since the log was opened.
    pub at_us: u64,
    /// The screen the frame drew ([`crate::stage::StageId::label`]).
    pub stage: &'static str,
    /// How long after the frame before this one began.
    pub interval_us: u32,
    /// How long the presenter's thread waited for the image this frame was drawn into.
    pub image_wait_us: u32,
    /// How long showing the frame before this one took on the presenter's thread.
    pub show_us: u32,
    /// How long after its image had come this frame began.
    pub wake_us: u32,
    /// From the frame's beginning to the end of the screen's update.
    pub update_us: u32,
    /// Queueing the screen's draws and the overlays.
    pub draw_us: u32,
    /// Encoding the queued frame, submitting it and handing it to the presenter.
    pub render_us: u32,
    /// Quads the frame queued.
    pub quads: u32,
}

/// A duration as whole microseconds, held at the largest a row can carry.
pub(crate) fn micros(duration: Duration) -> u32 {
    u32::try_from(duration.as_micros()).unwrap_or(u32::MAX)
}

/// How long the frame rate the debug overlay and a skin show is counted over: short enough to
/// follow a drop as it happens, long enough that the number can be read.
const METER_WINDOW: Duration = Duration::from_millis(500);

/// The frame rate over the last [`METER_WINDOW`], and the longest wait between two frames in it.
///
/// The rate is frames counted over time passed, not an average of each frame's own rate: an
/// average of rates reads a second of evenly spaced frames and a second of the same number of
/// frames in bursts as different numbers, and neither as what was shown. The longest wait is what
/// a hitch looks like, which a rate over half a second hides.
pub(crate) struct FrameMeter {
    window_began: Instant,
    frames: u32,
    longest: Duration,
    rate: f32,
    slowest: Duration,
}

impl FrameMeter {
    pub(crate) fn begun(now: Instant) -> Self {
        FrameMeter { window_began: now, frames: 0, longest: Duration::ZERO, rate: 0.0, slowest: Duration::ZERO }
    }

    /// Count the frame that began at `now`, `interval` after the one before it.
    pub(crate) fn count(&mut self, now: Instant, interval: Duration) {
        self.frames += 1;
        self.longest = self.longest.max(interval);
        let passed = now.duration_since(self.window_began);
        if passed < METER_WINDOW {
            return;
        }
        self.rate = self.frames as f32 / passed.as_secs_f32();
        self.slowest = self.longest;
        self.window_began = now;
        self.frames = 0;
        self.longest = Duration::ZERO;
    }

    /// Frames a second over the last window counted; zero until one has been.
    pub(crate) fn rate(&self) -> f32 {
        self.rate
    }

    /// The longest wait between two frames of the last window counted.
    pub(crate) fn slowest(&self) -> Duration {
        self.slowest
    }
}

/// The latest [`FRAME_LOG_ROWS`] frames while [`FRAME_LOG_ENV`] names a path.
pub(crate) struct FrameLog {
    path: Option<PathBuf>,
    opened: Instant,
    rows: Vec<FrameRow>,
    next: usize,
}

impl FrameLog {
    /// Reads [`FRAME_LOG_ENV`]; a missing or blank value leaves the log inert.
    pub(crate) fn from_env() -> Self {
        Self::at(env_path(std::env::var(FRAME_LOG_ENV).ok()), FRAME_LOG_ROWS)
    }

    fn at(path: Option<PathBuf>, rows: usize) -> Self {
        let rows = if path.is_some() { Vec::with_capacity(rows) } else { Vec::new() };
        FrameLog { path, opened: Instant::now(), rows, next: 0 }
    }

    pub(crate) fn enabled(&self) -> bool {
        self.path.is_some()
    }

    /// Microseconds from the log's opening to `now`.
    pub(crate) fn since_opened(&self, now: Instant) -> u64 {
        u64::try_from(now.duration_since(self.opened).as_micros()).unwrap_or(u64::MAX)
    }

    /// Keep `row`, over the oldest one once the ring is full.
    pub(crate) fn record(&mut self, row: FrameRow) {
        if self.path.is_none() || self.rows.capacity() == 0 {
            return;
        }
        if self.rows.len() < self.rows.capacity() {
            self.rows.push(row);
            return;
        }
        self.rows[self.next] = row;
        self.next = (self.next + 1) % self.rows.len();
    }

    /// The rows kept, oldest first, under the header.
    fn csv(&self) -> String {
        let (latest, oldest) = self.rows.split_at(self.next.min(self.rows.len()));
        let mut out = String::from(FRAME_LOG_HEADER);
        out.push('\n');
        for row in oldest.iter().chain(latest) {
            writeln!(
                out,
                "{},{},{},{},{},{},{},{},{},{}",
                row.at_us, row.stage, row.interval_us, row.image_wait_us, row.show_us, row.wake_us, row.update_us, row.draw_us, row.render_us, row.quads
            )
            .ok();
        }
        out
    }

    /// Write the rows kept to the path the log was opened with. Does nothing while the log is off.
    pub(crate) fn write(&self) -> std::io::Result<()> {
        let Some(path) = self.path.as_ref() else {
            return Ok(());
        };
        if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, self.csv())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(at_us: u64) -> FrameRow {
        FrameRow { at_us, stage: "play", interval_us: 2_777, image_wait_us: 40, show_us: 12, wake_us: 55, update_us: 9, draw_us: 61, render_us: 48, quads: 412 }
    }

    #[test]
    fn a_log_with_no_path_keeps_nothing_and_writes_nothing() {
        let mut log = FrameLog::at(None, 4);
        log.record(row(1));
        assert!(!log.enabled());
        assert_eq!(log.csv(), format!("{FRAME_LOG_HEADER}\n"));
        log.write().expect("a log that is off has nothing to fail at");
    }

    #[test]
    fn a_row_has_the_header_columns_in_order() {
        let mut log = FrameLog::at(Some(PathBuf::from("frames.csv")), 4);
        log.record(row(7));
        let csv = log.csv();
        let mut lines = csv.lines();
        assert_eq!(lines.next(), Some(FRAME_LOG_HEADER));
        assert_eq!(lines.next(), Some("7,play,2777,40,12,55,9,61,48,412"));
        assert_eq!(FRAME_LOG_HEADER.split(',').count(), "7,play,2777,40,12,55,9,61,48,412".split(',').count());
    }

    #[test]
    fn a_full_ring_keeps_the_latest_rows_oldest_first() {
        let mut log = FrameLog::at(Some(PathBuf::from("frames.csv")), 3);
        for at_us in 1..=5 {
            log.record(row(at_us));
        }
        let kept: Vec<String> = log.csv().lines().skip(1).map(|line| line.split(',').next().unwrap_or_default().to_string()).collect();
        assert_eq!(kept, ["3", "4", "5"]);
    }

    #[test]
    fn the_rate_is_frames_over_time_passed_however_unevenly_they_came() {
        let began = Instant::now();
        let mut meter = FrameMeter::begun(began);
        assert_eq!(meter.rate(), 0.0, "nothing is shown before a window has been counted");
        let mut now = began;
        for frame in 0..60 {
            let interval = if frame % 2 == 0 { Duration::from_micros(8_333) } else { Duration::from_micros(16_667) };
            now += interval;
            meter.count(now, interval);
        }
        assert!((meter.rate() - 80.0).abs() < 2.0, "frames alternating between one and two refreshes of 120 are 80 a second, not {}", meter.rate());
        assert_eq!(meter.slowest(), Duration::from_micros(16_667));
    }

    #[test]
    fn a_duration_past_what_a_row_carries_is_held_at_the_largest() {
        assert_eq!(micros(Duration::from_micros(2_777)), 2_777);
        assert_eq!(micros(Duration::from_secs(u64::from(u32::MAX))), u32::MAX);
    }
}
