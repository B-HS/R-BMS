//! The song list while the player is in a room of ONLINE MATCH: a host picks the room's chart from it,
//! and a player who does not have that chart is shown where it is got.

use super::SelectState;
use crate::keyconfig::Shortcut;
use crate::notify::{Level, notify_text};
use crate::stage::{OnlineState, Transition};
use crate::text::online::OnlineNoticeText;
use crate::{AppShared, MissingRef};

impl AppShared {
    /// The name of the key `shortcut` is on, as the screens call it.
    pub(crate) fn shortcut_key_name(&self, shortcut: Shortcut) -> String {
        super::guide::shortcut_bind_label(self, shortcut)
    }

    /// Whether a room or a wait for a match keeps the player from starting something of their own,
    /// which they are told.
    pub(crate) fn is_held_by_a_match(&self) -> bool {
        let is_held = self.online.is_engaged();
        if is_held {
            notify_text(Level::Info, OnlineNoticeText::BusyWithAMatch, &[&self.shortcut_key_name(Shortcut::OnlineMatch)]);
        }
        is_held
    }

    /// Where the chart `md5` is listed, in a difficulty table or in one of the player's folders. An
    /// entry with a link of its own to the chart goes before one without.
    fn listing_of(&self, md5: &str) -> Option<MissingRef> {
        let is_it = |entry: &rbms_table::TableEntry| entry.md5.trim().eq_ignore_ascii_case(md5);
        let mut found = Vec::new();
        for (table, extras) in self.table_extras.iter().enumerate() {
            for (level, missing) in extras.missing.iter().enumerate() {
                found.extend(missing.iter().position(is_it).map(|entry| MissingRef::Table { table, level, entry }));
            }
        }
        for (folder, shown) in self.user_folders.shown.iter().enumerate() {
            found.extend(shown.missing.iter().position(is_it).map(|entry| MissingRef::Folder { folder, entry }));
        }
        let has_a_link = |place: &MissingRef| self.missing_chart(place).is_some_and(|entry| !entry.url_diff.trim().is_empty());
        found.iter().copied().find(has_a_link).or_else(|| found.first().copied())
    }
}

impl SelectState {
    /// ENTER on the chart at `index` while the player is in a room or waits for a match: a host picks
    /// it for the room and goes back there, and anyone else is told that the host does.
    pub(super) fn enter_song_in_a_room(&mut self, shared: &mut AppShared, index: usize) -> Transition {
        if !shared.online.picks_the_chart() {
            let key = shared.shortcut_key_name(Shortcut::OnlineMatch);
            let text = if shared.online.room.is_some() { OnlineNoticeText::HostPicks } else { OnlineNoticeText::BusyWithAMatch };
            notify_text(Level::Info, text, &[&key]);
            return Transition::Stay;
        }
        if shared.pick_for_the_room(index) { Transition::Open(OnlineState::stage()) } else { Transition::Stay }
    }

    /// Take up the chart the player asked the way to from the room: open the modal that gets it, and
    /// once it has arrived go back to the room.
    pub(super) fn look_for_the_rooms_chart(&mut self, shared: &mut AppShared) -> Option<Transition> {
        if let Some(chart) = shared.online.wanted_chart.take() {
            match shared.listing_of(&chart.md5) {
                Some(missing) => {
                    self.open_download_modal(shared, &missing);
                    self.fetching_for_the_room = Some(chart.md5);
                }
                None => notify_text(Level::Warn, OnlineNoticeText::ChartNotInAnyTable, &[&chart.title]),
            }
        }
        let md5 = self.fetching_for_the_room.as_ref()?;
        let is_still_the_rooms = shared.online.room.as_ref().and_then(|room| room.chart.as_ref()).is_some_and(|chart| chart.md5 == *md5);
        if !is_still_the_rooms {
            self.fetching_for_the_room = None;
            return None;
        }
        if shared.library.indices_for_md5(md5).is_empty() {
            return None;
        }
        self.fetching_for_the_room = None;
        self.download_modal = None;
        Some(Transition::Open(OnlineState::stage()))
    }
}
