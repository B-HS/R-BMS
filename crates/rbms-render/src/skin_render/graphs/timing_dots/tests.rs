//! Where the timing dots put a hit, checked on their scale.

use super::*;

const PLOT: Rect = Rect { x: 0.0, y: 0.0, w: 400.0, h: 300.0 };

#[test]
fn an_early_hit_is_above_the_middle_and_one_past_the_scale_stands_on_its_end() {
    let scale = Scale::of(PLOT, 50);
    assert_eq!(scale.row(0.0), 150.0);
    assert!((scale.row(50.0) - 18.0).abs() < 0.01 && (scale.row(-50.0) - 282.0).abs() < 0.01);
    assert_eq!(scale.row(900.0), scale.row(50.0));
}

#[test]
fn a_mark_is_round_its_place_and_never_thinner_than_a_pixel() {
    let whole = Scale::of(PLOT, 50).mark((10.0, 20.0), TURNTABLE_MARK);
    assert_eq!((whole.x + whole.w / 2.0, whole.y + whole.h / 2.0, whole.w), (10.0, 20.0, 9.0));
    let small = Scale::of(Rect { h: 30.0, ..PLOT }, 50).mark((10.0, 20.0), KEY_MARK);
    assert_eq!((small.w, small.h), (1.0, 1.0));
}
