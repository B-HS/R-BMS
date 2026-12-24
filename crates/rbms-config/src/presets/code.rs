//! A set as a line of text a player hands to another: its name, its conditions and its settings, in as few
//! letters as they take.
//!
//! The figures are written one after another, each in as many seven-bit groups as it needs, then the name.
//! A check over all of it goes on the end, and the whole is spelt in thirty-two letters and digits, none of
//! which is easily taken for another. A code of an earlier build stays readable, so the order of the
//! figures, and the place of each choice in its list, are the format's and not to be moved.

use rbms_judge::GaugeKind;

use super::{PRESET_KEYS, Preset, PresetValues};
use crate::options::{FixHiSpeed, LaneOption};
use rbms_chart::shuffle::NoteOption;

/// What every code starts with, which is also what says how the rest is to be read.
const MARK: &str = "RBMS1-";

/// The letters a code is spelt in: no I, L, O or U.
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const BITS_PER_LETTER: u32 = 5;
const BITS_PER_BYTE: u32 = 8;

/// How finely a scroll speed and a share of the lane are written.
const HUNDREDTHS: f64 = 100.0;
const THOUSANDTHS: f32 = 1000.0;

/// How a figure is cut into groups: seven bits to a byte, the eighth saying that another follows.
const GROUP_BITS: u32 = 7;
const GROUP: u32 = 0x7f;
const MORE: u8 = 0x80;

/// The starting value and the multiplier of the check, the 32-bit FNV-1a's, of which sixteen bits are
/// kept.
const CHECK_START: u32 = 0x811c_9dc5;
const CHECK_STEP: u32 = 0x0100_0193;
const CHECK_BYTES: usize = 2;

/// The gauges in the order the format numbers them.
const GAUGES: [GaugeKind; 6] = [GaugeKind::AssistEasy, GaugeKind::Easy, GaugeKind::Normal, GaugeKind::Hard, GaugeKind::ExHard, GaugeKind::Hazard];

/// Why a line of text is no set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetCodeError {
    /// It is not a code at all, or one of a later build.
    NotACode,
    /// It is a code with letters missing or wrong.
    Damaged,
}

fn check(bytes: &[u8]) -> [u8; CHECK_BYTES] {
    let sum = bytes.iter().fold(CHECK_START, |sum, byte| (sum ^ u32::from(*byte)).wrapping_mul(CHECK_STEP));
    ((sum >> u16::BITS) as u16 ^ sum as u16).to_be_bytes()
}

fn spell(bytes: &[u8]) -> String {
    let mut spelt = String::new();
    let (mut held, mut bits) = (0_u32, 0);
    for byte in bytes {
        held = held << BITS_PER_BYTE | u32::from(*byte);
        bits += BITS_PER_BYTE;
        while bits >= BITS_PER_LETTER {
            bits -= BITS_PER_LETTER;
            spelt.push(char::from(LETTERS[(held >> bits) as usize % LETTERS.len()]));
        }
    }
    if bits > 0 {
        spelt.push(char::from(LETTERS[(held << (BITS_PER_LETTER - bits)) as usize % LETTERS.len()]));
    }
    spelt
}

/// The bytes a code spells, or `None` when a letter is none of the format's. Case, spaces and the
/// letters that look like a digit are forgiven, since a code may have been typed from a picture.
fn unspell(spelt: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let (mut held, mut bits) = (0_u32, 0);
    for letter in spelt.chars().filter(|letter| !letter.is_whitespace() && *letter != '-') {
        let letter = match letter.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            letter => letter,
        };
        let value = LETTERS.iter().position(|known| char::from(*known) == letter)?;
        held = held << BITS_PER_LETTER | value as u32;
        bits += BITS_PER_LETTER;
        if bits >= BITS_PER_BYTE {
            bits -= BITS_PER_BYTE;
            bytes.push((held >> bits) as u8);
        }
    }
    Some(bytes)
}

fn write(bytes: &mut Vec<u8>, figure: u32) {
    let mut left = figure;
    while left > GROUP {
        bytes.push((left & GROUP) as u8 | MORE);
        left >>= GROUP_BITS;
    }
    bytes.push(left as u8);
}

/// The figure at the head of `bytes`, which are left at what follows it.
fn read(bytes: &mut &[u8]) -> Option<u32> {
    let mut figure = 0_u32;
    for place in 0..=u32::BITS / GROUP_BITS {
        let (first, rest) = bytes.split_first()?;
        *bytes = rest;
        figure |= (u32::from(*first) & GROUP).checked_shl(place * GROUP_BITS)?;
        if first & MORE == 0 {
            return Some(figure);
        }
    }
    None
}

/// Where `value` stands in `list`.
fn place<T: PartialEq>(list: &[T], value: &T) -> u32 {
    list.iter().position(|entry| entry == value).unwrap_or_default() as u32
}

fn share(value: f32) -> u32 {
    (value * THOUSANDTHS).round() as u32
}

impl Preset {
    /// The set as a line of text, its settings being `values`: a set in use holds its own elsewhere
    /// ([`crate::Config::preset_values`]).
    pub fn code(&self, values: PresetValues) -> String {
        let switches = [values.constant_speed, values.keep_green_number, values.enable_cover, values.enable_lift, values.enable_hidden];
        let switched = switches.iter().enumerate().fold(0, |all, (bit, on)| all | u32::from(*on) << bit);
        let mut bytes = Vec::new();
        for figure in [
            place(&PRESET_KEYS, &self.keys.as_str()),
            self.bpm_from.unsigned_abs(),
            self.bpm_to.unsigned_abs(),
            self.level_from.unsigned_abs(),
            self.level_to.unsigned_abs(),
            (values.hispeed * HUNDREDTHS).round() as u32,
            values.duration_ms.unsigned_abs(),
            share(values.cover),
            share(values.lift),
            share(values.hidden),
            switched,
            place(&FixHiSpeed::ALL, &values.fix_hispeed),
            place(&GAUGES, &values.gauge),
            place(&NoteOption::ALL, &values.random),
            place(&LaneOption::ALL, &values.lane_option),
        ] {
            write(&mut bytes, figure);
        }
        bytes.extend_from_slice(self.name.as_bytes());
        bytes.extend_from_slice(&check(&bytes));
        format!("{MARK}{}", spell(&bytes))
    }
}

/// The set a line of text spells ([`Preset::code`]).
pub fn preset_from_code(text: &str) -> Result<Preset, PresetCodeError> {
    let text = text.trim();
    let marked = text.get(..MARK.len()).is_some_and(|mark| mark.eq_ignore_ascii_case(MARK));
    if !marked {
        return Err(PresetCodeError::NotACode);
    }
    let bytes = unspell(&text[MARK.len()..]).ok_or(PresetCodeError::Damaged)?;
    let (body, checked) = bytes.split_at_checked(bytes.len().saturating_sub(CHECK_BYTES)).ok_or(PresetCodeError::Damaged)?;
    if check(body) != checked {
        return Err(PresetCodeError::Damaged);
    }
    let mut set = figures(body).ok_or(PresetCodeError::Damaged)?;
    set.sanitise();
    Ok(set)
}

fn figures(mut bytes: &[u8]) -> Option<Preset> {
    let mut next = || read(&mut bytes);
    let mut set = Preset { keys: (*PRESET_KEYS.get(next()? as usize)?).to_owned(), ..Preset::default() };
    set.bpm_from = next()? as i32;
    set.bpm_to = next()? as i32;
    set.level_from = next()? as i32;
    set.level_to = next()? as i32;
    let values = &mut set.values;
    values.hispeed = f64::from(next()?) / HUNDREDTHS;
    values.duration_ms = next()? as i32;
    values.cover = next()? as f32 / THOUSANDTHS;
    values.lift = next()? as f32 / THOUSANDTHS;
    values.hidden = next()? as f32 / THOUSANDTHS;
    let switched = next()?;
    let switches = [&mut values.constant_speed, &mut values.keep_green_number, &mut values.enable_cover, &mut values.enable_lift, &mut values.enable_hidden];
    for (bit, on) in switches.into_iter().enumerate() {
        *on = switched >> bit & 1 == 1;
    }
    values.fix_hispeed = *FixHiSpeed::ALL.get(next()? as usize)?;
    values.gauge = *GAUGES.get(next()? as usize)?;
    values.random = *NoteOption::ALL.get(next()? as usize)?;
    values.lane_option = *LaneOption::ALL.get(next()? as usize)?;
    set.name = std::str::from_utf8(bytes).ok()?.to_owned();
    Some(set)
}
