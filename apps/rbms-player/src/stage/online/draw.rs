//! What the ONLINE MATCH screen draws, face by face.

use std::time::Instant;

use rbms_judge::clear_type_from_id;
use rbms_match::{ChartHold, ChartRef, JudgeRule, LiveState, LongNoteRule, MAX_PLAYERS, PlayerView, ResultRow, RoomKind, RoomPhase, RoomRules, RoomView};
use rbms_model::translations::Catalog;
use rbms_render::text::language;
use rbms_render::{Color, RANK_BANDS, Rect, Renderer, Theme, dj_rank, draw_text, draw_text_centered, draw_text_right, fit_text, text_width, theme};

use super::{Doubtful, OnlineState, Row, Rule, View};
use crate::format::clear_label_color;
use crate::keyconfig::Shortcut;
use crate::online::{LinkState, OnlineMatch, Queue, refusal_text};
use crate::stage::{Canvas, FrameCtx};
use crate::target::max_ex;
use crate::text::online::OnlineText;
use crate::{AppShared, CH, CW, Hot};

/// How many public rooms the list shows.
pub(super) const ROOMS_SHOWN: usize = 11;

const WIDTH: f32 = CW as f32;
const HEIGHT: f32 = CH as f32;

/// The room at the sides, and where the two columns stand.
const MARGIN: f32 = 44.0;
const LEFT_W: f32 = 700.0;
const RIGHT_X: f32 = 784.0;
const RIGHT_W: f32 = WIDTH - MARGIN - RIGHT_X;

/// The heading: its small line and its large one, the line under it and where the columns begin.
const KICKER_Y: f32 = 20.0;
const TITLE_Y: f32 = 36.0;
const HEAD_LINE_Y: f32 = 72.0;
const TOP: f32 = 92.0;

/// The line over the keys at the foot, and the keys.
const FOOT_LINE_Y: f32 = 672.0;
const KEYS_Y: f32 = 687.0;

const LINE_H: f32 = 1.0;

/// Text scales, and the height of a line of text at a scale of one.
const KICKER_SCALE: f32 = 1.1;
const TITLE_SCALE: f32 = 2.0;
const TEXT_SCALE: f32 = 1.4;
const SMALL_SCALE: f32 = 1.1;
const TEXT_LINE: f32 = 14.0;

/// How far under the top of a line at scale one the middle of its letters is.
const TEXT_MIDDLE: f32 = 5.0;

/// A row: its height, how far it is to the next, and the room inside it.
const ROW_H: f32 = 40.0;
const ROW_PITCH: f32 = 44.0;
const ROW_PAD: f32 = 14.0;

/// A caption over a column or a group of rows, and how far under it they begin.
const CAPTION_H: f32 = 24.0;

/// The gap between two groups of rows, and between a name and what stands beside it.
const GROUP_GAP: f32 = 16.0;
const GAP: f32 = 10.0;

/// The card of the room's chart.
const CARD_H: f32 = 116.0;
const CARD_EDGE: f32 = 5.0;
const CARD_TITLE_SCALE: f32 = 1.9;
const LEVEL_W: f32 = 84.0;
const LEVEL_SCALE: f32 = 2.6;
const FIGURE_GAP: f32 = 22.0;

/// The bar of a download or of a chart being loaded.
const BAR_H: f32 = 3.0;

/// The box a room code is typed in, a cell for every character.
const CODE_BOX_W: f32 = 560.0;
const CODE_BOX_H: f32 = 210.0;
const CODE_CELL_W: f32 = 64.0;
const CODE_CELL_H: f32 = 76.0;
const CODE_CELL_GAP: f32 = 12.0;
const CODE_SCALE: f32 = 3.4;

/// The result: the height of a player's row, and where its columns stand from the left margin.
const RESULT_ROW_H: f32 = 58.0;
const RESULT_PITCH: f32 = 63.0;
const RESULT_NAME_X: f32 = 72.0;
const RESULT_NAME_W: f32 = 300.0;
const RESULT_EX_X: f32 = 400.0;
const RESULT_BEHIND_X: f32 = 560.0;
const RESULT_RATE_X: f32 = 680.0;
const RESULT_BP_X: f32 = 800.0;
const RESULT_COMBO_X: f32 = 880.0;
const RESULT_RANK_W: f32 = 64.0;
const RESULT_WINS_X: f32 = 1_020.0;

const RANK_SCALE: f32 = 2.2;
const FIGURE_SCALE: f32 = 1.7;

/// What is well: ready, connected, ahead.
const WELL: Color = Color::rgb(95, 208, 138);

/// How a player who lost the connection or gave up is written.
const OUT_OF_IT: Color = Color::rgb(255, 107, 94);

/// What stands for a figure that is not there.
const NO_FIGURE: &str = "-";

const SECONDS_PER_MINUTE: u64 = 60;
const MILLIS_PER_SECOND: u32 = 1_000;
const PERCENT: f32 = 100.0;

fn say(text: OnlineText) -> &'static str {
    text.get(language())
}

fn fill(text: OnlineText, args: &[&dyn std::fmt::Display]) -> String {
    text.fill(language(), args)
}

/// Minutes and seconds.
pub(super) fn clock_text(seconds: u64) -> String {
    format!("{}:{:02}", seconds / SECONDS_PER_MINUTE, seconds % SECONDS_PER_MINUTE)
}

/// Where a line of text at `scale` stands in the middle of a height.
pub(super) fn centred(top: f32, height: f32, scale: f32) -> f32 {
    top + height * 0.5 - scale * TEXT_MIDDLE
}

/// Draws a face of the screen: the canvas, its colours, and the rows the cursor goes through.
struct Pen<'a, 'c> {
    canvas: &'a mut Canvas<'c>,
    colors: Theme,
    rows: Vec<Row>,
    cursor: usize,
    hot: Vec<(Rect, Hot)>,
}

/// How a row of the screen reads.
#[derive(Default)]
struct RowText<'a> {
    label: &'a str,
    label_color: Option<Color>,
    /// What stands at the right end, and in which colour.
    value: Option<(&'a str, Color)>,
    /// Whether LEFT and RIGHT change the value.
    is_changed_across: bool,
}

impl Pen<'_, '_> {
    fn text(&mut self, x: f32, y: f32, scale: f32, color: Color, text: &str) {
        draw_text(self.canvas, x, y, scale, color, text);
    }

    fn caption(&mut self, x: f32, y: f32, text: &str) {
        self.text(x, y, SMALL_SCALE, self.colors.text_muted, text);
    }

    fn line(&mut self, y: f32) {
        self.canvas.fill_rect(Rect::new(MARGIN, y, WIDTH - MARGIN * 2.0, LINE_H), self.colors.divider);
    }

    /// One row the cursor can be on.
    fn row(&mut self, rect: Rect, row: Row, text: &RowText<'_>) {
        let at = self.rows.iter().position(|shown| *shown == row);
        let is_focused = at == Some(self.cursor);
        self.canvas.fill_rect(rect, if is_focused { self.colors.button } else { self.colors.panel });
        let mut right = rect.x + rect.w - ROW_PAD;
        if let Some((value, color)) = text.value {
            let shown = if text.is_changed_across && is_focused { format!("<  {value}  >") } else { value.to_owned() };
            let shown = fit_text(&shown, TEXT_SCALE, rect.w * 0.7);
            draw_text_right(self.canvas, right, centred(rect.y, rect.h, TEXT_SCALE), TEXT_SCALE, color, &shown);
            right -= text_width(&shown, TEXT_SCALE) + GAP;
        }
        let color = text.label_color.unwrap_or(if is_focused { self.colors.title_focus } else { self.colors.text });
        let label = fit_text(text.label, TEXT_SCALE, right - rect.x - ROW_PAD);
        self.text(rect.x + ROW_PAD, centred(rect.y, rect.h, TEXT_SCALE), TEXT_SCALE, color, &label);
        if let Some(at) = at {
            self.hot.push((rect, Hot::OnlineRow(at)));
        }
    }

    fn heading(&mut self, kicker: &str, title: &str, online: &OnlineMatch) {
        self.caption_at_top(kicker);
        self.text(MARGIN, TITLE_Y, TITLE_SCALE, self.colors.text, &fit_text(title, TITLE_SCALE, LEFT_W));
        self.line(HEAD_LINE_Y);
        let (status, color) = link_text(online, &self.colors);
        draw_text_right(self.canvas, WIDTH - MARGIN, TITLE_Y + GAP * 0.5, SMALL_SCALE, color, &status);
    }

    fn caption_at_top(&mut self, kicker: &str) {
        self.text(MARGIN, KICKER_Y, KICKER_SCALE, self.colors.text_muted, kicker);
    }

    fn keys(&mut self, keys: &str) {
        self.line(FOOT_LINE_Y);
        self.text(MARGIN, KEYS_Y, SMALL_SCALE, self.colors.text_dim, &fit_text(keys, SMALL_SCALE, WIDTH - MARGIN * 2.0));
    }
}

/// How the connection stands, as the heading says it.
fn link_text(online: &OnlineMatch, colors: &Theme) -> (String, Color) {
    match online.link {
        LinkState::Up => {
            let round_trip = online.round_trip().map_or_else(|| NO_FIGURE.to_owned(), |time| time.as_millis().to_string());
            (fill(OnlineText::Counts, &[&online.online, &online.waiting, &round_trip]), WELL)
        }
        LinkState::Connecting => (say(OnlineText::Connecting).to_owned(), colors.text_dim),
        LinkState::Lost => (say(OnlineText::Reconnecting).to_owned(), colors.warn),
        LinkState::Off | LinkState::Refused(_) => (say(OnlineText::Offline).to_owned(), colors.warn),
    }
}

/// Draw the screen.
pub(super) fn screen(state: &OnlineState, ctx: &mut FrameCtx<'_>, canvas: &mut Canvas<'_>) {
    let shared = &*ctx.shared;
    let colors = theme();
    canvas.clear_bga();
    canvas.clear(colors.bg);
    let mut pen = Pen { canvas, colors, rows: OnlineState::rows(&shared.online), cursor: state.cursor, hot: Vec::new() };
    let online = &shared.online;
    match (View::of(online), &online.room, &online.queue) {
        (View::Queue, _, Some(queue)) => draw_queue(&mut pen, shared, queue, ctx.now),
        (View::Room, Some(room), _) => draw_room(&mut pen, state, shared, room, ctx.now),
        (View::Watching, Some(room), _) => draw_watching(&mut pen, state, shared, room, ctx.now),
        (View::Result, Some(room), _) => draw_result(&mut pen, shared, room),
        _ => draw_lobby(&mut pen, state, shared),
    }
    let hot = pen.hot;
    ctx.shared.hot.extend(hot);
}

fn draw_lobby(pen: &mut Pen<'_, '_>, state: &OnlineState, shared: &AppShared) {
    let online = &shared.online;
    let title = say(OnlineText::Title);
    pen.heading(OnlineText::Title.get(rbms_model::Language::English), title, online);
    pen.keys(say(OnlineText::LobbyKeys));
    if !online.is_up() {
        if let LinkState::Refused(refusal) = online.link {
            pen.text(MARGIN, TOP, TEXT_SCALE, pen.colors.warn, refusal_text(refusal).get(language()));
            let rect = Rect::new(MARGIN, TOP + ROW_PITCH, LEFT_W * 0.5, ROW_H);
            pen.row(rect, Row::TryAgain, &RowText { label: say(OnlineText::TryAgain), ..RowText::default() });
        }
        return;
    }
    let keys = format!("{} KEYS", state.keys.keys());
    let choices = [
        (Row::RandomMatch, OnlineText::RandomMatch, OnlineText::RandomMatchNote, Some(keys.as_str())),
        (Row::MakeRoom(RoomKind::Public), OnlineText::MakePublicRoom, OnlineText::MakePublicRoomNote, None),
        (Row::MakeRoom(RoomKind::Private), OnlineText::MakePrivateRoom, OnlineText::MakePrivateRoomNote, None),
        (Row::EnterCode, OnlineText::EnterCode, OnlineText::EnterCodeNote, None),
    ];
    let mut y = TOP;
    for (row, label, note, value) in choices {
        let value = value.map(|value| (value, pen.colors.text));
        pen.row(Rect::new(MARGIN, y, LEFT_W, ROW_H), row, &RowText { label: say(label), value, is_changed_across: true, ..RowText::default() });
        y += ROW_H + GAP * 0.5;
        pen.caption(MARGIN + ROW_PAD, y, say(note));
        y += CAPTION_H;
        if row == Row::RandomMatch && shared.config.play.scratch_auto {
            pen.text(MARGIN + ROW_PAD, y - GAP * 0.5, SMALL_SCALE, pen.colors.warn, say(OnlineText::ScratchAutoNote));
            y += CAPTION_H;
        }
        y += GROUP_GAP;
    }
    draw_public_rooms(pen, online);
    if let Some(edit) = &state.code {
        draw_code_entry(pen, edit.text());
    }
}

fn draw_public_rooms(pen: &mut Pen<'_, '_>, online: &OnlineMatch) {
    let rooms = online.rooms.as_deref().unwrap_or_default();
    pen.caption(RIGHT_X, TOP, &fill(OnlineText::PublicRooms, &[&rooms.len()]));
    let top = TOP + CAPTION_H;
    if rooms.is_empty() && online.rooms.is_some() {
        pen.text(RIGHT_X, top + GAP, TEXT_SCALE, pen.colors.text_dim, say(OnlineText::NoPublicRooms));
    }
    for (at, room) in rooms.iter().take(ROOMS_SHOWN).enumerate() {
        let rect = Rect::new(RIGHT_X, top + at as f32 * ROW_PITCH, RIGHT_W, ROW_H);
        let song = room.chart.as_ref().map_or("", |chart| chart.title.as_str());
        let doing = say(if room.phase == RoomPhase::Lobby { OnlineText::RoomChoosing } else { OnlineText::Playing });
        let value = format!("{doing}   {}/{}", room.players, room.rules.max_players);
        let label = if song.is_empty() { room.host.clone() } else { format!("{}   {song}", room.host) };
        let color = if room.phase == RoomPhase::Lobby { WELL } else { pen.colors.text_dim };
        pen.row(rect, Row::PublicRoom(at), &RowText { label: &label, value: Some((&value, color)), ..RowText::default() });
    }
}

fn draw_code_entry(pen: &mut Pen<'_, '_>, typed: &str) {
    let panel = Rect::new((WIDTH - CODE_BOX_W) * 0.5, (HEIGHT - CODE_BOX_H) * 0.5, CODE_BOX_W, CODE_BOX_H);
    pen.canvas.fill_rect(Rect::new(panel.x - LINE_H, panel.y - LINE_H, panel.w + LINE_H * 2.0, panel.h + LINE_H * 2.0), pen.colors.focus);
    pen.canvas.fill_rect(panel, pen.colors.panel_hi);
    draw_text_centered(pen.canvas, WIDTH * 0.5, panel.y + GROUP_GAP, TEXT_SCALE, pen.colors.text, say(OnlineText::EnterCode));
    let letters: Vec<char> = typed.chars().filter(|letter| !letter.is_whitespace() && *letter != '-').flat_map(char::to_uppercase).collect();
    let cells = rbms_match::code::CODE_LENGTH;
    let whole = cells as f32 * (CODE_CELL_W + CODE_CELL_GAP) - CODE_CELL_GAP;
    let top = panel.y + (CODE_BOX_H - CODE_CELL_H) * 0.5;
    for cell in 0..cells {
        let rect = Rect::new((WIDTH - whole) * 0.5 + cell as f32 * (CODE_CELL_W + CODE_CELL_GAP), top, CODE_CELL_W, CODE_CELL_H);
        pen.canvas.fill_rect(rect, pen.colors.panel);
        let edge = if cell == letters.len().min(cells - 1) { pen.colors.focus } else { pen.colors.divider };
        pen.canvas.fill_rect(Rect::new(rect.x, rect.y + rect.h - BAR_H, rect.w, BAR_H), edge);
        if let Some(letter) = letters.get(cell) {
            draw_text_centered(pen.canvas, rect.x + rect.w * 0.5, centred(rect.y, rect.h, CODE_SCALE), CODE_SCALE, pen.colors.text, &letter.to_string());
        }
    }
    draw_text_centered(pen.canvas, WIDTH * 0.5, panel.y + panel.h - CAPTION_H - GAP, SMALL_SCALE, pen.colors.text_muted, say(OnlineText::EnterCodeNote));
}

fn draw_queue(pen: &mut Pen<'_, '_>, shared: &AppShared, queue: &Queue, now: Instant) {
    let online = &shared.online;
    pen.heading(say(OnlineText::Title), say(OnlineText::RandomMatch), online);
    pen.keys(&fill(OnlineText::QueueKeys, &[&shared.shortcut_key_name(Shortcut::OnlineMatch)]));
    let middle = WIDTH * 0.5;
    let mut y = HEIGHT * 0.3;
    draw_text_centered(pen.canvas, middle, y, TITLE_SCALE, pen.colors.text, say(OnlineText::Looking));
    y += TITLE_SCALE * TEXT_LINE + GROUP_GAP;
    let waited = clock_text(now.saturating_duration_since(queue.since).as_secs());
    draw_text_centered(pen.canvas, middle, y, CODE_SCALE, pen.colors.text, &waited);
    y += CODE_SCALE * TEXT_LINE + GROUP_GAP;
    let mode = format!("{} KEYS{}", queue.keys.keys(), if queue.scratch_auto { "   SCRATCH AUTO" } else { "" });
    draw_text_centered(pen.canvas, middle, y, TEXT_SCALE, pen.colors.text_dim, &mode);
    y += CAPTION_H + GROUP_GAP;
    draw_text_centered(pen.canvas, middle, y, SMALL_SCALE, pen.colors.text_muted, say(OnlineText::LookingNote));
    y += CAPTION_H + GROUP_GAP;
    pen.row(Rect::new((WIDTH - RIGHT_W) * 0.5, y, RIGHT_W, ROW_H), Row::StopLooking, &RowText { label: say(OnlineText::StopLooking), ..RowText::default() });
}

/// What the heading of a room says of it.
fn room_title(room: &RoomView) -> String {
    match room.kind {
        RoomKind::Random => say(OnlineText::RandomRoom).to_owned(),
        RoomKind::Private | RoomKind::Public => fill(OnlineText::Room, &[&room.code]),
    }
}

fn draw_room(pen: &mut Pen<'_, '_>, state: &OnlineState, shared: &AppShared, room: &RoomView, now: Instant) {
    let online = &shared.online;
    let is_random = room.kind == RoomKind::Random;
    pen.heading(say(OnlineText::Title), &room_title(room), online);
    let keys =
        if is_random { say(OnlineText::RandomRoomKeys).to_owned() } else { fill(OnlineText::RoomKeys, &[&shared.shortcut_key_name(Shortcut::OnlineMatch)]) };
    pen.keys(&keys);
    let picker = if is_random { String::new() } else { fill(OnlineText::SongOf, &[&online.name_of(room.host)]) };
    pen.caption(MARGIN, TOP, say(OnlineText::ThisSong));
    draw_text_right(pen.canvas, MARGIN + LEFT_W, TOP, SMALL_SCALE, pen.colors.text_muted, &picker);
    let card = Rect::new(MARGIN, TOP + CAPTION_H, LEFT_W, CARD_H);
    let nothing_yet = if is_random { OnlineText::FindingSong } else { OnlineText::NoSongYet };
    draw_chart(pen, card, room.chart.as_ref(), say(nothing_yet));
    draw_players(pen, state, online, room, card.y + card.h + GROUP_GAP, now);
    let y = draw_actions(pen, state, online, room, now);
    draw_rules(pen, online, room, y);
}

/// The room's chart.
fn draw_chart(pen: &mut Pen<'_, '_>, card: Rect, chart: Option<&ChartRef>, nothing_yet: &str) {
    pen.canvas.fill_rect(card, pen.colors.panel);
    let Some(chart) = chart else {
        pen.text(card.x + ROW_PAD, centred(card.y, card.h, TEXT_SCALE), TEXT_SCALE, pen.colors.text_dim, nothing_yet);
        return;
    };
    pen.canvas.fill_rect(Rect::new(card.x, card.y, CARD_EDGE, card.h), pen.colors.accent);
    let x = card.x + CARD_EDGE + ROW_PAD;
    pen.caption(x, card.y + GAP, "LEVEL");
    let level = fit_text(&chart.level, LEVEL_SCALE, LEVEL_W - GAP);
    pen.text(x, card.y + GAP + CAPTION_H * 0.8, LEVEL_SCALE, pen.colors.text, &level);
    let x = x + LEVEL_W;
    let w = card.x + card.w - x - ROW_PAD;
    pen.text(x, card.y + GAP, CARD_TITLE_SCALE, pen.colors.text, &fit_text(&chart.title, CARD_TITLE_SCALE, w));
    pen.text(x, card.y + GAP + CARD_TITLE_SCALE * TEXT_LINE + GAP * 0.5, SMALL_SCALE, pen.colors.text_dim, &fit_text(&chart.artist, SMALL_SCALE, w));
    let length = clock_text(u64::from(chart.length_ms / MILLIS_PER_SECOND));
    let figures = [("KEYS", chart.keys.to_string()), ("NOTES", chart.notes.to_string()), ("BPM", chart.bpm.to_string()), ("LENGTH", length)];
    let mut at = x;
    let y = card.y + card.h - CAPTION_H - GAP * 0.4;
    for (name, figure) in figures {
        pen.text(at, y, SMALL_SCALE, pen.colors.text_muted, name);
        at += text_width(name, SMALL_SCALE) + GAP * 0.6;
        pen.text(at, y, SMALL_SCALE, pen.colors.text, &figure);
        at += text_width(&figure, SMALL_SCALE) + FIGURE_GAP;
    }
}

/// How a player in the room stands, between songs and while a song loads.
fn standing_of(player: &PlayerView, room: &RoomView, colors: &Theme) -> (String, Color) {
    let plain = |text: OnlineText, color: Color| (say(text).to_owned(), color);
    if !player.online {
        return plain(OnlineText::Away, colors.warn);
    }
    if room.phase == RoomPhase::Loading {
        return match (player.watching, player.loaded) {
            (true, _) => plain(OnlineText::Watching, colors.text_muted),
            (false, true) => plain(OnlineText::Loaded, WELL),
            (false, false) => plain(OnlineText::LoadingChart, colors.text_dim),
        };
    }
    if room.chart.is_none() || room.kind == RoomKind::Random {
        return (String::new(), colors.text_dim);
    }
    match player.hold {
        ChartHold::Downloading(percent) => (fill(OnlineText::Downloading, &[&percent]), colors.warn),
        ChartHold::Missing => plain(OnlineText::MissingTheChart, OUT_OF_IT),
        ChartHold::Have if player.ready => plain(OnlineText::Ready, WELL),
        ChartHold::Have if player.player == room.host => plain(OnlineText::HasTheChart, WELL),
        ChartHold::Have => plain(OnlineText::NotReady, colors.text_dim),
        ChartHold::Unknown => (String::new(), colors.text_dim),
    }
}

fn draw_players(pen: &mut Pen<'_, '_>, state: &OnlineState, online: &OnlineMatch, room: &RoomView, top: f32, now: Instant) {
    let seats = room.rules.max_players.min(MAX_PLAYERS);
    pen.caption(MARGIN, top, &fill(OnlineText::Players, &[&room.players.len(), &seats]));
    let top = top + CAPTION_H;
    let room_left = FOOT_LINE_Y - top - GAP;
    let pitch = (room_left / f32::from(seats.max(1))).min(ROW_PITCH);
    for seat in 0..usize::from(seats) {
        let rect = Rect::new(MARGIN, top + seat as f32 * pitch, LEFT_W, pitch - GAP * 0.4);
        let Some(player) = room.players.get(seat) else {
            pen.canvas.fill_rect(rect, pen.colors.row_odd);
            pen.text(rect.x + ROW_PAD, centred(rect.y, rect.h, SMALL_SCALE), SMALL_SCALE, pen.colors.text_muted, say(OnlineText::EmptySeat));
            continue;
        };
        let (mut standing, mut color) = standing_of(player, room, &pen.colors);
        let row = Row::Player(player.player);
        if pen.rows.get(pen.cursor) == Some(&row) {
            let is_doubted = state.is_doubted(Doubtful::PutOut(player.player), now);
            standing = say(if is_doubted { OnlineText::PutOutForSure } else { OnlineText::PutOut }).to_owned();
            color = pen.colors.warn;
        }
        let mut label = player.name.clone();
        for (applies, tag) in [(player.player == room.host && room.kind != RoomKind::Random, OnlineText::Host), (player.player == online.me, OnlineText::You)] {
            if applies {
                label = format!("{label}   [{}]", say(tag));
            }
        }
        if player.wins > 0 {
            label = format!("{label}   {}", fill(OnlineText::Wins, &[&player.wins]));
        }
        pen.row(rect, row, &RowText { label: &label, value: Some((&standing, color)), ..RowText::default() });
        if let ChartHold::Downloading(percent) = player.hold {
            let done = rect.w * f32::from(percent.min(100)) / PERCENT;
            pen.canvas.fill_rect(Rect::new(rect.x, rect.y + rect.h - BAR_H, done, BAR_H), pen.colors.warn);
        }
    }
}

/// What the player can do in the room, down the right column. Answers where the rules begin.
fn draw_actions(pen: &mut Pen<'_, '_>, state: &OnlineState, online: &OnlineMatch, room: &RoomView, now: Instant) -> f32 {
    let mut y = TOP;
    if room.kind == RoomKind::Random
        && let Some(left) = room.starts_at_us.and_then(|at| online.time_until(at))
    {
        pen.text(RIGHT_X, y, TITLE_SCALE, pen.colors.text, &fill(OnlineText::NextIn, &[&left.as_secs()]));
        y += TITLE_SCALE * TEXT_LINE + GROUP_GAP;
    }
    let is_ready = room.players.iter().any(|player| player.player == online.me && player.ready);
    let actions: Vec<Row> = pen.rows.iter().copied().filter(|row| !matches!(row, Row::Rule(_) | Row::Player(_))).collect();
    for row in actions {
        let label = match row {
            Row::Start => start_label(online, room),
            Row::PickASong => say(OnlineText::PickASong).to_owned(),
            Row::Ready => say(if is_ready { OnlineText::NotReadyAfterAll } else { OnlineText::GetReady }).to_owned(),
            Row::GetTheChart => say(OnlineText::GetTheChart).to_owned(),
            Row::CopyCode => say(OnlineText::CopyCode).to_owned(),
            Row::Leave => say(if state.is_doubted(Doubtful::Leave, now) { OnlineText::LeaveForSure } else { OnlineText::LeaveRoom }).to_owned(),
            _ => continue,
        };
        let is_first_thing = matches!(row, Row::Ready | Row::GetTheChart) || (row == Row::Start && room.chart.is_some());
        let label_color = is_first_thing.then_some(WELL);
        pen.row(Rect::new(RIGHT_X, y, RIGHT_W, ROW_H), row, &RowText { label: &label, label_color, ..RowText::default() });
        y += ROW_PITCH;
    }
    y + GROUP_GAP
}

/// What the start row says: when it can be pressed, and who it leaves behind.
fn start_label(online: &OnlineMatch, room: &RoomView) -> String {
    let locked = room.locked_until_us.and_then(|until| online.time_until(until)).filter(|left| !left.is_zero());
    if let Some(left) = locked {
        return fill(OnlineText::StartIn, &[&(left.as_secs() + 1)]);
    }
    let not_ready = room.players.iter().filter(|player| player.player != room.host && !(player.ready && player.online)).count();
    let is_worth_saying = not_ready > 0 && not_ready + 1 < room.players.len();
    if is_worth_saying { fill(OnlineText::StartWithout, &[&not_ready]) } else { say(OnlineText::Start).to_owned() }
}

/// What a rule of the room is called and is set to.
fn rule_text(rule: Rule, rules: &RoomRules) -> (OnlineText, String) {
    let words = |text: OnlineText| say(text).to_owned();
    match rule {
        Rule::LongNotes => {
            let mode = match rules.long_notes {
                LongNoteRule::Ln => "LN",
                LongNoteRule::Cn => "CN",
                LongNoteRule::Hcn => "HCN",
            };
            (OnlineText::LnMode, mode.to_owned())
        }
        Rule::Judge => {
            let judge = match rules.judge {
                JudgeRule::Beatoraja => "BEATORAJA",
                JudgeRule::Lr2 => "LR2",
            };
            (OnlineText::JudgeRule, judge.to_owned())
        }
        Rule::Arrangement => (OnlineText::Arrangement, words(if rules.shared_random { OnlineText::ArrangementShared } else { OnlineText::ArrangementOwn })),
        Rule::ScratchAuto => (OnlineText::ScratchAuto, words(if rules.scratch_auto { OnlineText::Allowed } else { OnlineText::NotAllowed })),
        Rule::Seats => (OnlineText::Seats, rules.max_players.to_string()),
    }
}

fn draw_rules(pen: &mut Pen<'_, '_>, online: &OnlineMatch, room: &RoomView, top: f32) {
    pen.caption(RIGHT_X, top, say(OnlineText::Rules));
    let mut y = top + CAPTION_H;
    let is_host = room.host == online.me && room.kind != RoomKind::Random;
    for rule in Rule::ALL {
        if room.kind == RoomKind::Random && rule == Rule::Seats {
            continue;
        }
        let (name, value) = rule_text(rule, &room.rules);
        let color = if is_host { pen.colors.text } else { pen.colors.text_dim };
        let text = RowText { label: say(name), label_color: Some(pen.colors.text_muted), value: Some((&value, color)), is_changed_across: is_host };
        pen.row(Rect::new(RIGHT_X, y, RIGHT_W, ROW_H - GAP * 0.6), Row::Rule(rule), &text);
        y += ROW_PITCH - GAP * 0.6;
    }
    pen.caption(RIGHT_X, y + GAP * 0.4, &fit_text(say(OnlineText::OwnSettingsNote), SMALL_SCALE, RIGHT_W));
}

/// The song of the room for a player who is not playing it: who has loaded it, and then how everyone
/// stands.
fn draw_watching(pen: &mut Pen<'_, '_>, state: &OnlineState, shared: &AppShared, room: &RoomView, now: Instant) {
    let online = &shared.online;
    pen.heading(say(OnlineText::Title), &room_title(room), online);
    pen.keys(say(OnlineText::RandomRoomKeys));
    let card = Rect::new(MARGIN, TOP + CAPTION_H, LEFT_W, CARD_H);
    pen.caption(MARGIN, TOP, say(OnlineText::ThisSong));
    draw_chart(pen, card, room.chart.as_ref(), "");
    let top = card.y + card.h + GROUP_GAP;
    let rows = online.song.as_ref().map(|song| song.rows.as_slice()).unwrap_or_default();
    if rows.is_empty() {
        draw_players(pen, state, online, room, top, now);
        pen.caption(RIGHT_X, TOP, say(OnlineText::StartsTogether));
    } else {
        pen.caption(MARGIN, top, say(OnlineText::Standings));
        for (at, row) in rows.iter().enumerate() {
            let y = top + CAPTION_H + at as f32 * ROW_PITCH;
            let place = row.rank.map_or_else(|| NO_FIGURE.to_owned(), |rank| rank.to_string());
            let (note, color) = live_note(row.state, &pen.colors);
            let label = format!("{place}   {}   {note}", online.name_of(row.player));
            let label_color = (row.player != online.me).then_some(color);
            let value = row.score.ex.to_string();
            let text = RowText { label: &label, label_color, value: Some((&value, pen.colors.text)), is_changed_across: false };
            pen.row(Rect::new(MARGIN, y, LEFT_W, ROW_H), Row::Player(row.player), &text);
        }
    }
    let leave = say(if state.is_doubted(Doubtful::Leave, now) { OnlineText::LeaveForSure } else { OnlineText::LeaveRoom });
    pen.row(Rect::new(RIGHT_X, TOP + CAPTION_H, RIGHT_W, ROW_H), Row::Leave, &RowText { label: leave, ..RowText::default() });
}

/// What is said of a player beside their score, and the colour they are written in.
pub(super) fn live_note(state: LiveState, colors: &Theme) -> (&'static str, Color) {
    match state {
        LiveState::Playing | LiveState::Other => ("", colors.text),
        LiveState::Finished => (say(OnlineText::FinishedSong), colors.text),
        LiveState::Reconnecting => (say(OnlineText::Away), colors.warn),
        LiveState::Forfeited => (say(OnlineText::GaveUp), colors.text_muted),
        LiveState::Lost => (say(OnlineText::LostConnection), colors.text_muted),
    }
}

fn draw_result(pen: &mut Pen<'_, '_>, shared: &AppShared, room: &RoomView) {
    let online = &shared.online;
    let Some(result) = &online.result else {
        return;
    };
    let kicker = format!("{}   {}   {}", say(OnlineText::Title), room_title(room), say(OnlineText::Result));
    pen.heading(&kicker, &result.chart.title, online);
    pen.keys(say(OnlineText::ResultKeys));
    let columns = [
        (RESULT_EX_X, say(OnlineText::ExScore)),
        (RESULT_BEHIND_X, say(OnlineText::Behind)),
        (RESULT_RATE_X, say(OnlineText::Rate)),
        (RESULT_BP_X, say(OnlineText::BadPoor)),
        (RESULT_COMBO_X, say(OnlineText::MaxCombo)),
    ];
    for (x, name) in columns {
        pen.caption(MARGIN + x, TOP, name);
    }
    let best = result.rows.iter().filter(|row| row.rank.is_some()).map(|row| row.ex).max().unwrap_or(0);
    for (at, row) in result.rows.iter().take(usize::from(MAX_PLAYERS)).enumerate() {
        let rect = Rect::new(MARGIN, TOP + CAPTION_H + at as f32 * RESULT_PITCH, WIDTH - MARGIN * 2.0, RESULT_ROW_H);
        draw_result_row(pen, rect, row, best, row.player == online.me);
    }
    if let Some(at) = pen.rows.iter().position(|row| *row == Row::CloseResult) {
        pen.hot.push((Rect::new(0.0, 0.0, WIDTH, HEIGHT), Hot::OnlineRow(at)));
    }
}

fn draw_result_row(pen: &mut Pen<'_, '_>, rect: Rect, row: &ResultRow, best: u32, is_me: bool) {
    pen.canvas.fill_rect(rect, if is_me { pen.colors.button } else { pen.colors.panel });
    let ink = pen.colors.text;
    let place = row.rank.map_or_else(|| NO_FIGURE.to_owned(), |rank| rank.to_string());
    pen.text(rect.x + ROW_PAD, centred(rect.y, rect.h, RANK_SCALE), RANK_SCALE, ink, &place);
    let (lamp, lamp_color) = match (row.state, &row.score) {
        (LiveState::Finished, Some(score)) => clear_label_color(clear_type_from_id(score.lamp)),
        (LiveState::Playing, _) => (say(OnlineText::Playing), pen.colors.text_muted),
        (state, _) => live_note(state, &pen.colors),
    };
    pen.canvas.fill_rect(Rect::new(rect.x + RESULT_NAME_X - GAP, rect.y + GAP, CARD_EDGE, rect.h - GAP * 2.0), lamp_color);
    let name = if is_me { format!("{}   [{}]", row.name, say(OnlineText::You)) } else { row.name.clone() };
    pen.text(rect.x + RESULT_NAME_X + GAP * 0.5, rect.y + GAP, TEXT_SCALE, ink, &fit_text(&name, TEXT_SCALE, RESULT_NAME_W));
    pen.text(rect.x + RESULT_NAME_X + GAP * 0.5, rect.y + rect.h - CAPTION_H, SMALL_SCALE, pen.colors.text_dim, lamp);
    let ceiling = max_ex(row.scored_notes);
    let rate = (ceiling > 0).then(|| row.ex as f32 / ceiling as f32 * PERCENT);
    let figures = [
        (RESULT_EX_X, row.ex.to_string()),
        (RESULT_BEHIND_X, if row.rank.is_none() || row.ex >= best { NO_FIGURE.to_owned() } else { format!("-{}", best - row.ex) }),
        (RESULT_RATE_X, rate.map_or_else(|| NO_FIGURE.to_owned(), |rate| format!("{rate:.2}%"))),
        (RESULT_BP_X, row.score.map_or_else(|| NO_FIGURE.to_owned(), |score| score.bp().to_string())),
        (RESULT_COMBO_X, row.score.map_or_else(|| NO_FIGURE.to_owned(), |score| score.max_combo.to_string())),
    ];
    for (x, figure) in figures {
        pen.text(rect.x + x, centred(rect.y, rect.h, FIGURE_SCALE), FIGURE_SCALE, ink, &figure);
    }
    pen.text(rect.x + RESULT_WINS_X, centred(rect.y, rect.h, TEXT_SCALE), TEXT_SCALE, pen.colors.text_dim, &fill(OnlineText::Wins, &[&row.wins]));
    if row.state == LiveState::Finished {
        let (rank, color) = RANK_BANDS[dj_rank(row.ex, ceiling)];
        draw_text_centered(pen.canvas, rect.x + rect.w - RESULT_RANK_W * 0.5 - GAP, centred(rect.y, rect.h, FIGURE_SCALE), FIGURE_SCALE, color, rank);
    }
}
