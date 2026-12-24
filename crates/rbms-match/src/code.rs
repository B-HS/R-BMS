//! The six characters a room is entered by.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// The characters a code is made of: digits and capitals without 0, 1, I, L and O, which are read
/// for one another when a code is told aloud or copied by hand.
pub const CODE_ALPHABET: &[u8; 31] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";

/// How many characters a code has.
pub const CODE_LENGTH: usize = 6;

/// A room's code, always [`CODE_LENGTH`] characters of [`CODE_ALPHABET`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RoomCode([u8; CODE_LENGTH]);

/// Why a text is not a room code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotARoomCode;

impl fmt::Display for NotARoomCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a room code is {CODE_LENGTH} characters without 0, 1, I, L or O")
    }
}

impl std::error::Error for NotARoomCode {}

impl RoomCode {
    /// The code the random number `draw` stands for. Every code is drawn as often as any other when
    /// `draw` is uniform, short of a bias below one in two billion.
    pub fn from_draw(draw: u64) -> RoomCode {
        let mut left = draw;
        RoomCode(std::array::from_fn(|_| {
            let base = CODE_ALPHABET.len() as u64;
            let character = CODE_ALPHABET[(left % base) as usize];
            left /= base;
            character
        }))
    }

    /// The code as text.
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.0).unwrap_or_default()
    }

    /// Whether `character` can stand in a code, in either case.
    pub fn takes(character: char) -> bool {
        u8::try_from(character.to_ascii_uppercase()).is_ok_and(|byte| CODE_ALPHABET.contains(&byte))
    }
}

/// Reads a code as a player types or pastes one: in either case, with blanks and hyphens passed over.
impl FromStr for RoomCode {
    type Err = NotARoomCode;

    fn from_str(text: &str) -> Result<RoomCode, NotARoomCode> {
        let mut code = [0; CODE_LENGTH];
        let mut filled = 0;
        for character in text.chars().filter(|c| !c.is_whitespace() && *c != '-') {
            let byte = u8::try_from(character.to_ascii_uppercase()).map_err(|_| NotARoomCode)?;
            if !CODE_ALPHABET.contains(&byte) {
                return Err(NotARoomCode);
            }
            *code.get_mut(filled).ok_or(NotARoomCode)? = byte;
            filled += 1;
        }
        if filled == CODE_LENGTH { Ok(RoomCode(code)) } else { Err(NotARoomCode) }
    }
}

impl TryFrom<String> for RoomCode {
    type Error = NotARoomCode;

    fn try_from(text: String) -> Result<RoomCode, NotARoomCode> {
        text.parse()
    }
}

impl From<RoomCode> for String {
    fn from(code: RoomCode) -> String {
        code.as_str().to_string()
    }
}

impl fmt::Display for RoomCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Debug for RoomCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "RoomCode({self})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_reads_back_as_it_is_written() {
        for draw in [0, 1, 30, 31, 887_503_680, u64::MAX] {
            let code = RoomCode::from_draw(draw);
            assert_eq!(code.as_str().len(), CODE_LENGTH);
            assert_eq!(code.as_str().parse(), Ok(code));
        }
    }

    #[test]
    fn neighbouring_draws_are_different_codes() {
        let codes: std::collections::HashSet<RoomCode> = (0..10_000).map(RoomCode::from_draw).collect();
        assert_eq!(codes.len(), 10_000);
    }

    #[test]
    fn a_pasted_code_is_read_whatever_its_case_and_spacing() {
        assert_eq!(" k7m-q4r\n".parse::<RoomCode>().map(|code| code.to_string()), Ok("K7MQ4R".to_string()));
    }

    #[test]
    fn a_text_that_is_no_code_is_refused() {
        for text in ["", "K7MQ4", "K7MQ4RR", "K7MQ4O", "K7MQ41", "가나다라마바"] {
            assert_eq!(text.parse::<RoomCode>(), Err(NotARoomCode), "{text}");
        }
    }

    #[test]
    fn a_code_that_is_none_is_refused_in_a_message() {
        assert!(serde_json::from_str::<RoomCode>("\"K7MQ4R\"").is_ok());
        assert!(serde_json::from_str::<RoomCode>("\"nope\"").is_err());
    }

    #[test]
    fn the_characters_read_for_one_another_are_not_taken() {
        for character in ['0', '1', 'i', 'l', 'o', 'I', 'L', 'O', ' ', '가'] {
            assert!(!RoomCode::takes(character), "{character}");
        }
        assert!(RoomCode::takes('k') && RoomCode::takes('7'));
    }
}
