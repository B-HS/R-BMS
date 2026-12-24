//! What a room settles for everyone in it. Only what changes the meaning of a score is here; the
//! gauge, the scroll speed, the covers and the skin stay each player's own.

use serde::{Deserialize, Serialize};

use crate::{MAX_PLAYERS, MIN_PLAYERS};

/// How long notes are judged, which also decides how many notes a chart has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LongNoteRule {
    #[default]
    Ln,
    Cn,
    Hcn,
}

/// The judge windows a room plays on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JudgeRule {
    #[default]
    Beatoraja,
    Lr2,
}

/// The key modes charts are matched within. A player who waits for a match waits in one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum KeyCount {
    #[serde(rename = "5")]
    Five,
    #[serde(rename = "7")]
    Seven,
    #[serde(rename = "9")]
    Nine,
    #[serde(rename = "10")]
    Ten,
    #[serde(rename = "14")]
    Fourteen,
}

impl KeyCount {
    /// Every key mode, fewest keys first.
    pub const ALL: [KeyCount; 5] = [KeyCount::Five, KeyCount::Seven, KeyCount::Nine, KeyCount::Ten, KeyCount::Fourteen];

    /// How many keys the mode has, its turntables not counted.
    pub fn keys(self) -> u8 {
        match self {
            KeyCount::Five => 5,
            KeyCount::Seven => 7,
            KeyCount::Nine => 9,
            KeyCount::Ten => 10,
            KeyCount::Fourteen => 14,
        }
    }

    /// The mode of `keys` keys.
    pub fn of_keys(keys: u8) -> Option<KeyCount> {
        KeyCount::ALL.into_iter().find(|mode| mode.keys() == keys)
    }
}

/// Who can come into a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomKind {
    /// Only who is told the code.
    #[default]
    Private,
    /// Anyone: the room is on the list.
    Public,
    /// The players the server put together. It has no code to tell and the server picks its songs.
    Random,
}

/// The rules of a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoomRules {
    pub long_notes: LongNoteRule,
    pub judge: JudgeRule,
    /// Whether RANDOM gives every player who uses it the same lanes.
    pub shared_random: bool,
    /// Whether SCRATCH AUTO may be used. In a [`RoomKind::Random`] room everyone uses it or nobody does.
    pub scratch_auto: bool,
    pub max_players: u8,
}

impl Default for RoomRules {
    fn default() -> RoomRules {
        RoomRules { long_notes: LongNoteRule::Ln, judge: JudgeRule::Beatoraja, shared_random: false, scratch_auto: false, max_players: MAX_PLAYERS }
    }
}

impl RoomRules {
    /// The rules with the seats kept inside what a room can have.
    pub fn within_limits(self) -> RoomRules {
        RoomRules { max_players: self.max_players.clamp(MIN_PLAYERS, MAX_PLAYERS), ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_seats_two_to_eight() {
        let seats = |max_players| RoomRules { max_players, ..RoomRules::default() }.within_limits().max_players;
        assert_eq!([seats(0), seats(2), seats(5), seats(8), seats(200)], [2, 2, 5, 8, 8]);
    }

    #[test]
    fn rules_a_side_leaves_out_are_the_shipped_ones() {
        let rules: RoomRules = serde_json::from_str("{\"scratch_auto\":true}").unwrap();
        assert_eq!(rules, RoomRules { scratch_auto: true, ..RoomRules::default() });
    }

    #[test]
    fn a_key_mode_is_named_by_its_keys() {
        for mode in KeyCount::ALL {
            assert_eq!(serde_json::to_string(&mode).unwrap(), format!("\"{}\"", mode.keys()));
            assert_eq!(KeyCount::of_keys(mode.keys()), Some(mode));
        }
        assert_eq!(KeyCount::of_keys(24), None);
    }
}
