//! The `judgeindicator` object: a scale of the judgement windows around the middle, with a mark for
//! every hit of the last second where it landed.
//!
//! This is an R-BMS extension; the reference has nothing like it. It differs from the two
//! visualisers beside it ([`super::HitErrorBody`], [`super::TimingVisualizerBody`]) in what it is
//! ruled in: they are ruled in milliseconds, so the narrow windows a player works in are a few
//! pixels in the middle, and this is ruled in windows. Every window is as wide as every other, and a
//! hit stands inside the window it was judged in, as far along it as the hit was between the
//! window's two bounds.
//!
//! How many windows are on the scale is the game's to say and not the document's
//! ([`IndicatorScale::shown`]): fewer of them leaves each one wider. A number between two whole ones
//! is a scale on its way from one to the other, which is what makes the change a zoom: every rule
//! moves out as the windows widen, and the ones past the end fade while they leave.
//!
//! Everything is laid out in units of the object's height ([`HEIGHT_UNITS`] of them), so a document
//! sizes the whole of it with its destination. It is drawn with plain rectangles and holds no
//! texture.

use rbms_skin::dst::SkinRect;
use rbms_skin::model::SkinDef;

use super::super::SkinFrame;
use super::super::draw::Placement;
use super::super::object::Body;
use super::pixmap::Rgba;
use super::{TIMING_JUDGE_AREAS, plot_of, visualizer_color};
use crate::ctx::RenderCtx;
use crate::{Color, Rect, Renderer};

/// How many judgement windows the whole scale has on each side of the middle: the perfect great, the
/// great, the good and the bad one.
pub const INDICATOR_WINDOWS: usize = 4;

/// How long a hit is marked, in microseconds.
pub const MARK_SHOWN_US: i64 = 1_100_000;

/// How long a hit in the best window stands taller than it is going to, in microseconds.
const FLASH_US: i64 = 160_000;

/// The height of the object, in the units everything on it is measured in.
const HEIGHT_UNITS: f32 = 76.0;

/// How far the end of the scale is from the side of the object, which is the room of an arrowhead.
const END_INSET: f32 = 30.0;

/// The rule of a window's outer bound, the one of the best window's, and the marks between two
/// rules: how thick each is and how far it reaches above and below the middle.
const RULE: (f32, f32) = (2.0, 10.0);
const BEST_RULE: (f32, f32) = (2.0, 7.0);
const TICK: (f32, f32) = (1.5, 6.0);

/// The line in the middle of the scale.
const CENTRE: (f32, f32) = (2.0, 12.0);

/// How many equal parts the marks between two rules cut a window into.
const TICKS_PER_WINDOW: usize = 4;

/// The band over the best window: how far it reaches above and below the middle.
const BAND_REACH: f32 = 6.0;

/// The arrowheads: how far the foot of one is past the end of the scale, how long it is and how far
/// it reaches above and below the middle.
const ARROW_GAP: f32 = 20.0;
const ARROW_LENGTH: f32 = 10.0;
const ARROW_REACH: f32 = 6.0;

/// The mark of a hit past the best window.
const MARK: (f32, f32) = (2.0, 14.0);

/// The mark of a hit in the best window: how thick it is and how much a flash adds, and how far it
/// reaches when it is about to go, how much more a fresh one does and how much more again a flash.
const BEST_MARK_WIDTH: f32 = 2.0;
const BEST_MARK_FLASH_WIDTH: f32 = 3.0;
const BEST_MARK_REACH: f32 = 18.0;
const BEST_MARK_FRESH_REACH: f32 = 12.0;
const BEST_MARK_FLASH_REACH: f32 = 8.0;

/// The glow around such a mark: how much wider and how much shorter than the mark it is.
const GLOW_WIDTH: f32 = 3.2;
const GLOW_REACH: f32 = 0.8;

/// How many steps the fade at each end of such a mark is drawn in, and what share of the reach the
/// part with no fade takes.
const FADE_STEPS: usize = 8;
const SOLID_SHARE: f32 = 0.3;

/// How much of its colour each part has.
const BAND_ALPHA: f32 = 0.24;
const BEST_RULE_ALPHA: f32 = 0.75;
const TICK_ALPHA: f32 = 0.45;
const ARROW_ALPHA: f32 = 0.55;
const MARK_ALPHA: f32 = 0.9;
const GLOW_ALPHA: f32 = 0.25;

/// How far past the end of the scale, in windows, a hit that landed off it is marked.
const OFF_SCALE: f32 = 0.12;

/// How quickly a rule fades as the end of the scale passes it: opaque up to a sixth of a window
/// inside of it and gone a sixth past.
const RULE_FADE: f32 = 6.0;

/// The names over the rules of the windows past the best one, how large they are written, and how
/// far above the middle the top of one is.
const LABELS: [&str; INDICATOR_WINDOWS - 1] = ["GR", "GD", "BD"];
const LABEL_SCALE: f32 = 1.3;
const LABEL_RISE: f32 = 27.0;

/// One hit as the indicator marks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndicatorHit {
    /// When it was judged, on the frame clock.
    pub at_us: i64,
    /// How early it was, in microseconds; a late one is negative.
    pub early_us: i64,
    /// Which judgement it took, best first from zero.
    pub judgement: usize,
    /// Which judgement region it landed in.
    pub region: usize,
}

/// What the indicator of a play screen shows this frame.
#[derive(Debug, Clone, Copy)]
pub struct IndicatorScale<'a> {
    /// How many windows are on each side of the middle, from one to [`INDICATOR_WINDOWS`]. Between
    /// two whole numbers the scale is on its way from one to the other.
    pub shown: f32,
    /// The latest hits, in any order. One marked for longer than [`MARK_SHOWN_US`] is not drawn.
    pub hits: &'a [IndicatorHit],
    /// The windows the hits were judged in, best first, in whole milliseconds: the late bound, which
    /// is negative, and then the early one.
    pub judge_area: [[i32; 2]; TIMING_JUDGE_AREAS],
}

impl IndicatorScale<'_> {
    /// Where `hit` is on the scale, in windows from the middle: to the left of it, which is
    /// negative, for an early hit, and to the right for a late one.
    ///
    /// The window is the one the judgement says, not the one the milliseconds do: a scratch is
    /// judged in windows of its own, and a hit marked in another window than the one it was called
    /// would read as a mistake. How far along it the hit is stays between the two bounds.
    pub fn place(&self, hit: &IndicatorHit) -> f32 {
        let early = hit.early_us > 0;
        let bound = |window: usize| {
            let [late_ms, early_ms] = self.judge_area[window.min(TIMING_JUDGE_AREAS - 1)];
            (if early { early_ms } else { late_ms }).unsigned_abs() as f32
        };
        let (inner, outer) = (hit.judgement.checked_sub(1).map_or(0.0, bound), bound(hit.judgement));
        let off_ms = hit.early_us.unsigned_abs() as f32 / MICROS_PER_MILLI;
        let along = if outer > inner { ((off_ms - inner) / (outer - inner)).clamp(0.0, 1.0) } else { 1.0 };
        let windows = hit.judgement as f32 + along;
        if early { -windows } else { windows }
    }
}

/// Microseconds in a millisecond.
const MICROS_PER_MILLI: f32 = 1000.0;

/// The indicator behind one record.
#[derive(Debug)]
pub(crate) struct JudgeIndicatorBody {
    region: usize,
    /// The colours of the windows, best first.
    windows: [Rgba; INDICATOR_WINDOWS],
    arrow: Rgba,
}

/// The indicator behind `id`, or `None` when the document declares none by that name.
pub(super) fn build(def: &SkinDef, id: &str, warnings: &mut Vec<String>) -> Option<Body> {
    let record = def.judgeindicator.iter().find(|record| record.id == id)?;
    let written = [(&record.pgreat_color, "PGColor"), (&record.great_color, "GRColor"), (&record.good_color, "GDColor"), (&record.bad_color, "BDColor")];
    Some(Body::JudgeIndicator(JudgeIndicatorBody {
        region: usize::try_from(record.index).unwrap_or_default(),
        windows: written.map(|(text, name)| visualizer_color(text, name, id, warnings)),
        arrow: visualizer_color(&record.arrow_color, "arrowColor", id, warnings),
    }))
}

/// Where the parts of the scale go on the screen, and the tint of the destination over all of them.
struct Layout {
    centre: (f32, f32),
    /// Screen pixels to a unit.
    unit: f32,
    /// Screen pixels from the middle to the end of the scale.
    half: f32,
    /// Screen pixels to a window.
    window: f32,
    tint: Color,
}

impl Layout {
    /// The layout of a scale of `shown` windows inside `plot`, or `None` when the arrowheads leave
    /// it no room.
    fn of(plot: Rect, shown: f32, tint: Color) -> Option<Layout> {
        let unit = plot.h / HEIGHT_UNITS;
        let half = plot.w / 2.0 - END_INSET * unit;
        (half > 0.0).then(|| Layout { centre: (plot.x + plot.w / 2.0, plot.y + plot.h / 2.0), unit, half, window: half / shown.max(1.0), tint })
    }

    /// `color` under the destination's tint, with `share` of its alpha.
    fn colored(&self, color: Rgba, share: f32) -> Color {
        let over = |channel: u8, tint: u8| (u32::from(channel) * u32::from(tint) / u32::from(u8::MAX)) as u8;
        let alpha = f32::from(over(color[3], self.tint.a)) * share.clamp(0.0, 1.0);
        Color { r: over(color[0], self.tint.r), g: over(color[1], self.tint.g), b: over(color[2], self.tint.b), a: alpha.round() as u8 }
    }

    /// The screen column `windows` from the middle.
    fn column(&self, windows: f32) -> f32 {
        self.centre.0 + windows * self.window
    }

    /// A vertical bar `thick` across the screen column `x` that reaches `reach` above and below the
    /// middle, both in units.
    fn bar(&self, x: f32, (thick, reach): (f32, f32)) -> Rect {
        let (width, reach) = ((thick * self.unit).max(1.0), reach * self.unit);
        Rect::new(x - width / 2.0, self.centre.1 - reach, width, reach * 2.0)
    }
}

/// Fills `rect`, unless what it is filled with cannot be seen.
fn fill<R: Renderer>(r: &mut R, rect: Rect, color: Color) {
    if color.a > 0 {
        r.fill_rect(rect, color);
    }
}

/// How much of a rule at the outer bound of window number `window`, counted from one, is on show
/// while the scale ends at `shown`.
fn rule_share(shown: f32, window: usize) -> f32 {
    ((shown + OFF_SCALE - window as f32) * RULE_FADE + 1.0).clamp(0.0, 1.0)
}

/// The band, the rules and what is written over them, and the arrowheads.
fn draw_scale<R: Renderer>(ctx: &mut RenderCtx<'_>, r: &mut R, body: &JudgeIndicatorBody, at: &Layout, shown: f32) {
    let best = body.windows[0];
    let band = Rect::new(at.column(-1.0), at.centre.1 - BAND_REACH * at.unit, at.window * 2.0, BAND_REACH * at.unit * 2.0);
    fill(r, band, at.colored(best, BAND_ALPHA));

    for (index, color) in body.windows.iter().enumerate() {
        let (outer, share) = (index + 1, rule_share(shown, index + 1));
        for side in [-1.0, 1.0] {
            let x = at.column(side * outer as f32);
            let Some(name) = index.checked_sub(1).map(|past_best| LABELS[past_best]) else {
                fill(r, at.bar(x, BEST_RULE), at.colored(*color, share * BEST_RULE_ALPHA));
                continue;
            };
            fill(r, at.bar(x, RULE), at.colored(*color, share));
            for tick in 1..TICKS_PER_WINDOW {
                let column = at.column(side * (outer as f32 - tick as f32 / TICKS_PER_WINDOW as f32));
                fill(r, at.bar(column, TICK), at.colored(*color, share * TICK_ALPHA));
            }
            let written = at.colored(*color, share);
            if written.a > 0 {
                ctx.draw_text_centered(r, x, at.centre.1 - LABEL_RISE * at.unit, LABEL_SCALE * at.unit, written, name);
            }
        }
    }
    fill(r, at.bar(at.centre.0, CENTRE), at.colored(best, 1.0));
    draw_arrowheads(r, body.arrow, at);
}

/// The two arrowheads, a screen column at a time from the foot to the point.
fn draw_arrowheads<R: Renderer>(r: &mut R, color: Rgba, at: &Layout) {
    let (length, reach) = (ARROW_LENGTH * at.unit, ARROW_REACH * at.unit);
    let foot = at.half + ARROW_GAP * at.unit;
    let columns = length.ceil().max(1.0) as usize;
    for column in 0..columns {
        let rise = reach * (1.0 - column as f32 / columns as f32);
        for (side, inset) in [(-1.0, 1.0), (1.0, 0.0)] {
            let x = at.centre.0 + side * (foot + column as f32) - inset;
            fill(r, Rect::new(x, at.centre.1 - rise, 1.0, rise * 2.0), at.colored(color, ARROW_ALPHA));
        }
    }
}

/// The mark of a hit in the best window `age` into being shown, as shares of a whole of it: a bar
/// that fades towards both ends, tallest as the hit lands, with a glow round it.
fn draw_best_mark<R: Renderer>(r: &mut R, color: Rgba, at: &Layout, x: f32, age_us: i64) {
    let left = 1.0 - age_us as f32 / MARK_SHOWN_US as f32;
    let flash = (1.0 - age_us as f32 / FLASH_US as f32).max(0.0);
    let reach = BEST_MARK_REACH + BEST_MARK_FRESH_REACH * left + BEST_MARK_FLASH_REACH * flash;
    let thick = BEST_MARK_WIDTH + BEST_MARK_FLASH_WIDTH * flash;
    let bars = [(thick, reach, left), (thick * GLOW_WIDTH, reach * GLOW_REACH, left * GLOW_ALPHA)];
    for (thick, reach, share) in bars {
        let solid = reach * SOLID_SHARE;
        let whole = at.bar(x, (thick, reach));
        fill(r, at.bar(x, (thick, solid)), at.colored(color, share));
        let step = (reach - solid) * at.unit / FADE_STEPS as f32;
        for index in 0..FADE_STEPS {
            let faded = at.colored(color, share * (index as f32 + 0.5) / FADE_STEPS as f32);
            let from_the_end = index as f32 * step;
            fill(r, Rect::new(whole.x, whole.y + from_the_end, whole.w, step), faded);
            fill(r, Rect::new(whole.x, whole.y + whole.h - from_the_end - step, whole.w, step), faded);
        }
    }
}

/// The marks of the hits still on show.
fn draw_marks<R: Renderer>(r: &mut R, body: &JudgeIndicatorBody, at: &Layout, scale: &IndicatorScale<'_>, now_us: i64) {
    let end = scale.shown + OFF_SCALE;
    for hit in scale.hits.iter().filter(|hit| hit.region == body.region) {
        let age_us = (now_us - hit.at_us).max(0);
        if age_us >= MARK_SHOWN_US {
            continue;
        }
        let x = at.column(scale.place(hit).clamp(-end, end));
        let color = body.windows[hit.judgement.min(INDICATOR_WINDOWS - 1)];
        if hit.judgement == 0 {
            draw_best_mark(r, color, at, x, age_us);
        } else {
            let left = 1.0 - age_us as f32 / MARK_SHOWN_US as f32;
            fill(r, at.bar(x, MARK), at.colored(color, left * MARK_ALPHA));
        }
    }
}

/// Draws the indicator, and answers whether it drew anything: a frame of a screen that judges
/// nothing has no scale to draw.
pub(crate) fn draw_judge_indicator<R: Renderer>(
    ctx: &mut RenderCtx<'_>,
    r: &mut R,
    place: &Placement<'_>,
    body: &JudgeIndicatorBody,
    rect: SkinRect,
    frame: &SkinFrame<'_>,
) -> bool {
    let Some(scale) = frame.data.series.judge_indicator else {
        return false;
    };
    let Some(at) = plot_of(place, rect).and_then(|plot| Layout::of(plot, scale.shown, place.tint)) else {
        return false;
    };
    draw_scale(ctx, r, body, &at, scale.shown);
    draw_marks(r, body, &at, &scale, frame.now_us);
    true
}

#[cfg(test)]
mod tests;
