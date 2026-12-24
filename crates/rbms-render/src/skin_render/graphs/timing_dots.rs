//! The `timingdots` object: every note of a finished run as a mark where it was in the chart and how
//! far off it was hit, early above the middle and late below it.
//!
//! This is an R-BMS extension. The reference's timing distribution says how the hits of a whole run
//! are spread and nothing of when: a run that was early for its first half and late for its second
//! has the distribution of one that was never either for long. The marks here say it, and which part
//! of the chart a player rushes.
//!
//! A note on a key is a square and one on a turntable a flat bar, so the two can be told apart in
//! one colour, which says the judgement. A note that was let go has no timing of its own and is
//! marked on the bottom edge.

use rbms_skin::dst::SkinRect;
use rbms_skin::model::SkinDef;

use super::super::SkinFrame;
use super::super::draw::Placement;
use super::super::object::Body;
use super::pixmap::Rgba;
use super::{TIMING_JUDGE_AREAS, VISUALIZER_JUDGEMENTS, column_of, fill, plot_of, tinted, visualizer_color, visualizer_palette};
use crate::ctx::RenderCtx;
use crate::{Color, Rect, Renderer};

/// The sizes of the marks, wide then high, for a plot this many pixels tall.
const SIZED_AT_HEIGHT: f32 = 300.0;
const KEY_MARK: (f32, f32) = (3.0, 3.0);
const TURNTABLE_MARK: (f32, f32) = (9.0, 2.5);
const MISS_MARK: (f32, f32) = (2.0, 10.0);

/// How much of its colour each part has.
const MARK_ALPHA: f32 = 0.85;
const BAND_ALPHA: f32 = 0.14;
const RULE_ALPHA: f32 = 0.5;

/// How much of the height is left empty at each edge, for a hit past the end of the scale to stand on
/// and the let go notes to be marked in.
const EDGE_SHARE: f32 = 0.06;

/// How large the figures are written and how far one is from what it stands beside.
const FIGURE_SCALE: f32 = 1.3;
const FIGURE_GAP: f32 = 6.0;

/// The height of a line of figures at a scale of one.
const FIGURE_LINE: f32 = 8.0;

/// Microseconds in a millisecond.
const MICROS_PER_MILLI: f32 = 1000.0;

/// One note of a finished run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimingDot {
    /// When the note was, in microseconds of the chart.
    pub at_us: i64,
    /// How early it was hit, in microseconds; a late one is negative. `None` for one let go.
    pub early_us: Option<i64>,
    /// Which judgement it took, best first from zero.
    pub judgement: usize,
    /// Whether it was on a turntable.
    pub turntable: bool,
}

/// Every note of a finished run.
#[derive(Debug, Clone, Copy)]
pub struct TimingDots<'a> {
    pub dots: &'a [TimingDot],
    /// The length of the chart, in microseconds.
    pub length_us: i64,
    /// How far off a hit at either end of the scale is, in milliseconds.
    pub reach_ms: i32,
    /// The windows the keys were judged in, best first, in whole milliseconds: the late bound, which
    /// is negative, and then the early one.
    pub judge_area: [[i32; 2]; TIMING_JUDGE_AREAS],
}

/// The marks behind one record.
#[derive(Debug)]
pub(crate) struct TimingDotsBody {
    /// The colours of the judgements, best first.
    judgements: [Rgba; VISUALIZER_JUDGEMENTS],
    middle: Rgba,
}

/// The marks behind `id`, or `None` when the document declares none by that name.
pub(super) fn build(def: &SkinDef, id: &str, warnings: &mut Vec<String>) -> Option<Body> {
    let record = def.timingdots.iter().find(|record| record.id == id)?;
    let written = [&record.pgreat_color, &record.great_color, &record.good_color, &record.bad_color, &record.poor_color];
    Some(Body::TimingDots(TimingDotsBody {
        judgements: visualizer_palette(written.map(String::as_str), 0, id, warnings),
        middle: visualizer_color(&record.middle_color, "middleColor", id, warnings),
    }))
}

/// The scale of the marks: the row of a hit right on its note and how many pixels a millisecond is.
struct Scale {
    middle: f32,
    milli: f32,
    reach_ms: f32,
    /// How much larger the marks are than at [`SIZED_AT_HEIGHT`].
    size: f32,
}

impl Scale {
    fn of(plot: Rect, reach_ms: i32) -> Scale {
        let reach_ms = reach_ms.max(1) as f32;
        let half = plot.h / 2.0;
        Scale { middle: plot.y + half, milli: (half - plot.h * EDGE_SHARE) / reach_ms, reach_ms, size: plot.h / SIZED_AT_HEIGHT }
    }

    /// The row of a hit `early_ms` before its note, held to the ends of the scale.
    fn row(&self, early_ms: f32) -> f32 {
        self.middle - early_ms.clamp(-self.reach_ms, self.reach_ms) * self.milli
    }

    /// A mark `(width, height)` in size around `(x, y)`, never less than a pixel either way.
    fn mark(&self, (x, y): (f32, f32), (width, height): (f32, f32)) -> Rect {
        let (width, height) = ((width * self.size).max(1.0), (height * self.size).max(1.0));
        Rect::new(x - width / 2.0, y - height / 2.0, width, height)
    }
}

/// The band of the best window, a rule at each bound of the second best that is on the scale, the
/// middle, and how far off the two ends are.
fn draw_scale<R: Renderer>(ctx: &mut RenderCtx<'_>, r: &mut R, body: &TimingDotsBody, plot: Rect, scale: &Scale, shown: &TimingDots<'_>, tint: Color) {
    let [[late, early], [great_late, great_early], ..] = shown.judge_area;
    let (top, bottom) = (scale.row(early as f32), scale.row(late as f32));
    fill(r, Rect::new(plot.x, top, plot.w, bottom - top), tinted(body.judgements[0], tint, BAND_ALPHA));
    for bound in [great_early, great_late] {
        if (bound.unsigned_abs() as f32) < scale.reach_ms {
            fill(r, Rect::new(plot.x, scale.row(bound as f32) - 0.5, plot.w, 1.0), tinted(body.judgements[1], tint, RULE_ALPHA));
        }
    }
    fill(r, Rect::new(plot.x, scale.middle - 0.5, plot.w, 1.0), tinted(body.middle, tint, 1.0));
    let size = FIGURE_SCALE * scale.size;
    let written = tinted(body.middle, tint, 1.0);
    ctx.draw_text(r, plot.x + FIGURE_GAP, plot.y + FIGURE_GAP, size, written, &format!("+{}", shown.reach_ms));
    ctx.draw_text(r, plot.x + FIGURE_GAP, plot.y + plot.h - FIGURE_GAP - FIGURE_LINE * size, size, written, &format!("-{}", shown.reach_ms));
}

/// Draws the marks, and answers whether it drew anything: a screen that shows no finished run has
/// none.
pub(crate) fn draw_timing_dots<R: Renderer>(
    ctx: &mut RenderCtx<'_>,
    r: &mut R,
    place: &Placement<'_>,
    body: &TimingDotsBody,
    rect: SkinRect,
    frame: &SkinFrame<'_>,
) -> bool {
    let Some(shown) = frame.data.series.timing_dots.filter(|shown| !shown.dots.is_empty() && shown.length_us > 0) else {
        return false;
    };
    let Some(plot) = plot_of(place, rect) else {
        return false;
    };
    let scale = Scale::of(plot, shown.reach_ms);
    draw_scale(ctx, r, body, plot, &scale, &shown, place.tint);
    for dot in shown.dots {
        let x = column_of(plot, dot.at_us, shown.length_us);
        let color = tinted(body.judgements[dot.judgement.min(VISUALIZER_JUDGEMENTS - 1)], place.tint, MARK_ALPHA);
        let mark = match dot.early_us {
            Some(early_us) => scale.mark((x, scale.row(early_us as f32 / MICROS_PER_MILLI)), if dot.turntable { TURNTABLE_MARK } else { KEY_MARK }),
            None => scale.mark((x, plot.y + plot.h - MISS_MARK.1 * scale.size / 2.0), MISS_MARK),
        };
        fill(r, mark, color);
    }
    true
}

#[cfg(test)]
mod tests;
