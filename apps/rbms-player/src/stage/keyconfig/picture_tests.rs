//! The picture of the key editor: that every key that can be bound is on its keyboard, that the
//! lanes stand as they do on the screen, that a press of the mouse or of a key goes to what it
//! stands for, and that everything it writes fits.

use std::time::Instant;

use rbms_model::Mode;
use winit::keyboard::KeyCode;

use super::picture::{color_of, keys, lane_rects, lanes_across, on_the_key, others_on_its_key};
use super::table::{Bindings, Line, lines};
use super::tests::{CAPTURE_SIZES, app, drawn, key_of, on, press};
use super::{Column, KeyConfigState, PANEL_W, PANEL_X, TABLE_W};
use crate::keyconfig::{Bindable, ControlAction, KeyBind, Shortcut, UNNAMED_KEY, default_keys_for_mode, key_name};
use crate::stage::{FrameCtx, StageHandler, Transition};
use crate::{App, Hot};
use rbms_render::Rect;
use winit::event::MouseButton;

fn overlap(one: Rect, other: Rect) -> bool {
    one.intersect(&other).is_some()
}

/// Presses the left button in the middle of what `hot` was registered for by the last frame.
fn click(app: &mut App, state: &mut KeyConfigState, hot: Hot) -> Transition {
    let rect = app.shared.hot.iter().find(|(_, other)| *other == hot).map(|(rect, _)| *rect).unwrap_or_else(|| panic!("nothing is registered for {hot:?}"));
    let at = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
    state.handle_mouse(&mut FrameCtx { shared: &mut app.shared, now: Instant::now(), dt: 0.0 }, at, MouseButton::Left, true)
}

fn frame(app: &mut App, state: &mut KeyConfigState) {
    app.shared.hot.clear();
    drawn(app, state, "picture", CAPTURE_SIZES[0]);
}

#[test]
fn every_key_that_can_be_bound_is_on_the_keyboard_once_and_none_overlaps_another() {
    let drawn: Vec<(KeyCode, Rect)> = keys().collect();
    for (at, (code, rect)) in drawn.iter().enumerate() {
        assert!(rect.x >= PANEL_X + TABLE_W && rect.x + rect.w <= PANEL_X + PANEL_W + 0.5, "{code:?} is off the picture: {rect:?}");
        for (other, theirs) in &drawn[at + 1..] {
            assert_ne!(code, other, "a key is drawn twice");
            assert!(!overlap(*rect, *theirs), "{code:?} and {other:?} overlap");
        }
    }
    for shortcut in Shortcut::ALL {
        let code = shortcut.default_key();
        assert!(drawn.iter().any(|(key, _)| *key == code), "{shortcut:?} ships on {code:?}, which is not drawn");
    }
    for mode in Mode::ALL {
        for (code, lane) in default_keys_for_mode(*mode) {
            assert!(drawn.iter().any(|(key, _)| *key == code), "lane {lane} of {} ships on {code:?}, which is not drawn", mode.name);
        }
    }
    let named = drawn.iter().filter(|(code, _)| key_name(*code) != UNNAMED_KEY).count();
    assert_eq!(named, 89, "a key the key config file has a word for is not on the keyboard");
}

#[test]
fn the_lanes_stand_as_they_do_on_the_screen_with_the_turntables_outside() {
    assert_eq!(lanes_across(Mode::BEAT_7K), [7, 0, 1, 2, 3, 4, 5, 6]);
    assert_eq!(lanes_across(Mode::BEAT_5K), [5, 0, 1, 2, 3, 4]);
    assert_eq!(lanes_across(Mode::BEAT_14K), [7, 0, 1, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 14, 15]);
    assert_eq!(lanes_across(Mode::BEAT_10K), [5, 0, 1, 2, 3, 4, 6, 7, 8, 9, 10, 11]);
    assert_eq!(lanes_across(Mode::POPN_9K), [0, 1, 2, 3, 4, 5, 6, 7, 8]);
    for mode in Mode::ALL {
        let rects = lane_rects(*mode);
        assert_eq!(rects.len(), mode.key, "{}", mode.name);
        for pair in rects.windows(2) {
            assert!(pair[0].1.x + pair[0].1.w < pair[1].1.x, "the lanes of {} overlap", mode.name);
        }
        let (first, last) = (rects[0].1, rects[rects.len() - 1].1);
        assert!(first.x > PANEL_X + TABLE_W && last.x + last.w <= PANEL_X + PANEL_W, "the lanes of {} run off the picture", mode.name);
        for lane in 0..mode.key {
            assert!(color_of(*mode, Bindable::Lane(lane)).is_some());
        }
    }
    assert_eq!(color_of(Mode::BEAT_7K, Bindable::Control(ControlAction::HiSpeedUp)), None);
}

#[test]
fn a_press_on_a_lane_or_a_key_goes_to_its_line_and_a_second_press_on_a_cell_arms_it() {
    let mut app = app("picture-click");
    let mut state = KeyConfigState::new();
    frame(&mut app, &mut state);
    click(&mut app, &mut state, Hot::KeyConfigLane(3));
    assert_eq!(state.focused_target(&app.shared), Some(Bindable::Lane(3)));
    assert!(!state.capturing, "a press on the picture armed a capture");
    let scratch = key_of(&app, Bindable::Lane(7)).expect("the scratch ships with a key");
    click(&mut app, &mut state, Hot::KeyConfigKey(scratch));
    assert_eq!(state.focused_target(&app.shared), Some(Bindable::Lane(7)));

    frame(&mut app, &mut state);
    let line = lines(app.shared.kc_edit_mode).iter().position(|line| *line == Line::Bind { target: Bindable::Lane(1), pad: true }).expect("the lane is listed");
    click(&mut app, &mut state, Hot::KeyConfigCell { line, pad: true });
    assert_eq!((state.focused_target(&app.shared), state.column, state.capturing), (Some(Bindable::Lane(1)), Column::Pad, false));
    click(&mut app, &mut state, Hot::KeyConfigCell { line, pad: false });
    assert_eq!((state.column, state.capturing), (Column::Keyboard, false), "a press on the other cell armed it at once");
    click(&mut app, &mut state, Hot::KeyConfigCell { line, pad: false });
    assert!(state.capturing, "a second press on the cell did not arm it");
    click(&mut app, &mut state, Hot::KeyConfigLane(0));
    assert_eq!((state.capturing, state.focused_target(&app.shared)), (false, Some(Bindable::Lane(1))), "a press while a cell waits does more than call it off");
}

#[test]
fn a_key_that_is_not_the_editors_goes_to_each_thing_it_does_in_turn() {
    let mut app = app("picture-key");
    let mut state = KeyConfigState::new();
    let mode = app.shared.kc_edit_mode;
    let bound = Bindings::read(&app.shared.keyconfig, mode);
    let (code, does) = keys()
        .map(|(code, _)| (code, on_the_key(&bound, code)))
        .filter(|(code, _)| key_name(*code).len() == 1)
        .find(|(_, does)| does.len() > 1)
        .expect("a letter or a digit ships on two things");
    for expected in does.iter().chain(does.first()) {
        press(&mut app, &mut state, code);
        assert_eq!(state.focused_target(&app.shared), Some(*expected));
    }
    let before = state.sel;
    press(&mut app, &mut state, KeyCode::CapsLock);
    assert_eq!(state.sel, before, "a key that does nothing moved the cursor");
}

#[test]
fn a_key_names_the_lanes_before_the_shortcuts_and_the_others_leave_out_the_one_asked_of() {
    let mut app = app("picture-others");
    let mode = app.shared.kc_edit_mode;
    let shortcut = Shortcut::ALL[0];
    app.shared.keyconfig.bind(mode, Bindable::Shortcut(shortcut), Some(KeyCode::KeyZ));
    let bound = Bindings::read(&app.shared.keyconfig, mode);
    let does = on_the_key(&bound, KeyCode::KeyZ);
    assert_eq!(does.first(), Some(&Bindable::Lane(0)));
    let others = others_on_its_key(&bound, Bindable::Lane(0));
    assert!(others.contains(&Bindable::Shortcut(shortcut)) && !others.contains(&Bindable::Lane(0)));
    assert!(bound.keys().any(|(target, bind)| target == Bindable::Lane(0) && bind == KeyBind::Single(KeyCode::KeyZ)));
}

/// The picture of every mode is drawn in every language and, where a folder is asked for, saved for a
/// person to look at.
#[test]
fn the_picture_of_every_mode_can_be_captured() {
    let mut app = app("picture-capture");
    for mode in Mode::ALL {
        app.shared.kc_edit_mode = *mode;
        let mut state = on(&app, Bindable::Lane(1));
        app.shared.hot.clear();
        for size in CAPTURE_SIZES {
            assert!(drawn(&mut app, &mut state, &format!("keyconfig-{}", mode.name.to_lowercase()), size).painted_pixels() > 0);
        }
        assert!(app.shared.hot.iter().any(|(_, hot)| matches!(hot, Hot::KeyConfigLane(_))));
    }
}
