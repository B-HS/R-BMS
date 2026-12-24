//! The code tables of MPEG-1 video (ISO/IEC 11172-2, annex B), written the way the standard prints
//! them, and the lookup they are read through.

use std::sync::LazyLock;

use super::bits::BitReader;

/// The bits of the longest code of any table.
const LONGEST_CODE: u32 = 16;

/// The zigzag order the coefficients of a block are sent in: the place in the block, row by row, of
/// each in turn.
pub(super) const ZIGZAG: [u8; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29,
    22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// The weights of an intra block for a stream that sends none, row by row.
pub(super) const DEFAULT_INTRA_WEIGHTS: [u8; 64] = [
    8, 16, 19, 22, 26, 27, 29, 34, 16, 16, 22, 24, 27, 29, 34, 37, 19, 22, 26, 27, 29, 34, 34, 38, 22, 22, 26, 27, 29, 34, 37, 40, 22, 26, 27, 29, 32, 35, 40,
    48, 26, 27, 29, 32, 35, 40, 48, 58, 26, 27, 29, 34, 38, 46, 56, 69, 27, 29, 35, 38, 46, 56, 69, 83,
];

/// The weight of every coefficient of a predicted block for a stream that sends none.
pub(super) const DEFAULT_PREDICTED_WEIGHT: u8 = 16;

/// A table of variable-length codes, looked up by the next [`Codes::width`] bits of the stream.
pub(super) struct Codes<T> {
    width: u32,
    /// For every value of those bits, what the code they start with means and how long it is.
    entries: Vec<Option<(T, u8)>>,
}

impl<T: Copy> Codes<T> {
    fn new(codes: &[(&str, T)]) -> Codes<T> {
        let width = codes.iter().map(|(code, _)| code.len() as u32).max().unwrap_or_default().min(LONGEST_CODE);
        let mut entries = vec![None; 1 << width];
        for (code, meaning) in codes {
            let value = code.bytes().fold(0usize, |value, bit| (value << 1) | usize::from(bit == b'1'));
            let spare = width - code.len() as u32;
            entries[value << spare..(value + 1) << spare].fill(Some((*meaning, code.len() as u8)));
        }
        Codes { width, entries }
    }

    /// Reads one code, or answers `None` for bits that are none.
    pub(super) fn read(&self, bits: &mut BitReader<'_>) -> Option<T> {
        let (meaning, length) = self.entries[bits.peek(self.width) as usize]?;
        bits.skip(u32::from(length));
        Some(meaning)
    }
}

/// What stands where a macroblock's distance from the one before it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Increment {
    By(u8),
    /// Thirty-three more, and another code follows.
    Escape,
    /// Nothing, and another code follows.
    Stuffing,
}

/// The distance of a macroblock from the one before it (table B.1).
pub(super) static INCREMENTS: LazyLock<Codes<Increment>> = LazyLock::new(|| {
    const CODES: [&str; 33] = [
        "1",
        "011",
        "010",
        "0011",
        "0010",
        "00011",
        "00010",
        "0000111",
        "0000110",
        "00001011",
        "00001010",
        "00001001",
        "00001000",
        "00000111",
        "00000110",
        "0000010111",
        "0000010110",
        "0000010101",
        "0000010100",
        "0000010011",
        "0000010010",
        "00000100011",
        "00000100010",
        "00000100001",
        "00000100000",
        "00000011111",
        "00000011110",
        "00000011101",
        "00000011100",
        "00000011011",
        "00000011010",
        "00000011001",
        "00000011000",
    ];
    let mut codes: Vec<(&str, Increment)> = CODES.into_iter().zip(1..).map(|(code, by)| (code, Increment::By(by))).collect();
    codes.extend([("00000001000", Increment::Escape), ("00000001111", Increment::Stuffing)]);
    Codes::new(&codes)
});

/// What a macroblock carries, as its type says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Carries {
    pub(super) quantiser: bool,
    pub(super) forward: bool,
    pub(super) backward: bool,
    pub(super) pattern: bool,
    pub(super) intra: bool,
}

/// The type of a macroblock written as the letters of what it carries: `q`, `f`, `b`, `p` and `i`.
fn carries(letters: &str) -> Carries {
    let has = |letter| letters.contains(letter);
    Carries { quantiser: has('q'), forward: has('f'), backward: has('b'), pattern: has('p'), intra: has('i') }
}

fn macroblock_types(codes: &[(&str, &str)]) -> Codes<Carries> {
    let codes: Vec<(&str, Carries)> = codes.iter().map(|(code, letters)| (*code, carries(letters))).collect();
    Codes::new(&codes)
}

/// The macroblock types of an I picture (table B.2a).
pub(super) static INTRA_TYPES: LazyLock<Codes<Carries>> = LazyLock::new(|| macroblock_types(&[("1", "i"), ("01", "qi")]));

/// The macroblock types of a P picture (table B.2b).
pub(super) static PREDICTED_TYPES: LazyLock<Codes<Carries>> =
    LazyLock::new(|| macroblock_types(&[("1", "fp"), ("01", "p"), ("001", "f"), ("00011", "i"), ("00010", "qfp"), ("00001", "qp"), ("000001", "qi")]));

/// The macroblock types of a B picture (table B.2c).
pub(super) static BIDIRECTIONAL_TYPES: LazyLock<Codes<Carries>> = LazyLock::new(|| {
    macroblock_types(&[
        ("10", "fb"),
        ("11", "fbp"),
        ("010", "b"),
        ("011", "bp"),
        ("0010", "f"),
        ("0011", "fp"),
        ("00011", "i"),
        ("00010", "qfbp"),
        ("000011", "qfp"),
        ("000010", "qbp"),
        ("000001", "qi"),
    ])
});

/// Which of a macroblock's six blocks are sent, the first luma block in the highest bit
/// (table B.3).
pub(super) static BLOCK_PATTERNS: LazyLock<Codes<u8>> = LazyLock::new(|| {
    Codes::new(&[
        ("111", 60),
        ("1101", 4),
        ("1100", 8),
        ("1011", 16),
        ("1010", 32),
        ("10011", 12),
        ("10010", 48),
        ("10001", 20),
        ("10000", 40),
        ("01111", 28),
        ("01110", 44),
        ("01101", 52),
        ("01100", 56),
        ("01011", 1),
        ("01010", 61),
        ("01001", 2),
        ("01000", 62),
        ("001111", 24),
        ("001110", 36),
        ("001101", 3),
        ("001100", 63),
        ("0010111", 5),
        ("0010110", 9),
        ("0010101", 17),
        ("0010100", 33),
        ("0010011", 6),
        ("0010010", 10),
        ("0010001", 18),
        ("0010000", 34),
        ("00011111", 7),
        ("00011110", 11),
        ("00011101", 19),
        ("00011100", 35),
        ("00011011", 13),
        ("00011010", 49),
        ("00011001", 21),
        ("00011000", 41),
        ("00010111", 14),
        ("00010110", 50),
        ("00010101", 22),
        ("00010100", 42),
        ("00010011", 15),
        ("00010010", 51),
        ("00010001", 23),
        ("00010000", 43),
        ("00001111", 25),
        ("00001110", 37),
        ("00001101", 26),
        ("00001100", 38),
        ("00001011", 29),
        ("00001010", 45),
        ("00001001", 53),
        ("00001000", 57),
        ("00000111", 30),
        ("00000110", 46),
        ("00000101", 54),
        ("00000100", 58),
        ("000000111", 31),
        ("000000110", 47),
        ("000000101", 55),
        ("000000100", 59),
        ("000000011", 27),
        ("000000010", 39),
    ])
});

/// How far a motion vector is from the one before it (table B.4), without its sign, which follows
/// as a bit when it is not zero.
pub(super) static MOTION_CODES: LazyLock<Codes<u8>> = LazyLock::new(|| {
    Codes::new(&[
        ("1", 0),
        ("01", 1),
        ("001", 2),
        ("0001", 3),
        ("000011", 4),
        ("0000101", 5),
        ("0000100", 6),
        ("0000011", 7),
        ("000001011", 8),
        ("000001010", 9),
        ("000001001", 10),
        ("0000010001", 11),
        ("0000010000", 12),
        ("0000001111", 13),
        ("0000001110", 14),
        ("0000001101", 15),
        ("0000001100", 16),
    ])
});

/// How many bits the change of a luma block's first coefficient takes (table B.5a).
pub(super) static LUMA_DC_SIZES: LazyLock<Codes<u8>> =
    LazyLock::new(|| Codes::new(&[("100", 0), ("00", 1), ("01", 2), ("101", 3), ("110", 4), ("1110", 5), ("11110", 6), ("111110", 7), ("1111110", 8)]));

/// How many bits the change of a chroma block's first coefficient takes (table B.5b).
pub(super) static CHROMA_DC_SIZES: LazyLock<Codes<u8>> =
    LazyLock::new(|| Codes::new(&[("00", 0), ("01", 1), ("10", 2), ("110", 3), ("1110", 4), ("11110", 5), ("111110", 6), ("1111110", 7), ("11111110", 8)]));

/// One step through a block's coefficients.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Coefficient {
    /// So many zeros, and then this level, whose sign follows as a bit.
    Run {
        zeros: u8,
        level: u8,
    },
    /// The zeros and the level follow as numbers.
    Escape,
    End,
}

/// The coefficients of a block after its first (tables B.5c to B.5f): the zeros, the level, and the
/// code without its sign.
const RUNS: [(u8, u8, &str); 111] = [
    (0, 1, "11"),
    (1, 1, "011"),
    (0, 2, "0100"),
    (2, 1, "0101"),
    (0, 3, "00101"),
    (3, 1, "00111"),
    (4, 1, "00110"),
    (1, 2, "000110"),
    (5, 1, "000111"),
    (6, 1, "000101"),
    (7, 1, "000100"),
    (0, 4, "0000110"),
    (2, 2, "0000100"),
    (8, 1, "0000111"),
    (9, 1, "0000101"),
    (0, 5, "00100110"),
    (0, 6, "00100001"),
    (1, 3, "00100101"),
    (3, 2, "00100100"),
    (10, 1, "00100111"),
    (11, 1, "00100011"),
    (12, 1, "00100010"),
    (13, 1, "00100000"),
    (0, 7, "0000001010"),
    (1, 4, "0000001100"),
    (2, 3, "0000001011"),
    (4, 2, "0000001111"),
    (5, 2, "0000001001"),
    (14, 1, "0000001110"),
    (15, 1, "0000001101"),
    (16, 1, "0000001000"),
    (0, 8, "000000011101"),
    (0, 9, "000000011000"),
    (0, 10, "000000010011"),
    (0, 11, "000000010000"),
    (1, 5, "000000011011"),
    (2, 4, "000000010100"),
    (3, 3, "000000011100"),
    (4, 3, "000000010010"),
    (6, 2, "000000011110"),
    (7, 2, "000000010101"),
    (8, 2, "000000010001"),
    (17, 1, "000000011111"),
    (18, 1, "000000011010"),
    (19, 1, "000000011001"),
    (20, 1, "000000010111"),
    (21, 1, "000000010110"),
    (0, 12, "0000000011010"),
    (0, 13, "0000000011001"),
    (0, 14, "0000000011000"),
    (0, 15, "0000000010111"),
    (1, 6, "0000000010110"),
    (1, 7, "0000000010101"),
    (2, 5, "0000000010100"),
    (3, 4, "0000000010011"),
    (5, 3, "0000000010010"),
    (9, 2, "0000000010001"),
    (10, 2, "0000000010000"),
    (22, 1, "0000000011111"),
    (23, 1, "0000000011110"),
    (24, 1, "0000000011101"),
    (25, 1, "0000000011100"),
    (26, 1, "0000000011011"),
    (0, 16, "00000000011111"),
    (0, 17, "00000000011110"),
    (0, 18, "00000000011101"),
    (0, 19, "00000000011100"),
    (0, 20, "00000000011011"),
    (0, 21, "00000000011010"),
    (0, 22, "00000000011001"),
    (0, 23, "00000000011000"),
    (0, 24, "00000000010111"),
    (0, 25, "00000000010110"),
    (0, 26, "00000000010101"),
    (0, 27, "00000000010100"),
    (0, 28, "00000000010011"),
    (0, 29, "00000000010010"),
    (0, 30, "00000000010001"),
    (0, 31, "00000000010000"),
    (0, 32, "000000000011000"),
    (0, 33, "000000000010111"),
    (0, 34, "000000000010110"),
    (0, 35, "000000000010101"),
    (0, 36, "000000000010100"),
    (0, 37, "000000000010011"),
    (0, 38, "000000000010010"),
    (0, 39, "000000000010001"),
    (0, 40, "000000000010000"),
    (1, 8, "000000000011111"),
    (1, 9, "000000000011110"),
    (1, 10, "000000000011101"),
    (1, 11, "000000000011100"),
    (1, 12, "000000000011011"),
    (1, 13, "000000000011010"),
    (1, 14, "000000000011001"),
    (1, 15, "0000000000010011"),
    (1, 16, "0000000000010010"),
    (1, 17, "0000000000010001"),
    (1, 18, "0000000000010000"),
    (6, 3, "0000000000010100"),
    (11, 2, "0000000000011010"),
    (12, 2, "0000000000011001"),
    (13, 2, "0000000000011000"),
    (14, 2, "0000000000010111"),
    (15, 2, "0000000000010110"),
    (16, 2, "0000000000010101"),
    (27, 1, "0000000000011111"),
    (28, 1, "0000000000011110"),
    (29, 1, "0000000000011101"),
    (30, 1, "0000000000011100"),
    (31, 1, "0000000000011011"),
];

/// The steps through a block after its first coefficient. The first coefficient of a predicted block
/// has a shorter code for the commonest step, which its reader takes itself.
pub(super) static COEFFICIENTS: LazyLock<Codes<Coefficient>> = LazyLock::new(|| {
    let mut codes: Vec<(&str, Coefficient)> = RUNS.iter().map(|(zeros, level, code)| (*code, Coefficient::Run { zeros: *zeros, level: *level })).collect();
    codes.extend([("10", Coefficient::End), ("000001", Coefficient::Escape)]);
    Codes::new(&codes)
});

#[cfg(test)]
mod tests {
    use super::*;

    /// How many of a table's lookups no code covers. A code that began another would have written
    /// over some of its lookups, so the lengths of the codes would no longer add up.
    fn uncovered<T: Copy>(codes: &Codes<T>, count: usize) -> usize {
        let mut seen = 0;
        let mut at = 0;
        while at < codes.entries.len() {
            match codes.entries[at] {
                Some((_, length)) => {
                    seen += 1;
                    at += 1 << (codes.width - u32::from(length));
                }
                None => at += 1,
            }
        }
        assert_eq!(seen, count, "a code begins another");
        codes.entries.iter().filter(|entry| entry.is_none()).count()
    }

    #[test]
    fn no_code_begins_another() {
        assert_eq!(uncovered(&LUMA_DC_SIZES, 9), 1);
        assert_eq!(uncovered(&CHROMA_DC_SIZES, 9), 1);
        uncovered(&INCREMENTS, 35);
        uncovered(&INTRA_TYPES, 2);
        uncovered(&PREDICTED_TYPES, 7);
        uncovered(&BIDIRECTIONAL_TYPES, 11);
        uncovered(&BLOCK_PATTERNS, 63);
        uncovered(&MOTION_CODES, 17);
        uncovered(&COEFFICIENTS, RUNS.len() + 2);
    }

    #[test]
    fn every_block_pattern_and_every_place_of_a_block_is_there_once() {
        let mut patterns: Vec<u8> = BLOCK_PATTERNS.entries.iter().flatten().map(|(pattern, _)| *pattern).collect();
        patterns.sort_unstable();
        patterns.dedup();
        assert_eq!(patterns, (1..=63).collect::<Vec<u8>>());
        let mut places = ZIGZAG;
        places.sort_unstable();
        assert!(places.iter().copied().eq(0..64));
    }
}
