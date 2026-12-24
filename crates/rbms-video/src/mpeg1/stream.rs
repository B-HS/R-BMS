//! Finding the pictures of an MPEG-1 file.
//!
//! A file is either the video alone or a program stream that carries it in packets beside the sound.
//! [`video_of`] takes the video out of either, and [`Index::read`] walks its start codes once to note
//! where every picture is, so that decoding can start at any picture that needs no other.

use std::ops::Range;

use super::bits::BitReader;
use super::tables::{DEFAULT_INTRA_WEIGHTS, DEFAULT_PREDICTED_WEIGHT, ZIGZAG};
use super::transform::BLOCK;
use crate::VideoError;

/// The bytes every start code begins with. The one after them says what starts.
const START_CODE: [u8; 3] = [0, 0, 1];
const START_CODE_BYTES: usize = START_CODE.len() + 1;

/// What the byte after a start code says starts.
const PICTURE: u8 = 0x00;
const FIRST_SLICE: u8 = 0x01;
const LAST_SLICE: u8 = 0xaf;
const USER_DATA: u8 = 0xb2;
const SEQUENCE: u8 = 0xb3;
const EXTENSION: u8 = 0xb5;
const PACK: u8 = 0xba;
const FIRST_VIDEO_PACKET: u8 = 0xe0;
const LAST_VIDEO_PACKET: u8 = 0xef;
const FIRST_PACKET: u8 = 0xbb;

/// The largest edge a picture may say it has, which is the most the format has room for.
const EDGE_LIMIT: u32 = 4095;

/// The rates a sequence header names by number, from one on, as frames and the seconds they take.
const FRAME_RATES: [(i64, i64); 8] = [(24_000, 1_001), (24, 1), (25, 1), (30_000, 1_001), (30, 1), (50, 1), (60_000, 1_001), (60, 1)];

/// Whether `head`, the first bytes of a file, begin a file this module reads.
pub(crate) fn is_mpeg(head: &[u8]) -> bool {
    head.starts_with(&START_CODE) && head.get(START_CODE.len()).is_some_and(|code| matches!(*code, PACK | SEQUENCE))
}

/// Whether what starts after a start code is a slice of a picture.
pub(super) fn is_slice(code: u8) -> bool {
    (FIRST_SLICE..=LAST_SLICE).contains(&code)
}

/// The next start code of `bytes` at or after `from`: where it begins, and its last byte.
fn next_start(bytes: &[u8], from: usize) -> Option<(usize, u8)> {
    let mut at = from;
    loop {
        let one = at + START_CODE.len() - 1;
        match *bytes.get(one)? {
            1 if bytes[at..one] == START_CODE[..START_CODE.len() - 1] => return bytes.get(one + 1).map(|code| (at, *code)),
            0 => at += 1,
            _ => at += START_CODE.len(),
        }
    }
}

/// Where the payload of the packet whose header's fields begin at `from` begins, for the headers of
/// MPEG-1 and of MPEG-2 program streams.
fn payload_start(bytes: &[u8], from: usize) -> Option<usize> {
    let mut at = from;
    while *bytes.get(at)? == 0xff {
        at += 1;
    }
    if bytes[at] & 0xc0 == 0x80 {
        return Some(at + 3 + usize::from(*bytes.get(at + 2)?));
    }
    if bytes[at] & 0xc0 == 0x40 {
        at += 2;
    }
    let stamps = match *bytes.get(at)? >> 4 {
        0b0010 => 5,
        0b0011 => 10,
        _ => 1,
    };
    Some(at + stamps)
}

/// The video of a file: the file itself when it holds nothing else, or the payloads of its first
/// video stream one after another.
pub(super) fn video_of(file: Vec<u8>) -> Vec<u8> {
    if next_start(&file, 0).is_some_and(|(_, code)| code != PACK) {
        return file;
    }
    let mut video = Vec::with_capacity(file.len());
    let mut stream = None;
    let mut at = 0;
    while let Some((start, code)) = next_start(&file, at) {
        at = start + START_CODE_BYTES;
        if code < FIRST_PACKET {
            continue;
        }
        let Some(length) = file.get(at..at + 2).map(|length| usize::from(u16::from_be_bytes([length[0], length[1]]))) else {
            break;
        };
        let body = at + 2;
        let end = (body + length).min(file.len());
        if (FIRST_VIDEO_PACKET..=LAST_VIDEO_PACKET).contains(&code)
            && *stream.get_or_insert(code) == code
            && let Some(payload) = payload_start(&file, body).filter(|payload| *payload <= end)
        {
            video.extend_from_slice(&file[payload..end]);
        }
        at = end;
    }
    video
}

/// What the pictures of a sequence share.
#[derive(Debug, Clone)]
pub(super) struct Sequence {
    pub(super) width: u32,
    pub(super) height: u32,
    /// Frames, and the seconds they take.
    pub(super) rate: (i64, i64),
    /// The weights coefficients are scaled by, row by row, in a block that stands alone and in one
    /// that is added to a prediction.
    pub(super) intra_weights: [u8; BLOCK],
    pub(super) predicted_weights: [u8; BLOCK],
}

impl Sequence {
    fn read(bytes: &[u8]) -> Result<Sequence, VideoError> {
        let mut bits = BitReader::new(bytes);
        let (width, height) = (bits.take(12), bits.take(12));
        bits.skip(4);
        let rate = bits.take(4) as usize;
        bits.skip(18 + 1 + 10 + 1);
        let mut weights = |default: [u8; BLOCK]| {
            if !bits.flag() {
                return default;
            }
            let mut sent = default;
            ZIGZAG.iter().for_each(|place| sent[usize::from(*place)] = bits.take(8) as u8);
            sent
        };
        let (intra_weights, predicted_weights) = (weights(DEFAULT_INTRA_WEIGHTS), weights([DEFAULT_PREDICTED_WEIGHT; BLOCK]));
        if !(1..=EDGE_LIMIT).contains(&width) || !(1..=EDGE_LIMIT).contains(&height) {
            return Err(VideoError::Malformed(format!("its pictures are {width}x{height}")));
        }
        let rate = *rate.checked_sub(1).and_then(|named| FRAME_RATES.get(named)).ok_or_else(|| VideoError::Malformed("it names no frame rate".into()))?;
        Ok(Sequence { width, height, rate, intra_weights, predicted_weights })
    }
}

/// How a picture is coded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// On its own.
    Intra,
    /// From the picture before it that is not a B picture.
    Predicted,
    /// From the pictures on both sides of it that are not B pictures.
    Bidirectional,
}

impl Kind {
    /// Whether other pictures are coded from it.
    pub(super) fn is_kept(self) -> bool {
        self != Kind::Bidirectional
    }
}

/// One picture of the stream, in the order the pictures are decoded in.
#[derive(Debug, Clone)]
pub(super) struct Picture {
    pub(super) kind: Kind,
    /// Which sequence header it falls under.
    pub(super) sequence: usize,
    /// Its bytes, from after its start code to the end of its last slice.
    pub(super) bytes: Range<usize>,
    /// Which picture it is in the order they are shown in.
    pub(super) shown: usize,
}

/// Where everything of a stream is.
#[derive(Debug)]
pub(super) struct Index {
    pub(super) sequences: Vec<Sequence>,
    pub(super) pictures: Vec<Picture>,
}

impl Index {
    /// Walks `video` from end to end. A picture that needs one from before the first is left out, as
    /// the B pictures a stream cut out of a longer one may begin with are.
    pub(super) fn read(video: &[u8]) -> Result<Index, VideoError> {
        let mut sequences: Vec<Sequence> = Vec::new();
        let mut pictures: Vec<Picture> = Vec::new();
        let mut open: Option<Picture> = None;
        let mut kept = 0;
        let mut at = 0;
        while let Some((start, code)) = next_start(video, at) {
            at = start + START_CODE_BYTES;
            if is_slice(code) || code == USER_DATA {
                continue;
            }
            pictures.extend(open.take().map(|picture| Picture { bytes: picture.bytes.start..start, ..picture }));
            match code {
                SEQUENCE => {
                    let sequence = Sequence::read(&video[at..])?;
                    if sequences.first().is_some_and(|first| (first.width, first.height) != (sequence.width, sequence.height)) {
                        return Err(VideoError::Unsupported("its pictures change size part way through".into()));
                    }
                    sequences.push(sequence);
                }
                EXTENSION => return Err(VideoError::Unsupported("it is MPEG-2 video".into())),
                PICTURE if !sequences.is_empty() => {
                    let mut bits = BitReader::new(&video[at..]);
                    bits.skip(10);
                    let kind = match bits.take(3) {
                        1 => Kind::Intra,
                        2 => Kind::Predicted,
                        3 => Kind::Bidirectional,
                        _ => continue,
                    };
                    let needs = match kind {
                        Kind::Intra => 0,
                        Kind::Predicted => 1,
                        Kind::Bidirectional => 2,
                    };
                    if kept >= needs {
                        kept += usize::from(kind.is_kept());
                        open = Some(Picture { kind, sequence: sequences.len() - 1, bytes: at..video.len(), shown: 0 });
                    }
                }
                _ => {}
            }
        }
        pictures.extend(open);
        if sequences.is_empty() || pictures.is_empty() {
            return Err(VideoError::Malformed("it holds no pictures".into()));
        }
        number_as_shown(&mut pictures);
        Ok(Index { sequences, pictures })
    }
}

/// Numbers `pictures` in the order they are shown in: a B picture as soon as it is decoded, and any
/// other once the next that is not a B picture has been.
fn number_as_shown(pictures: &mut [Picture]) {
    let mut shown = 0;
    let mut waiting: Option<usize> = None;
    for at in 0..pictures.len() {
        let due = if pictures[at].kind.is_kept() { waiting.replace(at) } else { Some(at) };
        if let Some(due) = due {
            pictures[due].shown = shown;
            shown += 1;
        }
    }
    if let Some(last) = waiting {
        pictures[last].shown = shown;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(kind: Kind) -> Picture {
        Picture { kind, sequence: 0, bytes: 0..0, shown: 0 }
    }

    #[test]
    fn pictures_are_numbered_as_they_are_shown() {
        use Kind::{Bidirectional as B, Intra as I, Predicted as P};
        let mut pictures: Vec<Picture> = [I, P, B, B, P, B, I].into_iter().map(picture).collect();
        number_as_shown(&mut pictures);
        assert_eq!(pictures.iter().map(|picture| picture.shown).collect::<Vec<_>>(), [0, 3, 1, 2, 5, 4, 6]);
    }

    #[test]
    fn start_codes_are_found_wherever_they_are() {
        let bytes = [9, 0, 0, 0, 1, 0xb3, 0, 0, 2, 0, 0, 1, 0];
        assert_eq!(next_start(&bytes, 0), Some((2, 0xb3)));
        assert_eq!(next_start(&bytes, 3), Some((9, 0)));
        assert_eq!(next_start(&bytes, 10), None);
        assert_eq!(next_start(&[0, 0, 1], 0), None);
    }

    #[test]
    fn a_stream_with_nothing_in_it_is_an_error() {
        assert!(matches!(Index::read(&[]), Err(VideoError::Malformed(_))));
        assert!(matches!(Index::read(&[0, 0, 1, 0xb3, 0xff]), Err(VideoError::Malformed(_))));
    }
}
