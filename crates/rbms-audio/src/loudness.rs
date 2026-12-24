//! How loud a set of sounds is once they are mixed, worked out without mixing them.
//!
//! The figure is the integrated loudness of ITU-R BS.1770-4 in LUFS: the sound is weighted by how loud
//! an ear hears each part of the spectrum, its energy is taken over blocks of 400 ms that begin every
//! 100 ms, and the quiet blocks are left out of the mean. A chart has thousands of sounds on top of each
//! other, and mixing the whole of it to measure it would take seconds. So each sound is weighted once,
//! where it was decoded, and kept as its energy in every 100 ms ([`SoundEnergy`]); the mix is then a sum
//! of those at the moments the sounds begin. Energies add when sounds have nothing to do with each other,
//! which the notes of a song nearly are, and that is close enough to set a volume by.

use std::collections::HashMap;
use std::f64::consts::{FRAC_1_SQRT_2, PI};

use crate::DecodedAudio;

/// How long one step of a sound's energy is, and how many of them a block is.
const STEP_US: i64 = 100_000;
const STEPS_PER_SECOND: u32 = 10;
const STEPS_PER_BLOCK: usize = 4;

/// Blocks quieter than this are silence, and blocks this much quieter than the rest are left out.
const SILENCE_LUFS: f64 = -70.0;
const QUIET_BY_LU: f64 = 10.0;

/// What the standard adds so a full-scale tone of 997 Hz in one channel reads as -3.01 LUFS.
const LOUDNESS_OFFSET: f64 = -0.691;

/// The two filters of the weighting as the analogue ones they are: a shelf that lifts the treble as a head
/// does, and a high pass that takes the deep bass away. The standard prints them for 48 kHz alone.
const SHELF_HZ: f64 = 1681.974450955533;
const SHELF_DB: f64 = 3.999843853973347;
const SHELF_Q: f64 = 0.7071752369554196;
const SHELF_BAND_EXPONENT: f64 = 0.4996667741545416;
const HIGH_PASS_HZ: f64 = 38.13547087602444;
const HIGH_PASS_Q: f64 = 0.5003270373238773;

const DB_PER_DECADE: f64 = 20.0;
const DB_PER_POWER_DECADE: f64 = 10.0;

/// What is left of a filter after a sound has ended is dropped under this: numbers near the smallest there
/// is are many times slower to multiply.
const FILTER_REST: f64 = 1e-20;

/// One second-order filter, and what it holds of the samples before.
#[derive(Clone, Copy)]
struct Filter {
    b: [f64; 3],
    a: [f64; 2],
    held: [f64; 2],
}

impl Filter {
    fn shelf(rate: f64) -> Filter {
        let k = (PI * SHELF_HZ / rate).tan();
        let high = 10f64.powf(SHELF_DB / DB_PER_DECADE);
        let band = high.powf(SHELF_BAND_EXPONENT);
        let whole = 1.0 + k / SHELF_Q + k * k;
        Filter {
            b: [(high + band * k / SHELF_Q + k * k) / whole, 2.0 * (k * k - high) / whole, (high - band * k / SHELF_Q + k * k) / whole],
            a: [2.0 * (k * k - 1.0) / whole, (1.0 - k / SHELF_Q + k * k) / whole],
            held: [0.0; 2],
        }
    }

    fn high_pass(rate: f64) -> Filter {
        let k = (PI * HIGH_PASS_HZ / rate).tan();
        let whole = 1.0 + k / HIGH_PASS_Q + k * k;
        Filter { b: [1.0, -2.0, 1.0], a: [2.0 * (k * k - 1.0) / whole, (1.0 - k / HIGH_PASS_Q + k * k) / whole], held: [0.0; 2] }
    }

    fn pass(&mut self, sample: f64) -> f64 {
        let out = self.b[0] * sample + self.held[0];
        self.held = [self.b[1] * sample - self.a[0] * out + self.held[1], self.b[2] * sample - self.a[1] * out];
        out
    }

    fn rest(&mut self) {
        self.held = self.held.map(|held| if held.abs() < FILTER_REST { 0.0 } else { held });
    }
}

/// The weighted energy of one sound in every 100 ms of it, as the mixer sounds it at unity gain in the
/// middle: a sound of one channel goes to both sides, and either way each side is 3 dB down.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundEnergy {
    steps: Vec<f32>,
}

impl SoundEnergy {
    pub fn of(audio: &DecodedAudio) -> SoundEnergy {
        let channels = usize::from(audio.channels).max(1);
        let rate = f64::from(audio.rate.max(1));
        let step = (audio.rate / STEPS_PER_SECOND).max(1) as usize;
        let heard = channels.min(2);
        let mut steps = vec![0.0f64; audio.samples.len().div_ceil(channels).div_ceil(step)];
        for channel in 0..heard {
            let (mut shelf, mut high_pass) = (Filter::shelf(rate), Filter::high_pass(rate));
            for (energy, samples) in steps.iter_mut().zip(audio.samples.chunks(step * channels)) {
                let weighted = samples.iter().skip(channel).step_by(channels).map(|sample| high_pass.pass(shelf.pass(f64::from(*sample))));
                *energy += weighted.map(|sample| sample * sample).sum::<f64>();
                shelf.rest();
                high_pass.rest();
            }
        }
        let per_side = FRAC_1_SQRT_2 * FRAC_1_SQRT_2;
        let sides = 2.0 / heard as f64;
        SoundEnergy { steps: steps.into_iter().map(|energy| (energy * per_side * sides / step as f64) as f32).collect() }
    }
}

/// How loud `plays` are together, in LUFS: each the moment a sound begins, in microseconds from the start
/// of the song, and which sound. A sound that begins again cuts itself off, as the mixer has it. `None`
/// when nothing is heard.
pub fn mixed_loudness(plays: &[(i64, u32)], sounds: &HashMap<u32, SoundEnergy>) -> Option<f32> {
    let mut plays = plays.to_vec();
    plays.sort_unstable();
    let first = plays.first()?.0;
    let mut mix: Vec<f64> = Vec::new();
    let mut begins_again: HashMap<u32, i64> = HashMap::new();
    for (at, id) in plays.into_iter().rev() {
        let lasts = begins_again.insert(id, at).map_or(i64::MAX, |next| next - at);
        let Some(sound) = sounds.get(&id) else {
            continue;
        };
        let from = ((at - first + STEP_US / 2) / STEP_US) as usize;
        if mix.len() < from + sound.steps.len() {
            mix.resize(from + sound.steps.len(), 0.0);
        }
        for (place, energy) in sound.steps.iter().enumerate() {
            let left = lasts - place as i64 * STEP_US;
            if left <= 0 {
                break;
            }
            mix[from + place] += f64::from(*energy) * (left.min(STEP_US) as f64 / STEP_US as f64);
        }
    }
    integrated(&mix)
}

/// The loudness of a mix whose energy in every 100 ms is `steps`.
fn integrated(steps: &[f64]) -> Option<f32> {
    let lufs = |energy: f64| LOUDNESS_OFFSET + DB_PER_POWER_DECADE * energy.log10();
    let mean = |blocks: &[f64]| blocks.iter().sum::<f64>() / blocks.len().max(1) as f64;
    let blocks = steps.windows(STEPS_PER_BLOCK).map(mean);
    let heard: Vec<f64> = blocks.filter(|energy| lufs(*energy) > SILENCE_LUFS).collect();
    let floor = lufs(mean(&heard)) - QUIET_BY_LU;
    let loud: Vec<f64> = heard.into_iter().filter(|energy| lufs(*energy) > floor).collect();
    (!loud.is_empty()).then(|| lufs(mean(&loud)) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Bus, Command, Mixer, SampleData};
    use std::sync::Arc;

    const TONE_HZ: f64 = 997.0;

    fn tone(rate: u32, channels: u16, seconds: f64, level: f64) -> DecodedAudio {
        let frames = (f64::from(rate) * seconds) as usize;
        let samples: Vec<f32> = (0..frames)
            .flat_map(|frame| {
                let sample = (level * (2.0 * PI * TONE_HZ * frame as f64 / f64::from(rate)).sin()) as f32;
                std::iter::repeat_n(sample, usize::from(channels))
            })
            .collect();
        DecodedAudio { samples: samples.into(), channels, rate }
    }

    fn loudness(audio: &DecodedAudio) -> f32 {
        mixed_loudness(&[(0, 1)], &HashMap::from([(1, SoundEnergy::of(audio))])).expect("a tone is heard")
    }

    /// The reference tone of the standard: a full-scale 997 Hz sine in one channel is -3.01 LUFS, and so is
    /// one the mixer sends to both sides 3 dB down.
    #[test]
    fn the_reference_tone_reads_as_the_standard_says_at_every_rate() {
        for rate in [22_050, 32_000, 44_100, 48_000, 96_000] {
            for channels in [1, 2] {
                let read = loudness(&tone(rate, channels, 5.0, 1.0));
                assert!((read + 3.01).abs() < 0.05, "{rate} Hz, {channels} channels: {read}");
            }
        }
    }

    #[test]
    fn half_the_level_is_six_decibels_down() {
        let (full, half) = (loudness(&tone(44_100, 2, 3.0, 0.8)), loudness(&tone(44_100, 2, 3.0, 0.4)));
        assert!((full - half - 6.02).abs() < 0.05, "{full} {half}");
    }

    /// The standard's filter leaves deep bass and lifts treble, so a figure that ignored it is caught here.
    #[test]
    fn the_coefficients_at_48_khz_are_the_ones_the_standard_prints() {
        let (shelf, high_pass) = (Filter::shelf(48_000.0), Filter::high_pass(48_000.0));
        let near = |have: &[f64], want: &[f64]| have.iter().zip(want).all(|(have, want)| (have - want).abs() < 1e-6);
        assert!(near(&shelf.b, &[1.53512485958697, -2.69169618940638, 1.19839281085285]) && near(&shelf.a, &[-1.69065929318241, 0.73248077421585]));
        assert!(near(&high_pass.a, &[-1.99004745483398, 0.99007225036621]));
    }

    #[test]
    fn silence_and_the_quiet_part_of_a_song_do_not_count() {
        let sounds = HashMap::from([(1, SoundEnergy::of(&tone(44_100, 2, 4.0, 0.5))), (2, SoundEnergy::of(&tone(44_100, 2, 30.0, 0.01)))]);
        let alone = mixed_loudness(&[(0, 1)], &sounds).expect("heard");
        let with_a_quiet_half = mixed_loudness(&[(0, 1), (10_000_000, 2)], &sounds).expect("heard");
        assert!((alone - with_a_quiet_half).abs() < 0.6, "{alone} {with_a_quiet_half}");
        assert_eq!(mixed_loudness(&[], &sounds), None);
        assert_eq!(mixed_loudness(&[(0, 9)], &sounds), None, "a sound that could not be read is not heard");
        let still = DecodedAudio { samples: vec![0.0; 44_100].into(), channels: 1, rate: 44_100 };
        assert_eq!(mixed_loudness(&[(0, 1)], &HashMap::from([(1, SoundEnergy::of(&still))])), None);
    }

    /// What is worked out from the parts is what the mixer's own output measures: sounds on top of each
    /// other, sounds that cut themselves off, one and two channels, and rates that are not the output's.
    #[test]
    fn the_sum_of_the_parts_is_what_the_mixer_puts_out() {
        const OUT_RATE: u32 = 48_000;
        const BUFFER_FRAMES: usize = 480;
        let mut state = 0x2545_F491u32;
        let mut dull = 0.0;
        let mut noise = move || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            dull += 0.1 * (f64::from(state) / f64::from(u32::MAX) * 2.0 - 1.0 - dull);
            dull
        };
        let sounds: Vec<DecodedAudio> = (0..6)
            .map(|sound: u16| {
                let (rate, channels) = (if sound.is_multiple_of(2) { 44_100 } else { 48_000 }, 1 + sound % 2);
                let frames = rate as usize * (1 + usize::from(sound)) / 4;
                let samples: Vec<f32> = (0..frames * usize::from(channels))
                    .map(|at| (0.4 * noise() * (-4.0 * (at / usize::from(channels)) as f64 / frames as f64).exp()) as f32)
                    .collect();
                DecodedAudio { samples: samples.into(), channels, rate }
            })
            .collect();
        let plays: Vec<(i64, u32)> = (0..160).map(|at| (at * 125_000, (at * 7 % 6) as u32)).collect();

        let mut mixer = Mixer::new(OUT_RATE, 2, 64);
        mixer.apply(Command::MasterGain(1.0));
        mixer.apply(Command::BusGain { bus: Bus::Key, gain: 1.0 });
        let mut mixed: Vec<f32> = vec![0.0; BUFFER_FRAMES * 2 * 10];
        mixer.mix(&mut mixed);
        let song_begins = mixer.clock_frames();
        mixed.clear();
        for (at, id) in &plays {
            let audio = &sounds[*id as usize];
            mixer.apply(Command::Play {
                sample: Arc::new(SampleData { pcm: audio.samples.clone(), channels: audio.channels, rate: audio.rate }),
                gain: 1.0,
                pan: 0.0,
                pitch: 1.0,
                key: *id,
                at_frame: song_begins + *at as u64 * u64::from(OUT_RATE) / 1_000_000,
                bus: Bus::Key,
            });
            let next = song_begins + (*at as u64 + 125_000) * u64::from(OUT_RATE) / 1_000_000;
            while mixer.clock_frames() + (BUFFER_FRAMES as u64) < next {
                let from = mixed.len();
                mixed.resize(from + BUFFER_FRAMES * 2, 0.0);
                mixer.mix(&mut mixed[from..]);
            }
        }
        let mixed = DecodedAudio { samples: mixed.into(), channels: 2, rate: OUT_RATE };
        let heard = loudness(&mixed) + 3.01;
        let worked_out = mixed_loudness(&plays, &sounds.iter().enumerate().map(|(id, audio)| (id as u32, SoundEnergy::of(audio))).collect()).expect("heard");
        assert!((heard - worked_out).abs() < 0.5, "mixed {heard}, worked out {worked_out}");
    }
}
