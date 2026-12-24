//! The figures over a loop being played: which bars it repeats and how far through them the run is,
//! how the time through being played is going, and how the last ones went.
//!
//! They are this player's own and no property of a skin, so they are laid over whatever screen is
//! being played on, in the layout the built-in screens are drawn in. They stand at the top of the
//! widest room the lanes of that screen leave: right of the field of a single run, between the two of
//! a double one.

use rbms_model::translations::Catalog;
use rbms_render::text::language;
use rbms_render::{Color, Rect, Renderer, draw_text, draw_text_centered, draw_text_right, theme};

use super::PlayState;
use rbms_skin::loader::LoadedSkin;

use crate::practice::looping::{LoopRun, PASSES_SHOWN, PassTally};
use crate::stage::Canvas;
use crate::text::menus::practice::PracticeText;
use crate::{AppShared, CW};

/// The panel, in the built-in screens' own pixels: its size, its distance from the top of the screen and
/// from the right of the room it stands in,
/// and the room left inside it.
const WIDTH: f32 = 372.0;
const HEIGHT: f32 = 184.0;
const TOP: f32 = 88.0;
const ASIDE: f32 = 48.0;
const PAD: f32 = 14.0;
const GROUND: Color = Color { r: 10, g: 10, b: 10, a: 214 };

/// Rows of the panel, down from its top.
const HEAD_Y: f32 = 12.0;
const BAR_Y: f32 = 36.0;
const BAR_H: f32 = 3.0;
const LABEL_Y: f32 = 50.0;
const VALUE_Y: f32 = 66.0;
const CELLS_Y: f32 = 104.0;
const CELL_H: f32 = 66.0;

/// Where the three figures of the time through being played begin, across the panel.
const FIGURES_X: [f32; 3] = [0.0, 160.0, 240.0];

const HEAD_SCALE: f32 = 1.5;
const LABEL_SCALE: f32 = 1.1;
const VALUE_SCALE: f32 = 1.6;
const CELL_SCALE: f32 = 1.0;

/// A finished time through: the gap between two, the strip its error is drawn on, how far off the two
/// ends of the strip are in milliseconds, and the rows of its two lines of words.
const CELL_GAP: f32 = 6.0;
const STRIP_Y: f32 = 8.0;
const STRIP_H: f32 = 22.0;
const STRIP_REACH_MS: f64 = 30.0;
const SPREAD_INSET: f32 = 6.0;
const NUMBER_Y: f32 = 36.0;
const FIGURE_Y: f32 = 50.0;

/// What stands for a figure there is nothing to work out of yet.
const NO_FIGURE: &str = "-";

const PERCENT: f64 = 100.0;

/// An average error in milliseconds in words, with the colour of the way it went.
fn average_words(average_ms: f64) -> (String, Color) {
    let (words, color) = if average_ms >= 0.0 { (PracticeText::Fast, Color::CYAN) } else { (PracticeText::Slow, Color::ORANGE) };
    (words.fill(language(), &[&format!("{:.1}", average_ms.abs())]), color)
}

/// One finished time through: its average as a mark on a strip with the note in the middle and early
/// to the left, as the judgement indicator has it, its spread as a band round the mark, and its
/// number.
fn draw_pass(canvas: &mut Canvas<'_>, cell: Rect, number: usize, tally: &PassTally) {
    let colors = theme();
    canvas.fill_rect(cell, colors.panel);
    let strip = Rect::new(cell.x, cell.y + STRIP_Y, cell.w, STRIP_H);
    let column = |off_ms: f64| strip.x + strip.w * (0.5 - (off_ms / STRIP_REACH_MS).clamp(-1.0, 1.0) as f32 * 0.5);
    let centre = cell.x + cell.w / 2.0;
    canvas.fill_rect(Rect::new(centre, strip.y, 1.0, strip.h), colors.text_muted);
    let figure = match (tally.average_ms(), tally.spread_ms()) {
        (Some(average), Some(spread)) => {
            let (from, to) = (column(average + spread), column(average - spread));
            let (_, color) = average_words(average);
            canvas.fill_rect(Rect::new(from, strip.y + SPREAD_INSET, to - from, strip.h - SPREAD_INSET * 2.0), colors.divider);
            canvas.fill_rect(Rect::new(column(average) - 1.0, strip.y, 3.0, strip.h), color);
            format!("{average:+.1}")
        }
        _ => NO_FIGURE.to_owned(),
    };
    draw_text_centered(canvas, centre, cell.y + NUMBER_Y, CELL_SCALE, colors.text_muted, &number.to_string());
    draw_text_centered(canvas, centre, cell.y + FIGURE_Y, CELL_SCALE, colors.text, &figure);
}

/// The right end of the widest room `fields` leave across a screen `wide` wide, each the left and the
/// right end of some lanes. The rightmost of two as wide.
fn room_right(mut fields: Vec<(f32, f32)>, wide: f32) -> f32 {
    fields.sort_by(|one, other| one.0.total_cmp(&other.0));
    let mut taken_to = 0.0f32;
    let mut widest = (0.0, wide);
    for (left, right) in fields.into_iter().chain([(wide, wide)]) {
        if left - taken_to >= widest.0 {
            widest = (left - taken_to, left);
        }
        taken_to = taken_to.max(right);
    }
    widest.1
}

/// The panel of `run` in the room that ends at `room_right`, the chart standing at `song_us`.
fn draw_panel(canvas: &mut Canvas<'_>, run: &LoopRun, song_us: i64, room_right: f32) {
    let colors = theme();
    let panel = Rect::new((room_right - ASIDE - WIDTH).max(0.0), TOP, WIDTH, HEIGHT);
    let (left, wide) = (panel.x + PAD, panel.w - PAD * 2.0);
    let (number, tally) = run.current();
    let bars = run.looped.bars;
    canvas.fill_rect(panel, GROUND);
    draw_text(canvas, left, panel.y + HEAD_Y, HEAD_SCALE, colors.text, &PracticeText::LoopBars.fill(language(), &[&bars.first, &bars.last]));
    draw_text_right(canvas, left + wide, panel.y + HEAD_Y, HEAD_SCALE, colors.text, &PracticeText::Pass.fill(language(), &[&number]));
    canvas.fill_rect(Rect::new(left, panel.y + BAR_Y, wide, BAR_H), colors.divider);
    canvas.fill_rect(Rect::new(left, panel.y + BAR_Y, wide * run.looped.progress(song_us), BAR_H), colors.text);

    let average = tally.average_ms().map_or_else(|| (NO_FIGURE.to_owned(), colors.text), average_words);
    let spread = tally.spread_ms().map_or_else(|| NO_FIGURE.to_owned(), |spread| format!("{spread:.1} ms"));
    let score = tally.rate().map_or_else(|| NO_FIGURE.to_owned(), |rate| format!("{:.1}% / {}", rate * PERCENT, tally.breaks));
    let figures = [(PracticeText::Average, average), (PracticeText::Spread, (spread, colors.text)), (PracticeText::ScoreAndBreaks, (score, colors.text))];
    for ((label, (value, color)), across) in figures.into_iter().zip(FIGURES_X) {
        draw_text(canvas, left + across, panel.y + LABEL_Y, LABEL_SCALE, colors.text_muted, label.get(language()));
        draw_text(canvas, left + across, panel.y + VALUE_Y, VALUE_SCALE, color, &value);
    }

    let cell_w = (wide - CELL_GAP * (PASSES_SHOWN - 1) as f32) / PASSES_SHOWN as f32;
    for (place, (number, tally)) in run.finished().enumerate() {
        let cell = Rect::new(left + (cell_w + CELL_GAP) * place as f32, panel.y + CELLS_Y, cell_w, CELL_H);
        draw_pass(canvas, cell, number, &tally);
    }
}

impl PlayState {
    /// The figures over the loop being played, when one is, on the screen of `document` or, without
    /// one, on the built-in one.
    pub(super) fn draw_loop(&self, shared: &AppShared, canvas: &mut Canvas<'_>, document: Option<&LoadedSkin>) {
        let Some(run) = &self.loop_run else {
            return;
        };
        let wide = CW as f32;
        let fields = match document {
            Some(skin) => {
                let across = wide / skin.def.w.max(1) as f32;
                let lanes = skin.def.note.iter().flat_map(|note| &note.dst);
                lanes.filter_map(|lane| Some((lane.x? as f32 * across, (lane.x? + lane.w?) as f32 * across))).collect()
            }
            None => shared.skin.fields.iter().map(|(left, w)| (*left, left + w)).collect(),
        };
        draw_panel(canvas, run, self.song_us, room_right(fields, wide));
    }
}

#[cfg(test)]
mod tests {
    use super::room_right;

    const WIDE: f32 = 1280.0;

    #[test]
    fn the_figures_stand_in_the_widest_room_the_lanes_leave() {
        assert_eq!(room_right(vec![(40.0, 100.0), (100.0, 360.0)], WIDE), WIDE, "right of a field on the left");
        assert_eq!(room_right(vec![(900.0, 1240.0)], WIDE), 900.0, "left of a field on the right");
        assert_eq!(room_right(vec![(910.0, 1240.0), (40.0, 370.0)], WIDE), 910.0, "between two fields");
        assert_eq!(room_right(vec![(400.0, 880.0)], WIDE), WIDE, "right of a field in the middle");
        assert_eq!(room_right(Vec::new(), WIDE), WIDE);
    }
}
