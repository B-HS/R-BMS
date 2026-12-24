//! Reading a stream of bytes a few bits at a time, the highest bit of a byte first.

/// A place in a run of bytes, to the bit. Past the end it reads zeros, which is no code of any table,
/// so a stream that was cut short ends in a code that cannot be read and never in a panic.
#[derive(Debug, Clone)]
pub(super) struct BitReader<'a> {
    bytes: &'a [u8],
    /// How many bits have been read.
    at: usize,
}

/// The most bits one read takes.
const WIDEST_READ: u32 = 24;

const BYTE_BITS: usize = 8;

impl<'a> BitReader<'a> {
    pub(super) fn new(bytes: &'a [u8]) -> BitReader<'a> {
        BitReader { bytes, at: 0 }
    }

    /// The next `count` bits, left where they are.
    pub(super) fn peek(&self, count: u32) -> u32 {
        debug_assert!(count <= WIDEST_READ);
        let byte = self.at / BYTE_BITS;
        let word = match self.bytes.get(byte..byte + size_of::<u32>()) {
            Some(four) => u32::from_be_bytes([four[0], four[1], four[2], four[3]]),
            None => (0..size_of::<u32>()).fold(0, |word, next| (word << BYTE_BITS) | u32::from(self.bytes.get(byte + next).copied().unwrap_or_default())),
        };
        let from_here = word << (self.at % BYTE_BITS);
        if count == 0 { 0 } else { from_here >> (u32::BITS - count) }
    }

    pub(super) fn skip(&mut self, count: u32) {
        self.at += count as usize;
    }

    pub(super) fn take(&mut self, count: u32) -> u32 {
        let value = self.peek(count);
        self.skip(count);
        value
    }

    pub(super) fn flag(&mut self) -> bool {
        self.take(1) == 1
    }

    /// Whether every bit has been read.
    pub(super) fn is_spent(&self) -> bool {
        self.at >= self.bytes.len() * BYTE_BITS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_are_read_from_the_highest_and_run_out_as_zeros() {
        let mut bits = BitReader::new(&[0b1010_0101, 0b1100_0011]);
        assert_eq!((bits.take(3), bits.peek(7)), (0b101, 0b0010111));
        assert_eq!(bits.take(9), 0b0_0101_1100);
        assert!(!bits.is_spent());
        assert_eq!(bits.take(8), 0b0011_0000);
        assert!(bits.is_spent());
        assert_eq!((bits.take(24), bits.take(0)), (0, 0));
    }
}
