//! The sets of play settings: a list of them in the order a chart is held against them, and beside it
//! what the one under the cursor is for and what it holds.
//!
//! What a set is for is changed here. What it holds is not: the settings in use are always the ones the
//! other screens change, so a set is changed by using it.

use rbms_config::{Config, PRESET_BPM_MAX, PRESET_KEYS, PRESET_LEVEL_MAX, PRESET_NAME_CHARS, Preset, PresetCodeError, PresetValues, SettingId};
use rbms_model::translations::Catalog;
use rbms_render::text::language;
use rbms_render::{Rect, Renderer, draw_text, draw_text_right, fit_text, text_width, theme};
use winit::keyboard::KeyCode;

use crate::stage::preview_menu::shift_after;
use crate::stage::{Canvas, FrameCtx, KeyInput, StageHandler, Transition};
use crate::text::menus::presets::PresetText;
use crate::text::settings::row_label;
use crate::textedit::{ImeEdit, copy_text, edit_key, pasted_text};
use crate::{AppShared, CH, CW};

/// The room left at either side of the screen, and the width between.
const LEFT: f32 = 42.0;
const WIDE: f32 = CW as f32 - LEFT * 2.0;

const TITLE_Y: f32 = 30.0;
const TITLE_SCALE: f32 = 3.0;
const NOW_Y: f32 = 42.0;
const NOW_SCALE: f32 = 1.5;
const RULE_Y: f32 = 72.0;

/// The list at the left.
const LIST_Y: f32 = 88.0;
const LIST_W: f32 = 470.0;
const LINE_PITCH: f32 = 50.0;
const LINE_H: f32 = 45.0;
const LINE_PAD: f32 = 14.0;
const LINE_TEXT_DROP: f32 = 14.0;
const LINE_SCALE: f32 = 1.6;
const NOTE_SCALE: f32 = 1.1;
const NOTE_DROP: f32 = 8.0;
const NOTE_PITCH: f32 = 17.0;
const NOTE_ROOM: f32 = 200.0;
const LINES_SHOWN: usize = 10;

/// The set at the right.
const SIDE_X: f32 = LEFT + LIST_W + 34.0;
const SIDE_W: f32 = LEFT + WIDE - SIDE_X;
const ROW_PITCH: f32 = 30.0;
const ROW_H: f32 = 27.0;
const ROW_PAD: f32 = 14.0;
const ROW_TEXT_DROP: f32 = 7.0;
const ROW_SCALE: f32 = 1.3;
const HEAD_H: f32 = 24.0;
const HEAD_SCALE: f32 = 1.2;
const GROUP_GAP: f32 = 14.0;
const CARET_W: f32 = 2.0;
const CARET_H: f32 = 16.0;

const HELP_Y: f32 = CH as f32 - 104.0;
const SAID_Y: f32 = CH as f32 - 72.0;
const KEYS_Y: f32 = CH as f32 - 40.0;
const FOOT_SCALE: f32 = 1.2;

/// How far one press moves the end of a range, and with a shift key held.
const STEP: i32 = 1;
const WIDE_STEP: i32 = 10;

/// What a set is for, row by row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Name,
    Keys,
    BpmFrom,
    BpmTo,
    LevelFrom,
    LevelTo,
}

const FIELDS: [Field; 6] = [Field::Name, Field::Keys, Field::BpmFrom, Field::BpmTo, Field::LevelFrom, Field::LevelTo];

/// The settings of a set that are listed, a shade as its height.
const LISTED: [SettingId; 10] = [
    SettingId::HiSpeed,
    SettingId::GreenNumber,
    SettingId::FixHiSpeed,
    SettingId::SpeedFix,
    SettingId::LaneCover,
    SettingId::Lift,
    SettingId::Hidden,
    SettingId::Gauge,
    SettingId::Random,
    SettingId::LaneOption,
];

impl Field {
    fn label(self) -> PresetText {
        match self {
            Field::Name => PresetText::Name,
            Field::Keys => PresetText::Keys,
            Field::BpmFrom => PresetText::BpmFrom,
            Field::BpmTo => PresetText::BpmTo,
            Field::LevelFrom => PresetText::LevelFrom,
            Field::LevelTo => PresetText::LevelTo,
        }
    }

    fn value(self, set: &Preset) -> String {
        let any = || PresetText::Any.get(language()).to_owned();
        match self {
            Field::Name => set.name.clone(),
            Field::Keys if set.keys.is_empty() => any(),
            Field::Keys => set.keys.clone(),
            Field::BpmFrom if set.bpm_from == 0 => any(),
            Field::BpmFrom => set.bpm_from.to_string(),
            Field::BpmTo if set.bpm_to >= PRESET_BPM_MAX => any(),
            Field::BpmTo => set.bpm_to.to_string(),
            Field::LevelFrom if set.level_from == 0 => any(),
            Field::LevelFrom => set.level_from.to_string(),
            Field::LevelTo if set.level_to >= PRESET_LEVEL_MAX => any(),
            Field::LevelTo => set.level_to.to_string(),
        }
    }

    /// Move the row by `by`. One end of a range pushes the other along rather than passing it.
    fn step(self, set: &mut Preset, by: i32) {
        match self {
            Field::Name => {}
            Field::Keys => {
                let at = PRESET_KEYS.iter().position(|keys| *keys == set.keys).unwrap_or_default() as i32;
                set.keys = PRESET_KEYS[(at + by.signum()).rem_euclid(PRESET_KEYS.len() as i32) as usize].to_owned();
            }
            Field::BpmFrom => {
                set.bpm_from = (set.bpm_from + by).clamp(0, PRESET_BPM_MAX);
                set.bpm_to = set.bpm_to.max(set.bpm_from);
            }
            Field::BpmTo => {
                set.bpm_to = (set.bpm_to + by).clamp(0, PRESET_BPM_MAX);
                set.bpm_from = set.bpm_from.min(set.bpm_to);
            }
            Field::LevelFrom => {
                set.level_from = (set.level_from + by).clamp(0, PRESET_LEVEL_MAX);
                set.level_to = set.level_to.max(set.level_from);
            }
            Field::LevelTo => {
                set.level_to = (set.level_to + by).clamp(0, PRESET_LEVEL_MAX);
                set.level_from = set.level_from.min(set.level_to);
            }
        }
    }

    /// Have the row ask for nothing.
    fn clear(self, set: &mut Preset) {
        match self {
            Field::Name => {}
            Field::Keys => set.keys.clear(),
            Field::BpmFrom => set.bpm_from = 0,
            Field::BpmTo => set.bpm_to = PRESET_BPM_MAX,
            Field::LevelFrom => set.level_from = 0,
            Field::LevelTo => set.level_to = PRESET_LEVEL_MAX,
        }
    }
}

/// A range as it is written, or `None` for one that asks for nothing.
fn range(from: i32, to: i32, end: i32) -> Option<String> {
    let language = language();
    match (from > 0, to < end) {
        (false, false) => None,
        (true, false) => Some(PresetText::From.fill(language, &[&from])),
        (false, true) => Some(PresetText::UpTo.fill(language, &[&to])),
        (true, true) => Some(PresetText::Between.fill(language, &[&from, &to])),
    }
}

/// What a set is for, in one line.
fn told_conditions(set: &Preset) -> String {
    if !set.has_a_condition() {
        return PresetText::ByHand.get(language()).to_owned();
    }
    let keys = (!set.keys.is_empty()).then(|| set.keys.clone());
    let tempo = range(set.bpm_from, set.bpm_to, PRESET_BPM_MAX).map(|range| format!("{} {range}", PresetText::Bpm.get(language())));
    let level = range(set.level_from, set.level_to, PRESET_LEVEL_MAX).map(|range| format!("{} {range}", PresetText::Level.get(language())));
    [keys, tempo, level].into_iter().flatten().collect::<Vec<_>>().join("  ")
}

/// The listed settings of a set, each with its name.
fn told_values(values: PresetValues) -> Vec<(&'static str, String)> {
    let mut config = Config::default();
    values.put_into(&mut config.play);
    let shown = |id: SettingId| match id {
        SettingId::HiSpeed => !values.keep_green_number,
        SettingId::GreenNumber => values.keep_green_number,
        _ => true,
    };
    let off = |id: SettingId| match id {
        SettingId::LaneCover => !values.enable_cover,
        SettingId::Lift => !values.enable_lift,
        SettingId::Hidden => !values.enable_hidden,
        _ => false,
    };
    let value = |id: SettingId| if off(id) { rbms_config::OFF_VALUE.to_owned() } else { rbms_config::display_value(&config, id) };
    LISTED.into_iter().filter(|id| shown(*id)).map(|id| (row_label(id), value(id))).collect()
}

/// The screen. The list is the sets in their order and the default one after them.
pub(crate) struct PresetsState {
    sel: usize,
    /// The row of the set under the cursor that is being changed, or `None` while the list is.
    editing: Option<usize>,
    typing: Option<ImeEdit>,
    paste_held: bool,
    shift_held: bool,
    /// Whether the last key asked to delete the set under the cursor.
    deleting: bool,
    said: String,
    values: Vec<(&'static str, String)>,
}

impl PresetsState {
    /// The screen on the set in use.
    pub(crate) fn new(shared: &AppShared) -> PresetsState {
        let presets = &shared.config.presets;
        let sel = presets.in_use.unwrap_or(presets.sets.len());
        let mut state =
            PresetsState { sel, editing: None, typing: None, paste_held: false, shift_held: false, deleting: false, said: String::new(), values: Vec::new() };
        state.read_values(shared);
        state
    }

    /// Whether a name is being typed.
    pub(crate) fn is_typing(&self) -> bool {
        self.typing.is_some()
    }

    /// The set under the cursor, or `None` for the default one.
    fn set(&self, shared: &AppShared) -> Option<usize> {
        Some(self.sel).filter(|at| *at < shared.config.presets.sets.len())
    }

    fn read_values(&mut self, shared: &AppShared) {
        self.values = told_values(shared.config.preset_values(self.set(shared)));
    }

    fn say(&mut self, text: PresetText, name: &str) {
        self.said = text.fill(language(), &[&name]);
    }

    /// Put `set` at the end of the list with the cursor on it.
    fn add(&mut self, shared: &mut AppShared, set: Preset) {
        match shared.config.add_preset(set) {
            Some(at) => {
                self.sel = at;
                self.say(PresetText::Added, &shared.preset_name(Some(at)));
            }
            None => self.say(PresetText::Full, ""),
        }
    }

    /// Add the set a line of text spells.
    fn add_from(&mut self, shared: &mut AppShared, text: &str) {
        match rbms_config::preset_from_code(text) {
            Ok(set) => self.add(shared, set),
            Err(PresetCodeError::NotACode) => self.say(PresetText::NotACode, ""),
            Err(PresetCodeError::Damaged) => self.say(PresetText::Damaged, ""),
        }
    }

    /// The code of the set under the cursor. The default one is handed on without a name.
    fn code(&self, shared: &AppShared) -> String {
        let at = self.set(shared);
        let set = at.map(|at| shared.config.presets.sets[at].clone()).unwrap_or_default();
        set.code(shared.config.preset_values(at))
    }

    fn list_key(&mut self, shared: &mut AppShared, code: KeyCode) -> Transition {
        let deleting = std::mem::take(&mut self.deleting);
        self.said.clear();
        let at = self.set(shared);
        match code {
            KeyCode::Escape => {
                shared.save_settings();
                return Transition::Back;
            }
            KeyCode::ArrowUp => self.sel = self.sel.saturating_sub(1),
            KeyCode::ArrowDown => self.sel = (self.sel + 1).min(shared.config.presets.sets.len()),
            KeyCode::Enter | KeyCode::NumpadEnter => {
                shared.pick_preset(at);
            }
            KeyCode::ArrowRight if at.is_some() => self.editing = Some(0),
            KeyCode::KeyN => self.add(shared, Preset { values: PresetValues::of(&shared.config.play), ..Preset::default() }),
            KeyCode::KeyC if copy_text(self.code(shared)) => self.say(PresetText::Copied, &shared.preset_name(at)),
            KeyCode::KeyV => {
                if let Some(text) = pasted_text() {
                    self.add_from(shared, &text);
                }
            }
            KeyCode::PageUp | KeyCode::PageDown => {
                if let Some(at) = at {
                    self.sel = shared.config.move_preset(at, code == KeyCode::PageDown);
                }
            }
            KeyCode::Delete => {
                if let Some(at) = at {
                    self.delete(shared, at, deleting);
                }
            }
            _ => {}
        }
        Transition::Stay
    }

    /// Delete the set at `at` when that was `asked` before, and otherwise ask.
    fn delete(&mut self, shared: &mut AppShared, at: usize, asked: bool) {
        let name = shared.preset_name(Some(at));
        self.deleting = !asked;
        if asked {
            shared.config.remove_preset(at);
            shared.rebuild_skin();
        }
        self.say(if asked { PresetText::Deleted } else { PresetText::DeleteAgain }, &name);
    }

    fn edit_field(&mut self, shared: &mut AppShared, at: usize, code: KeyCode) {
        let row = self.editing.unwrap_or_default();
        let field = FIELDS[row];
        let by = if self.shift_held { WIDE_STEP } else { STEP };
        let set = &mut shared.config.presets.sets[at];
        match code {
            KeyCode::Escape => self.editing = None,
            KeyCode::ArrowUp => self.editing = Some(row.saturating_sub(1)),
            KeyCode::ArrowDown => self.editing = Some((row + 1).min(FIELDS.len() - 1)),
            KeyCode::ArrowLeft => field.step(set, -by),
            KeyCode::ArrowRight => field.step(set, by),
            KeyCode::Digit0 | KeyCode::Numpad0 => field.clear(set),
            KeyCode::Enter | KeyCode::NumpadEnter if field == Field::Name => self.typing = Some(ImeEdit::from_text(set.name.clone())),
            KeyCode::Enter | KeyCode::NumpadEnter => field.step(set, STEP),
            _ => {}
        }
    }

    /// One key of the name being typed. What is over its length is cut off once it is set.
    fn type_name(&mut self, shared: &mut AppShared, at: usize, key: &KeyInput<'_>) {
        let Some(edit) = self.typing.as_mut() else {
            return;
        };
        match key.code {
            KeyCode::Enter | KeyCode::NumpadEnter => {
                let name = edit.take();
                shared.config.presets.sets[at].name = name.trim().chars().take(PRESET_NAME_CHARS).collect();
                self.typing = None;
            }
            KeyCode::Escape => self.typing = None,
            _ => edit_key(edit.line_mut(), key, self.paste_held),
        }
    }

    fn draw_list(&self, shared: &AppShared, canvas: &mut Canvas<'_>) {
        let colors = theme();
        let presets = &shared.config.presets;
        let count = presets.sets.len() + 1;
        let top = self.sel.saturating_sub(LINES_SHOWN - 1).min(count.saturating_sub(LINES_SHOWN));
        for (line, at) in (top..count).take(LINES_SHOWN).enumerate() {
            let set = Some(at).filter(|at| *at < presets.sets.len());
            let bar = Rect::new(LEFT, LIST_Y + LINE_PITCH * line as f32, LIST_W, LINE_H);
            let on = at == self.sel;
            canvas.fill_rect(bar, if on { colors.button } else { colors.panel });
            let name = fit_text(&shared.preset_name(set), LINE_SCALE, bar.w - NOTE_ROOM - LINE_PAD * 2.0);
            draw_text(canvas, bar.x + LINE_PAD, bar.y + LINE_TEXT_DROP, LINE_SCALE, if on { colors.text } else { colors.text_dim }, &name);
            let right = bar.x + bar.w - LINE_PAD;
            let conditions = set.map(|at| told_conditions(&presets.sets[at])).unwrap_or_default();
            draw_text_right(canvas, right, bar.y + NOTE_DROP, NOTE_SCALE, colors.text_dim, &fit_text(&conditions, NOTE_SCALE, NOTE_ROOM));
            let marks = [(presets.fallback == set).then_some(PresetText::Rest), (presets.in_use == set).then_some(PresetText::InUse)];
            let marks = marks.into_iter().flatten().map(|mark| mark.get(language())).collect::<Vec<_>>().join("   ");
            draw_text_right(canvas, right, bar.y + NOTE_DROP + NOTE_PITCH, NOTE_SCALE, colors.accent, &marks);
        }
    }

    /// One row of the set at the right, answering where the next one goes.
    fn draw_row(canvas: &mut Canvas<'_>, y: f32, on: bool, label: &str, value: &str) -> f32 {
        let colors = theme();
        let bar = Rect::new(SIDE_X, y, SIDE_W, ROW_H);
        canvas.fill_rect(bar, if on { colors.button } else { colors.panel });
        draw_text(canvas, bar.x + ROW_PAD, y + ROW_TEXT_DROP, ROW_SCALE, colors.text_dim, label);
        draw_text_right(canvas, bar.x + bar.w - ROW_PAD, y + ROW_TEXT_DROP, ROW_SCALE, colors.text, value);
        y + ROW_PITCH
    }

    /// The name as it is being typed, with the caret after what is before it and what an input method is
    /// composing there.
    fn draw_typed(canvas: &mut Canvas<'_>, y: f32, edit: &ImeEdit) {
        let line = edit.line();
        let composing = edit.composing().map(|composing| composing.text.as_str()).unwrap_or_default();
        let before: String = line.text().chars().take(line.cursor()).collect();
        let after: String = line.text().chars().skip(line.cursor()).collect();
        let right = SIDE_X + SIDE_W - ROW_PAD;
        let x = right - text_width(&format!("{before}{composing}{after}"), ROW_SCALE);
        draw_text_right(canvas, right, y + ROW_TEXT_DROP, ROW_SCALE, theme().accent, &format!("{before}{composing}{after}"));
        let caret = x + text_width(&format!("{before}{composing}"), ROW_SCALE);
        canvas.fill_rect(Rect::new(caret, y + (ROW_H - CARET_H) * 0.5, CARET_W, CARET_H), theme().accent);
    }

    fn draw_set(&self, shared: &AppShared, canvas: &mut Canvas<'_>) {
        let colors = theme();
        let mut y = LIST_Y;
        match self.set(shared).map(|at| &shared.config.presets.sets[at]) {
            Some(set) => {
                draw_text(canvas, SIDE_X, y, HEAD_SCALE, colors.text_dim, PresetText::Conditions.get(language()));
                y += HEAD_H;
                for (row, field) in FIELDS.into_iter().enumerate() {
                    let typed = self.typing.as_ref().filter(|_| field == Field::Name);
                    let value = if typed.is_some() { String::new() } else { field.value(set) };
                    let next = PresetsState::draw_row(canvas, y, self.editing == Some(row), field.label().get(language()), &value);
                    if let Some(edit) = typed {
                        PresetsState::draw_typed(canvas, y, edit);
                    }
                    y = next;
                }
                y += GROUP_GAP;
            }
            None => {
                draw_text(canvas, SIDE_X, y, HEAD_SCALE, colors.text_dim, PresetText::DefaultHelp.get(language()));
                y += HEAD_H + GROUP_GAP;
            }
        }
        draw_text(canvas, SIDE_X, y, HEAD_SCALE, colors.text_dim, PresetText::Settings.get(language()));
        y += HEAD_H;
        for (label, value) in &self.values {
            y = PresetsState::draw_row(canvas, y, false, label, value);
        }
    }
}

impl StageHandler for PresetsState {
    fn update(&mut self, _ctx: &mut FrameCtx<'_>) -> Transition {
        Transition::Stay
    }

    fn handle_ime(&mut self, _ctx: &mut FrameCtx<'_>, ime: &winit::event::Ime) {
        if let Some(edit) = self.typing.as_mut() {
            edit.apply_ime(ime);
        }
    }

    fn handle_key(&mut self, ctx: &mut FrameCtx<'_>, key: KeyInput<'_>) -> Transition {
        if matches!(key.code, KeyCode::ControlLeft | KeyCode::ControlRight | KeyCode::SuperLeft | KeyCode::SuperRight) {
            self.paste_held = key.pressed;
            return Transition::Stay;
        }
        if let Some(held) = shift_after(self.shift_held, &key) {
            self.shift_held = held;
            return Transition::Stay;
        }
        if !key.pressed {
            return Transition::Stay;
        }
        let asked = match (self.set(ctx.shared), self.editing) {
            (Some(at), Some(_)) if self.is_typing() => {
                self.type_name(ctx.shared, at, &key);
                Transition::Stay
            }
            (Some(at), Some(_)) => {
                self.edit_field(ctx.shared, at, key.code);
                Transition::Stay
            }
            _ => self.list_key(ctx.shared, key.code),
        };
        self.read_values(ctx.shared);
        asked
    }

    fn holds_keys(&self, _ctx: &FrameCtx<'_>) -> bool {
        true
    }

    fn draw(&mut self, ctx: &mut FrameCtx<'_>, canvas: &mut Canvas<'_>) {
        let colors = theme();
        let language = language();
        canvas.clear_bga();
        canvas.clear(colors.bg);
        draw_text(canvas, LEFT, TITLE_Y, TITLE_SCALE, colors.text, PresetText::Title.get(language));
        let now = format!("{}: {}", PresetText::InUse.get(language), ctx.shared.preset_name(ctx.shared.config.presets.in_use));
        draw_text_right(canvas, LEFT + WIDE, NOW_Y, NOW_SCALE, colors.text_dim, &now);
        canvas.fill_rect(Rect::new(LEFT, RULE_Y, WIDE, 1.0), colors.divider);
        self.draw_list(ctx.shared, canvas);
        self.draw_set(ctx.shared, canvas);
        draw_text(canvas, LEFT, HELP_Y, FOOT_SCALE, colors.text_dim, PresetText::Order.get(language));
        draw_text(canvas, SIDE_X, HELP_Y, FOOT_SCALE, colors.text_dim, PresetText::HowToChange.get(language));
        draw_text(canvas, LEFT, SAID_Y, FOOT_SCALE, colors.accent, &self.said);
        let keys = match (self.is_typing(), self.editing) {
            (true, _) => PresetText::NameKeys,
            (false, Some(_)) => PresetText::EditKeys,
            (false, None) => PresetText::ListKeys,
        };
        draw_text(canvas, LEFT, KEYS_Y, FOOT_SCALE, colors.text_muted, keys.get(language));
    }
}

#[cfg(test)]
mod tests;
