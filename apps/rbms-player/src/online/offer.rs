//! The songs a player brings to a random match.
//!
//! What they would like is read off the browser: the chart under the cursor first, then the rest of
//! the list it is in from there on, which is the folder or the level they were looking at. After
//! those come the charts they played last, and for a player with few of either, charts from all over
//! the library. Only charts of the key mode they wait in count, each
//! once. The server is told no more of the library than this.

use std::collections::{HashSet, VecDeque};

use rbms_library::{Library, SongEntry};
use rbms_match::{KeyCount, MAX_OFFERED_CHARTS, is_md5};
use rbms_model::Mode;

use crate::{AppShared, SelectItem};

/// The most charts a player offers, in all. The server looks at no more.
const MOST_OFFERED: usize = 4 * MAX_OFFERED_CHARTS;

/// How many of the latest plays are looked through for charts to offer.
const PLAYS_LOOKED_AT: usize = 512;

/// The key mode of a chart as the match server counts it, its turntables left out.
pub(crate) fn key_count(mode: Mode) -> Option<KeyCount> {
    u8::try_from(mode.key - mode.scratch.len()).ok().and_then(KeyCount::of_keys)
}

/// The md5 of a chart as every client writes it, when the chart has a real one.
pub(crate) fn md5_of(song: &SongEntry) -> Option<String> {
    let md5 = song.md5.to_ascii_lowercase();
    is_md5(&md5).then_some(md5)
}

/// The charts a player has yet to name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Offer {
    left: VecDeque<String>,
}

impl Offer {
    /// Put `charts` in order, each named once, up to what the server looks at.
    fn of(charts: impl Iterator<Item = String>) -> Offer {
        let mut named = HashSet::new();
        Offer { left: charts.filter(|md5| named.insert(md5.clone())).take(MOST_OFFERED).collect() }
    }

    /// What a player who waits in `keys` would like, as the browser stands.
    pub(crate) fn from_browser(shared: &AppShared, keys: KeyCount) -> Offer {
        let library = &shared.library;
        let fits = |song: &SongEntry| (key_count(song.mode) == Some(keys)).then(|| md5_of(song)).flatten();
        let (before, from_cursor) = shared.select_items.split_at(shared.sel.min(shared.select_items.len()));
        let song_of = |item: &SelectItem| if let SelectItem::Song(index) = item { library.songs().get(*index) } else { None };
        let from_list = from_cursor.iter().chain(before).filter_map(song_of).filter_map(fits);
        let played = shared.scores.records().iter().rev().take(PLAYS_LOOKED_AT);
        let from_plays =
            played.filter_map(|record| library.indices_for_md5(&record.md5).first()).filter_map(|index| library.songs().get(*index)).filter_map(fits);
        let in_library = || library.songs().iter().filter_map(fits);
        let apart = (in_library().count() / MOST_OFFERED).max(1);
        Offer::of(from_list.chain(from_plays).chain(in_library().step_by(apart)))
    }

    /// The next charts to name, none when all have been.
    pub(crate) fn next_batch(&mut self) -> Vec<String> {
        self.left.drain(..self.left.len().min(MAX_OFFERED_CHARTS)).collect()
    }
}

/// Which of `charts` the library has, by their place in the list.
pub(crate) fn owned_of(library: &Library, charts: &[String]) -> Vec<u16> {
    let has = |md5: &String| !library.indices_for_md5(md5).is_empty();
    charts.iter().enumerate().filter(|(_, md5)| has(md5)).filter_map(|(at, _)| u16::try_from(at).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn md5(number: usize) -> String {
        format!("{number:032x}")
    }

    #[test]
    fn charts_are_named_once_in_order_and_in_batches() {
        let mut offer = Offer::of((0..100).chain(0..100).map(md5));
        assert_eq!(offer.next_batch(), (0..64).map(md5).collect::<Vec<_>>());
        assert_eq!(offer.next_batch(), (64..100).map(md5).collect::<Vec<_>>());
        assert!(offer.next_batch().is_empty());
    }

    #[test]
    fn a_whole_library_is_not_offered() {
        let mut offer = Offer::of((0..5_000).map(md5));
        let named = std::iter::from_fn(|| Some(offer.next_batch()).filter(|batch| !batch.is_empty())).map(|batch| batch.len()).sum::<usize>();
        assert_eq!(named, MOST_OFFERED);
    }

    #[test]
    fn the_key_mode_leaves_the_turntables_out() {
        assert_eq!([Mode::BEAT_5K, Mode::BEAT_7K, Mode::POPN_9K, Mode::BEAT_10K, Mode::BEAT_14K].map(key_count), KeyCount::ALL.map(Some));
        assert_eq!(key_count(Mode::KEYBOARD_24K), None);
    }
}
