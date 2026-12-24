//! What a day of play came to: how much was played, and which charts got a higher lamp or a higher
//! score than they had the day before.
//!
//! It opens on today and turns to the other days something was played on. A day is the machine's own
//! ([`LocalDay`]), and what it came to is read off the score database when the screen turns to it
//! ([`rbms_store::scoredb::ScoreDb::played_between`]).

use std::time::{SystemTime, UNIX_EPOCH};

use rbms_model::translations::Catalog;
use rbms_render::text::language;
use rbms_render::{Color, Rect, Renderer, draw_text, draw_text_right, fit_text, text_width, theme};
use rbms_store::scoredb::{PlayedChart, PlayedStretch, ScoreDb, ScoreDbError};
use winit::keyboard::KeyCode;

use crate::format::stored_lamp_label_color;
use crate::local_day::LocalDay;
use crate::notify::{Level, notify_text};
use crate::stage::{Canvas, FrameCtx, KeyInput, StageHandler, Transition};
use crate::text::menus::today::TodayText;
use crate::{AppShared, CH, CW};

/// The room left at either side of the screen, and the width between.
const LEFT: f32 = 42.0;
const WIDE: f32 = CW as f32 - LEFT * 2.0;

const TITLE_Y: f32 = 36.0;
const TITLE_SCALE: f32 = 3.0;
const DATE_Y: f32 = 46.0;
const DATE_SCALE: f32 = 1.6;
const RULE_Y: f32 = 78.0;

/// The six figures along the top.
const FIGURES: usize = 6;
const FIGURE_GAP: f32 = 8.0;
const FIGURE_Y: f32 = 94.0;
const FIGURE_H: f32 = 80.0;
const FIGURE_PAD: f32 = 14.0;
const FIGURE_LABEL_DROP: f32 = 13.0;
const FIGURE_LABEL_SCALE: f32 = 1.2;
const FIGURE_VALUE_DROP: f32 = 36.0;
const FIGURE_VALUE_SCALE: f32 = 2.8;

/// The two lists under them, side by side.
const LIST_GAP: f32 = 26.0;
const LIST_W: f32 = (WIDE - LIST_GAP) / 2.0;
const LIST_HEAD_Y: f32 = 194.0;
const LIST_HEAD_SCALE: f32 = 1.5;
const ROW_TOP: f32 = 222.0;
const ROW_PITCH: f32 = 42.0;
const ROW_H: f32 = 36.0;
const ROW_PAD: f32 = 14.0;
const ROW_TEXT_DROP: f32 = 11.0;
const ROW_SCALE: f32 = 1.4;
/// How many rows of a list are on the screen at once.
const ROWS_SHOWN: usize = 10;

/// The strip of a lamp's colour at the left of its row, the gap a title keeps from what is right of
/// it, and where the EX of a score's row ends from the right of the row.
const LAMP_STRIP_W: f32 = 5.0;
const TITLE_CLEAR: f32 = 16.0;
const SCORE_RIGHT: f32 = 110.0;

const KEYS_Y: f32 = CH as f32 - 40.0;
const KEYS_SCALE: f32 = 1.3;

const MILLIS_PER_MINUTE: i64 = 60_000;
const MINUTES_PER_HOUR: i64 = 60;

/// The days of the week, Sunday first ([`LocalDay::week_day`]).
const WEEK: [TodayText; 7] =
    [TodayText::Sunday, TodayText::Monday, TodayText::Tuesday, TodayText::Wednesday, TodayText::Thursday, TodayText::Friday, TodayText::Saturday];

/// `count` with a comma every three digits.
fn grouped(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// How long `playtime_ms` is, in whole minutes.
fn play_time(playtime_ms: i64) -> String {
    let minutes = playtime_ms / MILLIS_PER_MINUTE;
    match minutes / MINUTES_PER_HOUR {
        0 => TodayText::Minutes.fill(language(), &[&minutes]),
        hours => TodayText::HoursAndMinutes.fill(language(), &[&hours, &(minutes % MINUTES_PER_HOUR)]),
    }
}

/// The screen: the day it is on, what that day came to, and how far its lists are scrolled.
pub(crate) struct TodayState {
    today: LocalDay,
    day: LocalDay,
    stretch: PlayedStretch,
    scrolled: usize,
}

impl TodayState {
    /// The screen on the day it is now.
    pub(crate) fn new(shared: &AppShared) -> TodayState {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
        TodayState::at(shared, now)
    }

    /// The screen as it is opened at the epoch second `now`.
    pub(crate) fn at(shared: &AppShared, now: i64) -> TodayState {
        let today = LocalDay::of(now);
        let mut state = TodayState { today, day: today, stretch: PlayedStretch::default(), scrolled: 0 };
        state.turn_to(shared, today);
        state
    }

    /// Read what the player's database says, telling the player and answering `None` when it cannot be
    /// read. A database that is not open says nothing, which the player has been told of already.
    fn ask<T>(shared: &AppShared, question: impl FnOnce(&ScoreDb) -> Result<T, ScoreDbError>) -> Option<T> {
        shared.scoredb.as_ref().and_then(|db| question(db).map_err(|error| notify_text(Level::Error, TodayText::NotRead, &[&error])).ok())
    }

    fn turn_to(&mut self, shared: &AppShared, day: LocalDay) {
        self.day = day;
        self.scrolled = 0;
        self.stretch = TodayState::ask(shared, |db| db.played_between(day.from, day.to)).unwrap_or_default();
    }

    /// Turn to the nearest earlier day something was played on.
    fn turn_back(&mut self, shared: &AppShared) {
        if let Some(played) = TodayState::ask(shared, |db| db.last_play_before(self.day.from)).flatten() {
            self.turn_to(shared, LocalDay::of(played));
        }
    }

    /// Turn to the nearest later day something was played on, and to today after the last of them.
    fn turn_on(&mut self, shared: &AppShared) {
        if self.day.from >= self.today.from {
            return;
        }
        let played = TodayState::ask(shared, |db| db.first_play_from(self.day.to)).flatten();
        let next = played.map(LocalDay::of).filter(|day| day.from < self.today.from).unwrap_or(self.today);
        self.turn_to(shared, next);
    }

    fn lamps_up(&self) -> Vec<&PlayedChart> {
        self.stretch.charts.iter().filter(|chart| chart.lamp_raised().is_some()).collect()
    }

    fn scores_up(&self) -> Vec<&PlayedChart> {
        self.stretch.charts.iter().filter(|chart| chart.score_raised().is_some()).collect()
    }

    /// How far the lists can be scrolled: until the last row of the longer one is on the screen.
    fn furthest(&self) -> usize {
        self.lamps_up().len().max(self.scores_up().len()).saturating_sub(ROWS_SHOWN)
    }

    fn draw_figures(&self, canvas: &mut Canvas<'_>) {
        let colors = theme();
        let stretch = &self.stretch;
        let figures: [(TodayText, String); FIGURES] = [
            (TodayText::Plays, grouped(u64::from(stretch.plays))),
            (TodayText::Notes, grouped(stretch.notes)),
            (TodayText::PlayTime, play_time(stretch.playtime_ms)),
            (TodayText::Clears, grouped(u64::from(stretch.clears))),
            (TodayText::LampsUp, grouped(self.lamps_up().len() as u64)),
            (TodayText::ScoresUp, grouped(self.scores_up().len() as u64)),
        ];
        let wide = (WIDE - FIGURE_GAP * (FIGURES - 1) as f32) / FIGURES as f32;
        for (place, (label, value)) in figures.iter().enumerate() {
            let x = LEFT + (wide + FIGURE_GAP) * place as f32;
            canvas.fill_rect(Rect::new(x, FIGURE_Y, wide, FIGURE_H), colors.panel);
            draw_text(canvas, x + FIGURE_PAD, FIGURE_Y + FIGURE_LABEL_DROP, FIGURE_LABEL_SCALE, colors.text_muted, label.get(language()));
            draw_text(canvas, x + FIGURE_PAD, FIGURE_Y + FIGURE_VALUE_DROP, FIGURE_VALUE_SCALE, colors.text, value);
        }
    }

    /// A list of charts under `heading` from `x` on: what stands right of a title and the colour of the
    /// strip at its left are `row`'s to say, which answers how much room it took.
    fn draw_list(
        &self,
        canvas: &mut Canvas<'_>,
        x: f32,
        heading: TodayText,
        charts: &[&PlayedChart],
        row: impl Fn(&mut Canvas<'_>, Rect, &PlayedChart) -> f32,
    ) {
        let colors = theme();
        draw_text(canvas, x, LIST_HEAD_Y, LIST_HEAD_SCALE, colors.text_dim, heading.get(language()));
        if charts.is_empty() {
            draw_text(canvas, x, ROW_TOP + ROW_TEXT_DROP, ROW_SCALE, colors.text_muted, TodayText::NothingRaised.get(language()));
        }
        for (line, chart) in charts.iter().skip(self.scrolled).take(ROWS_SHOWN).enumerate() {
            let bar = Rect::new(x, ROW_TOP + ROW_PITCH * line as f32, LIST_W, ROW_H);
            canvas.fill_rect(bar, colors.panel);
            let taken = row(canvas, bar, chart);
            let title = fit_text(&chart.title, ROW_SCALE, bar.w - ROW_PAD * 2.0 - taken - TITLE_CLEAR);
            draw_text(canvas, bar.x + ROW_PAD, bar.y + ROW_TEXT_DROP, ROW_SCALE, colors.text, &title);
        }
    }
}

/// The lamp a chart had and the one it got, at the right of its row.
fn draw_lamp_row(canvas: &mut Canvas<'_>, bar: Rect, chart: &PlayedChart) -> f32 {
    let Some((before, after)) = chart.lamp_raised() else {
        return 0.0;
    };
    let (_, strip) = stored_lamp_label_color(after);
    canvas.fill_rect(Rect::new(bar.x, bar.y, LAMP_STRIP_W, bar.h), strip);
    let told = format!("{} > {}", stored_lamp_label_color(before).0, stored_lamp_label_color(after).0);
    draw_text_right(canvas, bar.x + bar.w - ROW_PAD, bar.y + ROW_TEXT_DROP, ROW_SCALE, theme().text, &told);
    text_width(&told, ROW_SCALE)
}

/// The EX a chart has now and how much of it is new, at the right of its row.
fn draw_score_row(canvas: &mut Canvas<'_>, bar: Rect, chart: &PlayedChart) -> f32 {
    let Some((before, after)) = chart.score_raised() else {
        return 0.0;
    };
    let gained = before.map_or_else(|| TodayText::FirstScore.get(language()).to_owned(), |before| format!("+{}", grouped(u64::from(after - before))));
    let now = grouped(u64::from(after));
    let right = bar.x + bar.w - ROW_PAD;
    draw_text_right(canvas, right, bar.y + ROW_TEXT_DROP, ROW_SCALE, Color::CYAN, &gained);
    draw_text_right(canvas, right - SCORE_RIGHT, bar.y + ROW_TEXT_DROP, ROW_SCALE, theme().text, &now);
    SCORE_RIGHT + text_width(&now, ROW_SCALE)
}

impl StageHandler for TodayState {
    fn update(&mut self, _ctx: &mut FrameCtx<'_>) -> Transition {
        Transition::Stay
    }

    fn handle_key(&mut self, ctx: &mut FrameCtx<'_>, key: KeyInput<'_>) -> Transition {
        if !key.pressed {
            return Transition::Stay;
        }
        match key.code {
            KeyCode::Escape | KeyCode::Enter | KeyCode::NumpadEnter => return Transition::Back,
            KeyCode::ArrowLeft => self.turn_back(ctx.shared),
            KeyCode::ArrowRight => self.turn_on(ctx.shared),
            KeyCode::ArrowUp => self.scrolled = self.scrolled.saturating_sub(1),
            KeyCode::ArrowDown => self.scrolled = (self.scrolled + 1).min(self.furthest()),
            _ => {}
        }
        Transition::Stay
    }

    fn draw(&mut self, _ctx: &mut FrameCtx<'_>, canvas: &mut Canvas<'_>) {
        let colors = theme();
        canvas.clear_bga();
        canvas.clear(colors.bg);
        let title = if self.day == self.today { TodayText::Today } else { TodayText::AnotherDay };
        draw_text(canvas, LEFT, TITLE_Y, TITLE_SCALE, colors.text, title.get(language()));
        let (year, month, day) = self.day.date();
        let date = TodayText::Date.fill(language(), &[&year, &month, &day, &WEEK[self.day.week_day()].get(language())]);
        draw_text_right(canvas, LEFT + WIDE, DATE_Y, DATE_SCALE, colors.text_dim, &date);
        canvas.fill_rect(Rect::new(LEFT, RULE_Y, WIDE, 1.0), colors.divider);
        self.draw_figures(canvas);
        if self.stretch.plays == 0 {
            draw_text(canvas, LEFT, LIST_HEAD_Y, LIST_HEAD_SCALE, colors.text_dim, TodayText::NothingPlayed.get(language()));
        } else {
            self.draw_list(canvas, LEFT, TodayText::LampsUp, &self.lamps_up(), draw_lamp_row);
            self.draw_list(canvas, LEFT + LIST_W + LIST_GAP, TodayText::ScoresUp, &self.scores_up(), draw_score_row);
        }
        draw_text(canvas, LEFT, KEYS_Y, KEYS_SCALE, colors.text_muted, TodayText::Keys.get(language()));
    }
}

#[cfg(test)]
mod tests;
