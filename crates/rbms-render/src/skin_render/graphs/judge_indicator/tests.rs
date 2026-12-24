//! Where the judgement indicator puts what it draws, checked on the layout it works out and on the
//! rectangles it fills.

use rbms_skin::model::{JudgeIndicator, SkinDef};

use super::*;
use crate::CpuCanvas;
use crate::font::TextContext;

/// Windows that are not as wide early as late past the good one, as a real chart's are not.
const AREA: [[i32; 2]; TIMING_JUDGE_AREAS] = [[-15, 15], [-45, 45], [-112, 112], [-210, 165], [-150, 150]];

const BEST: Rgba = [0xFF, 0xD8, 0x4A, 0xFF];
const GREAT: Rgba = [0x5F, 0xD0, 0x8C, 0xFF];
const OPAQUE: Color = Color { r: 255, g: 255, b: 255, a: 255 };
const CANVAS: (u32, u32) = (412, 76);
const PLOT: Rect = Rect { x: 0.0, y: 0.0, w: 412.0, h: 76.0 };
const MIDDLE: (u32, u32) = (206, 38);

fn hit(judgement: usize, early_ms: i64) -> IndicatorHit {
    IndicatorHit { at_us: 0, early_us: early_ms * 1_000, judgement, region: 0 }
}

fn scale(shown: f32, hits: &[IndicatorHit]) -> IndicatorScale<'_> {
    IndicatorScale { shown, hits, judge_area: AREA }
}

fn body() -> JudgeIndicatorBody {
    JudgeIndicatorBody { region: 0, windows: [BEST, GREAT, [0, 0, 255, 255], [160, 160, 160, 255]], arrow: [119, 119, 119, 255] }
}

/// The whole indicator over black at `now_us`, under `tint`.
fn drawn(scale: &IndicatorScale<'_>, now_us: i64, tint: Color) -> CpuCanvas {
    let mut canvas = CpuCanvas::new(CANVAS.0, CANVAS.1);
    canvas.clear(Color::BLACK);
    let mut text = TextContext::embedded_only();
    let mut ctx = RenderCtx::new(crate::theme::theme(), &mut text);
    let at = Layout::of(PLOT, scale.shown, tint).expect("the object has room for a scale");
    draw_scale(&mut ctx, &mut canvas, &body(), &at, scale.shown);
    draw_marks(&mut canvas, &body(), &at, scale, now_us);
    canvas
}

/// The columns of `row` in which two canvases differ.
fn differing(one: &CpuCanvas, other: &CpuCanvas, row: u32) -> Vec<u32> {
    (0..CANVAS.0).filter(|x| one.pixel_at(*x, row) != other.pixel_at(*x, row)).collect()
}

#[test]
fn every_window_is_as_wide_as_every_other_and_a_hit_is_as_far_along_its_own_as_it_was_judged() {
    let scale = scale(4.0, &[]);
    assert_eq!(scale.place(&hit(0, 0)), 0.0);
    assert_eq!(scale.place(&hit(0, -15)), 1.0, "a late hit is to the right");
    assert_eq!(scale.place(&hit(0, 15)), -1.0, "an early one to the left");
    assert_eq!(scale.place(&hit(1, 30)), -1.5, "halfway from 15 to 45 ms");
    assert_eq!(scale.place(&hit(2, -45)), 2.0);
    assert_eq!(scale.place(&hit(3, -161)), 3.5, "the late side of the bad window is its own");
    assert_eq!(scale.place(&hit(3, 165)), -4.0);
}

#[test]
fn a_hit_judged_in_windows_that_are_not_the_ones_drawn_stays_in_the_window_it_was_called() {
    let scale = scale(4.0, &[]);
    assert_eq!(scale.place(&hit(0, 20)), -1.0, "a scratch's best window reaches past the keys'");
    assert_eq!(scale.place(&hit(1, 3)), -1.0);
    let flat = IndicatorScale { judge_area: [[-10, 10]; TIMING_JUDGE_AREAS], ..scale };
    assert_eq!(flat.place(&hit(1, 10)), -2.0, "a window with no width has only its outer bound");
}

#[test]
fn fewer_windows_leave_each_of_them_wider_and_the_ends_where_they_were() {
    let (all, two) = (Layout::of(PLOT, 4.0, OPAQUE).expect("room"), Layout::of(PLOT, 2.0, OPAQUE).expect("room"));
    assert_eq!(all.column(4.0), two.column(2.0));
    assert_eq!(all.column(-4.0), two.column(-2.0));
    assert_eq!(two.window, all.window * 2.0);
    assert_eq!(all.column(4.0), 206.0 + 176.0);
    assert!(Layout::of(Rect::new(0.0, 0.0, 50.0, 76.0), 4.0, OPAQUE).is_none(), "an object with room for the arrowheads alone has no scale");
}

#[test]
fn a_rule_fades_as_the_end_of_the_scale_passes_it() {
    assert_eq!(rule_share(4.0, 4), 1.0);
    assert_eq!(rule_share(3.0, 4), 0.0);
    let leaving = rule_share(3.8, 4);
    assert!(leaving > 0.0 && leaving < 1.0, "{leaving}");
    assert_eq!(rule_share(3.8, 3), 1.0);
}

#[test]
fn a_mark_is_drawn_where_the_hit_is_and_goes_out_after_its_time() {
    let hits = [hit(1, -30)];
    let (with, without) = (scale(4.0, &hits), scale(4.0, &[]));
    let row = MIDDLE.1 - 12;
    let bare = drawn(&without, 0, OPAQUE);
    let at = differing(&drawn(&with, 0, OPAQUE), &bare, row);
    assert_eq!(at, [MIDDLE.0 + 65, MIDDLE.0 + 66], "one window and a half of 44 pixels to the right");
    let brightness = |now_us: i64| drawn(&with, now_us, OPAQUE).pixel_at(at[0], row).g;
    assert!(brightness(0) > brightness(MARK_SHOWN_US / 2) && brightness(MARK_SHOWN_US / 2) > 0);
    assert!(differing(&drawn(&with, MARK_SHOWN_US, OPAQUE), &bare, row).is_empty());
}

#[test]
fn a_hit_past_the_end_of_the_scale_is_marked_just_outside_of_it() {
    let hits = [hit(3, 150)];
    let (with, without) = (scale(2.0, &hits), scale(2.0, &[]));
    let at = differing(&drawn(&with, 0, OPAQUE), &drawn(&without, 0, OPAQUE), MIDDLE.1 - 12);
    let end = MIDDLE.0 - 176;
    assert!(!at.is_empty() && at.iter().all(|x| *x < end && *x > end - 20), "{at:?}");
}

#[test]
fn a_hit_in_the_best_window_stands_taller_as_it_lands() {
    let hits = [hit(0, 0)];
    let (with, without) = (scale(4.0, &hits), scale(4.0, &[]));
    let height = |now_us: i64| {
        let (one, other) = (drawn(&with, now_us, OPAQUE), drawn(&without, now_us, OPAQUE));
        (0..CANVAS.1).filter(|y| one.pixel_at(MIDDLE.0, *y) != other.pixel_at(MIDDLE.0, *y)).count()
    };
    assert!(height(0) > height(FLASH_US) && height(FLASH_US) > height(MARK_SHOWN_US * 9 / 10));
}

#[test]
fn a_hit_of_another_region_is_not_marked() {
    let hits = [IndicatorHit { region: 1, ..hit(1, 30) }];
    let row = MIDDLE.1 - 12;
    assert!(differing(&drawn(&scale(4.0, &hits), 0, OPAQUE), &drawn(&scale(4.0, &[]), 0, OPAQUE), row).is_empty());
}

/// The alpha of the destination, which is what an opacity the player sets comes to, is over every
/// part of it.
#[test]
fn the_destinations_alpha_fades_the_whole_of_it() {
    let hits = [hit(0, 0), hit(1, 30), hit(3, -120)];
    let shown = scale(4.0, &hits);
    let brightest = |tint: Color| {
        let canvas = drawn(&shown, 0, tint);
        (0..CANVAS.1).flat_map(|y| (0..CANVAS.0).map(move |x| (x, y))).map(|(x, y)| canvas.pixel_at(x, y).r).max().unwrap_or_default()
    };
    assert_eq!(brightest(Color { a: 0, ..OPAQUE }), 0);
    let (half, whole) = (brightest(Color { a: 128, ..OPAQUE }), brightest(OPAQUE));
    assert!(whole > 240 && half < whole && half > 60, "{half} of {whole}");
}

#[test]
fn a_record_is_read_with_its_colours_and_a_colour_that_is_none_is_warned_of() {
    let record = JudgeIndicator { id: "scale".to_owned(), index: 1, great_color: "nothing".to_owned(), ..JudgeIndicator::default() };
    let def = SkinDef { judgeindicator: vec![record], ..SkinDef::default() };
    let mut warnings = Vec::new();
    let Some(Body::JudgeIndicator(built)) = build(&def, "scale", &mut warnings) else {
        panic!("the record builds an indicator");
    };
    assert_eq!((built.region, built.windows[0]), (1, BEST));
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("GRColor"), "{warnings:?}");
    assert!(build(&def, "another", &mut warnings).is_none());
}
