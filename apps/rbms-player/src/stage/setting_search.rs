//! Finding a setting by its name, wherever it is: on the settings screen, on the PLAY menu or on the
//! skin menu.
//!
//! A row is found by what it is called in the language the screens are drawn in, by its English name,
//! and by what is said of it, in that order. The rows are the ones the three screens list right now, so
//! a row that is not on a screen is not found either.
//!
//! The screen takes the place of the one it was opened from. Enter opens the screen a row is on with the
//! cursor on the row, and Escape goes back to where the search was asked for.

use rbms_config::{SettingTab, descriptor};
use rbms_model::translations::Catalog;
use rbms_render::text::language;
use rbms_render::{Rect, Renderer, draw_text, draw_text_right, fit_text, text_width, theme};
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use crate::settings_ui::SettingRow;
use crate::stage::{Canvas, FrameCtx, KeyInput, PlayMenuState, SettingsState, SkinMenuState, Stage, StageHandler, Transition, is_left_press};
use crate::text::menus::setting_search::SettingSearchText;
use crate::textedit::{ImeEdit, edit_key};
use crate::{AppShared, CH, CW, Hot};

/// The key that opens the screen from the three it finds rows on, and what the lines of keys call it.
pub(crate) const FIND_KEY: KeyCode = KeyCode::Slash;
pub(crate) const FIND_KEY_NAME: &str = "/";

/// The room left at either side of the screen, and the width between.
const LEFT: f32 = 42.0;
const WIDE: f32 = CW as f32 - LEFT * 2.0;

const TITLE_Y: f32 = 30.0;
const TITLE_SCALE: f32 = 3.0;
const RULE_Y: f32 = 72.0;

const BOX_Y: f32 = 86.0;
const BOX_H: f32 = 44.0;
const BOX_PAD: f32 = 16.0;
const BOX_TEXT_DROP: f32 = 12.0;
const BOX_SCALE: f32 = 1.9;
const COUNT_DROP: f32 = 15.0;
const COUNT_SCALE: f32 = 1.3;
const CARET_W: f32 = 2.0;
const CARET_H: f32 = 24.0;

const ROW_TOP: f32 = 146.0;
const ROW_PITCH: f32 = 50.0;
const ROW_H: f32 = 45.0;
const ROW_PAD: f32 = 16.0;
const ROW_SCALE: f32 = 1.5;
const ROW_TEXT_DROP: f32 = 14.0;
const NOTE_SCALE: f32 = 1.1;
const NOTE_DROP: f32 = 17.0;
const ROWS_SHOWN: usize = 10;

/// Where what is said of a row, where it is and what it holds stand, and how much room each has.
const SAID_X: f32 = LEFT + 330.0;
const PLACE_RIGHT: f32 = LEFT + WIDE - 230.0;
const PLACE_ROOM: f32 = 190.0;
const COLUMN_GAP: f32 = 16.0;

const KEYS_Y: f32 = CH as f32 - 40.0;
const KEYS_SCALE: f32 = 1.2;

/// A row of one of the three screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FoundAt {
    /// A group of the settings screen, and the place in it of the row.
    Settings(SettingTab, usize),
    /// The PLAY menu previewing one of its modes, and the place of the row in its list.
    Play { mode: usize, row: usize },
    /// The skin menu's row at a place of its list.
    Skin(usize),
}

impl FoundAt {
    /// The screen it is on, with the cursor on the row.
    fn stage(self) -> Stage {
        match self {
            FoundAt::Settings(tab, row) => Stage::Settings(SettingsState::at(tab, row)),
            FoundAt::Play { mode, row } => PlayMenuState::stage_at(mode, row),
            FoundAt::Skin(place) => SkinMenuState::stage_at(place),
        }
    }
}

/// One row that can be found.
#[derive(Debug, Clone)]
pub(crate) struct Findable {
    pub(crate) at: FoundAt,
    pub(crate) label: String,
    /// What the row is called in English, which is what a guide in another language may call it.
    pub(crate) english: String,
    pub(crate) said: String,
    pub(crate) value: String,
    /// The group of its screen it is listed under, or nothing.
    pub(crate) group: String,
}

impl Findable {
    /// One of the rows of the settings table or of a skin document, with what is said of it and what it
    /// reads.
    pub(crate) fn new(at: FoundAt, row: SettingRow, label: String, said: String, value: String, group: String) -> Findable {
        let english = match row {
            SettingRow::Fixed(id) => descriptor(id).label.to_owned(),
            SettingRow::Skin(_) => label.clone(),
        };
        Findable { at, label, english, said, value, group }
    }
}

/// How well a row answers what was typed, the best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Answer {
    NameBegins,
    NameHolds,
    SaidOfIt,
}

/// `text` as it is compared: without case, spaces or the marks names are written with, since nobody
/// types those the way a screen writes them.
fn folded(text: &str) -> String {
    text.chars().filter(|letter| letter.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// A row with its names as they are compared.
struct Entry {
    row: Findable,
    names: [String; 2],
    said: String,
}

impl Entry {
    fn new(row: Findable) -> Entry {
        let names = [folded(&row.label), folded(&row.english)];
        let said = folded(&row.said);
        Entry { row, names, said }
    }

    /// How the row answers `words`, all of which it has to hold.
    fn answer(&self, words: &[String]) -> Option<Answer> {
        let whole: String = words.concat();
        if self.names.iter().any(|name| name.starts_with(&whole)) {
            return Some(Answer::NameBegins);
        }
        let named = |word: &String| self.names.iter().any(|name| name.contains(word));
        if words.iter().all(named) {
            return Some(Answer::NameHolds);
        }
        words.iter().all(|word| named(word) || self.said.contains(word)).then_some(Answer::SaidOfIt)
    }
}

/// The screen: every row there is, what has been typed, and the rows that answer it.
pub(crate) struct SettingSearchState {
    from: FoundAt,
    entries: Vec<Entry>,
    typed: ImeEdit,
    /// The rows that answer, by their place in `entries`.
    found: Vec<usize>,
    sel: usize,
    paste_held: bool,
}

impl SettingSearchState {
    /// The screen as it is asked for on `from`, every row of the three screens read.
    pub(crate) fn stage(shared: &AppShared, from: FoundAt) -> Stage {
        let mode = if let FoundAt::Play { mode, .. } = from { mode } else { 0 };
        let play = PlayMenuState::findable(shared, mode).into_iter();
        let rows = play.chain(SettingsState::findable(shared)).chain(SkinMenuState::findable(shared));
        let entries = rows.map(Entry::new).collect();
        Stage::SettingSearch(Box::new(SettingSearchState { from, entries, typed: ImeEdit::default(), found: Vec::new(), sel: 0, paste_held: false }))
    }

    /// Look for what is typed. Nothing typed finds nothing: the list would be every setting there is.
    fn look(&mut self) {
        let words: Vec<String> = self.typed.line().text().split_whitespace().map(folded).filter(|word| !word.is_empty()).collect();
        let mut answers: Vec<(Answer, usize)> = match words.is_empty() {
            true => Vec::new(),
            false => self.entries.iter().enumerate().filter_map(|(at, entry)| entry.answer(&words).map(|answer| (answer, at))).collect(),
        };
        answers.sort_unstable();
        self.found = answers.into_iter().map(|(_, at)| at).collect();
        self.sel = 0;
    }

    /// The screen the found row at `place` is on, with the cursor on the row.
    fn go_to(&self, place: usize) -> Transition {
        self.found.get(place).map_or(Transition::Stay, |at| Transition::To(self.entries[*at].row.at.stage()))
    }

    fn draw_box(&self, canvas: &mut Canvas<'_>) {
        let colors = theme();
        canvas.fill_rect(Rect::new(LEFT, BOX_Y, WIDE, BOX_H), colors.panel);
        let line = self.typed.line();
        let composing = self.typed.composing().map(|composing| composing.text.as_str()).unwrap_or_default();
        let before: String = line.text().chars().take(line.cursor()).chain(composing.chars()).collect();
        let after: String = line.text().chars().skip(line.cursor()).collect();
        let (x, y) = (LEFT + BOX_PAD, BOX_Y + BOX_TEXT_DROP);
        if before.is_empty() && after.is_empty() {
            draw_text(canvas, x + BOX_PAD, y, BOX_SCALE, colors.text_muted, SettingSearchText::Prompt.get(language()));
        } else {
            draw_text(canvas, x, y, BOX_SCALE, colors.text, &format!("{before}{after}"));
            let count = SettingSearchText::Found.fill(language(), &[&self.found.len()]);
            draw_text_right(canvas, LEFT + WIDE - BOX_PAD, BOX_Y + COUNT_DROP, COUNT_SCALE, colors.text_dim, &count);
        }
        canvas.fill_rect(Rect::new(x + text_width(&before, BOX_SCALE), BOX_Y + (BOX_H - CARET_H) * 0.5, CARET_W, CARET_H), colors.text);
    }

    fn draw_found(&self, shared: &mut AppShared, canvas: &mut Canvas<'_>) {
        let colors = theme();
        let top = self.sel.saturating_sub(ROWS_SHOWN - 1).min(self.found.len().saturating_sub(ROWS_SHOWN));
        for (line, (place, at)) in self.found.iter().enumerate().skip(top).take(ROWS_SHOWN).enumerate() {
            let row = &self.entries[*at].row;
            let on = place == self.sel;
            let bar = Rect::new(LEFT, ROW_TOP + ROW_PITCH * line as f32, WIDE, ROW_H);
            shared.hot.push((bar, Hot::SettingRow(place)));
            canvas.fill_rect(bar, if on { colors.button } else { colors.panel });
            let label = fit_text(&row.label, ROW_SCALE, SAID_X - bar.x - ROW_PAD - COLUMN_GAP);
            draw_text(canvas, bar.x + ROW_PAD, bar.y + ROW_TEXT_DROP, ROW_SCALE, if on { colors.text } else { colors.text_dim }, &label);
            let said = fit_text(&row.said, NOTE_SCALE, PLACE_RIGHT - PLACE_ROOM - COLUMN_GAP - SAID_X);
            draw_text(canvas, SAID_X, bar.y + NOTE_DROP, NOTE_SCALE, colors.text_dim, &said);
            draw_text_right(canvas, PLACE_RIGHT, bar.y + NOTE_DROP, NOTE_SCALE, colors.text_muted, &fit_text(&told_place(row), NOTE_SCALE, PLACE_ROOM));
            let right = bar.x + bar.w - ROW_PAD;
            draw_text_right(canvas, right, bar.y + ROW_TEXT_DROP, ROW_SCALE, colors.text, &fit_text(&row.value, ROW_SCALE, right - PLACE_RIGHT - COLUMN_GAP));
        }
    }
}

/// Where a row is, the screen first.
fn told_place(row: &Findable) -> String {
    let screen = match row.at {
        FoundAt::Settings(..) => SettingSearchText::OnSettings,
        FoundAt::Play { .. } => SettingSearchText::OnPlay,
        FoundAt::Skin(_) => SettingSearchText::OnSkin,
    };
    let screen = screen.get(language());
    if row.group.is_empty() { screen.to_owned() } else { format!("{screen} > {}", row.group) }
}

impl StageHandler for SettingSearchState {
    fn update(&mut self, _ctx: &mut FrameCtx<'_>) -> Transition {
        Transition::Stay
    }

    fn handle_ime(&mut self, _ctx: &mut FrameCtx<'_>, ime: &winit::event::Ime) {
        if self.typed.apply_ime(ime) {
            self.look();
        }
    }

    fn handle_key(&mut self, _ctx: &mut FrameCtx<'_>, key: KeyInput<'_>) -> Transition {
        if matches!(key.code, KeyCode::ControlLeft | KeyCode::ControlRight | KeyCode::SuperLeft | KeyCode::SuperRight) {
            self.paste_held = key.pressed;
            return Transition::Stay;
        }
        if !key.pressed {
            return Transition::Stay;
        }
        match key.code {
            KeyCode::Escape => return Transition::To(self.from.stage()),
            KeyCode::Enter | KeyCode::NumpadEnter => return self.go_to(self.sel),
            KeyCode::ArrowUp => self.sel = self.sel.saturating_sub(1),
            KeyCode::ArrowDown => self.sel = (self.sel + 1).min(self.found.len().saturating_sub(1)),
            KeyCode::PageUp => self.sel = self.sel.saturating_sub(ROWS_SHOWN),
            KeyCode::PageDown => self.sel = (self.sel + ROWS_SHOWN).min(self.found.len().saturating_sub(1)),
            _ => {
                let before = self.typed.line().text().to_owned();
                edit_key(self.typed.line_mut(), &key, self.paste_held);
                if self.typed.line().text() != before {
                    self.look();
                }
            }
        }
        Transition::Stay
    }

    /// A press on a found row opens the screen it is on.
    fn handle_mouse(&mut self, ctx: &mut FrameCtx<'_>, at: (f32, f32), button: MouseButton, pressed: bool) -> Transition {
        match ctx.shared.hit_test(at) {
            Some(Hot::SettingRow(place)) if is_left_press(button, pressed) => self.go_to(place),
            _ => Transition::Stay,
        }
    }

    fn holds_keys(&self, _ctx: &FrameCtx<'_>) -> bool {
        true
    }

    fn draw(&mut self, ctx: &mut FrameCtx<'_>, canvas: &mut Canvas<'_>) {
        let colors = theme();
        canvas.clear_bga();
        canvas.clear(colors.bg);
        draw_text(canvas, LEFT, TITLE_Y, TITLE_SCALE, colors.text, SettingSearchText::Title.get(language()));
        canvas.fill_rect(Rect::new(LEFT, RULE_Y, WIDE, 1.0), colors.divider);
        self.draw_box(canvas);
        self.draw_found(ctx.shared, canvas);
        if self.found.is_empty() && !self.typed.line().text().trim().is_empty() {
            draw_text(canvas, LEFT, ROW_TOP + ROW_TEXT_DROP, ROW_SCALE, colors.text_dim, SettingSearchText::NothingFound.get(language()));
        }
        draw_text(canvas, LEFT, KEYS_Y, KEYS_SCALE, colors.text_muted, SettingSearchText::Keys.get(language()));
    }
}

#[cfg(test)]
mod tests;
