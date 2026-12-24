//! MPEG-1 video (ISO/IEC 11172-2), out of a program stream or on its own: the `.mpg` a chart of the
//! years before MP4 names for its background.
//!
//! The file is read whole and walked once for where its pictures are ([`stream`]). From then on a
//! picture is decoded from its own bytes and the one or two pictures it is predicted from
//! ([`picture`]), and the pictures come out in the order they are shown. The format gives a movie one
//! frame rate, and a picture is shown at its place in that order: the clocks a program stream carries
//! for keeping sound and picture together are not read, there being no sound to keep.
//!
//! A slice that does not decode is left as what was there before, and the picture is counted as lost
//! though it is shown.

mod bits;
mod picture;
mod stream;
mod tables;
mod transform;

use std::path::Path;

use crate::color::{ColorHint, ColorMatrix, ColorSpec, Yuv420, yuv420_to_rgba};
use crate::{MICROS_PER_SECOND, VideoDecoder, VideoError, VideoInfo};
use picture::Planes;
use stream::{Index, Kind, Sequence};

pub(crate) use stream::is_mpeg;

/// The largest file that is read. Forty minutes at the format's highest ordinary rate, and far past
/// any chart's background.
const FILE_BYTES_LIMIT: u64 = 1 << 30;

/// One MPEG-1 movie being decoded.
pub(crate) struct Mpeg1Decoder {
    video: Vec<u8>,
    index: Index,
    info: VideoInfo,
    color: ColorSpec,
    /// The next picture to decode, in the order they are stored in.
    next: usize,
    /// The next picture to come out, in the order they are shown in.
    shown: usize,
    /// The last two pictures that others are predicted from, the older first.
    kept: [Planes; 2],
    /// Whether the newer of `kept` has still to come out.
    is_waiting: bool,
    between: Planes,
    lost: u64,
}

impl std::fmt::Debug for Mpeg1Decoder {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Mpeg1Decoder").field("info", &self.info).field("next", &self.next).field("shown", &self.shown).finish_non_exhaustive()
    }
}

/// Which decoded picture comes out.
enum Out {
    Kept(usize),
    Between,
}

impl Mpeg1Decoder {
    pub(crate) fn open(path: &Path) -> Result<Mpeg1Decoder, VideoError> {
        let bytes = std::fs::metadata(path).map_err(VideoError::io)?.len();
        if bytes > FILE_BYTES_LIMIT {
            return Err(VideoError::Unsupported(format!("it is {bytes} bytes long")));
        }
        Mpeg1Decoder::of(std::fs::read(path).map_err(VideoError::io)?)
    }

    fn of(file: Vec<u8>) -> Result<Mpeg1Decoder, VideoError> {
        let video = stream::video_of(file);
        let index = Index::read(&video)?;
        let sequence = &index.sequences[0];
        let frame_count = u32::try_from(index.pictures.len()).map_err(|_| VideoError::Unsupported("it has too many pictures".into()))?;
        let info = VideoInfo { width: sequence.width, height: sequence.height, frame_count, duration_us: time_of(sequence, index.pictures.len()) };
        let color = ColorSpec { matrix: ColorMatrix::Bt601, ..ColorSpec::resolve(ColorHint::default(), sequence.height) };
        let black = Planes::black(sequence);
        Ok(Mpeg1Decoder { video, index, info, color, next: 0, shown: 0, kept: [black.clone(), black.clone()], is_waiting: false, between: black, lost: 0 })
    }

    /// Goes to the picture stored `at`, which needs no other.
    fn go_to(&mut self, at: usize) {
        self.next = at;
        self.shown = self.index.pictures.get(at).map_or(self.index.pictures.len(), |picture| picture.shown);
        self.is_waiting = false;
    }

    /// Decodes until the next picture in the order they are shown is there. A B picture nothing is
    /// asked of (`wanted`) is passed over, no other picture being predicted from it.
    fn decode_next(&mut self, wanted: bool) -> Option<Out> {
        loop {
            let Some(picture) = self.index.pictures.get(self.next) else {
                return std::mem::take(&mut self.is_waiting).then_some(Out::Kept(1));
            };
            if picture.kind.is_kept() && std::mem::take(&mut self.is_waiting) {
                return Some(Out::Kept(1));
            }
            self.next += 1;
            if picture.kind == Kind::Bidirectional && picture.shown < self.shown {
                continue;
            }
            let sequence = &self.index.sequences[picture.sequence];
            let bytes = &self.video[picture.bytes.clone()];
            if picture.kind == Kind::Bidirectional {
                if wanted {
                    let [before, after] = &self.kept;
                    self.lost += u64::from(picture::decode(sequence, picture.kind, bytes, [before, after], &mut self.between) > 0);
                }
                return Some(Out::Between);
            }
            self.kept.swap(0, 1);
            let [before, out] = &mut self.kept;
            self.lost += u64::from(picture::decode(sequence, picture.kind, bytes, [before, before], out) > 0);
            self.is_waiting = true;
        }
    }
}

/// When picture `number` of a movie is shown, in microseconds.
fn time_of(sequence: &Sequence, number: usize) -> i64 {
    let (frames, seconds) = sequence.rate;
    number as i64 * seconds * MICROS_PER_SECOND / frames
}

impl VideoDecoder for Mpeg1Decoder {
    fn info(&self) -> VideoInfo {
        self.info
    }

    fn next_time_us(&self) -> Option<i64> {
        (self.shown < self.index.pictures.len()).then(|| time_of(&self.index.sequences[0], self.shown))
    }

    fn next_frame(&mut self, rgba: Option<&mut Vec<u8>>) -> Result<Option<i64>, VideoError> {
        let Some(out) = self.decode_next(rgba.is_some()) else {
            return Ok(None);
        };
        let at_us = time_of(&self.index.sequences[0], self.shown);
        self.shown += 1;
        if let Some(rgba) = rgba {
            let planes = match out {
                Out::Kept(which) => &self.kept[which],
                Out::Between => &self.between,
            };
            rgba.resize(self.info.frame_bytes(), 0);
            let frame = Yuv420 {
                y: &planes.luma.samples,
                u: &planes.blue.samples,
                v: &planes.red.samples,
                y_stride: planes.luma.stride,
                uv_stride: planes.blue.stride,
                width: self.info.width as usize,
                height: self.info.height as usize,
            };
            if !yuv420_to_rgba(self.color, &frame, rgba) {
                return Err(VideoError::Decode("a frame came out with planes shorter than its size".into()));
            }
        }
        Ok(Some(at_us))
    }

    fn rewind(&mut self) -> Result<(), VideoError> {
        self.go_to(0);
        Ok(())
    }

    fn seek(&mut self, time_us: i64) -> Result<bool, VideoError> {
        let sequence = &self.index.sequences[0];
        let pictures = self.index.pictures.iter().enumerate().filter(|(_, picture)| picture.kind == Kind::Intra);
        let start = pictures.take_while(|(at, picture)| *at == 0 || time_of(sequence, picture.shown) <= time_us).last().map_or(0, |(at, _)| at);
        let is_past = self.next_time_us().is_none_or(|next_us| next_us > time_us);
        if !is_past && self.index.pictures[start].shown <= self.shown {
            return Ok(false);
        }
        self.go_to(start);
        Ok(true)
    }

    fn lost_samples(&self) -> u64 {
        self.lost
    }
}

#[cfg(test)]
mod tests;
