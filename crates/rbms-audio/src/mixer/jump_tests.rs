//! A jump in a chart's accompaniment: what was sounding is heard up to the frame of the jump, and
//! what is begun in its middle is there from it, however far ahead of the frame both were booked.

use std::sync::Arc;

use super::*;

const RATE: u32 = 48_000;
const KEY: u32 = 7;
const JUMP_AT: u64 = 4_800;
const BOOKED_AT: usize = 480;
/// Longer than either ramp of an envelope, at [`RATE`].
const RAMP: usize = 960;

/// A mono sample whose every frame says how far into it it is.
fn counting(frames: usize) -> Arc<SampleData> {
    let pcm: Vec<f32> = (0..frames).map(|frame| frame as f32 / frames as f32 * 0.5).collect();
    Arc::new(SampleData { pcm: pcm.into(), channels: 1, rate: RATE })
}

fn mixed(mixer: &mut Mixer, frames: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; frames];
    mixer.mix(&mut out);
    out
}

/// A mixer over a voice of `sample` on the accompaniment's bus, mixed as far as [`BOOKED_AT`].
fn sounding(sample: &Arc<SampleData>) -> Mixer {
    let mut mixer = Mixer::new(RATE, 1, 8);
    mixer.apply(Command::Play { sample: Arc::clone(sample), gain: 1.0, pan: 0.0, pitch: 1.0, key: KEY, at_frame: 0, bus: Bus::Bg });
    mixed(&mut mixer, BOOKED_AT);
    mixer
}

fn jump(mixer: &mut Mixer, sample: &Arc<SampleData>, from_frame: u64) {
    mixer.apply(Command::EndBusAt { bus: Bus::Bg, at_frame: JUMP_AT });
    mixer.apply(Command::PlayFrom { sample: Arc::clone(sample), gain: 1.0, pitch: 1.0, key: KEY, at_frame: JUMP_AT, bus: Bus::Bg, from_frame });
}

#[test]
fn the_same_sound_goes_on_to_the_jump_and_from_its_middle_after_it() {
    let sample = counting(48_000);
    let (mut plain, mut jumped) = (sounding(&sample), sounding(&sample));
    jump(&mut jumped, &sample, 0);
    let before = JUMP_AT as usize - BOOKED_AT;
    assert_eq!(mixed(&mut jumped, before), mixed(&mut plain, before), "the booking of the jump was heard before the jump");
    let mut fresh = sounding(&sample);
    let after = mixed(&mut jumped, RAMP * 2);
    let opening = mixed(&mut fresh, RAMP * 2 - BOOKED_AT);
    assert_eq!(after[RAMP..RAMP * 2], opening[RAMP - BOOKED_AT..], "after the jump the sample is as far along as the jump put it");
    assert_eq!(jumped.stats().active_voices, 1);
}

#[test]
fn a_sound_is_begun_as_far_into_its_sample_as_was_asked() {
    let sample = counting(48_000);
    let mut mixer = Mixer::new(RATE, 1, 8);
    mixer.apply(Command::PlayFrom { sample: Arc::clone(&sample), gain: 1.0, pitch: 1.0, key: KEY, at_frame: 0, bus: Bus::Bg, from_frame: 24_000 });
    let mut whole = sounding(&sample);
    mixed(&mut whole, 24_000 - BOOKED_AT);
    assert_eq!(mixed(&mut mixer, RAMP * 2)[RAMP..], mixed(&mut whole, RAMP * 2)[RAMP..]);
}

#[test]
fn a_jump_ends_what_began_before_it_on_its_own_bus_alone() {
    let sample = counting(48_000);
    let mut mixer = sounding(&sample);
    mixer.apply(Command::Play { sample: Arc::clone(&sample), gain: 1.0, pan: 0.0, pitch: 1.0, key: KEY + 1, at_frame: 0, bus: Bus::Key });
    mixer.apply(Command::Play { sample: Arc::clone(&sample), gain: 1.0, pan: 0.0, pitch: 1.0, key: KEY + 2, at_frame: JUMP_AT, bus: Bus::Bg });
    mixer.apply(Command::EndBusAt { bus: Bus::Bg, at_frame: JUMP_AT });
    mixed(&mut mixer, JUMP_AT as usize + RAMP - BOOKED_AT);
    assert_eq!(mixer.stats().active_voices, 2, "the key's sound and the one booked for the jump are left");
}
