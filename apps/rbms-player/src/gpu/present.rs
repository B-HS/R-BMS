//! Waiting for the display on a thread of its own, so the thread the window's events reach is never
//! the one the display holds up.
//!
//! A surface hands out the image the next frame is drawn into only once it has one free, and a
//! frame is drawn only when it is due ([`Pace`]). The window's events reach the app on the thread
//! that runs its event loop, and they reach it only between the handlers that thread runs. A frame
//! that waited for its image or its turn there held every key that came in meanwhile, and a key is
//! judged at the instant it reaches the app (test-debt 3.53). Here a worker waits until the frame
//! is due, asks for the image and waits for it; the event loop is woken once it has come
//! ([`Presenter::start`]'s `wake`), draws into it, submits it and gives it back to the worker to
//! present. Between frames the event loop waits on nothing but the window, so a key reaches it as
//! it comes in.
//!
//! Frames are not tied to the display's refresh: the surface is configured without vsync
//! ([`super::Gpu::new`]). Under vsync a surface gives an image back only after the display has
//! shown it, and with the three images a surface has, each held three or four refreshes, a 120 Hz
//! display ran at 120, 90 or 60 frames a second by turns (three images every four refreshes is
//! 90), every drop a frame shown twice (`docs/reference/frame-pacing.md`). Without it an image a
//! later one has replaced comes back without being shown first. The worker spaces frames itself,
//! [`FRAMES_PER_SECOND`] a second, and where the system hands images out more slowly than that the
//! frames come as the images do.
//!
//! This is the arrangement every rhythm game that judges input precisely settles on: input is
//! never read by a thread the display holds up (LR2 polls input while it waits for vblank,
//! beatoraja and Etterna read it on threads of their own, osu!framework draws on another thread).
//! See `docs/acknowledge/2026-10-15-adr-keyboard-input-timing.md`.
//!
//! An image is asked for once at a time and taken by the event loop before the next is asked for,
//! so the worker never holds more than one. The event loop never waits for the worker: a surface
//! that has to be reconfigured while an image is being asked for is reconfigured once that image
//! has come and been let go of ([`Presenter::waiting`]), and the worker is waited for, a bounded
//! while, only when the app is shutting down ([`Presenter::stop`]).
//!
//! While an image is being asked for, the event loop does not submit to the queue, poll the device
//! or reconfigure the surface. wgpu holds the device's fence for reading for as long as it waits
//! for the image (wgpu-core 29.0.4 `present.rs:165-175`), and a submit takes it for writing
//! (`device/queue.rs`), so any of them would wait for the display on the event loop again, which is
//! the wait this thread exists to take off it. The only submit is the frame's own, made after its
//! image has come ([`super::Gpu::render`]).
//!
//! A worker that panics wakes the event loop on its way out, so the failure reaches the event loop
//! at once, as a panic on it ([`Presenter::take`], [`Presenter::request`]), rather than leaving a
//! window that never draws again.
//!
//! A window that cannot be shown -- hidden, minimised, on another space, under another window --
//! has no image to give, and on some backends says so at once (wgpu-hal 29.0.4 Metal
//! `surface.rs:150-152`). Asking again at once would run frames as fast as the processor allows on
//! a window nobody sees. Such an answer holds the next ask back for [`HIDDEN_FRAME_INTERVAL`]
//! ([`Presenter::settle`]), or until the window is shown again ([`Presenter::resume`]), and leaves
//! the surface as it is: it is not out of date, only not shown (wgpu 29.0.4
//! `surface_texture.rs:66-69`). Frames still run while it is held back, one an interval, so a run
//! goes on being judged and ends when its chart does.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use crate::notify::{Level, notify};

/// The name the worker thread shows in a debugger or a crash report.
const PRESENT_THREAD: &str = "rbms-present";

/// The longest wgpu waits for an image before it gives up on one (wgpu-core 29.0.4 `present.rs`,
/// `FRAME_TIMEOUT_MS`): as long as an app shutting down waits for the worker to let go of the
/// surface ([`Presenter::stop`]).
pub(crate) const STOP_PATIENCE: Duration = Duration::from_secs(1);

/// How many frames a second run while the window cannot be shown: a display's usual refresh, so a
/// run that is not seen is still judged and its sounds still booked as often as a seen one at that
/// refresh, at a small part of the processor a frame loop with no wait in it takes.
const HIDDEN_FRAMES_PER_SECOND: u64 = 60;

/// Nanoseconds in a second.
const NANOS_PER_SECOND: u64 = 1_000_000_000;

/// How many frames a second are drawn while the window can be shown, on any display. The player's
/// target is 360 at 3840x2160 (`docs/acknowledge/2026-12-02-adr-no-vsync-frame-pacing.md`); the
/// frames are spaced for more than that, so one that comes late does not take a second under it,
/// and for no more than this so a screen that costs nothing to draw does not run the processor
/// and the graphics adapter flat out.
pub(crate) const FRAMES_PER_SECOND: u64 = 480;

/// How long after one frame the next is due ([`Pace`]).
pub(crate) const FRAME_INTERVAL: Duration = Duration::from_nanos(NANOS_PER_SECOND / FRAMES_PER_SECOND);

/// How much of the time left until a frame is due the worker sleeps at once. A sleep comes back
/// late, on macOS by a quarter of what was asked for (measured, `docs/reference/frame-pacing.md`),
/// so the wait is taken in halves: each sleep may come back as late again as it was long and
/// still be in time.
const SLEEP_SHARE: f64 = 0.5;

/// The time left under which the worker stops sleeping and watches the clock instead: longer than a
/// sleep this short comes back late by, so the frame starts on its instant. Windows wakes a sleeping
/// thread on a coarser clock than the others.
const WATCHED: Duration = Duration::from_micros(if cfg!(target_os = "windows") { 1_000 } else { 250 });

/// How long the next image is not asked for after the window said it cannot be shown
/// ([`Presenter::settle`]).
pub(crate) const HIDDEN_FRAME_INTERVAL: Duration = Duration::from_nanos(NANOS_PER_SECOND / HIDDEN_FRAMES_PER_SECOND);

/// Why asking for an image gave none, as far as what to do next goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoImage {
    /// The window cannot be shown just now, or the display did not answer in time: nothing is
    /// wrong with the surface, and asking again at once would only get the same answer.
    Hidden,
    /// The surface no longer matches the window, was lost, or failed to give an image: it is
    /// reconfigured before the next image is asked for.
    Reconfigure,
}

/// What a frame does with the answer it took ([`Presenter::settle`]).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Settled<F> {
    /// Draw into this image.
    Draw(F),
    /// Reconfigure the surface, then ask for the next image.
    Reconfigure,
    /// Draw nothing and ask for nothing: the next image is asked for once asking is no longer held
    /// back ([`Presenter::held_until`]).
    Held,
}

/// A surface the images of frames come from and go back to.
pub(crate) trait Swapchain: Send + Sync + 'static {
    /// What asking for an image gives: the image, or why there is none.
    type Acquired: Send + 'static;
    /// An image drawn into, ready to be shown.
    type Frame: Send + 'static;

    /// Wait for the next image the display has room for.
    fn acquire(&self) -> Self::Acquired;

    /// Show an image whose drawing has been submitted.
    fn present(&self, frame: Self::Frame);

    /// The image an answer brought, or why it brought none.
    fn image(acquired: Self::Acquired) -> Result<Self::Frame, NoImage>;
}

impl Swapchain for wgpu::Surface<'static> {
    type Acquired = wgpu::CurrentSurfaceTexture;
    type Frame = wgpu::SurfaceTexture;

    fn acquire(&self) -> wgpu::CurrentSurfaceTexture {
        self.get_current_texture()
    }

    fn present(&self, frame: wgpu::SurfaceTexture) {
        frame.present();
    }

    /// wgpu's own advice for each answer (`surface_texture.rs:51-87`): an occluded window and a
    /// display that timed out are skipped and tried again later, and only a surface that is out of
    /// date or lost, or an acquire that failed validation, is configured again.
    fn image(acquired: wgpu::CurrentSurfaceTexture) -> Result<wgpu::SurfaceTexture, NoImage> {
        match acquired {
            wgpu::CurrentSurfaceTexture::Success(frame) | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => Ok(frame),
            wgpu::CurrentSurfaceTexture::Occluded | wgpu::CurrentSurfaceTexture::Timeout => Err(NoImage::Hidden),
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Validation => Err(NoImage::Reconfigure),
        }
    }
}

/// When an image asked for came, and what the worker spent on the way to it: what the frame log
/// reads to tell a frame that waited for the display from one the event loop was late to start
/// ([`crate::frame_log`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Arrival {
    /// The instant the image came.
    pub(crate) at: Instant,
    /// How long the worker waited for it once it had asked.
    pub(crate) waited: Duration,
    /// How long showing the frame drawn before it took.
    pub(crate) showing: Duration,
}

/// When each frame is due: one interval after the one before it, or now when that has already
/// passed. A frame that ran long is not made up for by a burst of short ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pace {
    interval: Duration,
    due: Instant,
}

impl Pace {
    /// Frames `interval` apart, counted from `now`.
    pub(crate) fn every(interval: Duration, now: Instant) -> Pace {
        Pace { interval, due: now }
    }

    /// When the frame asked for at `now` is due.
    fn next(&mut self, now: Instant) -> Instant {
        self.due = (self.due + self.interval).max(now);
        self.due
    }
}

/// Wait on this thread until `due`: sleep through most of what is left, a share at a time, and
/// watch the clock for the last of it ([`SLEEP_SHARE`], [`WATCHED`]).
fn wait_until(due: Instant) {
    while let Some(left) = due.checked_duration_since(Instant::now()) {
        if left > WATCHED {
            thread::sleep(left.mul_f64(SLEEP_SHARE));
        } else {
            std::hint::spin_loop();
        }
    }
}

/// An image that has come, on its way from the worker to the event loop, with the surface it came
/// from held for as long as the image is.
///
/// An image has to be let go of before its surface is: wgpu looks the surface up as it drops a
/// surface texture, and panics when it is gone (wgpu 29.0.4 `SurfaceTexture::drop`). One that came
/// as the app was closing is never taken, and waits here until the presenter is dropped, by when
/// the app has let go of the surface. The fields are dropped in the order they are written in, so
/// the image goes first and the surface it holds after it.
struct Came<S: Swapchain> {
    image: S::Acquired,
    arrival: Arrival,
    _chain: Arc<S>,
}

/// What the event loop asks the worker to do, in order.
enum Job<F> {
    /// Ask for the next image, no sooner than the instant the frame is due.
    Acquire(Option<Instant>),
    Present(F),
    Stop,
}

/// The worker's way out, however it goes: dropped last on it, after everything it held of the
/// surface, it wakes the event loop and tells [`Presenter::stop`] the worker is done.
struct Leaving<W: Fn()> {
    wake: W,
    _done: Sender<()>,
}

impl<W: Fn()> Drop for Leaving<W> {
    fn drop(&mut self) {
        (self.wake)();
    }
}

/// The worker, as the event loop sees it.
///
/// Dropping it ends the worker once it has finished what it is doing, without waiting for that: an
/// image asked for of a window that is going away may never come, and a worker still waiting for one
/// must not hold up the app's exit.
pub(crate) struct Presenter<S: Swapchain> {
    jobs: Sender<Job<S::Frame>>,
    acquired: Receiver<Came<S>>,
    done: Receiver<()>,
    /// Whether an image has been asked for and not yet taken.
    asked: bool,
    /// How the image last taken came ([`Presenter::arrival`]).
    arrival: Option<Arrival>,
    /// When each frame is due; `None` asks for every image at once.
    pace: Option<Pace>,
    /// When the next image is asked for, while a window that cannot be shown holds asking back.
    held_until: Option<Instant>,
}

impl<S: Swapchain> Presenter<S> {
    /// Start the worker on `chain`. `wake` is called on the worker each time an image asked for has
    /// come, to have the event loop take it ([`Presenter::take`]), and once more as the worker ends.
    /// With a `pace`, an image is asked for only once its frame is due.
    pub(crate) fn start(chain: Arc<S>, pace: Option<Pace>, wake: impl Fn() + Send + 'static) -> std::io::Result<Presenter<S>> {
        let (jobs, inbox) = mpsc::channel::<Job<S::Frame>>();
        let (outbox, acquired) = mpsc::channel::<Came<S>>();
        let (done_tx, done) = mpsc::channel();
        thread::Builder::new().name(PRESENT_THREAD.to_string()).spawn(move || {
            let leaving = Leaving { wake, _done: done_tx };
            let outbox = outbox;
            let chain = chain;
            let mut showing = Duration::ZERO;
            for job in inbox {
                match job {
                    Job::Acquire(due) => {
                        if let Some(due) = due {
                            wait_until(due);
                        }
                        let asked = Instant::now();
                        let image = chain.acquire();
                        let at = Instant::now();
                        let arrival = Arrival { at, waited: at.duration_since(asked), showing };
                        if outbox.send(Came { image, arrival, _chain: chain.clone() }).is_err() {
                            return;
                        }
                        showing = Duration::ZERO;
                        (leaving.wake)();
                    }
                    Job::Present(frame) => {
                        let began = Instant::now();
                        chain.present(frame);
                        showing = began.elapsed();
                    }
                    Job::Stop => return,
                }
            }
        })?;
        Ok(Presenter { jobs, acquired, done, asked: false, arrival: None, pace, held_until: None })
    }

    /// Ask for the next image, unless one is already asked for and not taken: the worker asks the
    /// surface once the frame is due. Returns at once.
    ///
    /// # Panics
    ///
    /// As [`Presenter::take`].
    pub(crate) fn request(&mut self) {
        self.held_until = None;
        if self.asked {
            return;
        }
        let due = self.pace.as_mut().map(|pace| pace.next(Instant::now()));
        if self.jobs.send(Job::Acquire(due)).is_err() {
            panic!("the {PRESENT_THREAD} thread stopped");
        }
        self.asked = true;
    }

    /// Whether an image has been asked for and not yet taken: the surface may not be reconfigured
    /// until it has been ([`Presenter::take`]).
    pub(crate) fn waiting(&self) -> bool {
        self.asked
    }

    /// The image asked for, if it has come. Returns at once.
    ///
    /// # Panics
    ///
    /// If the worker stopped without answering, which only a panic on it does: the app cannot draw
    /// another frame, and a panic is what the same failure on the event loop's thread was.
    pub(crate) fn take(&mut self) -> Option<S::Acquired> {
        if !self.asked {
            return None;
        }
        match self.acquired.try_recv() {
            Ok(Came { image, arrival, .. }) => {
                self.asked = false;
                self.arrival = Some(arrival);
                Some(image)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => panic!("the {PRESENT_THREAD} thread stopped"),
        }
    }

    /// How the image last taken came: when, and what the worker spent on the way to it. `None`
    /// until the first image has been taken.
    pub(crate) fn arrival(&self) -> Option<Arrival> {
        self.arrival
    }

    /// What a frame does with `answer`, the one it took: the image to draw into, or a surface to
    /// reconfigure before the next image is asked for. A window that cannot be shown holds the next
    /// ask back until a [`HIDDEN_FRAME_INTERVAL`] past `now`, and the frame draws nothing.
    pub(crate) fn settle(&mut self, answer: S::Acquired, now: Instant) -> Settled<S::Frame> {
        match S::image(answer) {
            Ok(frame) => Settled::Draw(frame),
            Err(NoImage::Reconfigure) => Settled::Reconfigure,
            Err(NoImage::Hidden) => {
                self.held_until = Some(now + HIDDEN_FRAME_INTERVAL);
                Settled::Held
            }
        }
    }

    /// When the next image is to be asked for, while a window that cannot be shown holds asking
    /// back: the event loop wakes then ([`Presenter::resume_if_due`]).
    pub(crate) fn held_until(&self) -> Option<Instant> {
        self.held_until
    }

    /// Ask for the next image if asking was held back until `now` or before.
    pub(crate) fn resume_if_due(&mut self, now: Instant) {
        if self.held_until.is_some_and(|until| until <= now) {
            self.request();
        }
    }

    /// Ask for the next image now if asking is held back: the window can be shown again.
    pub(crate) fn resume(&mut self) {
        if self.held_until.is_some() {
            self.request();
        }
    }

    /// Have the worker show `frame`, whose drawing has been submitted. Returns at once.
    pub(crate) fn present(&self, frame: S::Frame) {
        self.jobs.send(Job::Present(frame)).ok();
    }

    /// End the worker once it has done what it was asked, and wait for it to, for at most
    /// `patience`: what the app does as it shuts down, so the surface and the window it shows on are
    /// let go of last on the event loop's thread, which on macOS is the only one that may. A worker
    /// still waiting for an image past `patience` is left to the process's exit. Asks for nothing
    /// after this.
    pub(crate) fn stop(&mut self, patience: Duration) {
        self.jobs.send(Job::Stop).ok();
        self.asked = false;
        self.held_until = None;
        if let Err(RecvTimeoutError::Timeout) = self.done.recv_timeout(patience) {
            notify(Level::Warn, format!("the {PRESENT_THREAD} thread did not finish within {patience:?} of the app closing"));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::Duration;

    use super::*;

    /// How long a test waits for something the worker does at once before calling it a failure: far
    /// longer than anything here takes, so a slow machine does not fail it, and short enough that a
    /// wait that would never end fails the test rather than hanging it.
    const PATIENCE: Duration = Duration::from_secs(10);

    /// A surface whose every image comes only when the test lets it: the display a test holds up for
    /// as long as it likes. It numbers the images it hands out and notes each one it shows.
    struct HeldDisplay {
        vblanks: Mutex<Receiver<()>>,
        handed: Mutex<u32>,
        shown: Sender<u32>,
    }

    impl Swapchain for HeldDisplay {
        type Acquired = u32;
        type Frame = u32;

        fn acquire(&self) -> u32 {
            self.vblanks.lock().expect("the display's lock").recv().ok();
            let mut handed = self.handed.lock().expect("the display's lock");
            *handed += 1;
            *handed
        }

        fn present(&self, frame: u32) {
            self.shown.send(frame).ok();
        }

        fn image(acquired: u32) -> Result<u32, NoImage> {
            Ok(acquired)
        }
    }

    /// A presenter on a [`HeldDisplay`], with the levers a test pulls: the vblank that lets the
    /// next image come, the wakes the event loop is sent, and the images shown.
    struct Rig {
        presenter: Presenter<HeldDisplay>,
        display: Arc<HeldDisplay>,
        vblank: Sender<()>,
        woken: Receiver<()>,
        shown: Receiver<u32>,
    }

    fn rig() -> Rig {
        let (vblank, vblanks) = mpsc::channel();
        let (shown_tx, shown) = mpsc::channel();
        let (wake, woken) = mpsc::channel();
        let display = Arc::new(HeldDisplay { vblanks: Mutex::new(vblanks), handed: Mutex::new(0), shown: shown_tx });
        let presenter = Presenter::start(display.clone(), None, move || {
            wake.send(()).ok();
        })
        .expect("the worker starts");
        Rig { presenter, display, vblank, woken, shown }
    }

    /// The event loop's side of a frame: wait to be woken, then take the image. A wake that finds
    /// nothing to take sends the loop back to waiting, as the app does.
    fn next_image(rig: &mut Rig) -> u32 {
        loop {
            rig.woken.recv_timeout(PATIENCE).expect("the event loop was woken");
            if let Some(image) = rig.presenter.take() {
                return image;
            }
        }
    }

    /// The point of the worker: asking for the next image returns while the display is still being
    /// waited for, so whatever the event loop is sent meanwhile -- a key -- is handled as it comes and
    /// stamped with the instant it came, not the instant the display let go.
    #[test]
    fn asking_for_an_image_does_not_wait_for_the_display() {
        let mut rig = rig();
        let (asked, returned) = mpsc::channel();
        let mut presenter = rig.presenter;
        let asking = thread::spawn(move || {
            presenter.request();
            asked.send(()).ok();
            presenter
        });
        returned.recv_timeout(PATIENCE).expect("asking for an image returned while the display was held");
        rig.presenter = asking.join().expect("the asking thread");

        assert!(rig.presenter.take().is_none(), "the image came before the display let it");
        rig.vblank.send(()).expect("the display is there");
        assert_eq!(next_image(&mut rig), 1, "the image comes once the display lets it");
    }

    /// A frame's image goes back to the worker to be shown, and the next is asked for after it: one
    /// image out at a time, shown in the order they were drawn.
    #[test]
    fn images_are_handed_out_one_at_a_time_and_shown_in_order() {
        let mut rig = rig();
        for expected in 1..=3 {
            rig.presenter.request();
            rig.presenter.request();
            rig.vblank.send(()).expect("the display is there");
            let image = next_image(&mut rig);
            assert_eq!(image, expected, "a second request while one is out asked for nothing");
            rig.presenter.present(image);
            assert_eq!(rig.shown.recv_timeout(PATIENCE).expect("the image was shown"), expected);
        }
        assert!(rig.presenter.take().is_none(), "nothing is out once every image was taken");
    }

    /// Whether the surface may be reconfigured now: not while an image is being asked for, and again
    /// once it has been taken, so the event loop never has to wait for one to let it go.
    #[test]
    fn an_image_asked_for_is_waited_on_until_it_is_taken() {
        let mut rig = rig();
        assert!(!rig.presenter.waiting(), "nothing is asked for before the first request");
        rig.presenter.request();
        assert!(rig.presenter.waiting(), "an image is out while the display holds it");
        rig.vblank.send(()).expect("the display is there");
        assert_eq!(next_image(&mut rig), 1, "the image the display let go of");
        assert!(!rig.presenter.waiting(), "and no longer once it is taken");
        rig.presenter.request();
        rig.vblank.send(()).expect("the display is there");
        assert_eq!(next_image(&mut rig), 2, "the next request is a fresh image");
    }

    /// An app shutting down has the worker let go of the surface before it does, so the surface is
    /// let go of last on the event loop's thread.
    #[test]
    fn stopping_waits_for_the_worker_to_let_go_of_the_surface() {
        let mut rig = rig();
        rig.presenter.request();
        rig.vblank.send(()).expect("the display is there");
        let image = next_image(&mut rig);
        rig.presenter.present(image);
        rig.presenter.stop(PATIENCE);
        assert_eq!(Arc::strong_count(&rig.display), 1, "the worker let go of the surface before stop returned");
    }

    /// A display that never answers holds up an app shutting down for no longer than the patience
    /// it is given.
    #[test]
    fn stopping_gives_up_on_a_display_that_never_answers() {
        let mut rig = rig();
        rig.presenter.request();
        let (stopped, done) = mpsc::channel();
        let mut presenter = rig.presenter;
        thread::spawn(move || {
            presenter.stop(Duration::ZERO);
            stopped.send(()).ok();
        });
        done.recv_timeout(PATIENCE).expect("stop returned with the display still holding the image");
        drop(rig.vblank);
    }

    /// A surface whose every image is shown by panicking: a worker that dies.
    struct BrokenDisplay;

    impl Swapchain for BrokenDisplay {
        type Acquired = u32;
        type Frame = u32;

        fn acquire(&self) -> u32 {
            0
        }

        fn present(&self, _: u32) {
            panic!("the display broke");
        }

        fn image(acquired: u32) -> Result<u32, NoImage> {
            Ok(acquired)
        }
    }

    /// A worker that panics wakes the event loop on its way out, and the next thing the event loop
    /// asks of it panics there, rather than the window silently never drawing again.
    #[test]
    fn a_worker_that_panics_wakes_the_event_loop_and_fails_it() {
        let (wake, woken) = mpsc::channel();
        let mut presenter = Presenter::start(Arc::new(BrokenDisplay), None, move || {
            wake.send(()).ok();
        })
        .expect("the worker starts");
        presenter.request();
        woken.recv_timeout(PATIENCE).expect("the event loop was woken for the image");
        let image = presenter.take().expect("the image came");
        presenter.present(image);
        woken.recv_timeout(PATIENCE).expect("the event loop was woken by the worker dying");
        let asked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| presenter.request()));
        assert!(asked.is_err(), "asking a dead worker for an image fails the event loop");
    }

    /// An app closing while the display has not answered does not wait for it.
    #[test]
    fn dropping_the_presenter_does_not_wait_for_a_display_that_never_answers() {
        let mut rig = rig();
        rig.presenter.request();
        let (dropped, done) = mpsc::channel();
        let presenter = rig.presenter;
        thread::spawn(move || {
            drop(presenter);
            dropped.send(()).ok();
        });
        done.recv_timeout(PATIENCE).expect("the presenter was dropped with an image still asked for");
        drop(rig.vblank);
    }

    /// A window that cannot be shown: every image asked for is refused at once, as Metal refuses
    /// one for a hidden window, and each ask is noted with the instant it came.
    #[derive(Default)]
    struct HiddenDisplay {
        asked_at: Mutex<Vec<Instant>>,
    }

    impl Swapchain for HiddenDisplay {
        type Acquired = Result<u32, NoImage>;
        type Frame = u32;

        fn acquire(&self) -> Result<u32, NoImage> {
            self.asked_at.lock().expect("the display's lock").push(Instant::now());
            Err(NoImage::Hidden)
        }

        fn present(&self, _: u32) {}

        fn image(acquired: Result<u32, NoImage>) -> Result<u32, NoImage> {
            acquired
        }
    }

    /// How many asks the hidden-window test watches.
    const HIDDEN_ASKS: usize = 4;

    /// A hidden window that refuses every image at once is asked once a hidden frame interval, and
    /// its surface is never reconfigured for it: the event loop's side of each frame, as the app
    /// runs it, is to wait until it is woken or asking is due again, settle what it took, and
    /// reconfigure only when told to. Asking again the moment a refusal came, which is what a
    /// refusal once did, asks thousands of times in the time this one asks a few.
    #[test]
    fn a_window_that_cannot_be_shown_is_asked_once_a_hidden_frame_and_never_reconfigured() {
        let display = Arc::new(HiddenDisplay::default());
        let (wake, woken) = mpsc::channel();
        let mut presenter = Presenter::start(display.clone(), None, move || {
            wake.send(()).ok();
        })
        .expect("the worker starts");
        presenter.request();
        let mut reconfigured = 0;
        let mut held = 0;
        let started = Instant::now();
        while display.asked_at.lock().expect("the display's lock").len() < HIDDEN_ASKS {
            assert!(started.elapsed() < PATIENCE, "the hidden window stopped being asked");
            let wait = presenter.held_until().map_or(PATIENCE, |until| until.saturating_duration_since(Instant::now()));
            woken.recv_timeout(wait).ok();
            presenter.resume_if_due(Instant::now());
            if let Some(answer) = presenter.take() {
                match presenter.settle(answer, Instant::now()) {
                    Settled::Draw(_) => panic!("a hidden window gave an image"),
                    Settled::Reconfigure => {
                        reconfigured += 1;
                        presenter.request();
                    }
                    Settled::Held => held += 1,
                }
            }
        }
        let asked_at = display.asked_at.lock().expect("the display's lock").clone();
        assert_eq!(reconfigured, 0, "a surface that was only hidden was reconfigured");
        assert!(held >= HIDDEN_ASKS - 1, "the refusals did not hold asking back");
        for pair in asked_at.windows(2) {
            assert!(pair[1] - pair[0] >= HIDDEN_FRAME_INTERVAL, "the hidden window was asked again {:?} after it refused", pair[1] - pair[0]);
        }
    }

    /// A window shown again is asked for an image at once, without waiting out the interval, and a
    /// request made for any other reason -- a resize -- ends the hold as well.
    #[test]
    fn a_window_shown_again_is_asked_at_once() {
        let display = Arc::new(HiddenDisplay::default());
        let (wake, woken) = mpsc::channel();
        let mut presenter = Presenter::start(display.clone(), None, move || {
            wake.send(()).ok();
        })
        .expect("the worker starts");
        presenter.request();
        woken.recv_timeout(PATIENCE).expect("the refusal woke the event loop");
        let answer = presenter.take().expect("the refusal came");
        let refused_at = Instant::now();
        assert_eq!(presenter.settle(answer, refused_at), Settled::Held);
        assert_eq!(presenter.held_until(), Some(refused_at + HIDDEN_FRAME_INTERVAL));
        presenter.resume_if_due(refused_at);
        assert!(!presenter.waiting(), "asking was not held back");

        presenter.resume();
        assert!(presenter.waiting() && presenter.held_until().is_none(), "a window shown again was not asked at once");
        woken.recv_timeout(PATIENCE).expect("the second refusal woke the event loop");
        let answer = presenter.take().expect("the second refusal came");
        assert_eq!(presenter.settle(answer, Instant::now()), Settled::Held);
        presenter.request();
        assert!(presenter.held_until().is_none(), "a request left asking held back");
    }

    /// A surface whose images say, as each is let go of, whether the surface was still there.
    struct WatchedDisplay {
        open: Arc<std::sync::atomic::AtomicBool>,
        let_go: Sender<bool>,
    }

    impl Drop for WatchedDisplay {
        fn drop(&mut self) {
            self.open.store(false, std::sync::atomic::Ordering::SeqCst);
        }
    }

    /// An image of a [`WatchedDisplay`].
    struct WatchedImage {
        open: Arc<std::sync::atomic::AtomicBool>,
        let_go: Sender<bool>,
    }

    impl Drop for WatchedImage {
        fn drop(&mut self) {
            self.let_go.send(self.open.load(std::sync::atomic::Ordering::SeqCst)).ok();
        }
    }

    impl Swapchain for WatchedDisplay {
        type Acquired = WatchedImage;
        type Frame = WatchedImage;

        fn acquire(&self) -> WatchedImage {
            WatchedImage { open: self.open.clone(), let_go: self.let_go.clone() }
        }

        fn present(&self, _: WatchedImage) {}

        fn image(acquired: WatchedImage) -> Result<WatchedImage, NoImage> {
            Ok(acquired)
        }
    }

    /// An image that came as the app was closing is never taken. It is still let go of before its
    /// surface is, whatever order the app lets go of the surface and the presenter in: wgpu panics
    /// on a surface texture dropped after its surface, which is what closing the app did.
    #[test]
    fn an_image_never_taken_is_let_go_of_before_its_surface() {
        let (let_go, was_open) = mpsc::channel();
        let (wake, woken) = mpsc::channel();
        let display = Arc::new(WatchedDisplay { open: Arc::new(std::sync::atomic::AtomicBool::new(true)), let_go });
        let mut presenter = Presenter::start(display.clone(), None, move || {
            wake.send(()).ok();
        })
        .expect("the worker starts");
        presenter.request();
        woken.recv_timeout(PATIENCE).expect("the event loop was woken for the image");
        presenter.stop(PATIENCE);
        drop(display);
        drop(presenter);
        assert!(was_open.recv_timeout(PATIENCE).expect("the image was let go of"), "the surface was gone before the image it handed out");
    }

    /// Frames are due an interval apart, and one asked for late is due at once, with the one after
    /// it an interval on from then: a frame that ran long is not made up for by a burst.
    #[test]
    fn a_frame_is_due_an_interval_after_the_one_before_or_at_once_when_that_has_passed() {
        let began = Instant::now();
        let mut pace = Pace::every(PACED_INTERVAL, began);
        assert_eq!(pace.next(began), began + PACED_INTERVAL);
        assert_eq!(pace.next(began + PACED_INTERVAL / 2), began + PACED_INTERVAL * 2, "a frame asked for early was not held to its turn");
        let late = began + PACED_INTERVAL * 10;
        assert_eq!(pace.next(late), late, "a frame asked for late was held back");
        assert_eq!(pace.next(late), late + PACED_INTERVAL, "the frame after a late one came in a burst");
    }

    /// A surface with an image always free: every ask is answered at once, and noted with the
    /// instant it came.
    #[derive(Default)]
    struct ReadyDisplay {
        asked_at: Mutex<Vec<Instant>>,
    }

    impl Swapchain for ReadyDisplay {
        type Acquired = u32;
        type Frame = u32;

        fn acquire(&self) -> u32 {
            let mut asked_at = self.asked_at.lock().expect("the display's lock");
            asked_at.push(Instant::now());
            asked_at.len() as u32
        }

        fn present(&self, _: u32) {}

        fn image(acquired: u32) -> Result<u32, NoImage> {
            Ok(acquired)
        }
    }

    /// How far apart the frames of the paced tests are due, and how many the worker test draws.
    const PACED_INTERVAL: Duration = Duration::from_millis(4);
    const PACED_FRAMES: u32 = 5;

    /// A surface that could hand out an image at once is still asked for one only when its frame is
    /// due: the worker, not the display, spaces the frames. The event loop's side is to take each
    /// image, give it back and ask for the next, as fast as it is woken.
    #[test]
    fn a_paced_presenter_asks_for_an_image_no_sooner_than_its_frame_is_due() {
        let display = Arc::new(ReadyDisplay::default());
        let (wake, woken) = mpsc::channel();
        let began = Instant::now();
        let mut presenter = Presenter::start(display.clone(), Some(Pace::every(PACED_INTERVAL, began)), move || {
            wake.send(()).ok();
        })
        .expect("the worker starts");
        assert!(presenter.arrival().is_none(), "an image had come before any was asked for");
        for _ in 0..PACED_FRAMES {
            presenter.request();
            let image = loop {
                woken.recv_timeout(PATIENCE).expect("the event loop was woken");
                if let Some(image) = presenter.take() {
                    break image;
                }
            };
            let arrival = presenter.arrival().expect("the image taken says how it came");
            assert!(arrival.at >= began && arrival.at <= Instant::now(), "the image came at an instant outside the test");
            presenter.present(image);
        }
        let asked_at = display.asked_at.lock().expect("the display's lock").clone();
        assert_eq!(asked_at.len(), PACED_FRAMES as usize);
        for (frame, asked) in (1..).zip(&asked_at) {
            assert!(*asked >= began + PACED_INTERVAL * frame, "frame {frame} was asked for {:?} in, before it was due", *asked - began);
        }
    }

    /// wgpu's answers sorted the way wgpu says to handle them: a hidden window and a display that
    /// timed out are skipped, never reconfigured, and only a surface that no longer fits is.
    #[test]
    fn only_a_surface_that_no_longer_fits_is_reconfigured() {
        use wgpu::CurrentSurfaceTexture::{Lost, Occluded, Outdated, Timeout, Validation};
        for (answer, expected) in [
            (Occluded, NoImage::Hidden),
            (Timeout, NoImage::Hidden),
            (Outdated, NoImage::Reconfigure),
            (Lost, NoImage::Reconfigure),
            (Validation, NoImage::Reconfigure),
        ] {
            let label = format!("{answer:?}");
            assert_eq!(<wgpu::Surface<'static> as Swapchain>::image(answer).err(), Some(expected), "{label}");
        }
    }
}
