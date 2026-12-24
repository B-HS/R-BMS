//! What is done to the two sides of a chart as a whole before its lanes are shuffled: a double
//! chart's sides swapped (FLIP), and a single chart dealt to both sides (BATTLE).
//!
//! Both are the reference's (`LaneShuffleModifier.PlayerFlipModifier`, `PlayerBattleModifier`,
//! `BMSPlayer.java:239-258, 295-297`). A shuffle applied afterwards arranges each side on its own,
//! so on a battle the two sides come out differently.

use rbms_model::{Mode, Model, Note, NoteKind};

/// How many sides a double mode has, which is also how many times a battle deals its chart.
const DOUBLE_SIDES: usize = 2;

/// Whether a chart of `mode` has two sides of its own to swap.
pub fn has_two_sides(mode: Mode) -> bool {
    usize::from(mode.player) == DOUBLE_SIDES
}

/// The double mode a battle plays a chart of `mode` in: ten keys for five and fourteen for seven.
/// `None` for a mode no battle is played on. The reference also deals a 24-key chart to both sides,
/// in a 48-key mode this engine does not have.
pub fn battle_mode(mode: Mode) -> Option<Mode> {
    match mode {
        Mode::BEAT_5K => Some(Mode::BEAT_10K),
        Mode::BEAT_7K => Some(Mode::BEAT_14K),
        _ => None,
    }
}

/// Swap the two sides of a double chart, turntables and all, and answer whether there were two
/// sides to swap. A chart with one side is left as it is.
pub fn flip_sides(model: &mut Model) -> bool {
    if !has_two_sides(model.mode) {
        return false;
    }
    let half = model.mode.key / DOUBLE_SIDES;
    for timeline in &mut model.timelines {
        for lanes in [&mut timeline.notes, &mut timeline.hidden] {
            if lanes.len() == half * DOUBLE_SIDES {
                lanes.rotate_left(half);
            }
        }
    }
    true
}

/// Deal a single chart to both sides of its double mode ([`battle_mode`]), and answer whether the
/// chart was one a battle is played on. Every note is on both sides, so there are twice as many.
pub fn deal_to_both_sides(model: &mut Model) -> bool {
    let Some(mode) = battle_mode(model.mode) else {
        return false;
    };
    let side = model.mode.key;
    for timeline in &mut model.timelines {
        for lanes in [&mut timeline.notes, &mut timeline.hidden] {
            if lanes.len() == side {
                let dealt: Vec<Option<Note>> = lanes.clone();
                lanes.extend(dealt);
            }
        }
    }
    model.mode = mode;
    true
}

/// Take every landmine off a chart, and answer whether there was one to take
/// (`MineNoteModifier.modify` in its `REMOVE` mode).
pub fn remove_mines(model: &mut Model) -> bool {
    let mut removed = false;
    for slot in model.timelines.iter_mut().flat_map(|timeline| timeline.notes.iter_mut()) {
        if slot.as_ref().is_some_and(|note| matches!(note.kind, NoteKind::Mine { .. })) {
            *slot = None;
            removed = true;
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use rbms_model::{LnKind, ModelMeta, TimeLine};

    use super::*;
    use crate::count_playable_notes;

    const OPENING_BPM: f64 = 150.0;
    const NOTE_US: i64 = 1_000_000;
    const END_US: i64 = 2_000_000;
    const MINE_DAMAGE: f64 = 10.0;

    /// A chart of `mode` with a plain note on its first lane, a long note on its last and a mine
    /// beside the plain note, each sounding the lane it was written on.
    fn chart(mode: Mode) -> Model {
        let last = mode.key - 1;
        let note = |kind: NoteKind, lane: usize, time_us: i64| Note { kind, ..Note::normal(lane as i32, time_us, 0.0) };
        let mut head = TimeLine::empty(mode.key, NOTE_US, 0.0, OPENING_BPM);
        head.notes[0] = Some(note(NoteKind::Normal, 0, NOTE_US));
        head.notes[1] = Some(note(NoteKind::Mine { damage: MINE_DAMAGE }, 1, NOTE_US));
        head.notes[last] = Some(note(NoteKind::LongStart { ln: LnKind::Ln }, last, NOTE_US));
        let mut tail = TimeLine::empty(mode.key, END_US, 1.0, OPENING_BPM);
        tail.notes[last] = Some(note(NoteKind::LongEnd { ln: LnKind::Ln }, last, END_US));
        Model {
            mode,
            meta: ModelMeta::default(),
            wavmap: Vec::new(),
            bgamap: Vec::new(),
            init_bpm: OPENING_BPM,
            timelines: vec![head, tail],
            md5: String::new(),
            sha256: String::new(),
        }
    }

    /// The lane each note of a timeline was written on, in the lane it stands on now.
    fn written_on(line: &TimeLine) -> Vec<Option<i32>> {
        line.notes.iter().map(|slot| slot.as_ref().map(|note| note.wav)).collect()
    }

    #[test]
    fn a_flip_swaps_the_sides_whole_and_twice_is_nothing() {
        let mut model = chart(Mode::BEAT_14K);
        let written = written_on(&model.timelines[0]);
        assert!(flip_sides(&mut model));
        let flipped = written_on(&model.timelines[0]);
        assert_eq!((flipped[8], flipped[9], flipped[7]), (Some(0), Some(1), Some(15)), "a lane did not go to the same place on the other side");
        assert_eq!(written_on(&model.timelines[1])[7], Some(15), "a long note's end did not follow its head");
        assert!(flip_sides(&mut model));
        assert_eq!(written_on(&model.timelines[0]), written);
    }

    #[test]
    fn a_single_chart_has_no_sides_to_flip() {
        for mode in [Mode::BEAT_5K, Mode::BEAT_7K, Mode::POPN_9K, Mode::KEYBOARD_24K] {
            let mut model = chart(mode);
            let written = written_on(&model.timelines[0]);
            assert!(!flip_sides(&mut model), "{mode:?}");
            assert_eq!(written_on(&model.timelines[0]), written, "{mode:?}");
        }
    }

    #[test]
    fn a_battle_deals_every_note_to_both_sides_of_the_double_mode() {
        for (single, double) in [(Mode::BEAT_5K, Mode::BEAT_10K), (Mode::BEAT_7K, Mode::BEAT_14K)] {
            let mut model = chart(single);
            let (written, notes) = (written_on(&model.timelines[0]), count_playable_notes(&model));
            assert!(deal_to_both_sides(&mut model));
            assert_eq!(model.mode, double);
            assert_eq!(count_playable_notes(&model), notes * 2);
            let dealt = written_on(&model.timelines[0]);
            assert_eq!((&dealt[..single.key], &dealt[single.key..]), (written.as_slice(), written.as_slice()));
            for lane in 0..single.key {
                assert_eq!(double.is_scratch(lane), single.is_scratch(lane), "{double:?} lane {lane}");
                assert_eq!(double.is_scratch(lane + single.key), single.is_scratch(lane), "{double:?} lane {}", lane + single.key);
            }
        }
    }

    #[test]
    fn a_battle_is_played_on_no_other_mode() {
        for mode in [Mode::BEAT_10K, Mode::BEAT_14K, Mode::POPN_9K, Mode::KEYBOARD_24K] {
            let mut model = chart(mode);
            assert!(!deal_to_both_sides(&mut model), "{mode:?}");
            assert_eq!((model.mode, model.timelines[0].notes.len()), (mode, mode.key));
        }
    }

    #[test]
    fn mines_are_taken_off_and_nothing_else_is() {
        let mut model = chart(Mode::BEAT_7K);
        let notes = count_playable_notes(&model);
        assert!(remove_mines(&mut model));
        assert_eq!(count_playable_notes(&model), notes);
        assert!(model.timelines[0].notes[1].is_none());
        assert!(!remove_mines(&mut model), "a chart with no mine had one taken off");
    }
}
