//! The `pacegraph` object: how far ahead of its target a finished run stood, over the length of the
//! chart, with the stretch that lost it the most marked.
//!
//! This is an R-BMS extension; the reference has nothing like it. What it plots is a difference of
//! two scores and not two scores: the two lines of a graph of both lie on top of each other for the
//! whole of a chart, and a few points between them, which is all a close run is decided by, are less
//! than a pixel.
//!
//! The line of zero is where the run and its target were level. The graph is scaled to the furthest
//! the run ever stood on either side of it, with a least height ([`LEAST_SPAN`]) that keeps a run a
//! point or two off its target from looking like a rout.

use rbms_skin::dst::SkinRect;
use rbms_skin::model::SkinDef;

use super::super::SkinFrame;
use super::super::draw::Placement;
use super::super::object::Body;
use super::pixmap::Rgba;
use super::{column_of, fill, plot_of, tinted, visualizer_color, visualizer_line_width};
use crate::ctx::RenderCtx;
use crate::{Color, Rect, Renderer};

/// The fewest points the graph is tall.
const LEAST_SPAN: f32 = 20.0;

/// How much of its height the graph leaves empty above the highest point and below the lowest one.
const MARGIN_SHARE: f32 = 0.08;

/// How much of its colour the area between the line and zero has, and the marked stretch.
const AREA_ALPHA: f32 = 0.28;
const LOST_ALPHA: f32 = 0.16;

/// How large the figures are written, for a graph this many pixels tall, and how far one is from
/// what it stands beside.
const FIGURE_SCALE: f32 = 1.5;
const FIGURE_AT_HEIGHT: f32 = 300.0;
const FIGURE_GAP: f32 = 6.0;

/// The height of a line of figures at a scale of one.
const FIGURE_LINE: f32 = 8.0;

/// Where a run stood once a note was judged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacePoint {
    /// When the note was, in microseconds of the chart.
    pub at_us: i64,
    /// The run's EX score less the target's, after as many notes.
    pub lead: i32,
}

/// The stretch of a run that lost it the most points to its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaceLoss {
    pub from_us: i64,
    pub to_us: i64,
    /// How many points it lost there, which is more than zero.
    pub points: i32,
}

/// How a finished run stood against its target, note by note.
#[derive(Debug, Clone, Copy)]
pub struct PaceSeries<'a> {
    /// Where it stood after each note, in the order of the chart.
    pub points: &'a [PacePoint],
    /// The length of the chart, in microseconds.
    pub length_us: i64,
    pub loss: Option<PaceLoss>,
}

/// The graph behind one record.
#[derive(Debug)]
pub(crate) struct PaceGraphBody {
    ahead: Rgba,
    behind: Rgba,
    zero: Rgba,
    lost: Rgba,
    line_width: i32,
}

/// The graph behind `id`, or `None` when the document declares none by that name.
pub(super) fn build(def: &SkinDef, id: &str, warnings: &mut Vec<String>) -> Option<Body> {
    let record = def.pacegraph.iter().find(|record| record.id == id)?;
    Some(Body::PaceGraph(PaceGraphBody {
        ahead: visualizer_color(&record.ahead_color, "aheadColor", id, warnings),
        behind: visualizer_color(&record.behind_color, "behindColor", id, warnings),
        zero: visualizer_color(&record.zero_color, "zeroColor", id, warnings),
        lost: visualizer_color(&record.lost_color, "lostColor", id, warnings),
        line_width: visualizer_line_width(record.line_width),
    }))
}

/// The scale of the graph: the screen row of level and how many pixels a point is tall.
struct Scale {
    zero: f32,
    point: f32,
}

impl Scale {
    /// The scale that fits every one of `points` into `plot`.
    fn of(plot: Rect, points: &[PacePoint]) -> Scale {
        let highest = points.iter().map(|point| point.lead).max().unwrap_or_default().max(0) as f32;
        let lowest = points.iter().map(|point| point.lead).min().unwrap_or_default().min(0) as f32;
        let missing = (LEAST_SPAN - (highest - lowest)).max(0.0) / 2.0;
        let (highest, lowest) = (highest + missing, lowest - missing);
        let margin = plot.h * MARGIN_SHARE;
        let point = (plot.h - margin * 2.0) / (highest - lowest);
        Scale { zero: plot.y + margin + highest * point, point }
    }

    fn row(&self, lead: i32) -> f32 {
        self.zero - lead as f32 * self.point
    }
}

/// `value` as the figures of the graph write it, with its sign.
fn signed(value: i32) -> String {
    if value > 0 { format!("+{value}") } else { value.to_string() }
}

/// The area under the line and the line itself, a screen column at a time: the run stands where the
/// last note left it until the next one, and the line covers every place it stood at in a column.
/// Nothing is drawn past the column of the last note.
fn draw_line<R: Renderer>(r: &mut R, body: &PaceGraphBody, plot: Rect, scale: &Scale, series: &PaceSeries<'_>, tint: Color) {
    let thick = body.line_width as f32;
    let columns = plot.w.ceil().max(1.0) as usize;
    let column = |point: &PacePoint| ((column_of(plot, point.at_us, series.length_us) - plot.x) as usize).min(columns - 1);
    let mut points = series.points.iter().peekable();
    let mut lead = 0;
    for index in 0..=series.points.last().map(column).unwrap_or_default() {
        let (mut lowest, mut highest) = (lead, lead);
        while let Some(point) = points.next_if(|point| column(point) == index) {
            lead = point.lead;
            (lowest, highest) = (lowest.min(lead), highest.max(lead));
        }
        let color = if lead < 0 { body.behind } else { body.ahead };
        let (x, row) = (plot.x + index as f32, scale.row(lead));
        fill(r, Rect::new(x, row.min(scale.zero), 1.0, (row - scale.zero).abs()), tinted(color, tint, AREA_ALPHA));
        let (top, bottom) = (scale.row(highest), scale.row(lowest));
        fill(r, Rect::new(x, top - thick / 2.0, 1.0, bottom - top + thick), tinted(color, tint, 1.0));
    }
}

/// The figures: the most the run was ahead and behind in the corners at the left, clear of the line,
/// and what the marked stretch cost over it.
fn draw_figures<R: Renderer>(ctx: &mut RenderCtx<'_>, r: &mut R, body: &PaceGraphBody, plot: Rect, series: &PaceSeries<'_>, tint: Color) {
    let size = FIGURE_SCALE * plot.h / FIGURE_AT_HEIGHT;
    let line = FIGURE_LINE * size;
    let leads = || series.points.iter().map(|point| point.lead);
    let (highest, lowest) = (leads().max().unwrap_or_default(), leads().min().unwrap_or_default());
    if highest > 0 {
        ctx.draw_text(r, plot.x + FIGURE_GAP, plot.y + FIGURE_GAP, size, tinted(body.ahead, tint, 1.0), &signed(highest));
    }
    if lowest < 0 {
        ctx.draw_text(r, plot.x + FIGURE_GAP, plot.y + plot.h - FIGURE_GAP - line, size, tinted(body.behind, tint, 1.0), &signed(lowest));
    }
    if let Some(loss) = series.loss {
        let middle = (column_of(plot, loss.from_us, series.length_us) + column_of(plot, loss.to_us, series.length_us)) / 2.0;
        let written = signed(-loss.points);
        let half = ctx.text_width(&written, size) / 2.0 + FIGURE_GAP;
        let middle = middle.max(plot.x + half).min(plot.x + plot.w - half);
        ctx.draw_text_centered(r, middle, plot.y + FIGURE_GAP, size, tinted(body.lost, tint, 1.0), &written);
    }
}

/// Draws the graph, and answers whether it drew anything: a screen that shows no finished run, or
/// one of a run that was paced against nothing, has no line.
pub(crate) fn draw_pace_graph<R: Renderer>(
    ctx: &mut RenderCtx<'_>,
    r: &mut R,
    place: &Placement<'_>,
    body: &PaceGraphBody,
    rect: SkinRect,
    frame: &SkinFrame<'_>,
) -> bool {
    let Some(series) = frame.data.series.pace.filter(|series| !series.points.is_empty() && series.length_us > 0) else {
        return false;
    };
    let Some(plot) = plot_of(place, rect) else {
        return false;
    };
    let scale = Scale::of(plot, series.points);
    if let Some(loss) = series.loss {
        let (from, to) = (column_of(plot, loss.from_us, series.length_us), column_of(plot, loss.to_us, series.length_us));
        fill(r, Rect::new(from, plot.y, to - from, plot.h), tinted(body.lost, place.tint, LOST_ALPHA));
    }
    draw_line(r, body, plot, &scale, &series, place.tint);
    fill(r, Rect::new(plot.x, scale.zero - 0.5, plot.w, 1.0), tinted(body.zero, place.tint, 1.0));
    draw_figures(ctx, r, body, plot, &series, place.tint);
    true
}

#[cfg(test)]
mod tests;
