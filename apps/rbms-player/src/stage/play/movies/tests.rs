use std::path::Path;
use std::time::Duration;

use rbms_render::skin_render::frame::{BgaEvent, BgaPlayhead};

use super::{BgaMovies, OPEN_MOVIES_LIMIT};
use crate::assets::BgaMovieFile;
use crate::assets::scripted_movie::{ScriptedMovie, open_on};
use crate::stage::play::PlayState;

/// How long a test waits for a frame that a worker has to decode: far past what one takes.
const PATIENCE: Duration = Duration::from_secs(30);

const FRAME_US: i64 = 100_000;
const FRAMES: u32 = 5;
const SIDE: u32 = 4;

/// A folder of the test's own.
fn folder(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("rbms-bga-movies-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("the folder is writable");
    dir
}

/// Movies numbered from 1, each a script written into `dir`.
fn movies(dir: &Path, scripts: &[ScriptedMovie]) -> (BgaMovies, Vec<BgaMovieFile>) {
    let named = scripts.iter().zip(1..);
    let files: Vec<BgaMovieFile> = named
        .map(|(script, number)| {
            let path = dir.join(format!("{number}.mpg"));
            script.write(&path);
            BgaMovieFile { number, path }
        })
        .collect();
    let mut movies = BgaMovies::new(files.clone());
    movies.wait_for_frames(PATIENCE);
    (movies, files)
}

fn plain() -> ScriptedMovie {
    ScriptedMovie::new(SIDE, SIDE, FRAMES, FRAME_US)
}

fn puts_up(time_ms: i64, base: i32) -> BgaEvent {
    BgaEvent { time_ms, base, layer: -1, miss: None }
}

/// A chart's events with play yet to start.
fn playhead(events: Vec<BgaEvent>) -> BgaPlayhead {
    let mut playhead = BgaPlayhead::new(events);
    playhead.prepare(-1);
    playhead
}

/// The frame of movie `number` that is up with the chart at `chart_ms`, by its place in the movie.
fn frame_at(movies: &mut BgaMovies, playhead: &mut BgaPlayhead, number: i32, chart_ms: i64) -> Option<u32> {
    playhead.prepare(chart_ms);
    movies.follow(playhead, chart_ms * 1_000);
    let picture = movies.picture(number)?;
    assert!(picture.moving);
    (0..FRAMES).find(|index| picture.rgba.starts_with(&ScriptedMovie::pixel_of(*index)))
}

#[test]
fn a_movie_runs_on_the_charts_clock_from_when_it_is_put_up() {
    let dir = folder("clock");
    let (mut movies, files) = movies(&dir, &[plain()]);
    let mut playhead = BgaPlayhead::new(vec![puts_up(1_000, 1), puts_up(9_000, 1)]);
    let mut at = |chart_ms| frame_at(&mut movies, &mut playhead, 1, chart_ms);
    assert_eq!(at(500), None, "it is not up yet");
    assert_eq!((at(1_000), at(1_099), at(1_100), at(1_450)), (Some(0), Some(0), Some(1), Some(4)));
    assert_eq!(at(1_200), Some(2), "a replay that goes back takes it back");
    assert_eq!(at(1_500), None, "nothing is up once it is over");
    assert_eq!(at(9_250), Some(2), "it starts over when it is put up again");
    movies.stop();
    assert_eq!(open_on(&files[0].path), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_frame_that_stays_up_keeps_its_number() {
    let dir = folder("number");
    let (mut movies, _) = movies(&dir, &[plain()]);
    let mut playhead = playhead(vec![puts_up(0, 1)]);
    let mut number_at = |chart_ms| {
        frame_at(&mut movies, &mut playhead, 1, chart_ms);
        movies.picture(1).map(|picture| picture.generation)
    };
    let (first, same, next) = (number_at(0), number_at(50), number_at(100));
    assert!(first.is_some() && first == same && next > same);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_so_many_movies_are_open_and_one_is_opened_ahead_of_its_time() {
    let dir = folder("limit");
    let count = OPEN_MOVIES_LIMIT + 3;
    let (mut movies, files) = movies(&dir, &vec![plain(); count]);
    let mut playhead = BgaPlayhead::new((1..).take(count).map(|number| puts_up(i64::from(number) * 4_000, number)).collect());
    for number in (1..).take(count) {
        let up_ms = i64::from(number) * 4_000;
        assert_eq!(frame_at(&mut movies, &mut playhead, number, up_ms - 3_100), None);
        assert_eq!(open_on(&files[number as usize - 1].path), 0, "movie {number} was opened too early");
        frame_at(&mut movies, &mut playhead, number, up_ms - 2_900);
        assert_eq!(open_on(&files[number as usize - 1].path), 1, "movie {number} was not opened ahead");
        assert_eq!(frame_at(&mut movies, &mut playhead, number, up_ms), Some(0));
        assert!(movies.open() <= OPEN_MOVIES_LIMIT);
    }
    assert_eq!(movies.open(), OPEN_MOVIES_LIMIT);
    playhead.reset();
    assert_eq!(frame_at(&mut movies, &mut playhead, 1, 4_100), Some(1), "one that was closed is opened again");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_movie_that_will_not_play_is_given_up_on_and_the_others_go_on() {
    let dir = folder("broken");
    let unplayable = ScriptedMovie { unplayable: true, ..plain() };
    let (mut movies, files) = movies(&dir, &[unplayable, plain()]);
    let mut playhead = playhead(vec![BgaEvent { time_ms: 0, base: 1, layer: 2, miss: None }]);
    assert_eq!(frame_at(&mut movies, &mut playhead, 1, 100), None);
    assert_eq!(frame_at(&mut movies, &mut playhead, 2, 100), Some(1));
    assert_eq!((movies.open(), open_on(&files[0].path)), (1, 0));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The whole of it, from a chart that names a movie to the screen it is played behind.
#[test]
fn a_chart_that_names_a_movie_is_played_with_it_behind() {
    let dir = folder("screen");
    std::fs::write(dir.join("back.png"), b"not a picture that is read").expect("writable");
    plain().write(&dir.join("back.mpg"));
    let src = rbms_parser::parse_with(b"#PLAYER 1\n#TITLE t\n#BPM 120\n#BMP01 back.mpg\n#00104:01\n#00111:0100\n", Default::default());
    let model = rbms_chart::to_model(&src, rbms_chart::detect_mode(&src, "t.bms"));
    let files = crate::assets::bga_movies(&model.bgamap, &dir);
    assert_eq!(files, [BgaMovieFile { number: 1, path: dir.join("back.mpg") }]);
    let up_us = model.timelines.iter().find(|line| line.bga >= 0).expect("the chart puts it up").time_us;
    let session = rbms_play::PlaySession::new(model, rbms_play::SessionOptions::default());
    let mut state = PlayState::new(session, std::collections::HashMap::new(), 0, rbms_store::SCORE_LN_MODE_FROM_CHART.to_string());
    state.set_movies(files);
    state.movies.wait_for_frames(PATIENCE);
    state.song_us = up_us + 2 * FRAME_US;
    state.session.tick(rbms_play::SessionClock::at(state.song_us), &mut rbms_play::NullSink);
    let mut app = crate::stage::render_tests::app();
    let pixels = crate::stage::render_tests::render(&mut app, crate::stage::Stage::Play(Box::new(state)));
    assert_eq!(pixels.background(), app.shared.skin.bga, "the movie is not behind the field");
    assert!(pixels.background().is_some());
    let _ = std::fs::remove_dir_all(&dir);
}
