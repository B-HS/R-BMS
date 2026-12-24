//! The movies a chart puts up as its background.
//!
//! A chart names a movie where it would name a picture, and [`BgaPlayhead`] says when its number is
//! up. Each movie has a player of its own ([`VideoPlayer`]), which opens and decodes it on its own
//! thread, so nothing of a movie waits on the frame that judges keys: a movie that is late is simply
//! not up yet, and the chart goes on.
//!
//! The chart's clock is the only one a movie has. It is told how far into the movie the chart is every
//! frame, so a run at another speed plays its movie at that speed, and a replay that is paused or
//! jumps takes the movie with it. The reference starts a movie from its first frame whenever its
//! number first shows; here a slice of a chart that begins after the movie did shows the frame that
//! belongs there.
//!
//! A movie is played once. When it is over nothing is up in its place, as in the reference.

use std::collections::BTreeMap;
use std::path::PathBuf;

use rbms_render::skin_render::frame::{BgaPicture, BgaPlayhead};
use rbms_video::VideoPlayer;

use crate::assets::{BgaMovieFile, next_image_generation, open_movie};
use crate::notify::{Level, notify_text};
use crate::text::notices::NoticeText;

/// How long before its number is up a movie begins to be decoded, in milliseconds: more than opening
/// a file on a slow disk and starting another program take between them.
const READY_AHEAD_MS: i64 = 3_000;

/// The most movies that are held open at one time. A chart cut from many short ones keeps the last few
/// it used; one it goes back to is opened again.
const OPEN_MOVIES_LIMIT: usize = 6;

const MICROS_PER_MILLI: i64 = 1_000;

/// One of a chart's movies.
struct BgaMovie {
    path: PathBuf,
    player: Option<VideoPlayer>,
    /// The number of the frame that is up, for a draw target to tell it from the last, or `None` when
    /// none is.
    up: Option<u64>,
    /// When it was last wanted, counted in frames drawn.
    wanted_at: u64,
    /// Whether it was given up on: it would not open or decode.
    given_up: bool,
}

/// The movies of the chart being played, by picture number.
#[derive(Default)]
pub(crate) struct BgaMovies {
    movies: BTreeMap<i32, BgaMovie>,
    /// Frames drawn, which is what [`BgaMovie::wanted_at`] counts in.
    frames: u64,
    /// Whether the player has been told of a movie that will not play: once a chart is enough.
    said_unplayed: bool,
    /// How long a frame waits for the frame of a movie that is due, when it waits at all.
    #[cfg(test)]
    patience: Option<std::time::Duration>,
}

impl BgaMovies {
    pub(crate) fn new(files: Vec<BgaMovieFile>) -> BgaMovies {
        let movies = files.into_iter().map(|file| (file.number, BgaMovie { path: file.path, player: None, up: None, wanted_at: 0, given_up: false })).collect();
        BgaMovies { movies, ..BgaMovies::default() }
    }

    /// Makes every frame wait up to `patience` for the frame of a movie that is due, for a test that
    /// draws one frame and has to have the right one.
    #[cfg(test)]
    pub(crate) fn wait_for_frames(&mut self, patience: std::time::Duration) {
        self.patience = Some(patience);
    }

    pub(super) fn is_empty(&self) -> bool {
        self.movies.is_empty()
    }

    /// Stops every movie and closes its file.
    pub(super) fn stop(&mut self) {
        for movie in self.movies.values_mut() {
            (movie.player, movie.up) = (None, None);
        }
    }

    /// Brings the movies up to where `playhead` stands, `chart_us` being the chart's clock in the
    /// finer unit a movie is timed in. A movie that is up or about to be is given a player.
    pub(super) fn follow(&mut self, playhead: &BgaPlayhead, chart_us: i64) {
        self.frames += 1;
        for (number, movie) in &mut self.movies {
            let since_ms = playhead.shown_since_ms(*number);
            if movie.given_up || (since_ms.is_none() && !playhead.shows_soon(*number, READY_AHEAD_MS)) {
                movie.up = None;
                continue;
            }
            movie.wanted_at = self.frames;
            if movie.player.is_none() {
                let path = movie.path.clone();
                movie.player = VideoPlayer::spawn_opening(move || open_movie(&path)).ok();
            }
            let Some(player) = movie.player.as_mut() else {
                movie.given_up = true;
                continue;
            };
            let into_us = since_ms.map_or(0, |since_ms| (chart_us - since_ms * MICROS_PER_MILLI).max(0));
            if since_ms.is_some() && player.info().is_some_and(|info| into_us >= info.duration_us) {
                movie.up = None;
                continue;
            }
            #[cfg(test)]
            let changed = match self.patience {
                Some(patience) => player.advance_blocking(into_us, patience),
                None => player.advance(into_us),
            };
            #[cfg(not(test))]
            let changed = player.advance(into_us);
            if since_ms.is_none() || player.frame().is_none() {
                movie.up = None;
            } else if changed || movie.up.is_none() {
                movie.up = Some(next_image_generation());
            }
            if player.has_ended() {
                let name = movie.path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
                if !std::mem::replace(&mut self.said_unplayed, true) {
                    match player.needs_program() {
                        true => notify_text(Level::Warn, NoticeText::BgaMovieNeedsProgram, &[&name]),
                        false => notify_text(Level::Warn, NoticeText::BgaMovieNotPlayed, &[&name, &player.failure().unwrap_or_default()]),
                    }
                }
                (movie.player, movie.up, movie.given_up) = (None, None, true);
            }
        }
        self.close_the_rest();
    }

    /// Closes the movies wanted longest ago until no more than [`OPEN_MOVIES_LIMIT`] are open. One that
    /// is wanted now is never closed.
    fn close_the_rest(&mut self) {
        while self.movies.values().filter(|movie| movie.player.is_some()).count() > OPEN_MOVIES_LIMIT {
            let idle = self.movies.values_mut().filter(|movie| movie.player.is_some() && movie.wanted_at < self.frames);
            let Some(oldest) = idle.min_by_key(|movie| movie.wanted_at) else {
                return;
            };
            oldest.player = None;
        }
    }

    /// The frame of movie `number` that is up.
    pub(super) fn picture(&self, number: i32) -> Option<BgaPicture<'_>> {
        let movie = self.movies.get(&number)?;
        let (generation, frame) = (movie.up?, movie.player.as_ref()?.frame()?);
        Some(BgaPicture { generation, width: frame.width, height: frame.height, rgba: &frame.rgba, prepared: None, moving: true })
    }

    /// How many movies are open, for a test of the limit.
    #[cfg(test)]
    fn open(&self) -> usize {
        self.movies.values().filter(|movie| movie.player.is_some()).count()
    }
}

#[cfg(test)]
mod tests;
