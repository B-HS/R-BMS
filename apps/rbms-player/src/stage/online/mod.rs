//! ONLINE MATCH: the screen a player finds others on, sits in a room on, and reads the result of a
//! match on.
//!
//! What it shows follows the match ([`crate::online::OnlineMatch`]) and not the other way round: with
//! no room it is the lobby, waiting for a random match it says so, in a room it is the room, and once
//! a song of the room is over it is that song's result until the player closes it. The screen itself
//! only keeps where the cursor is and what is being typed.
//!
//! It is opened over the song list, and leaving it with the ONLINE MATCH key keeps the room, so a
//! host picks a chart there and a player without the chart gets it there. ESC leaves the room, on a
//! second press.

mod draw;
pub(crate) mod panel;
#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use rbms_match::{ChartHold, ClientMessage, JudgeRule, KeyCount, LongNoteRule, MAX_PLAYERS, MIN_PLAYERS, RoomCode, RoomKind, RoomPhase, RoomRules, RoomView};
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use crate::gamepad::PadEvent;
use crate::keyconfig::{ControlAction, Shortcut, ShortcutScreen};
use crate::notify::{Level, notify_text};
use crate::online::{LinkState, OnlineMatch};
use crate::stage::{Canvas, FrameCtx, KeyInput, Stage, StageHandler, Transition, is_left_press};
use crate::syssound::SystemSound;
use crate::text::online::OnlineNoticeText;
use crate::textedit::{TextEdit, edit_key};
use crate::{AppShared, Hot};

/// How often the list of public rooms is asked for while it is on show.
const LIST_EVERY: Duration = Duration::from_secs(5);

/// How long a first press that needs a second one waits for it.
const PRESSED_TWICE_WITHIN: Duration = Duration::from_secs(2);

/// One thing the cursor can be on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Row {
    TryAgain,
    RandomMatch,
    MakeRoom(RoomKind),
    EnterCode,
    /// A room of the public list, by its place in it.
    PublicRoom(usize),
    StopLooking,
    Start,
    PickASong,
    Ready,
    GetTheChart,
    Rule(Rule),
    CopyCode,
    Leave,
    Player(u32),
    CloseResult,
}

/// A rule of the room, as a row that changes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rule {
    LongNotes,
    Judge,
    Arrangement,
    ScratchAuto,
    Seats,
}

impl Rule {
    pub(super) const ALL: [Rule; 5] = [Rule::LongNotes, Rule::Judge, Rule::Arrangement, Rule::ScratchAuto, Rule::Seats];

    /// `rules` with this one moved a step on, or a step back.
    fn moved(self, rules: RoomRules, forward: bool) -> RoomRules {
        match self {
            Rule::LongNotes => {
                const MODES: [LongNoteRule; 3] = [LongNoteRule::Ln, LongNoteRule::Cn, LongNoteRule::Hcn];
                RoomRules { long_notes: neighbour(&MODES, rules.long_notes, forward), ..rules }
            }
            Rule::Judge => RoomRules { judge: neighbour(&[JudgeRule::Beatoraja, JudgeRule::Lr2], rules.judge, forward), ..rules },
            Rule::Arrangement => RoomRules { shared_random: !rules.shared_random, ..rules },
            Rule::ScratchAuto => RoomRules { scratch_auto: !rules.scratch_auto, ..rules },
            Rule::Seats => {
                let seats = if forward { rules.max_players + 1 } else { rules.max_players.saturating_sub(1) };
                RoomRules { max_players: seats.clamp(MIN_PLAYERS, MAX_PLAYERS), ..rules }
            }
        }
    }
}

/// The value after `current` in `values`, or the one before it, going round at the ends.
fn neighbour<T: Copy + PartialEq>(values: &[T], current: T, forward: bool) -> T {
    let at = values.iter().position(|value| *value == current).unwrap_or(0);
    values[(at + if forward { 1 } else { values.len() - 1 }) % values.len()]
}

/// Something that takes a second press to be done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Doubtful {
    Leave,
    PutOut(u32),
}

/// Which face the screen shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum View {
    Lobby,
    Queue,
    Room,
    /// A song of the room is loading or playing without this player, or the player is done with it.
    Watching,
    Result,
}

impl View {
    pub(super) fn of(online: &OnlineMatch) -> View {
        match &online.room {
            None if online.queue.is_some() => View::Queue,
            None => View::Lobby,
            Some(_) if online.result.is_some() => View::Result,
            Some(room) if room.phase != RoomPhase::Lobby => View::Watching,
            Some(_) => View::Room,
        }
    }
}

/// The screen's own state.
pub(crate) struct OnlineState {
    cursor: usize,
    /// The face the cursor was last on, so it starts at the top of another one.
    shown: Option<View>,
    /// The key mode a random match is looked for in.
    keys: KeyCount,
    /// The room code being typed.
    code: Option<TextEdit>,
    paste_held: bool,
    listed_at: Option<Instant>,
    /// What was pressed once and waits for its second press, and since when.
    doubted: Option<(Doubtful, Instant)>,
}

impl OnlineState {
    pub(crate) fn new() -> OnlineState {
        OnlineState { cursor: 0, shown: None, keys: KeyCount::Seven, code: None, paste_held: false, listed_at: None, doubted: None }
    }

    /// The screen, ready to be opened.
    pub(crate) fn stage() -> Stage {
        Stage::Online(Box::new(OnlineState::new()))
    }

    /// The rows of the screen as the match stands, in the order the cursor goes through them.
    pub(super) fn rows(online: &OnlineMatch) -> Vec<Row> {
        match View::of(online) {
            View::Lobby if online.is_up() => {
                let rooms = online.rooms.as_ref().map_or(0, Vec::len).min(draw::ROOMS_SHOWN);
                [Row::RandomMatch, Row::MakeRoom(RoomKind::Public), Row::MakeRoom(RoomKind::Private), Row::EnterCode]
                    .into_iter()
                    .chain((0..rooms).map(Row::PublicRoom))
                    .collect()
            }
            View::Lobby if matches!(online.link, LinkState::Refused(_)) => vec![Row::TryAgain],
            View::Lobby => Vec::new(),
            View::Queue => vec![Row::StopLooking],
            View::Result => vec![Row::CloseResult],
            View::Watching => vec![Row::Leave],
            View::Room => online.room.as_ref().map(|room| OnlineState::room_rows(online, room)).unwrap_or_default(),
        }
    }

    fn room_rows(online: &OnlineMatch, room: &RoomView) -> Vec<Row> {
        if room.kind == RoomKind::Random {
            return vec![Row::Leave];
        }
        let is_missing = room.chart.is_some() && !holds_the_chart(online, room);
        let mut rows = Vec::new();
        if room.host == online.me {
            rows.extend([Row::PickASong, Row::Start]);
            if room.chart.is_some() && !is_missing {
                rows.swap(0, 1);
            }
        } else if room.chart.is_some() && !is_missing {
            rows.push(Row::Ready);
        }
        if is_missing {
            rows.push(Row::GetTheChart);
        }
        if room.host == online.me {
            rows.extend(Rule::ALL.map(Row::Rule));
        }
        rows.extend([Row::CopyCode, Row::Leave]);
        if room.host == online.me {
            rows.extend(room.players.iter().filter(|player| player.player != online.me).map(|player| Row::Player(player.player)));
        }
        rows
    }

    fn focused(&self, online: &OnlineMatch) -> Option<Row> {
        OnlineState::rows(online).get(self.cursor).copied()
    }

    /// Whether `doubt` was pressed a moment ago, so that this press is the second one. The first one
    /// is remembered.
    fn is_sure_of(&mut self, doubt: Doubtful, now: Instant) -> bool {
        let is_second = self.is_doubted(doubt, now);
        self.doubted = (!is_second).then_some((doubt, now));
        is_second
    }

    pub(super) fn is_doubted(&self, doubt: Doubtful, now: Instant) -> bool {
        self.doubted.is_some_and(|(what, since)| what == doubt && now.saturating_duration_since(since) <= PRESSED_TWICE_WITHIN)
    }

    fn move_cursor(&mut self, shared: &mut AppShared, down: bool) {
        let last = OnlineState::rows(&shared.online).len().saturating_sub(1);
        let to = if down { (self.cursor + 1).min(last) } else { self.cursor.saturating_sub(1) };
        if to != self.cursor {
            self.cursor = to;
            shared.play_system_sound(SystemSound::Scratch);
        }
    }

    /// LEFT and RIGHT on the row under the cursor.
    fn change(&mut self, shared: &mut AppShared, forward: bool) {
        match self.focused(&shared.online) {
            Some(Row::RandomMatch) => self.keys = neighbour(&KeyCount::ALL, self.keys, forward),
            Some(Row::Rule(rule)) => {
                let Some(rules) = shared.online.room.as_ref().map(|room| room.rules) else {
                    return;
                };
                let changed = rule.moved(rules, forward);
                if changed != rules {
                    shared.online.say(ClientMessage::SetRules { rules: changed });
                }
            }
            _ => return,
        }
        shared.play_system_sound(SystemSound::OptionChange);
    }

    /// ENTER on the row under the cursor.
    fn enter(&mut self, shared: &mut AppShared, now: Instant) -> Transition {
        let Some(row) = self.focused(&shared.online) else {
            return Transition::Stay;
        };
        match row {
            Row::TryAgain => shared.go_online(),
            Row::RandomMatch => shared.queue_for_a_match(self.keys),
            Row::MakeRoom(kind) => shared.online.make_room(kind, RoomRules::default()),
            Row::EnterCode => self.code = Some(TextEdit::new()),
            Row::PublicRoom(at) => {
                if let Some(code) = shared.online.rooms.as_ref().and_then(|rooms| rooms.get(at)).map(|room| room.code) {
                    shared.online.join(code);
                }
            }
            Row::StopLooking => shared.online.leave(),
            Row::Start => self.start(shared),
            Row::PickASong => return Transition::Back,
            Row::Ready => {
                let ready = !own_seat(shared).is_some_and(|(_, ready)| ready);
                shared.online.say(ClientMessage::Ready { ready });
            }
            Row::GetTheChart => {
                shared.online.wanted_chart = shared.online.room.as_ref().and_then(|room| room.chart.clone());
                return Transition::Back;
            }
            Row::Rule(_) => self.change(shared, true),
            Row::CopyCode => copy_code(shared),
            Row::Leave => return self.leave(shared, now),
            Row::Player(_) => {}
            Row::CloseResult => shared.online.close_result(),
        }
        Transition::Stay
    }

    /// Start the song, leaving behind whoever is not ready, which the row has said it will.
    fn start(&mut self, shared: &mut AppShared) {
        let Some(room) = &shared.online.room else {
            return;
        };
        let ready = room.players.iter().filter(|player| player.player == room.host || (player.ready && player.online)).count();
        if room.chart.is_none() || ready < usize::from(MIN_PLAYERS) {
            notify_text(Level::Info, OnlineNoticeText::NoOneCanStart, &[]);
            return;
        }
        shared.online.say(ClientMessage::Start { leave_behind: ready < room.players.len() });
    }

    /// Leave the room on the second of two presses.
    fn leave(&mut self, shared: &mut AppShared, now: Instant) -> Transition {
        if self.is_sure_of(Doubtful::Leave, now) {
            shared.online.leave();
        }
        Transition::Stay
    }

    fn put_out(&mut self, shared: &mut AppShared, now: Instant) {
        if let Some(Row::Player(player)) = self.focused(&shared.online)
            && self.is_sure_of(Doubtful::PutOut(player), now)
        {
            shared.online.say(ClientMessage::Kick { player });
        }
    }

    /// ESC: close the result, stop looking, leave the room on a second press, or go back to the song
    /// list, which ends the connection with nothing left to keep it for.
    fn escape(&mut self, shared: &mut AppShared, now: Instant) -> Transition {
        match View::of(&shared.online) {
            View::Lobby => return Transition::Back,
            View::Queue => shared.online.leave(),
            View::Result => shared.online.close_result(),
            View::Room | View::Watching => return self.leave(shared, now),
        }
        Transition::Stay
    }

    /// Typing a room code. A code that is complete is entered by ENTER.
    fn code_key(&mut self, shared: &mut AppShared, key: &KeyInput<'_>) {
        let Some(edit) = self.code.as_mut() else {
            return;
        };
        match key.code {
            KeyCode::Escape => self.code = None,
            KeyCode::Enter | KeyCode::NumpadEnter => match edit.text().parse::<RoomCode>() {
                Ok(code) => {
                    self.code = None;
                    shared.online.join(code);
                }
                Err(_) => notify_text(Level::Info, OnlineNoticeText::NotACode, &[]),
            },
            _ => edit_key(edit, key, self.paste_held),
        }
    }

    fn click(&mut self, shared: &mut AppShared, at: (f32, f32), now: Instant) -> Transition {
        let Some(Hot::OnlineRow(row)) = shared.hit_test(at) else {
            return Transition::Stay;
        };
        self.cursor = row;
        self.enter(shared, now)
    }
}

/// Whether the player has the room's chart, as the room knows it.
fn holds_the_chart(online: &OnlineMatch, room: &RoomView) -> bool {
    room.players.iter().any(|player| player.player == online.me && matches!(player.hold, ChartHold::Have | ChartHold::Unknown))
}

/// How the player stands with the chart, and whether they are ready.
fn own_seat(shared: &AppShared) -> Option<(ChartHold, bool)> {
    let online = &shared.online;
    online.room.as_ref()?.players.iter().find(|player| player.player == online.me).map(|player| (player.hold, player.ready))
}

/// Put the room's code on the clipboard.
fn copy_code(shared: &AppShared) {
    let Some(code) = shared.online.room.as_ref().filter(|room| room.kind != RoomKind::Random).map(|room| room.code) else {
        return;
    };
    match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_text(code.as_str())) {
        Ok(()) => notify_text(Level::Info, OnlineNoticeText::CodeCopied, &[&code]),
        Err(error) => crate::notify::notify(Level::Warn, error.to_string()),
    }
}

impl StageHandler for OnlineState {
    fn on_enter(&mut self, ctx: &mut FrameCtx<'_>) {
        if let Some(keys) = ctx.shared.focused_song_index().and_then(|index| crate::online::key_count(ctx.shared.library.songs()[index].mode)) {
            self.keys = keys;
        }
        ctx.shared.go_online();
    }

    /// A player who is in no room and waits for no match has nothing to be connected for.
    fn on_exit(&mut self, ctx: &mut FrameCtx<'_>) {
        if !ctx.shared.online.is_engaged() {
            ctx.shared.online.disconnect();
        }
    }

    fn update(&mut self, ctx: &mut FrameCtx<'_>) -> Transition {
        if crate::download::apply_finished(ctx.shared).is_some() {
            ctx.shared.online.library_changed = true;
        }
        let online = &mut ctx.shared.online;
        let view = View::of(online);
        if self.shown != Some(view) {
            self.shown = Some(view);
            self.cursor = 0;
            self.code = None;
            self.doubted = None;
            self.listed_at = None;
        }
        self.cursor = self.cursor.min(OnlineState::rows(online).len().saturating_sub(1));
        if view == View::Lobby && online.is_up() && self.listed_at.is_none_or(|at| ctx.now.saturating_duration_since(at) >= LIST_EVERY) {
            self.listed_at = Some(ctx.now);
            online.list_rooms();
        }
        Transition::Stay
    }

    fn handle_key(&mut self, ctx: &mut FrameCtx<'_>, key: KeyInput<'_>) -> Transition {
        if matches!(key.code, KeyCode::ControlLeft | KeyCode::ControlRight | KeyCode::SuperLeft | KeyCode::SuperRight) {
            self.paste_held = !key.released;
            return Transition::Stay;
        }
        if !key.pressed {
            return Transition::Stay;
        }
        if self.code.is_some() {
            self.code_key(ctx.shared, &key);
            return Transition::Stay;
        }
        if ctx.shared.shortcut_for(ShortcutScreen::Browser, key.code) == Some(Shortcut::OnlineMatch) {
            return Transition::Back;
        }
        match key.code {
            KeyCode::Escape => return self.escape(ctx.shared, ctx.now),
            KeyCode::Enter | KeyCode::NumpadEnter => return self.enter(ctx.shared, ctx.now),
            KeyCode::ArrowUp => self.move_cursor(ctx.shared, false),
            KeyCode::ArrowDown => self.move_cursor(ctx.shared, true),
            KeyCode::ArrowLeft => self.change(ctx.shared, false),
            KeyCode::ArrowRight => self.change(ctx.shared, true),
            KeyCode::Delete | KeyCode::Backspace => self.put_out(ctx.shared, ctx.now),
            KeyCode::KeyC => copy_code(ctx.shared),
            KeyCode::KeyR => self.listed_at = None,
            _ => {}
        }
        Transition::Stay
    }

    fn handle_mouse(&mut self, ctx: &mut FrameCtx<'_>, at: (f32, f32), button: MouseButton, pressed: bool) -> Transition {
        if !is_left_press(button, pressed) || self.code.is_some() {
            return Transition::Stay;
        }
        self.click(ctx.shared, at, ctx.now)
    }

    /// A controller moves the cursor with its turntable and presses the row with a white key, changes
    /// it with the black keys around it.
    fn handle_pad(&mut self, ctx: &mut FrameCtx<'_>, event: PadEvent) -> Transition {
        match event {
            PadEvent::Lane { lane, dir, press: true } if ctx.shared.mode.is_scratch(lane) => {
                self.move_cursor(ctx.shared, dir == rbms_play::ScratchDir::Forward);
            }
            PadEvent::Lane { press: true, .. } | PadEvent::Control(ControlAction::Start) => return self.enter(ctx.shared, ctx.now),
            PadEvent::Control(ControlAction::Select) => self.change(ctx.shared, true),
            _ => {}
        }
        Transition::Stay
    }

    /// A code being typed takes every letter as it is.
    fn holds_keys(&self, _ctx: &FrameCtx<'_>) -> bool {
        self.code.is_some()
    }

    fn draw(&mut self, ctx: &mut FrameCtx<'_>, canvas: &mut Canvas<'_>) {
        draw::screen(self, ctx, canvas);
    }
}
