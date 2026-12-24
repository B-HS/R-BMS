//! Where the pace graph puts a run against its target, checked on its scale and on what it fills.

use super::*;
use crate::CpuCanvas;

const PLOT: Rect = Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 };
const OPAQUE: Color = Color { r: 255, g: 255, b: 255, a: 255 };
const AHEAD: Rgba = [0, 0, 255, 255];
const BEHIND: Rgba = [255, 0, 0, 255];

fn point(at_us: i64, lead: i32) -> PacePoint {
    PacePoint { at_us, lead }
}

fn body() -> PaceGraphBody {
    PaceGraphBody { ahead: AHEAD, behind: BEHIND, zero: [255; 4], lost: [255, 255, 0, 255], line_width: 1 }
}

#[test]
fn the_scale_holds_every_point_and_is_never_shorter_than_its_least() {
    let scale = Scale::of(PLOT, &[point(0, 60), point(1, -24)]);
    assert!((scale.row(60) - 8.0).abs() < 0.01 && (scale.row(-24) - 92.0).abs() < 0.01);
    let close = Scale::of(PLOT, &[point(0, 1), point(1, 0)]);
    assert!(close.row(0) - close.row(1) < 5.0, "a point is not a rout: {}", close.row(0) - close.row(1));
}

#[test]
fn a_run_is_drawn_above_level_while_it_is_ahead_and_below_it_in_the_other_colour_while_behind() {
    let points = [point(0, 40), point(50, -40)];
    let series = PaceSeries { points: &points, length_us: 100, loss: None };
    let mut canvas = CpuCanvas::new(100, 100);
    canvas.clear(Color::BLACK);
    let scale = Scale::of(PLOT, &points);
    draw_line(&mut canvas, &body(), PLOT, &scale, &series, OPAQUE);
    let (above, below) = (canvas.pixel_at(25, 30), canvas.pixel_at(50, 70));
    assert!(above.b > 0 && above.r == 0, "{above:?}");
    assert!(below.r > 0 && below.b == 0, "{below:?}");
    assert_eq!(canvas.pixel_at(25, 70), Color::BLACK);
    assert_eq!(canvas.pixel_at(75, 70), Color::BLACK, "nothing is drawn past the last note judged");
}

#[test]
fn a_figure_carries_its_sign() {
    assert_eq!([signed(12), signed(0), signed(-3)], ["+12", "0", "-3"]);
}
