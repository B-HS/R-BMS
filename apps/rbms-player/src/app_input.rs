//! `App` methods: lane/control input mapping, settings + skin/font round-trip, replay
//! playback & analysis, and the key-config editor. Split out of the crate root; `use crate::*`
//! pulls in the crate-root types/consts/helpers these methods reference.
//!
//! Assembling the browser's row list moved to [`crate::stage::select`], which is the screen that
//! owns it.
#![allow(clippy::wildcard_imports)]

use crate::gamepad::PadMark;
use crate::keyconfig::{Bindable, ChordEvent, HeldKeys, KeyBind, Shortcut, ShortcutScreen, held_chords_with, key_index_of, keys_in_held_chords};
use crate::skin_host::HeldKeyQuery;
use crate::*;

/// The tempo a pinned green number is held at, and the travel time it is being held at.
///
/// A run that pins its green number keeps this instead of a scroll speed: the speed is whatever
/// puts a note's travel time at `green` when the chart is at `bpm`, so the number the player reads
/// stays put while the chart's own tempo does not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FixedSpeed {
    pub(crate) bpm: f64,
    pub(crate) green: f64,
}

/// What the in-play controls need to know about the run they are adjusting.
///
/// None of it belongs to the configuration: the base speed and the pinned tempo are properties of
/// the chart that is up, and the modifier is the state of a key right now.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ControlContext {
    /// Whether the finer of the two lane-shade steps was asked for.
    pub(crate) fine: bool,
    /// The scroll speed the run started at. A pinned green number steps in multiples of it, so one
    /// press moves the speed by the same proportion whatever tempo the chart is at
    /// (`LaneRenderer.java:238-240`).
    pub(crate) base_hispeed: f64,
    /// The green number this run is pinned to, when it is pinned to one.
    pub(crate) fixed: Option<FixedSpeed>,
}

/// What an in-play control moved, so the run can keep a pinned green number in step with it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ControlEffect {
    /// Nothing moved: the row was already at the end of its range.
    None,
    /// The scroll speed itself moved, so a pinned green number follows it to its new value.
    Speed,
    /// The lane cover moved, so a pinned green number holds and the scroll speed follows it
    /// (`LaneRenderer.java:212-215`).
    Shade,
}

/// The scroll speed that puts a note's travel time at `green` ms on a chart at `bpm`.
///
/// This is the inverse of the engine's own green number (`rbms_chart::scroll::green_number`) rather
/// than a constant copied from anywhere: that one divides 240000 by the tempo and the speed and
/// scales the result by the window the cover leaves, so solving it for the speed is the line below.
/// The reference implementation states the same relation in its own units
/// (`LaneRenderer.java:206-210`).
pub(crate) fn hispeed_for_green(bpm: f64, green: f64, cover: f32) -> f64 {
    if bpm <= 0.0 || green <= 0.0 {
        return rbms_config::DEFAULT_HISPEED;
    }
    (MS_PER_MEASURE_NUM / bpm / green) * f64::from(1.0 - cover)
}

/// Travel time in ms of a note at `bpm` and `hispeed`, with `cover` of the field hidden.
///
/// The chart's own SCROLL is left at one here: a pinned green number is pinned to a tempo the whole
/// chart is measured against, not to whichever timeline the play head happens to be in.
pub(crate) fn green_for_hispeed(bpm: f64, hispeed: f64, cover: f32) -> f64 {
    rbms_chart::scroll::green_number(bpm, hispeed, 1.0, f64::from(cover))
}

/// A measure's length in milliseconds at one beat per minute — the numerator the engine's own green
/// number divides by the tempo. Taken from the engine's constant rather than restated, so the
/// forward and inverse directions cannot drift apart.
const MS_PER_MEASURE_NUM: f64 = rbms_model::US_PER_MEASURE_NUM / US_PER_MS;

/// Microseconds in a millisecond.
const US_PER_MS: f64 = 1000.0;

/// One step in the increasing direction, for the controls that come in up/down pairs.
const STEP_UP: f32 = 1.0;

/// One step in the decreasing direction.
const STEP_DOWN: f32 = -1.0;

/// What the two keys that halve and double the scroll speed multiply it by.
pub(crate) const HALF_SPEED: f64 = 0.5;
pub(crate) const DOUBLE_SPEED: f64 = 2.0;

/// How far one press of a judge offset key moves the offset, in milliseconds: the finest step the
/// offset has, so a run can be nudged without leaving it.
const OFFSET_KEY_STEP_MS: i32 = 1;

/// One step forwards on a settings row, which is what flips a row that is on or off.
const ROW_STEP: i32 = 1;

/// The keys that are the fine-step modifier while the control has no key of its own.
const FINE_FALLBACK_KEYS: [KeyCode; 2] = [KeyCode::ShiftLeft, KeyCode::ShiftRight];

/// The keys of a keyboard as libGDX numbers them and as the window reports them: each `Input.Keys`
/// code a skin can ask after, beside the physical key it stands for.
///
/// The codes are the ones the skin's own `Input.Keys` table answers (`rbms_skin`'s `luajava`
/// facade, read out of the reference's `gdx.jar`). A code that is not here names something a
/// keyboard does not have -- a phone's or a controller's button, a media key -- or a key the window
/// reports no physical position for, and is never held.
const GDX_KEYS: &[(i32, KeyCode)] = &[
    (3, KeyCode::Home),
    (7, KeyCode::Digit0),
    (8, KeyCode::Digit1),
    (9, KeyCode::Digit2),
    (10, KeyCode::Digit3),
    (11, KeyCode::Digit4),
    (12, KeyCode::Digit5),
    (13, KeyCode::Digit6),
    (14, KeyCode::Digit7),
    (15, KeyCode::Digit8),
    (16, KeyCode::Digit9),
    (19, KeyCode::ArrowUp),
    (20, KeyCode::ArrowDown),
    (21, KeyCode::ArrowLeft),
    (22, KeyCode::ArrowRight),
    (29, KeyCode::KeyA),
    (30, KeyCode::KeyB),
    (31, KeyCode::KeyC),
    (32, KeyCode::KeyD),
    (33, KeyCode::KeyE),
    (34, KeyCode::KeyF),
    (35, KeyCode::KeyG),
    (36, KeyCode::KeyH),
    (37, KeyCode::KeyI),
    (38, KeyCode::KeyJ),
    (39, KeyCode::KeyK),
    (40, KeyCode::KeyL),
    (41, KeyCode::KeyM),
    (42, KeyCode::KeyN),
    (43, KeyCode::KeyO),
    (44, KeyCode::KeyP),
    (45, KeyCode::KeyQ),
    (46, KeyCode::KeyR),
    (47, KeyCode::KeyS),
    (48, KeyCode::KeyT),
    (49, KeyCode::KeyU),
    (50, KeyCode::KeyV),
    (51, KeyCode::KeyW),
    (52, KeyCode::KeyX),
    (53, KeyCode::KeyY),
    (54, KeyCode::KeyZ),
    (55, KeyCode::Comma),
    (56, KeyCode::Period),
    (57, KeyCode::AltLeft),
    (58, KeyCode::AltRight),
    (59, KeyCode::ShiftLeft),
    (60, KeyCode::ShiftRight),
    (61, KeyCode::Tab),
    (62, KeyCode::Space),
    (66, KeyCode::Enter),
    (67, KeyCode::Backspace),
    (68, KeyCode::Backquote),
    (69, KeyCode::Minus),
    (70, KeyCode::Equal),
    (71, KeyCode::BracketLeft),
    (72, KeyCode::BracketRight),
    (73, KeyCode::Backslash),
    (74, KeyCode::Semicolon),
    (75, KeyCode::Quote),
    (76, KeyCode::Slash),
    (92, KeyCode::PageUp),
    (93, KeyCode::PageDown),
    (112, KeyCode::Delete),
    (129, KeyCode::ControlLeft),
    (130, KeyCode::ControlRight),
    (131, KeyCode::Escape),
    (132, KeyCode::End),
    (133, KeyCode::Insert),
    (144, KeyCode::Numpad0),
    (145, KeyCode::Numpad1),
    (146, KeyCode::Numpad2),
    (147, KeyCode::Numpad3),
    (148, KeyCode::Numpad4),
    (149, KeyCode::Numpad5),
    (150, KeyCode::Numpad6),
    (151, KeyCode::Numpad7),
    (152, KeyCode::Numpad8),
    (153, KeyCode::Numpad9),
    (244, KeyCode::F1),
    (245, KeyCode::F2),
    (246, KeyCode::F3),
    (247, KeyCode::F4),
    (248, KeyCode::F5),
    (249, KeyCode::F6),
    (250, KeyCode::F7),
    (251, KeyCode::F8),
    (252, KeyCode::F9),
    (253, KeyCode::F10),
    (254, KeyCode::F11),
    (255, KeyCode::F12),
];

/// The physical key a libGDX key code stands for, when it stands for one.
pub(crate) fn key_of_gdx_code(code: i32) -> Option<KeyCode> {
    GDX_KEYS.iter().find(|(gdx, _)| *gdx == code).map(|(_, key)| *key)
}

/// The keyboard as a skin asks about it: by libGDX key code, answered from the keys the window has
/// reported as down.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SkinKeys<'a> {
    held: &'a HeldKeys,
}

impl HeldKeyQuery for SkinKeys<'_> {
    fn key_pressed(&self, code: i32) -> bool {
        key_of_gdx_code(code).is_some_and(|key| self.held.is_down(key))
    }
}

/// What a lane shade set at `set_at` shows: that amount while it is switched on (`enabled`), and
/// nothing while it is off ([`AppShared::effective_cover`]).
pub(crate) fn shade_shown(enabled: bool, set_at: f32) -> f32 {
    if enabled { set_at } else { LANE_SHADE_MIN }
}

impl AppShared {
    /// The held keys in the form a skin's host answers `Gdx.input:isKeyPressed` from.
    pub(crate) fn skin_keys(&self) -> SkinKeys<'_> {
        SkinKeys { held: &self.keyconfig.held }
    }

    pub(crate) fn lane_for(&self, code: KeyCode) -> Option<usize> {
        self.active_keys.iter().find(|(k, _)| *k == code).map(|(_, l)| *l)
    }

    /// Which lane a key plays and which way it spins it. A scratch lane has one key per direction
    /// and the judge engine needs to know which one arrived, because spinning the other way is what
    /// ends a charge note (`JudgeManager.java:358-372`). Every other binding spins forward.
    ///
    /// The press that makes a chord of two keys plays its lane in a run and nowhere else: on any
    /// other screen the key is the chord's ([`ChordEvent::keeps_lanes`]).
    pub(crate) fn lane_input_for(&self, code: KeyCode) -> Option<(usize, ScratchDir)> {
        if self.keyconfig.held.chord_event().is_some_and(|event| event.made_by(code) && !event.keeps_lanes) {
            return None;
        }
        self.lane_on(code)
    }

    /// The lane a key plays and the way it spins it, whatever the key being handled did.
    fn lane_on(&self, code: KeyCode) -> Option<(usize, ScratchDir)> {
        match self.lane_for(code) {
            Some(lane) => Some((lane, ScratchDir::Forward)),
            None => self.active_reverse_keys.iter().find(|(k, _)| *k == code).map(|(_, lane)| (*lane, ScratchDir::Backward)),
        }
    }

    /// The key a control is read from right now ([`AppShared::control_bind_in_force`]).
    pub(crate) fn control_key_in_force(&self, action: ControlAction) -> Option<KeyCode> {
        self.control_bind_in_force(action).and_then(KeyBind::single)
    }

    /// The key or the two keys a control is read from right now: its chord, which no lane takes, or
    /// its single key unless a lane of the mode that is up plays it. Every control gives way to such
    /// a lane, so that no column is ever left dead: START, SELECT and the lane cover switch ship on
    /// keys a key config written before they existed may already have given to a lane, and the key
    /// editor keeps a control off the lanes of the mode it shows but not off those of another.
    pub(crate) fn control_bind_in_force(&self, action: ControlAction) -> Option<KeyBind> {
        match self.keyconfig.control_bind(action)? {
            KeyBind::Single(code) if self.lane_on(code).is_some() => None,
            bind => Some(bind),
        }
    }

    /// Which configured control (if any) a key triggers. The press that makes a chord triggers
    /// none: the chord is handed to the screen as a controller hands it a control
    /// ([`crate::stage::Stage::handle_key`]), and the key's own control waits for a press of its own.
    pub(crate) fn control_for(&self, code: KeyCode) -> Option<ControlAction> {
        if self.keyconfig.held.press_made_a_chord(code) {
            return None;
        }
        self.single_control_on(code)
    }

    /// The control a key alone is the key of right now, whatever the key being handled did.
    fn single_control_on(&self, code: KeyCode) -> Option<ControlAction> {
        ControlAction::ALL.into_iter().find(|a| self.control_key_in_force(*a) == Some(code))
    }

    /// Record one keyboard event in the held-key set the START, SELECT and key-index queries read,
    /// with what it did to the chords bound on the keyboard: the ones its press made or its release
    /// broke ([`HeldKeys::chord_event`]), which lasts until the key has been handled. A repeat of a
    /// key already down changes nothing. The keys of every chord held after a press stay the
    /// chords' until each is let go ([`HeldKeys::keep_for_chords`]).
    pub(crate) fn note_key(&mut self, key: &KeyInput<'_>) {
        let chords = self.keyconfig.chords();
        let held = &mut self.keyconfig.held;
        held.forget_chord_event();
        if key.pressed {
            held.press(key.code);
            let made = held_chords_with(&chords, held, key.code);
            let kept = keys_in_held_chords(&chords, held);
            held.keep_for_chords(kept);
            held.note_chord_event(ChordEvent { code: key.code, pressed: true, chords: made, keeps_lanes: true });
        } else if key.released {
            let broken = held_chords_with(&chords, held, key.code);
            held.release(key.code);
            held.note_chord_event(ChordEvent { code: key.code, pressed: false, chords: broken, keeps_lanes: true });
        }
    }

    /// The key that is ESC as well as Escape itself, when ESC has one key of its own.
    pub(crate) fn escape_key(&self) -> Option<KeyCode> {
        self.control_key_in_force(ControlAction::Escape)
    }

    /// Every key that is one of two keys of a chord that is held ([`keys_in_held_chords`]), or that
    /// has been since it went down ([`HeldKeys::kept_for_chords`]).
    fn keys_in_chords(&self) -> std::collections::HashSet<KeyCode> {
        let held = &self.keyconfig.held;
        let mut keys = keys_in_held_chords(&self.keyconfig.chords(), held);
        keys.extend(held.kept_for_chords());
        keys
    }

    /// Whether `bind` is down: a single key that is down and is not one of two keys of a chord that
    /// is held, or a chord both of whose keys are down.
    fn bind_down(&self, bind: KeyBind) -> bool {
        match bind {
            KeyBind::Single(code) => self.keyconfig.held.is_down(code) && !self.keys_in_chords().contains(&code),
            KeyBind::Chord(..) => bind.is_held(&self.keyconfig.held),
        }
    }

    /// Every key the window reported as down and has not reported released.
    pub(crate) fn held_key_codes(&self) -> Vec<KeyCode> {
        self.keyconfig.held.iter().collect()
    }

    /// Let go of every key and mouse button the window reported as down.
    ///
    /// A window that loses focus is not told about what is released while it is away, so anything
    /// still counted as down would stay down: a START left held keeps the browser deaf to the
    /// controller, and a button left held keeps every later cursor move a drag.
    pub(crate) fn release_held_inputs(&mut self) {
        self.keyconfig.held.clear();
        self.mouse_held.clear();
    }

    /// Whatever the controller is holding down right now, or nothing when there is no controller.
    fn pad_held(&self) -> Vec<PadEvent> {
        self.pad.as_ref().map(|pad| pad.held(&self.keyconfig.pad, self.mode)).unwrap_or_default()
    }

    /// Whether START is down on the keyboard or the controller.
    pub(crate) fn start_pressed(&self) -> bool {
        self.control_held(ControlAction::Start)
    }

    /// Whether SELECT is down on the keyboard or the controller.
    pub(crate) fn select_pressed(&self) -> bool {
        self.control_held(ControlAction::Select)
    }

    /// Whether the finer step of the covers and of a held green number is asked for: the key or
    /// the controller element given to it is down, or, while it has no key, a shift key that plays
    /// no lane and runs no control.
    ///
    /// The fallback is what the modifier always was. On the shipped single-play layouts the left
    /// shift is the turntable and on the double-play ones the right is too, so no one key can ship
    /// as the modifier for every mode; a shift that has no other job is the modifier until the
    /// player names a key.
    pub(crate) fn fine_pressed(&self) -> bool {
        if self.control_held(ControlAction::Fine) {
            return true;
        }
        self.keyconfig.control_bind(ControlAction::Fine).is_none()
            && FINE_FALLBACK_KEYS
                .into_iter()
                .any(|code| self.bind_down(KeyBind::Single(code)) && self.lane_on(code).is_none() && self.single_control_on(code).is_none())
    }

    /// Whether a control is down on the keyboard or the controller. A control bound to two keys is
    /// down while both are, and one bound to a key that is one of two keys of a chord that is held
    /// is not: the chord the player bound wins.
    fn control_held(&self, action: ControlAction) -> bool {
        self.control_bind_in_force(action).is_some_and(|bind| self.bind_down(bind)) || self.pad_held().contains(&PadEvent::Control(action))
    }

    /// Whether a control that repeats while it is held is down: the key a press of it is read from
    /// ([`AppShared::control_for`]), the two keys it is bound to, or the controller element it was
    /// given. A key two controls were left on repeats the one its press runs and not the other.
    pub(crate) fn control_repeating(&self, action: ControlAction) -> bool {
        let key_down = match self.control_bind_in_force(action) {
            Some(KeyBind::Single(code)) => self.bind_down(KeyBind::Single(code)) && self.single_control_on(code) == Some(action),
            Some(chord) => self.bind_down(chord),
            None => false,
        };
        key_down || self.pad_held().contains(&PadEvent::Control(action))
    }

    /// The key a shortcut is read from right now, or `None` for one the player left without a key.
    pub(crate) fn shortcut_key(&self, shortcut: Shortcut) -> Option<KeyCode> {
        self.keyconfig.shortcut_key(shortcut)
    }

    /// The key or the two keys a shortcut is read from right now.
    pub(crate) fn shortcut_bind(&self, shortcut: Shortcut) -> Option<KeyBind> {
        self.keyconfig.shortcut_bind(shortcut)
    }

    /// The shortcut `screen` reads from `code`, if one is on it. The press of `code` that makes a
    /// chord reads the chord's shortcut, if it is one of the screen's, and never the key's own.
    pub(crate) fn shortcut_for(&self, screen: ShortcutScreen, code: KeyCode) -> Option<Shortcut> {
        match self.keyconfig.held.chord_event().filter(|event| event.made_by(code)) {
            Some(event) => event.chords.iter().find_map(|target| match target {
                Bindable::Shortcut(shortcut) if shortcut.screen() == screen => Some(*shortcut),
                _ => None,
            }),
            None => self.keyconfig.shortcut_on(screen, code),
        }
    }

    /// Whether `code` going down or up is the key of `shortcut` right now: its own key, or one of
    /// the two keys of its chord whose press made the chord or whose release broke it. The press
    /// that makes a chord is not the key's own shortcut.
    pub(crate) fn is_shortcut(&self, shortcut: Shortcut, code: KeyCode) -> bool {
        let event = self.keyconfig.held.chord_event().filter(|event| event.code == code);
        let chord = event.is_some_and(|event| event.chords.contains(&Bindable::Shortcut(shortcut)));
        let made = event.is_some_and(|event| event.pressed);
        chord || (!made && self.shortcut_key(shortcut) == Some(code))
    }

    /// Whether the key or the two keys of a shortcut that is read as held are down.
    pub(crate) fn shortcut_held(&self, shortcut: Shortcut) -> bool {
        self.shortcut_bind(shortcut).is_some_and(|bind| self.bind_down(bind))
    }

    /// Whether the key with the reference implementation's index `index` (`0..KEY_INDEX_COUNT`:
    /// keys one to seven are 0 to 6, the turntable forward and backward are 7 and 8) is down on
    /// the keyboard or the controller, in the mode that is up. See [`key_index_of`] for how a lane
    /// maps to an index.
    pub(crate) fn key_index_pressed(&self, index: usize) -> bool {
        self.keyboard_index_pressed(index)
            || self.pad_held().into_iter().any(|event| matches!(event, PadEvent::Lane { lane, dir, .. } if key_index_of(self.mode, lane, dir) == Some(index)))
    }

    /// Whether the key with the index `index` is down on the keyboard, whatever the controller
    /// holds: what a turntable's direction is read from beside a controller whose turntable is
    /// counted in ticks ([`AppShared::take_turntable_ticks`]).
    ///
    /// A key that is one of two keys of a chord that is held is the chord's, and is no index.
    pub(crate) fn keyboard_index_pressed(&self, index: usize) -> bool {
        let chorded = self.keys_in_chords();
        self.keyconfig
            .held
            .iter()
            .filter(|code| !chorded.contains(code))
            .filter_map(|code| self.lane_on(code))
            .any(|(lane, dir)| key_index_of(self.mode, lane, dir) == Some(index))
    }

    /// How many ticks the controller's turntable has turned since this was last asked, forward
    /// counted up, or `None` when there is no controller or its scratch is read as keys
    /// ([`crate::gamepad::PadMapper::take_turn`]).
    pub(crate) fn take_turntable_ticks(&mut self) -> Option<i32> {
        self.pad.as_mut().and_then(crate::gamepad::PadState::take_turn)
    }

    /// Everything the controller did since the last frame, each with the instant it happened at
    /// and what it carries beyond itself ([`PadMark`]), or nothing when there is no controller.
    ///
    /// The two fields are taken apart rather than reached through `self`, because the poll needs
    /// the controller mutably and its bindings immutably at the same time.
    pub(crate) fn poll_pad(&mut self) -> Vec<(PadEvent, Instant, PadMark)> {
        let AppShared { pad, keyconfig, mode, .. } = self;
        pad.as_mut().map(|pad| pad.poll_now(&keyconfig.pad, *mode)).unwrap_or_default()
    }

    /// Whether the course in progress forbids the hi-speed and lane-shade controls
    /// (`BMSPlayer.java:419-423` disables the control outright rather than clamping it).
    pub(crate) fn course_locks_speed(&self) -> bool {
        self.course_overrides.as_ref().is_some_and(|overrides| !overrides.accepts_speed_input())
    }

    /// How much of the field the lane cover hides right now: the amount the row holds while the
    /// cover is switched on, and nothing while it is off.
    ///
    /// The amount and the switch are separate values, as they are in the reference implementation
    /// (`PlayConfig.java:62,66`), so switching a cover off and back on returns the height the player
    /// had rather than a default. The same shape holds for the lift and the hidden band, which is
    /// what lets SUD+ and HID+ be up at the same time.
    pub(crate) fn effective_cover(&self) -> f32 {
        shade_shown(self.config.play.enable_cover, self.config.play.cover)
    }

    /// How much of the field the hidden band hides right now.
    pub(crate) fn effective_hidden(&self) -> f32 {
        shade_shown(self.config.play.enable_hidden, self.config.play.hidden)
    }

    /// How far the lift raises the judgment line right now.
    pub(crate) fn effective_lift(&self) -> f32 {
        shade_shown(self.config.play.enable_lift, self.config.play.lift)
    }

    /// Apply an in-play control and answer what moved: hi-speed, lane cover (sudden), lift and the
    /// hidden band, clamped to the ranges their settings rows declare; each shade on or off; and the
    /// rows a run is judged and scrolled by.
    ///
    /// The hi-speed step is the one the HI-SPEED STEP row holds, so a player can trade reach for
    /// precision without leaving the chart, and the lane shades take the finer of their two steps
    /// while the modifier is down (`PlayConfig.java:87,91`).
    ///
    /// A course that locks the speed locks the shades and their switches with it
    /// (`BMSPlayer.java:419-423`); the judge rows are not the speed's and stay the player's. The two
    /// green number controls move a travel time only the run itself knows, so they are the play
    /// screen's and move nothing here.
    pub(crate) fn apply_control(&mut self, action: ControlAction, ctx: &ControlContext) -> ControlEffect {
        match action {
            ControlAction::OffsetUp => return self.nudge_judge_offset(OFFSET_KEY_STEP_MS),
            ControlAction::OffsetDown => return self.nudge_judge_offset(-OFFSET_KEY_STEP_MS),
            ControlAction::AutoAdjustToggle => {
                rbms_config::adjust(&mut self.config, rbms_config::SettingId::AutoCal, ROW_STEP);
                return ControlEffect::None;
            }
            _ => {}
        }
        if self.course_locks_speed() {
            return ControlEffect::None;
        }
        let step = if ctx.fine { self.config.play.lanecover_step_fine } else { LANE_SHADE_STEP };
        match action {
            ControlAction::HiSpeedUp => self.step_hispeed(ctx, STEP_UP),
            ControlAction::HiSpeedDown => self.step_hispeed(ctx, STEP_DOWN),
            ControlAction::HiSpeedHalf => self.scale_hispeed(HALF_SPEED),
            ControlAction::HiSpeedDouble => self.scale_hispeed(DOUBLE_SPEED),
            ControlAction::CoverUp => {
                self.config.play.cover = shaded(self.config.play.cover, step * STEP_UP);
                ControlEffect::Shade
            }
            ControlAction::CoverDown => {
                self.config.play.cover = shaded(self.config.play.cover, step * STEP_DOWN);
                ControlEffect::Shade
            }
            ControlAction::CoverToggle => {
                self.config.play.enable_cover = !self.config.play.enable_cover;
                ControlEffect::Shade
            }
            ControlAction::HiddenUp => {
                self.config.play.hidden = shaded(self.config.play.hidden, step * STEP_UP);
                ControlEffect::None
            }
            ControlAction::HiddenDown => {
                self.config.play.hidden = shaded(self.config.play.hidden, step * STEP_DOWN);
                ControlEffect::None
            }
            ControlAction::HiddenToggle => {
                self.config.play.enable_hidden = !self.config.play.enable_hidden;
                ControlEffect::None
            }
            ControlAction::LiftUp => {
                self.config.play.lift = shaded(self.config.play.lift, step * STEP_UP);
                self.rebuild_skin();
                ControlEffect::None
            }
            ControlAction::LiftDown => {
                self.config.play.lift = shaded(self.config.play.lift, step * STEP_DOWN);
                self.rebuild_skin();
                ControlEffect::None
            }
            ControlAction::LiftToggle => {
                self.config.play.enable_lift = !self.config.play.enable_lift;
                self.rebuild_skin();
                ControlEffect::None
            }
            ControlAction::KeepGreenToggle => {
                rbms_config::adjust(&mut self.config, rbms_config::SettingId::KeepGreenNumber, ROW_STEP);
                ControlEffect::None
            }
            ControlAction::GreenUp
            | ControlAction::GreenDown
            | ControlAction::OffsetUp
            | ControlAction::OffsetDown
            | ControlAction::AutoAdjustToggle
            | ControlAction::Fine
            | ControlAction::Start
            | ControlAction::Select
            | ControlAction::Escape
            | ControlAction::RestartNew
            | ControlAction::RestartSame
            | ControlAction::Screenshot => ControlEffect::None,
        }
    }

    /// Move the judge offset by `by_ms`, inside the range its settings row declares: the notes are
    /// drawn that much further ahead of the song, which is the way to move them for a player who
    /// presses late.
    ///
    /// Only a run the player is playing moves it. A replay and an autoplay take no key of the
    /// player's, so on either the key would only leave the player with an offset they never played
    /// at.
    fn nudge_judge_offset(&mut self, by_ms: i32) -> ControlEffect {
        if !self.run_plays_itself() && self.replay.is_none() {
            let offset = &mut self.config.judge.offset_ms;
            *offset = (*offset + by_ms).clamp(rbms_config::JUDGE_OFFSET_MIN_MS, rbms_config::JUDGE_OFFSET_MAX_MS);
        }
        ControlEffect::None
    }

    /// Move the scroll speed one step.
    ///
    /// A run with a pinned green number steps in multiples of the speed it started at, so one press
    /// is the same proportional change whatever the chart's tempo is. The bounds are tested
    /// exclusively, as they are in the reference implementation (`LaneRenderer.java:236-245`): a step
    /// that would land on or past either end is not taken at all rather than clamped onto it.
    fn step_hispeed(&mut self, ctx: &ControlContext, direction: f32) -> ControlEffect {
        let margin = self.config.play.hispeed_step;
        let step = if ctx.fixed.is_some() { ctx.base_hispeed * margin } else { margin };
        let Some(next) = rbms_config::stepped_hispeed(self.config.play.hispeed, step * f64::from(direction)) else {
            return ControlEffect::None;
        };
        self.config.play.hispeed = next;
        ControlEffect::Speed
    }

    /// Move the scroll speed to `by` times what it is. A speed that would leave its range is not taken at
    /// all, as a step past the end is not: half of it there would be no half, and doubling it again
    /// would not come back.
    fn scale_hispeed(&mut self, by: f64) -> ControlEffect {
        let next = self.config.play.hispeed * by;
        if !(HISPEED_MIN..=HISPEED_MAX).contains(&next) {
            return ControlEffect::None;
        }
        self.config.play.hispeed = next;
        ControlEffect::Speed
    }

    /// Put the scroll speed back where a pinned green number wants it, which is what a changed lane
    /// cover asks for: the window the notes cross has moved, so the speed has to move with it for
    /// the number the player reads to stay put (`LaneRenderer.java:212-215`).
    ///
    /// A run pinned with the lane fully covered has no travel time to hold — the window the notes
    /// cross is nothing — and there is no speed that produces it. That run keeps the speed it has
    /// rather than being thrown back to the shipped one, which is what solving for a green number of
    /// zero would otherwise do the moment the cover was touched.
    pub(crate) fn retarget_hispeed(&mut self, fixed: FixedSpeed) {
        if fixed.green <= 0.0 {
            return;
        }
        self.config.play.hispeed = hispeed_for_green(fixed.bpm, fixed.green, self.effective_cover()).clamp(HISPEED_MIN, HISPEED_MAX);
    }

    /// Write the whole configuration out.
    ///
    /// The live [`AccountSession`] — not the configuration — owns the credential while the app
    /// runs, so it is folded back in here on the way to disk. Every other value the settings
    /// screen edits is already in `config`.
    ///
    /// The file is written on the save thread ([`crate::save_worker`]), so a save never stalls the
    /// frame it was asked for on.
    pub(crate) fn save_settings(&mut self) {
        self.config.network.ir_token = self.session.token().map(str::to_string);
        self.config.network.ir_login_id = self.session.login_id().map(str::to_string);
        self.saves.save_settings(self.settings_to_save().into_owned(), self.settings_path.clone());
    }

    /// Load a chosen UI font (TTF/OTF/TTC) live as the preferred family, and persist the path so it
    /// is reapplied next launch.
    ///
    /// The picker that chose it runs beside the frame loop, so this is called from the settings
    /// screen's own update once an answer has come back rather than from the key that asked.
    pub(crate) fn apply_font(&mut self, path: &Path) {
        match std::fs::read(path) {
            Ok(bytes) => match rbms_render::load_font(bytes) {
                Some(family) => {
                    rbms_render::set_ui_family(&family);
                    self.config.display.font_path = Some(path.to_string_lossy().to_string());
                    self.save_settings();
                    println!("font: {} ({family})", path.display());
                }
                None => notify_text(Level::Warn, NoticeText::FontNotLoadedNoUsableFace, &[&path.display()]),
            },
            Err(e) => notify_text(Level::Error, NoticeText::FontNotRead, &[&path.display(), &e]),
        }
    }

    /// Revert the UI font to the bundled default.
    pub(crate) fn reset_font(&mut self) {
        rbms_render::reset_ui_family();
        self.config.display.font_path = None;
        self.save_settings();
    }

    /// The judge offset in microseconds: how far ahead of the song the notes are drawn.
    pub(crate) fn offset_us(&self) -> i64 {
        self.config.judge.offset_ms as i64 * 1000
    }

    /// Rebuild the resolved skin from the loaded base config plus the live scratch-side, lift and
    /// five-key layout.
    ///
    /// The lift is the effective one: a height the player has set but switched off must not move the
    /// judgment line, and switching it back on must return the height rather than a default.
    pub(crate) fn rebuild_skin(&mut self) {
        let mut cfg = self.skin_cfg.clone();
        cfg.scratch_left = self.config.play.scratch_left;
        cfg.lift = self.effective_lift();
        cfg.five_key_layout = self.config.display.five_key_layout;
        self.result_palette = ResultPalette::from_skin(&cfg);
        self.skin = Skin::build(&cfg, self.mode, CW as f32, CH as f32);
    }

    /// md5 of the currently focused chart, if a song (not a folder) is focused.
    pub(crate) fn focused_md5(&self) -> Option<String> {
        match self.select_items.get(self.sel) {
            Some(SelectItem::Song(si)) => self.library.songs().get(*si).map(|e| e.md5.clone()),
            _ => None,
        }
    }

    /// Index into `songs` of the focused select row, if it is a chart (not a folder).
    pub(crate) fn focused_song_index(&self) -> Option<usize> {
        match self.select_items.get(self.sel) {
            Some(SelectItem::Song(si)) => Some(*si),
            _ => None,
        }
    }

    /// Map a local score record into the renderer's record-row view (owned data, no borrow escapes).
    /// `trend` carries the EX delta versus the next-older play when the score graph is enabled.
    pub(crate) fn record_row_view(&self, r: &ScoreRecord, older: Option<&ScoreRecord>) -> RecordRowView {
        let (label, color) = crate::format::stored_lamp_label_color(r.lamp());
        let trend = older.filter(|_| self.config.display.score_graph).map(|o| ex_delta_label(r.ex_score as i64 - o.ex_score as i64));
        let when = format!("{}{}", fmt_datetime(r.played_at), rule_version_mark(r.rule_version));
        RecordRowView { when, lamp: color, lamp_label: label, ex: r.ex_score, max_ex: r.max_ex, bp: r.counts[3] + r.counts[4] + r.counts[5], trend }
    }
}

/// One step of a lane shade, held inside the range its settings rows declare.
fn shaded(value: f32, delta: f32) -> f32 {
    (value + delta).clamp(LANE_SHADE_MIN, LANE_SHADE_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keyconfig::{KEY_INDEX_COUNT, SCRATCH_BACKWARD_INDEX, SCRATCH_FORWARD_INDEX};
    use crate::{App, Config, LaunchOptions};

    /// The reference tempo the green-number arithmetic is checked at.
    const TEST_BPM: f64 = 150.0;

    /// How far two travel times may sit apart and still count as the same one. A thousandth of a
    /// millisecond is far below anything a player could read off the HUD, and leaves room for the
    /// lane shades being stored at single precision while the arithmetic runs at double.
    const GREEN_TOLERANCE_MS: f64 = 1e-3;

    fn app() -> App {
        let dir = std::env::temp_dir().join(format!("rbms-app-input-tests-{}-{:?}", std::process::id(), std::thread::current().id()));
        App::new(String::new(), Config::default(), LaunchOptions::default(), dir.join("settings.ron"))
    }

    fn free(base_hispeed: f64) -> ControlContext {
        ControlContext { fine: false, base_hispeed, fixed: None }
    }

    fn key_down(app: &mut App, code: KeyCode) {
        app.shared.note_key(&KeyInput { code, pressed: true, released: false, text: None });
    }

    fn key_up(app: &mut App, code: KeyCode) {
        app.shared.note_key(&KeyInput { code, pressed: false, released: true, text: None });
    }

    /// The app switched to `mode` the way loading a chart of that mode switches it: the mode and the
    /// keys that play its lanes.
    fn in_mode(mode: Mode) -> App {
        let mut app = app();
        app.shared.mode = mode;
        app.shared.active_keys = app.shared.keyconfig.lane_keys(mode);
        app.shared.active_reverse_keys = app.shared.keyconfig.scratch_reverse_keys(mode);
        app
    }

    fn pressed_indices(app: &App) -> Vec<usize> {
        (0..KEY_INDEX_COUNT).filter(|&index| app.shared.key_index_pressed(index)).collect()
    }

    /// The two directions have to be exact inverses, or a pinned green number would drift every
    /// time it was recomputed.
    #[test]
    fn the_green_number_and_the_speed_that_produces_it_are_inverses() {
        for bpm in [60.0, TEST_BPM, 222.0] {
            for hispeed in [0.5, 1.0, 3.75, 12.0] {
                for cover in [0.0, 0.25, 0.8] {
                    let green = green_for_hispeed(bpm, hispeed, cover);
                    let back = hispeed_for_green(bpm, green, cover);
                    assert!((back - hispeed).abs() < 1e-9, "bpm {bpm} hispeed {hispeed} cover {cover}: {green} came back as {back}");
                }
            }
        }
    }

    /// A chart with no tempo, or a run asking for a travel time of nothing, has no speed to compute:
    /// answering with the shipped default is what keeps a division by zero off the screen.
    #[test]
    fn a_speed_that_cannot_be_computed_falls_back_to_the_shipped_one() {
        assert_eq!(hispeed_for_green(0.0, 300.0, 0.0), rbms_config::DEFAULT_HISPEED);
        assert_eq!(hispeed_for_green(TEST_BPM, 0.0, 0.0), rbms_config::DEFAULT_HISPEED);
    }

    /// A run with no pinned tempo steps by the flat amount the row holds, which is what the speed
    /// has always done.
    #[test]
    fn an_unpinned_run_steps_the_speed_by_the_row_it_holds() {
        let mut app = app();
        app.shared.config.play.hispeed = 2.0;
        app.shared.config.play.hispeed_step = 0.25;
        assert_eq!(app.shared.apply_control(ControlAction::HiSpeedUp, &free(2.0)), ControlEffect::Speed);
        assert!((app.shared.config.play.hispeed - 2.25).abs() < 1e-9);
        app.shared.apply_control(ControlAction::HiSpeedDown, &free(2.0));
        assert!((app.shared.config.play.hispeed - 2.0).abs() < 1e-9);
    }

    /// The two keys that halve and double the speed undo each other, and leave a speed whose half or double
    /// is out of the range where it is.
    #[test]
    fn halving_and_doubling_the_speed_undo_each_other_inside_the_range() {
        let mut app = app();
        app.shared.config.play.hispeed = 2.5;
        assert_eq!(app.shared.apply_control(ControlAction::HiSpeedHalf, &free(2.5)), ControlEffect::Speed);
        assert_eq!(app.shared.config.play.hispeed, 1.25);
        app.shared.apply_control(ControlAction::HiSpeedDouble, &free(2.5));
        assert_eq!(app.shared.config.play.hispeed, 2.5);
        for (at, action) in [(rbms_config::HISPEED_MAX, ControlAction::HiSpeedDouble), (rbms_config::HISPEED_MIN, ControlAction::HiSpeedHalf)] {
            app.shared.config.play.hispeed = at;
            assert_eq!(app.shared.apply_control(action, &free(2.5)), ControlEffect::None);
            assert_eq!(app.shared.config.play.hispeed, at);
        }
    }

    /// A pinned run steps in multiples of the speed it started at, so one press is the same
    /// proportional change whatever tempo the chart is at (`LaneRenderer.java:238-240`).
    #[test]
    fn a_pinned_run_steps_the_speed_in_multiples_of_the_one_it_started_at() {
        let mut app = app();
        app.shared.config.play.hispeed = 4.0;
        app.shared.config.play.hispeed_step = 0.25;
        let ctx = ControlContext { fine: false, base_hispeed: 4.0, fixed: Some(FixedSpeed { bpm: TEST_BPM, green: 300.0 }) };
        app.shared.apply_control(ControlAction::HiSpeedUp, &ctx);
        assert!((app.shared.config.play.hispeed - 5.0).abs() < 1e-9, "a quarter of 4.0 is 1.0, got {}", app.shared.config.play.hispeed);
    }

    /// The bounds are exclusive in the reference (`LaneRenderer.java:243`): a step that would land
    /// on or past either end is not taken, rather than clamped onto the end.
    #[test]
    fn a_step_that_would_leave_the_range_is_not_taken_at_all() {
        let mut app = app();
        app.shared.config.play.hispeed_step = 1.0;
        app.shared.config.play.hispeed = rbms_config::HISPEED_MAX - 0.5;
        assert_eq!(app.shared.apply_control(ControlAction::HiSpeedUp, &free(1.0)), ControlEffect::None);
        assert_eq!(app.shared.config.play.hispeed, rbms_config::HISPEED_MAX - 0.5, "the speed stayed where it was");

        app.shared.config.play.hispeed = 0.5;
        assert_eq!(app.shared.apply_control(ControlAction::HiSpeedDown, &free(1.0)), ControlEffect::None);
        assert_eq!(app.shared.config.play.hispeed, 0.5);
    }

    /// The settings screen and the in-play key edit the same field, so they have to agree on where
    /// its ends are. One clamping onto the ceiling while the other stops short of it left a speed
    /// the settings row could reach and the key could then only move downwards from.
    #[test]
    fn the_settings_row_and_the_in_play_key_stop_at_the_same_ceiling() {
        let mut app = app();
        let hispeed_step = rbms_config::HISPEED_STEP_MAX;
        app.shared.config.play.hispeed_step = hispeed_step;

        for (at, action, delta, expected) in [
            (rbms_config::HISPEED_MAX - hispeed_step, ControlAction::HiSpeedUp, 1, rbms_config::HISPEED_MAX - hispeed_step),
            (
                rbms_config::HISPEED_MAX - hispeed_step - rbms_config::HISPEED_STEP_MIN,
                ControlAction::HiSpeedUp,
                1,
                rbms_config::HISPEED_MAX - rbms_config::HISPEED_STEP_MIN,
            ),
            (rbms_config::HISPEED_MIN, ControlAction::HiSpeedDown, -1, rbms_config::HISPEED_MIN),
            (rbms_config::HISPEED_MIN, ControlAction::HiSpeedUp, 1, rbms_config::HISPEED_MIN + hispeed_step),
        ] {
            app.shared.config.play.hispeed = at;
            app.shared.apply_control(action, &free(1.0));
            let by_key = app.shared.config.play.hispeed;

            let mut config = app.shared.config.clone();
            config.play.hispeed = at;
            rbms_config::adjust(&mut config, rbms_config::SettingId::HiSpeed, delta);

            assert!((by_key - expected).abs() < 1e-9, "at {at} stepping {delta}: key left {by_key}, expected {expected}");
            assert!((config.play.hispeed - expected).abs() < 1e-9, "at {at} stepping {delta}: row left {}, expected {expected}", config.play.hispeed);
        }
    }

    /// A run pinned with the lane fully covered has no travel time to hold: there is no speed that
    /// produces one of nothing. Touching the cover then has to leave the speed the player chose
    /// alone rather than solve for it and land on the shipped one.
    #[test]
    fn a_fully_covered_pinned_run_keeps_the_speed_it_has() {
        let mut app = app();
        app.shared.config.play.hispeed = 4.5;
        app.shared.config.play.enable_cover = true;
        app.shared.config.play.cover = rbms_config::LANE_SHADE_MAX;
        app.shared.retarget_hispeed(FixedSpeed { bpm: TEST_BPM, green: green_for_hispeed(TEST_BPM, 4.5, rbms_config::LANE_SHADE_MAX) });
        assert!((app.shared.config.play.hispeed - 4.5).abs() < 1e-9, "a covered lane threw the speed away: {}", app.shared.config.play.hispeed);
    }

    /// The lane shades take the finer of their two steps while the modifier is down
    /// (`PlayConfig.java:87,91`), which is what makes a cover placeable to the pixel.
    #[test]
    fn the_modifier_switches_a_lane_shade_to_its_finer_step() {
        let mut app = app();
        app.shared.config.play.cover = 0.5;
        app.shared.apply_control(ControlAction::CoverUp, &ControlContext { fine: false, base_hispeed: 1.0, fixed: None });
        let coarse = app.shared.config.play.cover - 0.5;
        app.shared.config.play.cover = 0.5;
        app.shared.apply_control(ControlAction::CoverUp, &ControlContext { fine: true, base_hispeed: 1.0, fixed: None });
        let fine = app.shared.config.play.cover - 0.5;
        assert!((coarse - rbms_config::LANE_SHADE_STEP).abs() < 1e-6, "the coarse step is the shipped one");
        assert!((fine - app.shared.config.play.lanecover_step_fine).abs() < 1e-6, "the fine step is the row's");
        assert!(fine < coarse, "the modifier has to make the step smaller");
    }

    /// Every shade is held inside the range its row declares, at both ends.
    #[test]
    fn a_lane_shade_stops_at_both_ends_of_its_range() {
        let mut app = app();
        for _ in 0..1000 {
            app.shared.apply_control(ControlAction::HiddenUp, &free(1.0));
        }
        assert_eq!(app.shared.config.play.hidden, rbms_config::LANE_SHADE_MAX);
        for _ in 0..1000 {
            app.shared.apply_control(ControlAction::HiddenDown, &free(1.0));
        }
        assert_eq!(app.shared.config.play.hidden, rbms_config::LANE_SHADE_MIN);
    }

    /// Switching a shade off leaves the amount alone, so switching it back on returns the height the
    /// player had rather than a default (`PlayConfig.java:62,66`).
    #[test]
    fn switching_a_shade_off_hides_it_without_forgetting_it() {
        let mut app = app();
        app.shared.config.play.cover = 0.4;
        app.shared.config.play.hidden = 0.3;
        app.shared.config.play.lift = 0.2;
        app.shared.config.play.enable_cover = true;
        app.shared.config.play.enable_hidden = true;
        app.shared.config.play.enable_lift = true;
        assert_eq!((app.shared.effective_cover(), app.shared.effective_hidden(), app.shared.effective_lift()), (0.4, 0.3, 0.2));
        app.shared.config.play.enable_cover = false;
        app.shared.config.play.enable_hidden = false;
        app.shared.config.play.enable_lift = false;
        assert_eq!((app.shared.effective_cover(), app.shared.effective_hidden(), app.shared.effective_lift()), (0.0, 0.0, 0.0));
        assert_eq!((app.shared.config.play.cover, app.shared.config.play.hidden, app.shared.config.play.lift), (0.4, 0.3, 0.2), "the amounts are kept");
    }

    /// Moving the cover on a pinned run moves the speed with it, so the travel time the player reads
    /// stays where they put it (`LaneRenderer.java:212-215`).
    #[test]
    fn a_pinned_run_keeps_its_travel_time_when_the_cover_moves() {
        let mut app = app();
        app.shared.config.play.hispeed = 3.0;
        app.shared.config.play.enable_cover = true;
        app.shared.config.play.cover = 0.2;
        let green = green_for_hispeed(TEST_BPM, 3.0, app.shared.effective_cover());
        let ctx = ControlContext { fine: false, base_hispeed: 3.0, fixed: Some(FixedSpeed { bpm: TEST_BPM, green }) };

        assert_eq!(app.shared.apply_control(ControlAction::CoverUp, &ctx), ControlEffect::Shade);
        let fixed = ctx.fixed.expect("the run is pinned");
        app.shared.retarget_hispeed(fixed);
        let after = green_for_hispeed(TEST_BPM, app.shared.config.play.hispeed, app.shared.effective_cover());
        assert!((after - green).abs() < GREEN_TOLERANCE_MS, "the travel time moved from {green} to {after}");
        assert!(app.shared.config.play.hispeed < 3.0, "a taller cover means a slower scroll");
    }

    /// A cover switched off must not enter the arithmetic, or a run would speed up the moment the
    /// row was turned off.
    #[test]
    fn a_cover_that_is_switched_off_does_not_reach_the_pinned_speed() {
        let mut app = app();
        app.shared.config.play.cover = 0.5;
        app.shared.config.play.enable_cover = false;
        app.shared.retarget_hispeed(FixedSpeed { bpm: TEST_BPM, green: 300.0 });
        let uncovered = app.shared.config.play.hispeed;
        app.shared.config.play.enable_cover = true;
        app.shared.retarget_hispeed(FixedSpeed { bpm: TEST_BPM, green: 300.0 });
        assert!(app.shared.config.play.hispeed < uncovered, "switching the cover on has to change the speed it asks for");
    }

    /// The lift moves the judgment line, so the resolved skin has to follow the switch as well as
    /// the amount.
    #[test]
    fn the_resolved_skin_follows_the_lift_switch() {
        let mut app = app();
        app.shared.config.play.lift = 0.5;
        app.shared.config.play.enable_lift = false;
        app.shared.rebuild_skin();
        let flat = app.shared.skin.judge_y;
        app.shared.config.play.enable_lift = true;
        app.shared.rebuild_skin();
        assert!(app.shared.skin.judge_y < flat, "a lift that is on raises the judgment line");
    }

    /// The five-key layout is a settings row, so the resolved skin has to be built with it.
    #[test]
    fn the_resolved_skin_follows_the_five_key_layout_row() {
        let mut app = app();
        app.shared.mode = rbms_model::Mode::BEAT_5K;
        app.shared.config.display.five_key_layout = false;
        app.shared.rebuild_skin();
        let stretched = app.shared.skin.w[0];
        app.shared.config.display.five_key_layout = true;
        app.shared.rebuild_skin();
        assert!(app.shared.skin.w[0] < stretched, "the row does not reach the resolved skin");
    }

    /// START and SELECT are down exactly while their keys are: a press sets one, a release clears it,
    /// and a repeat of a key already down is neither.
    #[test]
    fn start_and_select_follow_the_keys_that_are_bound_to_them() {
        let mut app = app();
        assert!(!app.shared.start_pressed() && !app.shared.select_pressed());

        key_down(&mut app, KeyCode::KeyA);
        assert!(app.shared.start_pressed());
        assert!(!app.shared.select_pressed(), "START does not read as SELECT");

        key_down(&mut app, KeyCode::KeyW);
        assert!(app.shared.start_pressed() && app.shared.select_pressed(), "both can be down at once");

        app.shared.note_key(&KeyInput { code: KeyCode::KeyA, pressed: false, released: false, text: None });
        assert!(app.shared.start_pressed(), "an auto-repeat is neither a press nor a release");

        key_up(&mut app, KeyCode::KeyA);
        assert!(!app.shared.start_pressed());
        assert!(app.shared.select_pressed());
        key_up(&mut app, KeyCode::KeyW);
        assert!(!app.shared.select_pressed());
    }

    /// A window that loses focus is never told that what it saw go down came back up, so losing
    /// focus lets go of all of it: START, SELECT, a lane key and a mouse button alike.
    #[test]
    fn losing_focus_lets_go_of_every_key_and_button_that_was_down() {
        let mut app = in_mode(Mode::BEAT_7K);
        key_down(&mut app, KeyCode::KeyA);
        key_down(&mut app, KeyCode::KeyW);
        key_down(&mut app, KeyCode::KeyZ);
        app.shared.mouse_held.on_button(winit::event::MouseButton::Left, true);
        assert!(app.shared.start_pressed() && app.shared.select_pressed());
        assert_eq!(pressed_indices(&app), vec![0]);
        assert_eq!(app.shared.mouse_held.on_move(), Some(PointerInput::Drag));

        app.shared.release_held_inputs();
        assert!(!app.shared.start_pressed(), "START was left down");
        assert!(!app.shared.select_pressed(), "SELECT was left down");
        assert_eq!(pressed_indices(&app), Vec::<usize>::new(), "a lane key was left down");
        assert_eq!(app.shared.mouse_held.on_move(), None, "a mouse button was left down");

        key_down(&mut app, KeyCode::KeyA);
        assert!(app.shared.start_pressed(), "a key pressed after the focus came back is down again");
    }

    /// Rebinding START moves what the query reads: the old key stops counting and the new one starts.
    #[test]
    fn a_rebound_start_is_read_from_its_new_key() {
        let mut app = app();
        app.shared.keyconfig.set_control(ControlAction::Start, KeyCode::KeyP);
        key_down(&mut app, KeyCode::KeyA);
        assert!(!app.shared.start_pressed(), "the key START used to be on no longer is START");
        key_down(&mut app, KeyCode::KeyP);
        assert!(app.shared.start_pressed());
    }

    /// The shipped seven-key layout reads Z S X D C F V as indices 0 to 6 and the turntable as 7.
    #[test]
    fn the_key_index_query_follows_the_lane_keys_of_the_mode_that_is_up() {
        let mut app = in_mode(Mode::BEAT_7K);
        assert_eq!(pressed_indices(&app), Vec::<usize>::new());

        for (index, code) in [KeyCode::KeyZ, KeyCode::KeyS, KeyCode::KeyX, KeyCode::KeyD, KeyCode::KeyC, KeyCode::KeyF, KeyCode::KeyV].into_iter().enumerate() {
            key_down(&mut app, code);
            assert!(app.shared.key_index_pressed(index), "key {} is index {index}", index + 1);
            assert_eq!(pressed_indices(&app), vec![index], "and only that index");
            key_up(&mut app, code);
            assert!(!app.shared.key_index_pressed(index), "letting go clears it");
        }

        key_down(&mut app, KeyCode::ShiftLeft);
        assert_eq!(pressed_indices(&app), vec![SCRATCH_FORWARD_INDEX], "the turntable key spins forward");
    }

    /// The second turntable direction is the reverse key, and an index is down while any of its
    /// inputs is.
    #[test]
    fn the_reverse_key_is_the_backward_turntable_index() {
        let mut app = app();
        app.shared.keyconfig.set_scratch_reverse(Mode::BEAT_7K, 7, KeyCode::ControlLeft);
        app.shared.active_reverse_keys = app.shared.keyconfig.scratch_reverse_keys(Mode::BEAT_7K);

        key_down(&mut app, KeyCode::ControlLeft);
        assert_eq!(pressed_indices(&app), vec![SCRATCH_BACKWARD_INDEX]);
        key_down(&mut app, KeyCode::ShiftLeft);
        assert_eq!(pressed_indices(&app), vec![SCRATCH_FORWARD_INDEX, SCRATCH_BACKWARD_INDEX], "both directions can be down together");
    }

    /// A key that plays no lane, and the letters START and SELECT sit on, are not indices.
    #[test]
    fn a_key_that_plays_no_lane_is_not_an_index() {
        let mut app = in_mode(Mode::BEAT_7K);
        for code in [KeyCode::KeyA, KeyCode::KeyW, KeyCode::KeyP, KeyCode::F13] {
            key_down(&mut app, code);
        }
        assert_eq!(pressed_indices(&app), Vec::<usize>::new());
    }

    /// Pop'n has nine buttons and no turntable: index 8 is its ninth button.
    #[test]
    fn a_nine_button_mode_reads_all_nine_indices() {
        let mut app = in_mode(Mode::POPN_9K);
        for (lane, (code, _)) in app.shared.keyconfig.lane_keys(Mode::POPN_9K).into_iter().enumerate() {
            key_down(&mut app, code);
            assert_eq!(pressed_indices(&app), vec![lane], "button {}", lane + 1);
            key_up(&mut app, code);
        }
    }

    /// The second player's keys of a double-play mode answer to the same indices as the first's.
    #[test]
    fn the_second_side_of_a_double_play_mode_reads_the_same_indices() {
        let mut app = in_mode(Mode::BEAT_14K);
        let keys = app.shared.keyconfig.lane_keys(Mode::BEAT_14K);
        let first = keys.iter().find(|(_, lane)| *lane == 2).map(|(code, _)| *code).expect("first side key 3");
        let second = keys.iter().find(|(_, lane)| *lane == 10).map(|(code, _)| *code).expect("second side key 3");

        key_down(&mut app, second);
        assert_eq!(pressed_indices(&app), vec![2]);
        key_down(&mut app, first);
        assert_eq!(pressed_indices(&app), vec![2], "both sides together are still the one index");
    }

    /// The mode that is up decides the layout: the same key is a different index in another mode.
    #[test]
    fn the_same_physical_key_is_read_against_the_mode_that_is_up() {
        let mut app = in_mode(Mode::BEAT_7K);
        key_down(&mut app, KeyCode::KeyG);
        assert_eq!(pressed_indices(&app), Vec::<usize>::new(), "G plays no seven-key lane");
        app.shared.mode = Mode::POPN_9K;
        app.shared.active_keys = app.shared.keyconfig.lane_keys(Mode::POPN_9K);
        assert_eq!(pressed_indices(&app), vec![7], "but it is the eighth button of the pop'n layout");
    }

    /// A config written before START existed may play a column on the letter START ships on. The
    /// lane has to keep playing, and START must not count that key as its own.
    #[test]
    fn a_lane_keeps_the_key_it_shares_with_start() {
        let mut app = app();
        app.shared.keyconfig.set_lane(Mode::BEAT_7K, 1, KeyCode::KeyA);
        app.shared.active_keys = app.shared.keyconfig.lane_keys(Mode::BEAT_7K);

        assert_eq!(app.shared.control_for(KeyCode::KeyA), None, "the key plays a column, so it is not a control");
        key_down(&mut app, KeyCode::KeyA);
        assert!(!app.shared.start_pressed(), "a column being hit is not START");
        assert_eq!(pressed_indices(&app), vec![1], "it is the column's index");
        assert_eq!(app.shared.control_for(KeyCode::KeyW), Some(ControlAction::Select), "the other shipped key is unaffected");
    }

    /// A key config that plays a lane on the key an older control has keeps playing the lane, as it
    /// does for START: the control is left without that key in the mode.
    #[test]
    fn a_lane_keeps_the_key_it_shares_with_an_older_control() {
        let mut app = app();
        app.shared.keyconfig.set_lane(Mode::BEAT_7K, 1, KeyCode::ArrowUp);
        app.shared.active_keys = app.shared.keyconfig.lane_keys(Mode::BEAT_7K);
        assert_eq!(app.shared.control_for(KeyCode::ArrowUp), None, "the key plays a column, so it is not a control");
        assert_eq!(app.shared.control_key_in_force(ControlAction::HiSpeedUp), None);
        key_down(&mut app, KeyCode::ArrowUp);
        assert_eq!(pressed_indices(&app), vec![1], "it is the column's index");
    }

    /// The key editor keeps a control off the lanes of the mode it shows, but a key that is no lane
    /// there may be one of another mode. A run of that mode plays the lane on it, as it does for
    /// ESC, rather than leaving the column dead; in the mode the key was given in it is the control.
    #[test]
    fn a_control_on_a_key_another_mode_plays_a_lane_on_gives_way_to_the_lane() {
        use crate::keyconfig::Bindable;
        const SECOND_SIDE_KEY: KeyCode = KeyCode::KeyM;
        let shipped = crate::keyconfig::KeyConfig::default();
        assert!(shipped.lane_keys(Mode::BEAT_7K).iter().all(|(code, _)| *code != SECOND_SIDE_KEY), "a lane of seven keys");
        assert!(shipped.lane_keys(Mode::BEAT_14K).iter().any(|(code, _)| *code == SECOND_SIDE_KEY), "no lane of fourteen keys");
        let up = Bindable::Control(ControlAction::HiSpeedUp);
        assert_eq!(shipped.clash(Mode::BEAT_7K, up, SECOND_SIDE_KEY), None, "the editor showing seven keys refuses the key");

        let mut fourteen = in_mode(Mode::BEAT_14K);
        fourteen.shared.keyconfig.bind(Mode::BEAT_7K, up, Some(SECOND_SIDE_KEY));
        assert_eq!(fourteen.shared.control_for(SECOND_SIDE_KEY), None, "the control took the key of a lane");
        assert!(fourteen.shared.lane_input_for(SECOND_SIDE_KEY).is_some());
        key_down(&mut fourteen, SECOND_SIDE_KEY);
        assert!(!fourteen.shared.control_repeating(ControlAction::HiSpeedUp), "a lane being held is the control held");

        let mut seven = in_mode(Mode::BEAT_7K);
        seven.shared.keyconfig.bind(Mode::BEAT_7K, up, Some(SECOND_SIDE_KEY));
        assert_eq!(seven.shared.control_for(SECOND_SIDE_KEY), Some(ControlAction::HiSpeedUp), "the key is not the control where no lane has it");
    }

    /// START and SELECT mean nothing to a run yet: handing them to the in-play control path moves
    /// nothing, so the pad's menu buttons can be pressed mid-song harmlessly.
    #[test]
    fn start_and_select_move_nothing_in_a_run() {
        let mut app = app();
        let before = (app.shared.config.play.hispeed, app.shared.config.play.cover, app.shared.config.play.lift);
        for action in [ControlAction::Start, ControlAction::Select] {
            assert_eq!(app.shared.apply_control(action, &free(2.0)), ControlEffect::None, "{action:?}");
        }
        assert_eq!((app.shared.config.play.hispeed, app.shared.config.play.cover, app.shared.config.play.lift), before);
    }

    /// The editor refuses a key another action already has, for START and SELECT as for the rest, in
    /// both directions.
    #[test]
    fn the_editor_refuses_a_key_that_start_or_a_lane_already_has() {
        use crate::keyconfig::{Bindable, Clash};
        let app = app();
        let mode = Mode::BEAT_7K;
        let keys = &app.shared.keyconfig;
        let start = Bindable::Control(ControlAction::Start);
        assert_eq!(keys.clash(mode, start, KeyCode::KeyZ), Some(Clash::With(Bindable::Lane(0))), "START onto a lane's key");
        assert_eq!(keys.clash(mode, Bindable::Control(ControlAction::Select), KeyCode::KeyA), Some(Clash::With(start)), "SELECT onto START's key");
        assert_eq!(keys.clash(mode, Bindable::Lane(0), KeyCode::KeyA), Some(Clash::With(start)), "a lane onto START's key");
        assert!(keys.clash(mode, Bindable::ScratchReverse(7), KeyCode::KeyW).is_some(), "a reverse key onto SELECT's key");
        assert_eq!(keys.clash(mode, start, KeyCode::KeyA), None, "START onto its own key");
        assert_eq!(keys.clash(mode, start, KeyCode::Semicolon), None, "START onto a free key");
    }

    /// The editor lists START and SELECT among the control rows, on the keyboard and on the pad, so
    /// they can be rebound like the rest.
    #[test]
    fn the_editor_lists_start_and_select_on_both_devices() {
        for &mode in Mode::ALL {
            let rows = crate::kc_rows(mode);
            for action in [ControlAction::Start, ControlAction::Select] {
                assert!(rows.iter().any(|row| matches!(row, KcRow::Control(a) if *a == action)), "{} keyboard row {action:?}", mode.name);
                assert!(rows.iter().any(|row| matches!(row, KcRow::PadControl(a) if *a == action)), "{} pad row {action:?}", mode.name);
            }
        }
    }

    /// The libGDX codes of the four arrow keys, which are the ones a published skin polls.
    const GDX_UP: i32 = 19;
    const GDX_DOWN: i32 = 20;
    const GDX_LEFT: i32 = 21;
    const GDX_RIGHT: i32 = 22;

    /// The libGDX codes at the two ends of the letters, and of the last function key.
    const GDX_A: i32 = 29;
    const GDX_Z: i32 = 54;
    const GDX_F12: i32 = 255;

    /// A libGDX code that names a controller's button, and one that names nothing.
    const GDX_BUTTON_A: i32 = 96;
    const GDX_NOTHING: i32 = 9_999;

    /// A skin asks about a key by its libGDX code and is answered from the keys the window reported
    /// as down, each code standing for one physical key and a code no keyboard has for none.
    #[test]
    fn a_skin_is_answered_by_libgdx_key_code_from_the_keys_that_are_down() {
        assert_eq!(
            [GDX_UP, GDX_DOWN, GDX_LEFT, GDX_RIGHT].map(key_of_gdx_code),
            [Some(KeyCode::ArrowUp), Some(KeyCode::ArrowDown), Some(KeyCode::ArrowLeft), Some(KeyCode::ArrowRight)]
        );
        assert_eq!([GDX_A, GDX_Z, GDX_F12].map(key_of_gdx_code), [Some(KeyCode::KeyA), Some(KeyCode::KeyZ), Some(KeyCode::F12)]);
        assert_eq!([GDX_BUTTON_A, GDX_NOTHING, -1].map(key_of_gdx_code), [None; 3]);
        for (index, (code, key)) in GDX_KEYS.iter().enumerate() {
            assert!(GDX_KEYS[..index].iter().all(|(other, taken)| other != code && taken != key), "{code} or {key:?} is listed twice");
        }

        let mut app = app();
        assert!(!app.shared.skin_keys().key_pressed(GDX_RIGHT));
        key_down(&mut app, KeyCode::ArrowRight);
        assert!(app.shared.skin_keys().key_pressed(GDX_RIGHT));
        assert!(!app.shared.skin_keys().key_pressed(GDX_LEFT), "one arrow being down says nothing of another");
        assert!(!app.shared.skin_keys().key_pressed(GDX_NOTHING));
        key_up(&mut app, KeyCode::ArrowRight);
        assert!(!app.shared.skin_keys().key_pressed(GDX_RIGHT));

        key_down(&mut app, KeyCode::ArrowLeft);
        app.shared.release_held_inputs();
        assert!(!app.shared.skin_keys().key_pressed(GDX_LEFT), "a window that lost focus holds nothing");
    }

    /// Every key the window reports reaches the held set through the stage's own entry point, whether
    /// or not the screen then does anything with it.
    #[test]
    fn the_stage_feeds_every_key_event_into_the_held_set() {
        let mut app = app();
        let now = Instant::now();
        let feed = |app: &mut App, key: KeyInput<'_>| {
            let mut ctx = crate::stage::FrameCtx { shared: &mut app.shared, now, dt: 0.0 };
            app.stage.handle_key(&mut ctx, key);
        };
        feed(&mut app, KeyInput { code: KeyCode::KeyA, pressed: true, released: false, text: None });
        assert!(app.shared.start_pressed());
        feed(&mut app, KeyInput { code: KeyCode::KeyA, pressed: false, released: true, text: None });
        assert!(!app.shared.start_pressed());
    }
}
