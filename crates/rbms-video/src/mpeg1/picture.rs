//! Decoding one picture of an MPEG-1 stream into its three planes.

use super::bits::BitReader;
use super::stream::{Kind, Sequence, is_slice};
use super::tables::{
    BIDIRECTIONAL_TYPES, BLOCK_PATTERNS, CHROMA_DC_SIZES, COEFFICIENTS, Carries, Codes, Coefficient, INCREMENTS, INTRA_TYPES, Increment, LUMA_DC_SIZES,
    MOTION_CODES, PREDICTED_TYPES, ZIGZAG,
};
use super::transform::{BLOCK, EDGE, inverse};

/// The side of a macroblock in luma pixels, and in chroma ones.
const MACROBLOCK: usize = 16;
const CHROMA: usize = MACROBLOCK / 2;

/// How many of a macroblock's blocks are luma, and how many it has.
const LUMA_BLOCKS: usize = 4;
const BLOCKS: usize = 6;

/// The first coefficient a slice begins its predictions from: middle grey.
const MIDDLE_GREY: i32 = 128;

/// What a first coefficient counts in.
const DC_STEP: i32 = 8;

/// How far an escaped increment goes.
const ESCAPED_INCREMENT: usize = 33;

/// The farthest a scaled coefficient goes either way.
const COEFFICIENT_LIMITS: (i32, i32) = (-2048, 2047);

/// How many zero bits stand before the next start code, and so after the last macroblock of a slice.
const SLICE_END_BITS: u32 = 23;

/// The bytes of a start code.
const START_CODE_BYTES: usize = 4;

/// A stream that is not what it says it is at some place. The slice it is met in is given up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Damaged;

/// One of the three planes of a picture, out of the whole.
type PlaneOf = fn(&Planes) -> &Plane;

/// One plane of a picture, as whole macroblocks.
#[derive(Debug, Clone, Default)]
pub(super) struct Plane {
    pub(super) samples: Vec<u8>,
    pub(super) stride: usize,
    rows: usize,
}

impl Plane {
    fn new(stride: usize, rows: usize, value: u8) -> Plane {
        Plane { samples: vec![value; stride * rows], stride, rows }
    }

    /// Copies the `size` by `size` samples whose corner is at (`x`, `y`) in half samples into `out`,
    /// averaging the neighbours of a place between two. What is off the plane is its nearest edge.
    fn fetch(&self, (x, y): (i32, i32), size: usize, out: &mut [u8; MACROBLOCK * MACROBLOCK]) {
        let (left, top, right, down) = (x >> 1, y >> 1, (x & 1) as usize, (y & 1) as usize);
        let inside = left >= 0 && top >= 0 && left as usize + size + right <= self.stride && top as usize + size + down <= self.rows;
        let mut edge = [0u8; (MACROBLOCK + 1) * (MACROBLOCK + 1)];
        let (samples, stride) = if inside {
            (&self.samples[top as usize * self.stride + left as usize..], self.stride)
        } else {
            for (row, line) in edge.chunks_exact_mut(MACROBLOCK + 1).enumerate() {
                let from = (top + row as i32).clamp(0, self.rows as i32 - 1) as usize * self.stride;
                for (column, sample) in line.iter_mut().enumerate() {
                    *sample = self.samples[from + (left + column as i32).clamp(0, self.stride as i32 - 1) as usize];
                }
            }
            (&edge[..], MACROBLOCK + 1)
        };
        for (row, line) in out.chunks_exact_mut(size).take(size).enumerate() {
            let above = &samples[row * stride..];
            let below = &samples[(row + down) * stride..];
            match (right, down) {
                (0, 0) => line.copy_from_slice(&above[..size]),
                (0, _) => line.iter_mut().zip(above.iter().zip(below)).for_each(|(out, (a, b))| *out = halfway(*a, *b)),
                (_, 0) => line.iter_mut().zip(above.windows(2)).for_each(|(out, pair)| *out = halfway(pair[0], pair[1])),
                _ => line.iter_mut().zip(above.windows(2).zip(below.windows(2))).for_each(|(out, (above, below))| {
                    let sum = [above[0], above[1], below[0], below[1]].into_iter().map(u16::from).sum::<u16>();
                    *out = ((sum + 2) >> 2) as u8;
                }),
            }
        }
    }

    /// Puts `size` by `size` samples down with their corner at (`x`, `y`).
    fn put(&mut self, (x, y): (usize, usize), size: usize, from: &[u8; MACROBLOCK * MACROBLOCK]) {
        for (row, line) in from.chunks_exact(size).take(size).enumerate() {
            let at = (y + row) * self.stride + x;
            self.samples[at..at + size].copy_from_slice(line);
        }
    }

    /// Adds a block to what is at (`x`, `y`), or puts it there in place of it.
    fn add(&mut self, (x, y): (usize, usize), block: &[i32; BLOCK], replaces: bool) {
        for (row, line) in block.chunks_exact(EDGE).enumerate() {
            let at = (y + row) * self.stride + x;
            for (sample, value) in self.samples[at..at + EDGE].iter_mut().zip(line) {
                let under = if replaces { 0 } else { i32::from(*sample) };
                *sample = (under + value).clamp(0, i32::from(u8::MAX)) as u8;
            }
        }
    }
}

/// The mean of two samples, rounded up.
#[inline(always)]
fn halfway(a: u8, b: u8) -> u8 {
    ((u16::from(a) + u16::from(b) + 1) >> 1) as u8
}

/// A decoded picture: luma, and the two chroma planes at half its size.
#[derive(Debug, Clone, Default)]
pub(super) struct Planes {
    pub(super) luma: Plane,
    pub(super) blue: Plane,
    pub(super) red: Plane,
}

impl Planes {
    /// A black picture large enough for the pictures of `sequence`.
    pub(super) fn black(sequence: &Sequence) -> Planes {
        let (across, down) = macroblocks(sequence);
        let chroma = Plane::new(across * CHROMA, down * CHROMA, MIDDLE_GREY as u8);
        Planes { luma: Plane::new(across * MACROBLOCK, down * MACROBLOCK, 16), blue: chroma.clone(), red: chroma }
    }
}

/// How many macroblocks a picture of `sequence` is across and down.
fn macroblocks(sequence: &Sequence) -> (usize, usize) {
    ((sequence.width as usize).div_ceil(MACROBLOCK), (sequence.height as usize).div_ceil(MACROBLOCK))
}

/// How the motion vectors of one direction are written in a picture.
#[derive(Debug, Clone, Copy, Default)]
struct VectorScale {
    /// Whether they count whole pixels and not halves.
    whole: bool,
    /// How many more bits each carries.
    spare_bits: u32,
}

/// A motion vector, across and down, in the unit its picture writes them in.
type Vector = [i32; 2];

/// Everything that is the same for the slices of one picture.
struct Frame<'a> {
    sequence: &'a Sequence,
    types: &'static Codes<Carries>,
    kind: Kind,
    across: usize,
    down: usize,
    scales: [VectorScale; 2],
    /// The pictures it is predicted from: the one before it, and the one after.
    from: [&'a Planes; 2],
}

/// What one macroblock carries over to the next in its slice.
struct Running {
    quantiser: i32,
    /// The first coefficients of the last block of luma, blue and red.
    dc: [i32; 3],
    vectors: [Vector; 2],
    /// Which directions the last macroblock was predicted from, for a skipped one of a B picture.
    directions: [bool; 2],
}

impl Running {
    fn new(quantiser: i32) -> Running {
        Running { quantiser, dc: [MIDDLE_GREY; 3], vectors: [Vector::default(); 2], directions: [false; 2] }
    }
}

/// Decodes the picture whose bytes, from after its start code, are `bytes` into `out`, predicted from
/// `from`, the pictures shown before and after it. Answers how many of its slices were damaged: a
/// damaged slice leaves the rest of what was in `out` at its place.
pub(super) fn decode(sequence: &Sequence, kind: Kind, bytes: &[u8], from: [&Planes; 2], out: &mut Planes) -> u64 {
    let mut header = BitReader::new(bytes);
    header.skip(10 + 3 + 16);
    let mut scales = [VectorScale::default(); 2];
    let directions = match kind {
        Kind::Intra => 0,
        Kind::Predicted => 1,
        Kind::Bidirectional => 2,
    };
    for scale in &mut scales[..directions] {
        *scale = VectorScale { whole: header.flag(), spare_bits: header.take(3).saturating_sub(1) };
    }
    let types: &'static Codes<Carries> = match kind {
        Kind::Intra => &INTRA_TYPES,
        Kind::Predicted => &PREDICTED_TYPES,
        Kind::Bidirectional => &BIDIRECTIONAL_TYPES,
    };
    let (across, down) = macroblocks(sequence);
    let frame = Frame { sequence, types, kind, across, down, scales, from };
    let mut damaged = 0;
    let mut slices = starts(bytes).peekable();
    while let Some((at, row)) = slices.next() {
        let end = slices.peek().map_or(bytes.len(), |(next, _)| *next);
        damaged += u64::from(frame.slice(row, &bytes[at + START_CODE_BYTES..end], out).is_err());
    }
    damaged
}

/// Where each slice of a picture begins, and the row of macroblocks it begins on.
fn starts(bytes: &[u8]) -> impl Iterator<Item = (usize, usize)> {
    bytes.windows(START_CODE_BYTES).enumerate().filter(|(_, four)| four[..3] == [0, 0, 1] && is_slice(four[3])).map(|(at, four)| (at, usize::from(four[3]) - 1))
}

impl Frame<'_> {
    /// Decodes one slice, which begins at the left of `row`.
    fn slice(&self, row: usize, bytes: &[u8], out: &mut Planes) -> Result<(), Damaged> {
        let mut bits = BitReader::new(bytes);
        let mut running = Running::new(bits.take(5) as i32);
        while bits.flag() {
            bits.skip(8);
        }
        let mut place = row * self.across;
        let mut is_first = true;
        while !bits.is_spent() && bits.peek(SLICE_END_BITS) != 0 {
            let increment = increment(&mut bits)?;
            if is_first {
                place += increment - 1;
            } else {
                for skipped in place + 1..place + increment {
                    self.skip(skipped, &mut running, out)?;
                }
                place += increment;
            }
            is_first = false;
            self.macroblock(place, &mut bits, &mut running, out)?;
        }
        Ok(())
    }

    /// The corner of a macroblock in macroblocks, or an error for one off the picture.
    fn corner(&self, place: usize) -> Result<(usize, usize), Damaged> {
        if place < self.across * self.down { Ok((place % self.across, place / self.across)) } else { Err(Damaged) }
    }

    /// A macroblock nothing was sent for: the same place of the picture before in a P picture, and
    /// the last macroblock's prediction again in a B picture.
    fn skip(&self, place: usize, running: &mut Running, out: &mut Planes) -> Result<(), Damaged> {
        running.dc = [MIDDLE_GREY; 3];
        if self.kind != Kind::Bidirectional {
            running.vectors = [Vector::default(); 2];
            running.directions = [true, false];
        }
        self.predict(self.corner(place)?, running, out);
        Ok(())
    }

    fn macroblock(&self, place: usize, bits: &mut BitReader<'_>, running: &mut Running, out: &mut Planes) -> Result<(), Damaged> {
        let corner = self.corner(place)?;
        let carries = self.types.read(bits).ok_or(Damaged)?;
        if carries.quantiser {
            running.quantiser = bits.take(5) as i32;
        }
        for (direction, sent) in [carries.forward, carries.backward].into_iter().enumerate() {
            if sent {
                for part in &mut running.vectors[direction] {
                    *part = vector_part(bits, *part, self.scales[direction].spare_bits)?;
                }
            }
        }
        if carries.intra {
            running.vectors = [Vector::default(); 2];
            running.directions = [self.kind == Kind::Predicted, false];
        } else {
            running.dc = [MIDDLE_GREY; 3];
            if self.kind == Kind::Predicted {
                if !carries.forward {
                    running.vectors[0] = Vector::default();
                }
                running.directions = [true, false];
            } else {
                running.directions = [carries.forward, carries.backward];
            }
            self.predict(corner, running, out);
        }
        let pattern = match (carries.intra, carries.pattern) {
            (true, _) => (1 << BLOCKS) - 1,
            (false, true) => BLOCK_PATTERNS.read(bits).ok_or(Damaged)?,
            (false, false) => 0,
        };
        for number in (0..BLOCKS).filter(|number| pattern & (1 << (BLOCKS - 1 - number)) != 0) {
            let mut block = if carries.intra { self.intra_block(number, bits, running)? } else { self.predicted_block(bits, running)? };
            inverse(&mut block);
            let (x, y) = (corner.0 * CHROMA, corner.1 * CHROMA);
            match number {
                0..LUMA_BLOCKS => out.luma.add((x * 2 + number % 2 * EDGE, y * 2 + number / 2 * EDGE), &block, carries.intra),
                LUMA_BLOCKS => out.blue.add((x, y), &block, carries.intra),
                _ => out.red.add((x, y), &block, carries.intra),
            }
        }
        Ok(())
    }

    /// Puts down a macroblock's prediction: from one picture, or the mean of two.
    fn predict(&self, (column, row): (usize, usize), running: &Running, out: &mut Planes) {
        let directions = (0..2).filter(|direction| running.directions[*direction]);
        let mut held = [0u8; MACROBLOCK * MACROBLOCK];
        let mut other = [0u8; MACROBLOCK * MACROBLOCK];
        let planes: [(PlaneOf, &mut Plane, usize); 3] =
            [(|planes| &planes.luma, &mut out.luma, MACROBLOCK), (|planes| &planes.blue, &mut out.blue, CHROMA), (|planes| &planes.red, &mut out.red, CHROMA)];
        for (plane_of, out, size) in planes {
            let at = [column * size, row * size];
            for (nth, direction) in directions.clone().enumerate() {
                let unit = if self.scales[direction].whole { 2 } else { 1 };
                let vector = running.vectors[direction].map(|part| if size == MACROBLOCK { part * unit } else { part * unit / 2 });
                let from = (at[0] as i32 * 2 + vector[0], at[1] as i32 * 2 + vector[1]);
                let plane = plane_of(self.from[direction]);
                if nth == 0 {
                    plane.fetch(from, size, &mut held);
                } else {
                    plane.fetch(from, size, &mut other);
                    held.iter_mut().zip(&other).for_each(|(held, other)| *held = halfway(*held, *other));
                }
            }
            out.put((at[0], at[1]), size, &held);
        }
    }

    /// The coefficients of a block that stands alone.
    fn intra_block(&self, number: usize, bits: &mut BitReader<'_>, running: &mut Running) -> Result<[i32; BLOCK], Damaged> {
        let (part, sizes) = if number < LUMA_BLOCKS { (0, &LUMA_DC_SIZES) } else { (number - LUMA_BLOCKS + 1, &CHROMA_DC_SIZES) };
        let size = u32::from(sizes.read(bits).ok_or(Damaged)?);
        if size > 0 {
            let value = bits.take(size) as i32;
            let change = if value >> (size - 1) == 1 { value } else { value - (1 << size) + 1 };
            running.dc[part] = (running.dc[part] + change).clamp(0, i32::from(u8::MAX));
        }
        let mut block = [0; BLOCK];
        block[0] = running.dc[part] * DC_STEP;
        let weights = &self.sequence.intra_weights;
        let scale = |level: i32, place: usize| 2 * level * running.quantiser * i32::from(weights[place]) / 16;
        coefficients(bits, &mut block, 1, scale)?;
        Ok(block)
    }

    /// The coefficients of a block that is added to a prediction.
    fn predicted_block(&self, bits: &mut BitReader<'_>, running: &Running) -> Result<[i32; BLOCK], Damaged> {
        let mut block = [0; BLOCK];
        let weights = &self.sequence.predicted_weights;
        let scale = |level: i32, place: usize| (2 * level + level.signum()) * running.quantiser * i32::from(weights[place]) / 16;
        let mut next = 0;
        if bits.peek(1) == 1 {
            bits.skip(1);
            let level = if bits.flag() { -1 } else { 1 };
            block[0] = settled(scale(level, 0));
            next = 1;
        }
        coefficients(bits, &mut block, next, scale)?;
        Ok(block)
    }
}

/// How far the next macroblock is from the last.
fn increment(bits: &mut BitReader<'_>) -> Result<usize, Damaged> {
    let mut escaped = 0;
    while !bits.is_spent() {
        match INCREMENTS.read(bits).ok_or(Damaged)? {
            Increment::By(by) => return Ok(escaped + usize::from(by)),
            Increment::Escape => escaped += ESCAPED_INCREMENT,
            Increment::Stuffing => {}
        }
    }
    Err(Damaged)
}

/// One part of a motion vector, from the same part of the vector before it.
fn vector_part(bits: &mut BitReader<'_>, before: i32, spare_bits: u32) -> Result<i32, Damaged> {
    let code = i32::from(MOTION_CODES.read(bits).ok_or(Damaged)?);
    if code == 0 {
        return Ok(before);
    }
    let is_negative = bits.flag();
    let by = ((code - 1) << spare_bits) + bits.take(spare_bits) as i32 + 1;
    let reach = 16 << spare_bits;
    let part = if is_negative { before - by } else { before + by };
    Ok(match part {
        _ if part < -reach => part + 2 * reach,
        _ if part >= reach => part - 2 * reach,
        _ => part,
    })
}

/// A scaled coefficient made odd, toward zero, and kept in range.
fn settled(value: i32) -> i32 {
    let odd = if value & 1 == 0 { value - value.signum() } else { value };
    odd.clamp(COEFFICIENT_LIMITS.0, COEFFICIENT_LIMITS.1)
}

/// Reads the coefficients of a block from its `next` on, each scaled by `scale`.
fn coefficients(bits: &mut BitReader<'_>, block: &mut [i32; BLOCK], mut next: usize, scale: impl Fn(i32, usize) -> i32) -> Result<(), Damaged> {
    loop {
        let (zeros, level) = match COEFFICIENTS.read(bits).ok_or(Damaged)? {
            Coefficient::End => return Ok(()),
            Coefficient::Run { zeros, level } => (usize::from(zeros), if bits.flag() { -i32::from(level) } else { i32::from(level) }),
            Coefficient::Escape => {
                let zeros = bits.take(6) as usize;
                (zeros, escaped_level(bits))
            }
        };
        next += zeros;
        let place = usize::from(*ZIGZAG.get(next).ok_or(Damaged)?);
        block[place] = settled(scale(level, place));
        next += 1;
    }
}

/// A level written as a number: eight bits, or sixteen for one that does not fit in them.
fn escaped_level(bits: &mut BitReader<'_>) -> i32 {
    match bits.take(8) as u8 as i8 {
        0 => bits.take(8) as i32,
        i8::MIN => bits.take(8) as i32 - 256,
        level => i32::from(level),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plane() -> Plane {
        Plane { samples: (0..32 * 32).map(|at| (at % 32 * 2 + at / 32 * 4) as u8).collect(), stride: 32, rows: 32 }
    }

    #[test]
    fn a_prediction_between_two_samples_is_their_mean() {
        let mut out = [0; MACROBLOCK * MACROBLOCK];
        let plane = plane();
        plane.fetch((8, 8), CHROMA, &mut out);
        assert_eq!(out[0], 4 * 2 + 4 * 4);
        plane.fetch((9, 8), CHROMA, &mut out);
        assert_eq!(out[0], 4 * 2 + 1 + 4 * 4);
        plane.fetch((8, 9), CHROMA, &mut out);
        assert_eq!(out[0], 4 * 2 + 4 * 4 + 2);
        plane.fetch((9, 9), CHROMA, &mut out);
        assert_eq!(out[0], 4 * 2 + 1 + 4 * 4 + 2);
    }

    /// A vector that points off the picture, which only a damaged stream has, reads its edge.
    #[test]
    fn a_prediction_off_the_picture_is_its_edge() {
        let mut out = [7; MACROBLOCK * MACROBLOCK];
        let plane = plane();
        plane.fetch((-200, -200), MACROBLOCK, &mut out);
        assert_eq!(out, [0; MACROBLOCK * MACROBLOCK]);
        plane.fetch((1000, 1000), MACROBLOCK, &mut out);
        assert_eq!(out, [plane.samples[32 * 32 - 1]; MACROBLOCK * MACROBLOCK]);
    }

    #[test]
    fn a_vector_wraps_round_its_reach() {
        let one_more = [0b0100_0000];
        assert_eq!(vector_part(&mut BitReader::new(&one_more), 15, 0), Ok(-16));
        let one_less = [0b0110_0000];
        assert_eq!(vector_part(&mut BitReader::new(&one_less), -16, 0), Ok(15));
        assert_eq!(vector_part(&mut BitReader::new(&[0x80]), 5, 0), Ok(5));
        assert_eq!(vector_part(&mut BitReader::new(&[0]), 5, 0), Err(Damaged));
    }

    #[test]
    fn a_scaled_coefficient_is_odd_and_in_range() {
        assert_eq!([0, 4, -4, 5, 9000, -9000].map(settled), [0, 3, -3, 5, 2047, -2048]);
    }
}
