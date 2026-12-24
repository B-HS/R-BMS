//! Every other format, through the `ffmpeg` program when the player has one installed.
//!
//! The program is not part of this application and nothing here fetches it. It is looked for where a
//! shell would find it and in the folders package managers put it in, asked once what a file holds,
//! and from then on run once for every place the movie is played from, writing its frames down a pipe
//! at a fixed rate. A frame's time is its place in that count.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};

use crate::color::RGBA_BYTES;
use crate::{MICROS_PER_SECOND, VideoDecoder, VideoError, VideoInfo};

/// What the program is called.
const PROGRAM: &str = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };

/// The folders package managers put programs in that an application started from the desktop is not
/// told of.
const USUAL_FOLDERS: [&str; 4] = ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin", "/usr/bin"];

/// The most frames a second a movie is played at. A file that says it has more, as some that keep no
/// rate do, is played at this many.
const MOST_FRAMES_A_SECOND: f64 = 60.0;

/// The rate of a file that says none.
const USUAL_FRAMES_A_SECOND: f64 = 30.0;

/// The largest edge of a movie that is played at its own size. A larger one is halved until it fits.
const LARGEST_EDGE: u32 = 1920;

/// How far back a movie is played from the start of again rather than by reading on, in microseconds:
/// about what starting the program costs.
const READ_ON_US: i64 = 2 * MICROS_PER_SECOND;

/// The marks of what the program says of a file.
const DURATION_MARK: &str = "Duration: ";
const VIDEO_MARK: &str = "Video: ";
const RATE_MARK: &str = " fps";

/// On Windows, run the program without the console window it would open.
#[cfg(windows)]
fn quietly(command: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW)
}

#[cfg(not(windows))]
fn quietly(command: &mut Command) -> &mut Command {
    command
}

/// The program, where it is installed.
fn program() -> Option<PathBuf> {
    let told = std::env::var_os("PATH").map(|path| std::env::split_paths(&path).collect::<Vec<_>>()).unwrap_or_default();
    told.into_iter().chain(USUAL_FOLDERS.map(PathBuf::from)).map(|folder| folder.join(PROGRAM)).find(|program| program.is_file())
}

/// How `path` is named to the program: as a file, so that a name with a colon in it is no address.
fn input(path: &Path) -> std::ffi::OsString {
    let mut input = std::ffi::OsString::from("file:");
    input.push(path);
    input
}

/// What a file holds, as the program says it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Holds {
    width: u32,
    height: u32,
    frames_a_second: f64,
    duration_us: i64,
}

impl Holds {
    /// Reads what the program printed of a file: the line with its length, and the line of its first
    /// picture stream.
    fn read(printed: &str) -> Option<Holds> {
        let length = printed.split(DURATION_MARK).nth(1)?.split([',', '\n']).next()?;
        let stream = printed.lines().find(|line| line.contains("Stream #") && line.contains(VIDEO_MARK))?;
        let said = stream.split(VIDEO_MARK).nth(1)?;
        let (width, height) = said.split([' ', ',']).find_map(|word| {
            let (width, height) = word.split_once('x')?;
            Some((width.parse().ok()?, height.parse().ok()?))
        })?;
        let rate = said.split(',').find_map(|part| part.strip_suffix(RATE_MARK)?.trim().parse::<f64>().ok());
        let frames_a_second = rate.filter(|rate| *rate > 0.0).unwrap_or(USUAL_FRAMES_A_SECOND).min(MOST_FRAMES_A_SECOND);
        let holds = Holds { width, height, frames_a_second, duration_us: microseconds(length)? };
        (holds.width > 0 && holds.height > 0 && holds.duration_us > 0).then_some(holds)
    }

    /// The size its frames are asked for in.
    fn fitted(&self) -> (u32, u32) {
        let mut size = (self.width, self.height);
        while size.0.max(size.1) > LARGEST_EDGE {
            size = (size.0 / 2, size.1 / 2);
        }
        (size.0.max(1), size.1.max(1))
    }
}

/// A length written `hours:minutes:seconds`.
fn microseconds(written: &str) -> Option<i64> {
    let seconds = written.trim().split(':').try_fold(0.0, |total, part| Some(total * 60.0 + part.parse::<f64>().ok()?))?;
    Some((seconds * MICROS_PER_SECOND as f64) as i64)
}

/// The program while it is writing frames. It is stopped when this is let go of.
#[derive(Debug)]
struct Running {
    child: Child,
    frames: ChildStdout,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.child.kill().ok();
        self.child.wait().ok();
    }
}

/// One movie being decoded by the program.
#[derive(Debug)]
pub(crate) struct ExternalDecoder {
    program: PathBuf,
    path: PathBuf,
    info: VideoInfo,
    frames_a_second: f64,
    running: Option<Running>,
    /// The next frame to come out.
    next: u32,
    /// The bytes of a frame nobody asked for.
    unseen: Vec<u8>,
}

impl ExternalDecoder {
    /// Asks the program what is in the file at `path`. `why` is what this application's own decoders
    /// said of it, which is what is said when there is no program to ask.
    pub(crate) fn open(path: &Path, why: VideoError) -> Result<ExternalDecoder, VideoError> {
        let program = program().ok_or(VideoError::NeedsProgram)?;
        let asked =
            quietly(Command::new(&program).args(["-hide_banner", "-nostdin", "-i"]).arg(input(path)).stdin(Stdio::null())).output().map_err(VideoError::io)?;
        let holds = Holds::read(&String::from_utf8_lossy(&asked.stderr)).ok_or(why)?;
        let (width, height) = holds.fitted();
        let frame_count = (holds.duration_us as f64 / MICROS_PER_SECOND as f64 * holds.frames_a_second).round().clamp(1.0, f64::from(u32::MAX)) as u32;
        let info = VideoInfo { width, height, frame_count, duration_us: holds.duration_us };
        Ok(ExternalDecoder { program, path: path.to_path_buf(), info, frames_a_second: holds.frames_a_second, running: None, next: 0, unseen: Vec::new() })
    }

    fn time_of(&self, frame: u32) -> i64 {
        (f64::from(frame) / self.frames_a_second * MICROS_PER_SECOND as f64).round() as i64
    }

    /// Runs the program from the frame that comes out next.
    fn start(&mut self) -> Result<&mut Running, VideoError> {
        let from = format!("{:.6}", f64::from(self.next) / self.frames_a_second);
        let shape = format!("fps={},scale={}:{}", self.frames_a_second, self.info.width, self.info.height);
        let mut command = Command::new(&self.program);
        command.args(["-v", "error", "-nostdin", "-ss", &from, "-i"]).arg(input(&self.path));
        command.args(["-map", "0:v:0", "-an", "-sn", "-vf", &shape, "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1"]);
        let mut child = quietly(&mut command).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(VideoError::io)?;
        let frames = child.stdout.take().ok_or_else(|| VideoError::Decode("the program writes nowhere".into()))?;
        Ok(self.running.insert(Running { child, frames }))
    }
}

impl VideoDecoder for ExternalDecoder {
    fn info(&self) -> VideoInfo {
        self.info
    }

    fn next_time_us(&self) -> Option<i64> {
        (self.next < self.info.frame_count).then(|| self.time_of(self.next))
    }

    fn next_frame(&mut self, rgba: Option<&mut Vec<u8>>) -> Result<Option<i64>, VideoError> {
        let Some(at_us) = self.next_time_us() else {
            return Ok(None);
        };
        let bytes = self.info.width as usize * self.info.height as usize * RGBA_BYTES;
        let mut unseen = std::mem::take(&mut self.unseen);
        let running = match self.running.take() {
            Some(running) => self.running.insert(running),
            None => self.start()?,
        };
        let frame = rgba.unwrap_or(&mut unseen);
        frame.resize(bytes, 0);
        let read = running.frames.read_exact(frame);
        self.unseen = unseen;
        if read.is_err() {
            self.running = None;
            self.next = self.info.frame_count;
            return Ok(None);
        }
        self.next += 1;
        Ok(Some(at_us))
    }

    fn rewind(&mut self) -> Result<(), VideoError> {
        self.running = None;
        self.next = 0;
        Ok(())
    }

    fn seek(&mut self, time_us: i64) -> Result<bool, VideoError> {
        let is_ahead = self.next_time_us().is_some_and(|next_us| next_us <= time_us && time_us - next_us <= READ_ON_US);
        if is_ahead {
            return Ok(false);
        }
        self.running = None;
        let frame = (time_us.max(0) as f64 / MICROS_PER_SECOND as f64 * self.frames_a_second).floor();
        self.next = frame.clamp(0.0, f64::from(self.info.frame_count)) as u32;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRINTED: &str = "Input #0, asf, from 'file:a.wmv':\n  Metadata:\n    title : x\n  Duration: 00:01:40.50, start: 0.000000, bitrate: 1200 kb/s\n  \
        Stream #0:0: Audio: wmav2 (a[1][0][0] / 0x0161), 44100 Hz, 2 channels, fltp, 128 kb/s\n  \
        Stream #0:1: Video: wmv2 (WMV2 / 0x32564D57), yuv420p, 640x480 [SAR 1:1 DAR 4:3], 1024 kb/s, 29.97 fps, 29.97 tbr, 1k tbn\n";

    #[test]
    fn what_the_program_prints_of_a_file_is_read() {
        let holds = Holds::read(PRINTED).expect("the lines read");
        assert_eq!(holds, Holds { width: 640, height: 480, frames_a_second: 29.97, duration_us: 100_500_000 });
        assert_eq!(Holds::read(&PRINTED.replace("29.97 fps, ", "")).expect("reads").frames_a_second, USUAL_FRAMES_A_SECOND);
        assert_eq!(Holds::read(&PRINTED.replace("29.97 fps", "1000 fps")).expect("reads").frames_a_second, MOST_FRAMES_A_SECOND);
        assert_eq!(Holds::read(&PRINTED.replace("Video: ", "Data: ")), None, "a file with no picture in it");
        assert_eq!(Holds::read(&PRINTED.replace("00:01:40.50", "N/A")), None, "a file with no length");
        assert_eq!(Holds::read("No such file or directory"), None);
    }

    #[test]
    fn a_movie_past_the_largest_edge_is_asked_for_smaller() {
        let holds = |width, height| Holds { width, height, frames_a_second: 30.0, duration_us: 1 };
        assert_eq!(holds(1920, 1080).fitted(), (1920, 1080));
        assert_eq!(holds(3840, 2160).fitted(), (1920, 1080));
        assert_eq!(holds(1, 9000).fitted(), (1, 1125));
    }

    /// The program is not part of this application, so where it is not installed there is nothing to
    /// ask of it but that the answer says so.
    #[test]
    fn the_program_plays_a_movie_from_its_start_and_from_the_middle() {
        const PIXELS: usize = 4;
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/mpeg1/fixtures/turning.mpg");
        let opened = ExternalDecoder::open(&path, VideoError::Unsupported("why".into()));
        if program().is_none() {
            assert!(matches!(opened, Err(VideoError::NeedsProgram)));
            return;
        }
        let mut movie = opened.expect("the program reads the movie");
        let info = movie.info();
        let mut frame = Vec::new();
        let first = movie.next_frame(Some(&mut frame)).expect("decodes");
        assert_eq!((first, frame.len()), (Some(0), info.width as usize * info.height as usize * PIXELS));
        let mut times = vec![0];
        while let Some(time_us) = movie.next_frame(None).expect("decodes") {
            times.push(time_us);
        }
        assert!(times.is_sorted_by(|before, after| before < after) && times.len() > 2);
        let middle_us = times[times.len() / 2];
        assert!(movie.seek(middle_us).expect("goes back"));
        assert_eq!(movie.next_frame(Some(&mut frame)).expect("decodes"), Some(middle_us));
        assert!(matches!(ExternalDecoder::open(Path::new(file!()), VideoError::Unsupported("why".into())), Err(VideoError::Unsupported(_))));
    }
}
