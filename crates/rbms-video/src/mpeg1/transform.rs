//! The inverse transform that turns a block's sixty-four coefficients back into differences or
//! pixels: the usual factoring of the eight-point inverse cosine transform into twelve
//! multiplications (Loeffler, Ligtenberg and Moschytz, 1989), done on the columns and then on the
//! rows in whole numbers.

/// The side of a block.
pub(super) const EDGE: usize = 8;

/// How many values a block has.
pub(super) const BLOCK: usize = EDGE * EDGE;

/// The fraction bits of the multipliers, and the extra ones kept between the two passes.
const MULTIPLIER_BITS: u32 = 13;
const PASS_BITS: u32 = 2;

/// The bits the two passes scale a value up by between them: eight, the square of the root of eight
/// each leaves in.
const GAIN_BITS: u32 = 3;

/// The farthest a value goes between the passes. No picture comes near it; a damaged one that did
/// would run out of the thirty-two bits the second pass has.
const BETWEEN_LIMIT: i32 = 1 << 14;

/// `value` as a multiplier.
const fn fixed(value: f64) -> i32 {
    (value * (1 << MULTIPLIER_BITS) as f64 + 0.5) as i32
}

const F_0_298631336: i32 = fixed(0.298631336);
const F_0_390180644: i32 = fixed(0.390180644);
const F_0_541196100: i32 = fixed(0.541196100);
const F_0_765366865: i32 = fixed(0.765366865);
const F_0_899976223: i32 = fixed(0.899976223);
const F_1_175875602: i32 = fixed(1.175875602);
const F_1_501321110: i32 = fixed(1.501321110);
const F_1_847759065: i32 = fixed(1.847759065);
const F_1_961570560: i32 = fixed(1.961570560);
const F_2_053119869: i32 = fixed(2.053119869);
const F_2_562915447: i32 = fixed(2.562915447);
const F_3_072711026: i32 = fixed(3.072711026);

/// Eight coefficients transformed, each scaled up by [`MULTIPLIER_BITS`].
#[inline(always)]
fn eight(v: [i32; EDGE]) -> [i32; EDGE] {
    let shared = (v[2] + v[6]) * F_0_541196100;
    let low = shared - v[6] * F_1_847759065;
    let high = shared + v[2] * F_0_765366865;
    let (sum, difference) = ((v[0] + v[4]) << MULTIPLIER_BITS, (v[0] - v[4]) << MULTIPLIER_BITS);
    let even = [sum + high, difference + low, difference - low, sum - high];

    let (outer, inner) = (-(v[7] + v[1]) * F_0_899976223, -(v[5] + v[3]) * F_2_562915447);
    let turned = (v[7] + v[3] + v[5] + v[1]) * F_1_175875602;
    let (left, right) = (turned - (v[7] + v[3]) * F_1_961570560, turned - (v[5] + v[1]) * F_0_390180644);
    let odd =
        [v[1] * F_1_501321110 + outer + right, v[3] * F_3_072711026 + inner + left, v[5] * F_2_053119869 + inner + right, v[7] * F_0_298631336 + outer + left];
    [even[0] + odd[0], even[1] + odd[1], even[2] + odd[2], even[3] + odd[3], even[3] - odd[3], even[2] - odd[2], even[1] - odd[1], even[0] - odd[0]]
}

/// `value` with its lowest `bits` rounded off.
#[inline(always)]
fn rounded(value: i32, bits: u32) -> i32 {
    (value + (1 << (bits - 1))) >> bits
}

/// Turns `block`'s coefficients, row by row, into the values they stand for, in place.
pub(super) fn inverse(block: &mut [i32; BLOCK]) {
    for column in 0..EDGE {
        let out = eight(std::array::from_fn(|row| block[row * EDGE + column]));
        for (row, value) in out.into_iter().enumerate() {
            block[row * EDGE + column] = rounded(value, MULTIPLIER_BITS - PASS_BITS).clamp(-BETWEEN_LIMIT, BETWEEN_LIMIT);
        }
    }
    for row in block.chunks_exact_mut(EDGE) {
        let out = eight(std::array::from_fn(|column| row[column]));
        for (value, out) in row.iter_mut().zip(out) {
            *value = rounded(out, MULTIPLIER_BITS + PASS_BITS + GAIN_BITS);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The transform as its definition has it.
    fn defined(block: &[i32; BLOCK]) -> [f64; BLOCK] {
        let scale = |frequency: usize| if frequency == 0 { std::f64::consts::FRAC_1_SQRT_2 } else { 1.0 };
        let wave = |at: usize, frequency: usize| ((2 * at + 1) as f64 * frequency as f64 * std::f64::consts::PI / 16.0).cos();
        std::array::from_fn(|place| {
            let (y, x) = (place / EDGE, place % EDGE);
            let sum: f64 =
                (0..BLOCK).map(|k| (k / EDGE, k % EDGE)).map(|(v, u)| scale(u) * scale(v) * f64::from(block[v * EDGE + u]) * wave(x, u) * wave(y, v)).sum();
            sum / 4.0
        })
    }

    #[test]
    fn the_transform_is_within_one_of_its_definition() {
        let mut seed = 0x2545_f491_u32;
        for _ in 0..200 {
            let mut block: [i32; BLOCK] = std::array::from_fn(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 24) as i32 - 128
            });
            let wanted = defined(&block);
            inverse(&mut block);
            assert!(block.iter().zip(wanted).all(|(got, wanted)| (f64::from(*got) - wanted).abs() <= 1.0));
        }
    }

    /// Coefficients as large as they come, which only a damaged stream sends, overflow nothing.
    #[test]
    fn the_largest_coefficients_are_transformed() {
        for signs in 0..=u8::MAX {
            let mut block = std::array::from_fn(|at| if signs >> (at % EDGE) & 1 == 0 { 2047 } else { -2048 });
            inverse(&mut block);
        }
        inverse(&mut [-2048; BLOCK]);
    }

    #[test]
    fn a_lone_first_coefficient_is_flat() {
        let mut block = [0; BLOCK];
        block[0] = 80;
        inverse(&mut block);
        assert_eq!(block, [10; BLOCK]);
    }
}
