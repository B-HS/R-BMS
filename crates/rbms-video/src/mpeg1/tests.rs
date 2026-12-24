//! The decoder against a movie another encoder made and another decoder took apart.
//!
//! `turning.mpg` is thirteen frames of a turning test card, 48 by 32, in I, P and B pictures inside a
//! program stream, and `turning.yuv` is what `ffmpeg` makes of it, as planes one after another. Both
//! were made with it for this test.

use super::*;

const MOVIE: &[u8] = include_bytes!("fixtures/turning.mpg");
const PLANES: &[u8] = include_bytes!("fixtures/turning.yuv");
const SIZE: (usize, usize) = (48, 32);
const FRAMES: usize = 13;
const FRAME_US: i64 = 40_000;

/// How far a channel of a pixel may be from the reference: the format leaves the last bit of the
/// inverse transform open, and the differences add up from one predicted picture to the next.
const NEAR: u8 = 6;

fn decoder() -> Mpeg1Decoder {
    Mpeg1Decoder::of(MOVIE.to_vec()).expect("the movie opens")
}

/// Frame `number` of the reference, in colour.
fn reference(number: usize) -> Vec<u8> {
    let (width, height) = SIZE;
    let (luma, chroma) = (width * height, width * height / 4);
    let planes = &PLANES[number * (luma + 2 * chroma)..][..luma + 2 * chroma];
    let frame =
        Yuv420 { y: &planes[..luma], u: &planes[luma..luma + chroma], v: &planes[luma + chroma..], y_stride: width, uv_stride: width / 2, width, height };
    let mut rgba = vec![0; luma * 4];
    assert!(yuv420_to_rgba(ColorSpec { matrix: ColorMatrix::Bt601, range: crate::color::ColorRange::Limited }, &frame, &mut rgba));
    rgba
}

fn assert_shows(rgba: &[u8], number: usize) {
    let farthest = rgba.iter().zip(reference(number)).map(|(got, wanted)| got.abs_diff(wanted)).max().expect("a frame has pixels");
    assert!(farthest <= NEAR, "frame {number} is {farthest} away from the reference");
}

#[test]
fn every_frame_is_the_one_another_decoder_shows_at_its_time() {
    let mut decoder = decoder();
    let info = VideoInfo { width: 48, height: 32, frame_count: FRAMES as u32, duration_us: FRAMES as i64 * FRAME_US };
    assert_eq!(decoder.info(), info);
    for pass in 0..2 {
        let mut rgba = Vec::new();
        for number in 0..FRAMES {
            assert_eq!(decoder.next_time_us(), Some(number as i64 * FRAME_US));
            assert_eq!(decoder.next_frame(Some(&mut rgba)).expect("decodes"), Some(number as i64 * FRAME_US), "pass {pass}");
            assert_shows(&rgba, number);
        }
        assert_eq!((decoder.next_time_us(), decoder.next_frame(Some(&mut rgba)).expect("ends")), (None, None));
        decoder.rewind().expect("rewinds");
    }
    assert_eq!(decoder.lost_samples(), 0);
}

/// Wherever it is told to go, the frames from there on are the ones of the whole movie, also with the
/// ones in between passed over unseen.
#[test]
fn a_jump_lands_on_the_frames_of_the_movie() {
    let mut rgba = Vec::new();
    for target in (0..FRAMES).rev().chain(0..FRAMES) {
        let mut decoder = decoder();
        decoder.next_frame(None).expect("decodes");
        decoder.seek(target as i64 * FRAME_US).expect("goes there");
        while decoder.next_time_us().expect("frames are left") < target as i64 * FRAME_US {
            decoder.next_frame(None).expect("decodes");
        }
        assert_eq!(decoder.next_frame(Some(&mut rgba)).expect("decodes"), Some(target as i64 * FRAME_US));
        assert_shows(&rgba, target);
    }
    let mut decoder = decoder();
    assert!(!decoder.seek(FRAME_US).expect("goes there"), "reading on is sooner than starting over");
    while decoder.next_frame(None).expect("decodes").is_some() {}
    assert!(decoder.seek(0).expect("goes there"));
    assert_eq!(decoder.next_time_us(), Some(0));
}

/// The video on its own is the same movie as the program stream around it.
#[test]
fn the_video_alone_is_the_same_movie() {
    let video = stream::video_of(MOVIE.to_vec());
    assert!(is_mpeg(MOVIE) && is_mpeg(&video) && video.len() < MOVIE.len());
    let mut rgba = Vec::new();
    Mpeg1Decoder::of(video).expect("opens").next_frame(Some(&mut rgba)).expect("decodes");
    assert_shows(&rgba, 0);
}

/// A stream cut short, or with bytes of it turned into others, decodes to something or to an error and
/// never to a panic.
#[test]
fn a_damaged_stream_never_panics() {
    let mut rgba = Vec::new();
    let mut play = |bytes: Vec<u8>| {
        if let Ok(mut decoder) = Mpeg1Decoder::of(bytes) {
            while decoder.next_frame(Some(&mut rgba)).expect("a damaged slice is no error").is_some() {}
        }
    };
    (0..MOVIE.len()).step_by(97).for_each(|length| play(MOVIE[..length].to_vec()));
    let mut seed = 1u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as usize
    };
    for _ in 0..400 {
        let mut bytes = MOVIE.to_vec();
        for _ in 0..8 {
            let at = random() % bytes.len();
            bytes[at] = random() as u8;
        }
        play(bytes);
    }
}
