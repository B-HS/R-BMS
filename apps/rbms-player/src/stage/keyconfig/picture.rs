//! The picture beside the key editor's table: the lanes of the mode being edited with the key each
//! is played with, a keyboard with every key coloured by what it does, and in words what the thing
//! under the cursor is bound to and what else its key does.
//!
//! The table says which key a lane has; the picture says where that key is and what is beside it,
//! which is what a hand is laid out by. It is a second way to move the cursor too: a press on a lane
//! or on a key goes to the line it stands for.
//!
//! The keyboard drawn is the one the names of the key config file are for: a full ANSI one. A key
//! the file has no word for is drawn with nothing on it, because nothing can be bound to it.

use rbms_model::Mode;
use rbms_model::translations::Catalog;
use rbms_render::text::language;
use rbms_render::{Color, Rect, Renderer, fit_text};
use winit::keyboard::KeyCode;

use super::Column;
use super::table::Bindings;
use crate::keyconfig::{Bindable, KeyBind, UNNAMED_KEY, key_name};
use crate::stage::Canvas;
use crate::text::menus::key_editor::KeyEditorText;
use crate::{AppShared, Hot, draw_text, draw_text_centered};

/// Where the picture is: to the right of the table, down to the foot of the screen.
const PICTURE_X: f32 = 512.0;
const PICTURE_W: f32 = 740.0;

/// The lanes: where their boxes are and how tall, the line a note reaches in them, how thick a
/// note is, and how wide the lanes of a mode are against each other.
const LANES_Y: f32 = 116.0;
const LANES_H: f32 = 150.0;
const LANE_LINE_FROM_FOOT: f32 = 44.0;
const LANE_NOTE_H: f32 = 12.0;
const LANE_LINE_H: f32 = 3.0;
const LANE_GAP: f32 = 3.0;
const SCRATCH_SHARE: f32 = 1.7;
const WHITE_SHARE: f32 = 1.0;
const DARK_SHARE: f32 = 0.84;
/// The widest one share of a lane is drawn, and the room between the two sides of a double mode.
const LANE_MAX_W: f32 = 52.0;
const SIDE_ROOM: f32 = 22.0;
const LANE_NAME_Y: f32 = 8.0;
const LANE_KEY_FROM_FOOT: f32 = 27.0;
const LANE_NAME_SCALE: f32 = 1.2;
const LANE_KEY_SCALE: f32 = 1.7;

/// The keyboard: where it starts, how wide a key of one unit is, how much of that is the gap to the
/// next, and the extra room under the row of function keys.
const KEYS_Y: f32 = 296.0;
const UNIT: f32 = PICTURE_W / KEYBOARD_UNITS;
const KEY_GAP: f32 = 3.0;
const FUNCTION_ROW_ROOM: f32 = 8.0;
const CAP_NAME_Y: f32 = 4.0;
const CAP_NAME_SCALE: f32 = 1.2;
const CAP_TAG_FROM_FOOT: f32 = 12.0;
const CAP_TAG_SCALE: f32 = 0.95;
const CAP_PAD: f32 = 2.0;

/// The words under the keyboard.
const DETAIL_Y: f32 = 522.0;
const DETAIL_H: f32 = 158.0;
const DETAIL_PAD: f32 = 14.0;
const DETAIL_TITLE_SCALE: f32 = 2.0;
const DETAIL_SCALE: f32 = 1.4;
const DETAIL_LINE: f32 = 23.0;
const DETAIL_FIRST_LINE_Y: f32 = 42.0;
const DETAIL_HINT_FROM_FOOT: f32 = 22.0;
const DETAIL_HINT_SCALE: f32 = 1.1;

/// How many of the other things on a key are named.
const OTHERS_NAMED: usize = 3;

/// How thick the outline of the lane and of the keys under the cursor is.
const OUTLINE: f32 = 2.0;

/// The colours of the lanes: a turntable, the keys of a beat mode in turn, and the nine buttons.
const SCRATCH: Color = Color::rgb(229, 72, 77);
const WHITE: Color = Color::rgb(241, 244, 248);
const BLUE: Color = Color::rgb(76, 201, 240);
const YELLOW: Color = Color::rgb(247, 214, 74);
const GREEN: Color = Color::rgb(84, 204, 128);
const RED: Color = Color::rgb(240, 98, 94);
const BUTTONS: [Color; 9] = [WHITE, YELLOW, GREEN, BLUE, RED, BLUE, GREEN, YELLOW, WHITE];

/// How dark the other direction of a turntable is beside the turntable's own colour, in percent.
const REVERSE_SHADE: u32 = 62;

/// The brightness past which what is written on a colour is dark.
const DARK_TEXT_FROM: u32 = 130;

/// One piece of a row of the keyboard: a key and how many units wide it is, or room with no key.
#[derive(Clone, Copy)]
enum Piece {
    Key(KeyCode, f32),
    Room(f32),
}

/// How many units wide the whole keyboard is: the block of letters, the navigation keys and the
/// number pad, with a quarter of a unit between each two.
const KEYBOARD_UNITS: f32 = 22.5;

/// The rows of the keyboard, top to bottom. Every key is one row tall: the two of the number pad that
/// reach over two rows on a real one have no word in the key config file.
const ROWS: [&[Piece]; 6] = {
    use KeyCode::*;
    use Piece::{Key, Room};
    [
        &[
            Key(Escape, 1.0),
            Room(1.0),
            Key(F1, 1.0),
            Key(F2, 1.0),
            Key(F3, 1.0),
            Key(F4, 1.0),
            Room(0.5),
            Key(F5, 1.0),
            Key(F6, 1.0),
            Key(F7, 1.0),
            Key(F8, 1.0),
            Room(0.5),
            Key(F9, 1.0),
            Key(F10, 1.0),
            Key(F11, 1.0),
            Key(F12, 1.0),
        ],
        &[
            Key(Backquote, 1.0),
            Key(Digit1, 1.0),
            Key(Digit2, 1.0),
            Key(Digit3, 1.0),
            Key(Digit4, 1.0),
            Key(Digit5, 1.0),
            Key(Digit6, 1.0),
            Key(Digit7, 1.0),
            Key(Digit8, 1.0),
            Key(Digit9, 1.0),
            Key(Digit0, 1.0),
            Key(Minus, 1.0),
            Key(Equal, 1.0),
            Key(Backspace, 2.0),
            Room(0.25),
            Key(Insert, 1.0),
            Key(Home, 1.0),
            Key(PageUp, 1.0),
            Room(0.25),
            Key(NumLock, 1.0),
            Key(NumpadDivide, 1.0),
            Key(NumpadMultiply, 1.0),
            Key(NumpadSubtract, 1.0),
        ],
        &[
            Key(Tab, 1.5),
            Key(KeyQ, 1.0),
            Key(KeyW, 1.0),
            Key(KeyE, 1.0),
            Key(KeyR, 1.0),
            Key(KeyT, 1.0),
            Key(KeyY, 1.0),
            Key(KeyU, 1.0),
            Key(KeyI, 1.0),
            Key(KeyO, 1.0),
            Key(KeyP, 1.0),
            Key(BracketLeft, 1.0),
            Key(BracketRight, 1.0),
            Key(Backslash, 1.5),
            Room(0.25),
            Key(Delete, 1.0),
            Key(End, 1.0),
            Key(PageDown, 1.0),
            Room(0.25),
            Key(Numpad7, 1.0),
            Key(Numpad8, 1.0),
            Key(Numpad9, 1.0),
            Key(NumpadAdd, 1.0),
        ],
        &[
            Key(CapsLock, 1.75),
            Key(KeyA, 1.0),
            Key(KeyS, 1.0),
            Key(KeyD, 1.0),
            Key(KeyF, 1.0),
            Key(KeyG, 1.0),
            Key(KeyH, 1.0),
            Key(KeyJ, 1.0),
            Key(KeyK, 1.0),
            Key(KeyL, 1.0),
            Key(Semicolon, 1.0),
            Key(Quote, 1.0),
            Key(Enter, 2.25),
            Room(3.5),
            Key(Numpad4, 1.0),
            Key(Numpad5, 1.0),
            Key(Numpad6, 1.0),
        ],
        &[
            Key(ShiftLeft, 2.25),
            Key(KeyZ, 1.0),
            Key(KeyX, 1.0),
            Key(KeyC, 1.0),
            Key(KeyV, 1.0),
            Key(KeyB, 1.0),
            Key(KeyN, 1.0),
            Key(KeyM, 1.0),
            Key(Comma, 1.0),
            Key(Period, 1.0),
            Key(Slash, 1.0),
            Key(ShiftRight, 2.75),
            Room(1.25),
            Key(ArrowUp, 1.0),
            Room(1.25),
            Key(Numpad1, 1.0),
            Key(Numpad2, 1.0),
            Key(Numpad3, 1.0),
            Key(NumpadEnter, 1.0),
        ],
        &[
            Key(ControlLeft, 1.25),
            Key(SuperLeft, 1.25),
            Key(AltLeft, 1.25),
            Key(Space, 6.25),
            Key(AltRight, 1.25),
            Key(SuperRight, 1.25),
            Key(ContextMenu, 1.25),
            Key(ControlRight, 1.25),
            Room(0.25),
            Key(ArrowLeft, 1.0),
            Key(ArrowDown, 1.0),
            Key(ArrowRight, 1.0),
            Room(0.25),
            Key(Numpad0, 2.0),
            Key(NumpadDecimal, 1.0),
        ],
    ]
};

/// Every key of the keyboard with where it is drawn.
pub(super) fn keys() -> impl Iterator<Item = (KeyCode, Rect)> {
    ROWS.iter().enumerate().flat_map(|(row, pieces)| {
        let y = KEYS_Y + row as f32 * UNIT + if row > 0 { FUNCTION_ROW_ROOM } else { 0.0 };
        pieces
            .iter()
            .scan(PICTURE_X, move |x, piece| {
                let (code, units) = match piece {
                    Piece::Key(code, units) => (Some(*code), *units),
                    Piece::Room(units) => (None, *units),
                };
                let at = *x;
                *x += units * UNIT;
                Some(code.map(|code| (code, Rect::new(at, y, units * UNIT - KEY_GAP, UNIT - KEY_GAP))))
            })
            .flatten()
    })
}

/// What is written on a key: its mark where the key config file spells one out, and the file's word
/// for every other. Nothing on a key the file has no word for.
fn cap_name(code: KeyCode) -> &'static str {
    match code {
        KeyCode::Comma => ",",
        KeyCode::Period => ".",
        KeyCode::Slash => "/",
        KeyCode::Semicolon => ";",
        KeyCode::Quote => "'",
        KeyCode::BracketLeft => "[",
        KeyCode::BracketRight => "]",
        KeyCode::Backslash => "\\",
        KeyCode::Backquote => "`",
        KeyCode::Minus => "-",
        KeyCode::Equal => "=",
        KeyCode::Backspace => "BACK",
        KeyCode::PageUp => "PGUP",
        KeyCode::PageDown => "PGDN",
        KeyCode::Insert => "INS",
        KeyCode::Delete => "DEL",
        KeyCode::Numpad0 => "0",
        KeyCode::Numpad1 => "1",
        KeyCode::Numpad2 => "2",
        KeyCode::Numpad3 => "3",
        KeyCode::Numpad4 => "4",
        KeyCode::Numpad5 => "5",
        KeyCode::Numpad6 => "6",
        KeyCode::Numpad7 => "7",
        KeyCode::Numpad8 => "8",
        KeyCode::Numpad9 => "9",
        _ => Some(key_name(code)).filter(|name| *name != UNNAMED_KEY).unwrap_or_default(),
    }
}

/// How many lanes one side of `mode` has.
fn lanes_a_side(mode: Mode) -> usize {
    if mode.scratch.len() > 1 { mode.key / mode.scratch.len() } else { mode.key }
}

/// The lanes of `mode` as they stand on the screen, left to right: the turntable of the first side
/// at its left and that of the second at its right.
pub(super) fn lanes_across(mode: Mode) -> Vec<usize> {
    let side = lanes_a_side(mode);
    let mut lanes: Vec<usize> = (0..mode.key).collect();
    lanes.sort_by_key(|lane| (lane / side, if mode.is_scratch(*lane) { lane / side } else { usize::from(lane / side == 0) }, *lane));
    lanes
}

/// What a lane is called on the picture: the number of its key on its side, or that it is a
/// turntable.
fn lane_name(mode: Mode, lane: usize) -> String {
    if mode.is_scratch(lane) { KeyEditorText::ScratchShort.get(language()).to_string() } else { (lane % lanes_a_side(mode) + 1).to_string() }
}

/// The colour a lane of `mode` is drawn in, here and on its line of the table.
pub(super) fn lane_color(mode: Mode, lane: usize) -> Color {
    if mode.is_scratch(lane) {
        return SCRATCH;
    }
    let key = lane % lanes_a_side(mode);
    if mode.scratch.is_empty() {
        return BUTTONS[key % BUTTONS.len()];
    }
    if key.is_multiple_of(2) { WHITE } else { BLUE }
}

/// The colour of what is bound to a key, or `None` for a control or a shortcut, which has none.
pub(super) fn color_of(mode: Mode, target: Bindable) -> Option<Color> {
    let shaded = |channel: u8| (u32::from(channel) * REVERSE_SHADE / 100) as u8;
    match target {
        Bindable::Lane(lane) => Some(lane_color(mode, lane)),
        Bindable::ScratchReverse(lane) => {
            let own = lane_color(mode, lane);
            Some(Color::rgb(shaded(own.r), shaded(own.g), shaded(own.b)))
        }
        Bindable::Control(_) | Bindable::Shortcut(_) => None,
    }
}

/// Black or white, whichever is read on `ground`.
fn ink_on(ground: Color) -> Color {
    let brightness = (u32::from(ground.r) + u32::from(ground.g) + u32::from(ground.b)) / 3;
    if brightness >= DARK_TEXT_FROM { Color::BLACK } else { Color::WHITE }
}

/// Where each lane is drawn, in the order [`lanes_across`] gives them.
pub(super) fn lane_rects(mode: Mode) -> Vec<(usize, Rect)> {
    let side = lanes_a_side(mode);
    let lanes = lanes_across(mode);
    let share = |lane: usize| match lane {
        lane if mode.is_scratch(lane) => SCRATCH_SHARE,
        lane if (lane % side).is_multiple_of(2) || mode.scratch.is_empty() => WHITE_SHARE,
        _ => DARK_SHARE,
    };
    let rooms = (mode.key.div_ceil(side) - 1) as f32 * SIDE_ROOM;
    let gaps = (lanes.len() - 1) as f32 * LANE_GAP;
    let shares: f32 = lanes.iter().map(|lane| share(*lane)).sum();
    let one = ((PICTURE_W - rooms - gaps) / shares).min(LANE_MAX_W);
    let mut x = PICTURE_X + (PICTURE_W - one * shares - rooms - gaps) / 2.0;
    let mut drawn = Vec::with_capacity(lanes.len());
    for (at, lane) in lanes.iter().enumerate() {
        if at > 0 && lanes[at - 1] / side != lane / side {
            x += SIDE_ROOM;
        }
        let width = one * share(*lane);
        drawn.push((*lane, Rect::new(x, LANES_Y, width, LANES_H)));
        x += width + LANE_GAP;
    }
    drawn
}

/// Whether `code` is one of the keys of `bind`.
fn is_on(bind: KeyBind, code: KeyCode) -> bool {
    match bind {
        KeyBind::Single(own) => own == code,
        KeyBind::Chord(first, second) => first == code || second == code,
    }
}

/// What the key `code` does, the lanes first, then the controls of a run and then the shortcuts of
/// the other screens, each in the order the table lists them.
pub(super) fn on_the_key(bound: &Bindings, code: KeyCode) -> Vec<Bindable> {
    let mut found: Vec<Bindable> = bound.keys().filter(|(_, bind)| is_on(*bind, code)).map(|(target, _)| target).collect();
    found.sort_by_key(|target| match target {
        Bindable::Lane(_) | Bindable::ScratchReverse(_) => 0,
        Bindable::Control(_) => 1,
        Bindable::Shortcut(_) => 2,
    });
    found
}

/// Draws an outline round `rect`, just outside of it.
fn outline(canvas: &mut Canvas<'_>, rect: Rect, color: Color) {
    let whole = Rect::new(rect.x - OUTLINE, rect.y - OUTLINE, rect.w + OUTLINE * 2.0, rect.h + OUTLINE * 2.0);
    canvas.fill_rect(Rect::new(whole.x, whole.y, whole.w, OUTLINE), color);
    canvas.fill_rect(Rect::new(whole.x, rect.y + rect.h, whole.w, OUTLINE), color);
    canvas.fill_rect(Rect::new(whole.x, rect.y, OUTLINE, rect.h), color);
    canvas.fill_rect(Rect::new(rect.x + rect.w, rect.y, OUTLINE, rect.h), color);
}

/// Draws the whole picture for `mode`, with `focused` the thing under the cursor and `column` which
/// of its cells the cursor is on, and registers where the lanes and the keys are for the mouse.
pub(super) fn draw(shared: &mut AppShared, canvas: &mut Canvas<'_>, mode: Mode, bound: &Bindings, focused: Option<Bindable>, column: Column) {
    draw_lanes(shared, canvas, mode, bound, focused, column);
    draw_keys(shared, canvas, mode, bound, focused);
    draw_detail(canvas, mode, bound, focused);
}

fn draw_lanes(shared: &mut AppShared, canvas: &mut Canvas<'_>, mode: Mode, bound: &Bindings, focused: Option<Bindable>, column: Column) {
    let theme = rbms_render::theme();
    for (lane, rect) in lane_rects(mode) {
        let target = Bindable::Lane(lane);
        let on = focused == Some(target) || focused == Some(Bindable::ScratchReverse(lane));
        canvas.fill_rect(rect, if on { theme.panel_hi } else { theme.panel });
        if on {
            outline(canvas, rect, theme.focus);
        }
        let middle = rect.x + rect.w / 2.0;
        let line_y = rect.y + rect.h - LANE_LINE_FROM_FOOT;
        canvas.fill_rect(Rect::new(rect.x, line_y, rect.w, LANE_LINE_H), theme.text_dim);
        canvas.fill_rect(Rect::new(rect.x, line_y - LANE_NOTE_H, rect.w, LANE_NOTE_H), lane_color(mode, lane));
        draw_text_centered(canvas, middle, rect.y + LANE_NAME_Y, LANE_NAME_SCALE, theme.text_muted, &lane_name(mode, lane));
        let given = match column {
            Column::Keyboard => match bound.key_of(target) {
                Some(KeyBind::Single(code)) => cap_name(code).to_string(),
                other => super::key_token(other),
            },
            Column::Pad => super::pad_token(bound.pad_of(target), None),
        };
        let written = fit_text(&given, LANE_KEY_SCALE, rect.w);
        let scale = if written == given { LANE_KEY_SCALE } else { CAP_TAG_SCALE };
        let ink = if on { theme.text } else { theme.text_dim };
        draw_text_centered(canvas, middle, rect.y + rect.h - LANE_KEY_FROM_FOOT, scale, ink, &fit_text(&given, scale, rect.w));
        shared.hot.push((rect, Hot::KeyConfigLane(lane)));
    }
}

fn draw_keys(shared: &mut AppShared, canvas: &mut Canvas<'_>, mode: Mode, bound: &Bindings, focused: Option<Bindable>) {
    let theme = rbms_render::theme();
    let focused_key = focused.and_then(|target| bound.key_of(target));
    for (code, rect) in keys() {
        let does = on_the_key(bound, code);
        let first = does.first().copied();
        let ground = match first {
            Some(target) => color_of(mode, target).unwrap_or(theme.button),
            None => theme.panel,
        };
        canvas.fill_rect(rect, ground);
        if focused_key.is_some_and(|bind| is_on(bind, code)) {
            outline(canvas, rect, theme.focus);
        }
        let ink = if first.is_some() { ink_on(ground) } else { theme.text_muted };
        let middle = rect.x + rect.w / 2.0;
        let room = rect.w - CAP_PAD * 2.0;
        let name = cap_name(code);
        let scale = if fit_text(name, CAP_NAME_SCALE, room) == name { CAP_NAME_SCALE } else { CAP_TAG_SCALE };
        draw_text_centered(canvas, middle, rect.y + CAP_NAME_Y, scale, ink, &fit_text(name, scale, room));
        if let Some(Bindable::Lane(lane) | Bindable::ScratchReverse(lane)) = first {
            let tag = fit_text(&lane_name(mode, lane), CAP_TAG_SCALE, room);
            draw_text_centered(canvas, middle, rect.y + rect.h - CAP_TAG_FROM_FOOT, CAP_TAG_SCALE, ink, &tag);
        }
        if !does.is_empty() {
            shared.hot.push((rect, Hot::KeyConfigKey(code)));
        }
    }
}

/// What the thing under the cursor is bound to in words, and what else its key does.
fn draw_detail(canvas: &mut Canvas<'_>, mode: Mode, bound: &Bindings, focused: Option<Bindable>) {
    let theme = rbms_render::theme();
    canvas.fill_rect(Rect::new(PICTURE_X, DETAIL_Y, PICTURE_W, DETAIL_H), theme.panel);
    let x = PICTURE_X + DETAIL_PAD;
    let room = PICTURE_W - DETAIL_PAD * 2.0;
    let hint = KeyEditorText::PictureHint.get(language());
    let hint_y = DETAIL_Y + DETAIL_H - DETAIL_HINT_FROM_FOOT;
    draw_text(canvas, x, hint_y, DETAIL_HINT_SCALE, theme.text_muted, &fit_text(hint, DETAIL_HINT_SCALE, room));
    let Some(target) = focused else {
        return;
    };
    draw_text(canvas, x, DETAIL_Y + DETAIL_PAD, DETAIL_TITLE_SCALE, theme.text, &fit_text(&target.label(mode), DETAIL_TITLE_SCALE, room));
    let mut lines = vec![
        format!("{}: {}", KeyEditorText::KeyboardColumn.get(language()), super::key_token(bound.key_of(target))),
        format!("{}: {}", KeyEditorText::Controller.get(language()), super::pad_token(bound.pad_of(target), bound.pad_chord_of(target))),
    ];
    let others = others_on_its_key(bound, target);
    if !others.is_empty() {
        let named: Vec<String> = others.iter().take(OTHERS_NAMED).map(|other| other.label(mode)).collect();
        let more = if others.len() > OTHERS_NAMED { format!(" +{}", others.len() - OTHERS_NAMED) } else { String::new() };
        lines.push(format!("{}: {}{more}", KeyEditorText::AlsoOnTheKey.get(language()), named.join(", ")));
    }
    for (at, line) in lines.iter().enumerate() {
        let y = DETAIL_Y + DETAIL_FIRST_LINE_Y + at as f32 * DETAIL_LINE;
        draw_text(canvas, x, y, DETAIL_SCALE, theme.text_dim, &fit_text(line, DETAIL_SCALE, room));
    }
}

/// Everything but `target` that the key or the two keys of `target` do.
pub(super) fn others_on_its_key(bound: &Bindings, target: Bindable) -> Vec<Bindable> {
    let codes = match bound.key_of(target) {
        Some(KeyBind::Single(code)) => vec![code],
        Some(KeyBind::Chord(first, second)) => vec![first, second],
        None => Vec::new(),
    };
    let mut others: Vec<Bindable> = Vec::new();
    for other in codes.into_iter().flat_map(|code| on_the_key(bound, code)) {
        if other != target && !others.contains(&other) {
            others.push(other);
        }
    }
    others
}
