use rbms_model::translations::Catalog;

use crate::ctx::{RenderCtx, with_render_ctx};
use crate::result::{KEY_LANE_KIND, LANE_KIND_COUNT, SCRATCH_LANE_KIND, lane_kind_total};
use crate::skin::Skin;
use crate::text::hud::HudText;
use crate::{Color, Rect, Renderer};

/// A judge-text position of this value means "wherever the skin puts it", so a player who has not
/// moved the row keeps the placement the skin was authored with.
const JUDGE_TEXT_FROM_SKIN: f32 = 0.0;

/// How far right of a FAST/SLOW total its key/scratch breakdown is drawn.
const FASTSLOW_SPLIT_X: f32 = 96.0;

/// Text scale of the key/scratch breakdown, smaller than the total it belongs to.
const FASTSLOW_SPLIT_SCALE: f32 = 1.2;

/// Width of the reference screen the HUD is laid out in, matching the skin's own coordinate space.
const CW_REFERENCE: f32 = 1280.0;

/// Distance from the right edge of the screen to the layout name. The result screen reports the
/// same layout in the same place, so the two screens share the placement.
pub(crate) const MODE_LABEL_MARGIN: f32 = 14.0;

/// Height the layout name sits at.
pub(crate) const MODE_LABEL_Y: f32 = 14.0;

/// Text scale of the layout name.
pub(crate) const MODE_LABEL_SCALE: f32 = 1.4;

/// Height the pacemaker line sits at, under the white number in the left-hand column.
const PACE_Y: f32 = 112.0;

/// Text scale of the pacemaker line, matching the numbers above it.
const PACE_SCALE: f32 = 1.4;

const GRAPH_FIELD_GAP: f32 = 28.0;
const GRAPH_BGA_GAP: f32 = 16.0;
const GRAPH_MAX_WIDTH: f32 = 170.0;
const GRAPH_MIN_WIDTH: f32 = 80.0;
const GRAPH_FALLBACK_WIDTH: f32 = 150.0;
const GRAPH_RIGHT_MARGIN: f32 = 24.0;
const GRAPH_DEFAULT_TOP_OFFSET: f32 = 26.0;
const GRAPH_TEXT_GAP: f32 = 8.0;
const HUD_JUDGE_ROWS: usize = 6;
const HUD_JUDGE_ROW_HEIGHT: f32 = 16.0;
const HUD_FAST_SLOW_ROWS: usize = 2;
const HUD_FAST_SLOW_GAP: f32 = 8.0;

/// The target a run is being paced against, and how the run stands against it right now.
pub struct HudPace<'a> {
    /// What the target is called, as the TARGET row settled it.
    pub name: &'a str,
    /// Current EX minus the EX the target would hold at this point in the run, so a positive
    /// number is ahead of the pace and a negative one behind it.
    pub delta: i64,
}

/// Live play-HUD snapshot, filled from the judge engine each frame.
pub struct HudView<'a> {
    /// Short name of the layout the chart is being played on, so a five-key chart says so while it
    /// is running rather than only in the browser.
    pub mode_label: &'a str,
    pub combo: u32,
    pub last_judge: Option<u8>,
    pub last_fast: bool,
    /// Whether the last judgement is a PGREAT far enough off for the player to be told which way it
    /// went, as they are of a GREAT, a GOOD or a BAD whatever this says.
    pub perfect_called: bool,
    /// Early and late hits, split into the keys and the turntable. A scratch is thrown rather than
    /// pressed and drifts in its own direction, so a run's key timing says nothing about it and the
    /// two are counted apart; the headline number stays the sum.
    pub fast: [u32; LANE_KIND_COUNT],
    pub slow: [u32; LANE_KIND_COUNT],
    pub counts: [u32; 6],
    pub ex_score: u32,
    pub gauge: f32,
    /// IIDX-style green number (note travel time across the visible field, ms) for the current
    /// scroll speed; 0 hides it. Recomputed each frame so it tracks BPM/hi-speed/cover changes.
    pub green_number: f64,
    /// White number: how long a note spends under the lane cover before it appears, in ms. 0 hides
    /// it, which is what a run with no cover, or with the row switched off, asks for.
    pub white_number: f64,
    /// Where the judgment label sits, as a fraction of the field height above the judgment line.
    /// [`JUDGE_TEXT_FROM_SKIN`] keeps the skin's own placement.
    pub judge_text_y: f32,
    /// Max attainable EX (notes*2) — the live score-graph's full-scale top.
    pub max_ex: u32,
    /// Local best EX on this chart (for the graph's BEST bar + delta); `None` = no prior play.
    pub best_ex: Option<u32>,
    /// How the run stands against its target at this moment, or `None` when the run is not being
    /// paced against one.
    pub pace: Option<HudPace<'a>>,
}

/// How far above the judgment line the judgment label is drawn: the skin's own offset, or the
/// fraction of the field the JUDGE TEXT Y row asks for.
fn judge_text_offset(skin: &Skin, frac: f32) -> f32 {
    if frac <= JUDGE_TEXT_FROM_SKIN { skin.judge_text_y_offset } else { (skin.judge_y - skin.top_y) * frac }
}

/// The live pacemaker score graph's placement and scores.
struct ScoreGraph {
    rect: Rect,
    ex: u32,
    max_ex: u32,
    best: Option<u32>,
}

struct ScoreGraphLayout {
    rect: Rect,
    text_x: f32,
}

fn score_graph_layout(skin: &Skin, field_right: f32, top: f32, judge_y: f32) -> Option<ScoreGraphLayout> {
    let graph_x = field_right + GRAPH_FIELD_GAP;
    let graph_right = skin.bga.map(|bga| bga.x - GRAPH_BGA_GAP).unwrap_or(graph_x + GRAPH_FALLBACK_WIDTH);
    let graph_w = (graph_right - graph_x).clamp(0.0, GRAPH_MAX_WIDTH);

    let Some(bga) = skin.bga else {
        return (graph_w >= GRAPH_MIN_WIDTH).then_some(ScoreGraphLayout {
            rect: Rect::new(graph_x, top + GRAPH_DEFAULT_TOP_OFFSET, graph_w, (judge_y - top - GRAPH_DEFAULT_TOP_OFFSET).max(40.0)),
            text_x: graph_x + graph_w + 20.0,
        });
    };
    let right_graph_x = bga.x + bga.w + GRAPH_BGA_GAP;
    let right_graph_w = (CW_REFERENCE - GRAPH_RIGHT_MARGIN - right_graph_x).clamp(0.0, GRAPH_MAX_WIDTH);
    if bga.x >= field_right && right_graph_w >= GRAPH_MIN_WIDTH {
        let text_height = HUD_JUDGE_ROWS as f32 * HUD_JUDGE_ROW_HEIGHT + HUD_FAST_SLOW_GAP + HUD_FAST_SLOW_ROWS as f32 * HUD_JUDGE_ROW_HEIGHT;
        let graph_y = top + text_height + GRAPH_TEXT_GAP;
        return Some(ScoreGraphLayout { rect: Rect::new(right_graph_x, graph_y, right_graph_w, (judge_y - graph_y).max(40.0)), text_x: right_graph_x });
    }
    (graph_w >= GRAPH_MIN_WIDTH).then_some(ScoreGraphLayout {
        rect: Rect::new(graph_x, top + GRAPH_DEFAULT_TOP_OFFSET, graph_w, (judge_y - top - GRAPH_DEFAULT_TOP_OFFSET).max(40.0)),
        text_x: bga.x.max(field_right + 20.0),
    })
}

fn draw_score_graph<R: Renderer>(ctx: &mut RenderCtx<'_>, r: &mut R, graph: &ScoreGraph, draw_frame: bool) {
    let ScoreGraph { rect: Rect { x, y, w, h }, ex, max_ex, best } = *graph;
    let th = ctx.theme;
    r.fill_rect(Rect::new(x, y, w, h), th.panel);
    if draw_frame {
        draw_layout_outline(r, graph.rect, th.divider);
    }
    let ratio = |v: u32| {
        if max_ex > 0 { (v as f32 / max_ex as f32).clamp(0.0, 1.0) } else { 0.0 }
    };
    for (band, label) in [(6.0f32 / 9.0, "A"), (7.0 / 9.0, "AA"), (8.0 / 9.0, "AAA")] {
        let ly = y + h * (1.0 - band);
        r.fill_rect(Rect::new(x, ly, w, 1.0), th.divider);
        ctx.draw_text(r, x + 4.0, ly + 2.0, 1.0, th.text_muted, label);
    }
    let (bar_w, gap) = (26.0, 12.0);
    let bx = x + (w - (bar_w * 2.0 + gap)) * 0.5;
    let cur_top = y + h * (1.0 - ratio(ex));
    r.fill_rect(Rect::new(bx, cur_top, bar_w, (y + h) - cur_top), Color::CYAN);
    if let Some(b) = best {
        let bt = y + h * (1.0 - ratio(b));
        r.fill_rect(Rect::new(bx + bar_w + gap, bt, bar_w, (y + h) - bt), Color::GREEN);
        let d = ex as i64 - b as i64;
        let (txt, col) = if d >= 0 { (format!("+{d}"), Color::GREEN) } else { (format!("{d}"), Color::rgb(230, 90, 70)) };
        ctx.draw_text_centered(r, x + w * 0.5, y - 18.0, 1.4, col, &HudText::VsBest.fill(ctx.language, &[&txt]));
    }
    ctx.draw_text_centered(r, bx + bar_w * 0.5, y + h + 2.0, 1.0, Color::CYAN, HudText::Now.get(ctx.language));
    if best.is_some() {
        ctx.draw_text_centered(r, bx + bar_w + gap + bar_w * 0.5, y + h + 2.0, 1.0, Color::GREEN, HudText::Best.get(ctx.language));
    }
}

fn draw_layout_outline<R: Renderer>(r: &mut R, rect: Rect, color: Color) {
    r.fill_rect(Rect::new(rect.x, rect.y, rect.w, 1.0), color);
    r.fill_rect(Rect::new(rect.x, rect.y + rect.h - 1.0, rect.w, 1.0), color);
    r.fill_rect(Rect::new(rect.x, rect.y, 1.0, rect.h), color);
    r.fill_rect(Rect::new(rect.x + rect.w - 1.0, rect.y, 1.0, rect.h), color);
}

/// [`render_hud_ctx`] against this thread's installed theme and shared text engine.
pub fn render_hud<R: Renderer>(r: &mut R, skin: &Skin, hud: &HudView<'_>) {
    with_render_ctx(|ctx| render_hud_ctx(ctx, r, skin, hud));
}

/// Draw the play HUD: gauge, score column, combo/judgment flash, pacemaker graph and judge counts.
pub fn render_hud_ctx<R: Renderer>(ctx: &mut RenderCtx<'_>, r: &mut R, skin: &Skin, hud: &HudView<'_>) {
    let th = ctx.theme;
    let field_x0 = skin.x.iter().copied().fold(f32::MAX, f32::min);
    let field_right = skin.x.iter().zip(&skin.w).map(|(x, w)| x + w).fold(f32::MIN, f32::max);
    let field_w = field_right - field_x0;
    let cx = field_x0 + field_w * 0.5;
    let jy = skin.judge_y;
    let top = skin.top_y;

    let gy = jy + 10.0;
    let gh = skin.gauge_height;
    r.fill_rect(Rect::new(field_x0, gy, field_w, gh), th.panel_hi);
    let v = (hud.gauge / 100.0).clamp(0.0, 1.0);
    let gcol = if hud.gauge >= skin.gauge_clear_threshold {
        skin.gauge_color_clear
    } else if hud.gauge >= skin.gauge_warn_threshold {
        skin.gauge_color_warn
    } else {
        skin.gauge_color_fail
    };
    r.fill_rect(Rect::new(field_x0, gy, field_w * v, gh), gcol);
    r.fill_rect(Rect::new(field_x0 + field_w * (skin.gauge_clear_threshold / 100.0).clamp(0.0, 1.0), gy - 2.0, 2.0, gh + 4.0), Color::WHITE);
    ctx.draw_text_right(r, field_x0 + field_w - 4.0, gy + gh + 4.0, 1.6, gcol, &format!("{}", hud.gauge.round() as i32));
    ctx.draw_text(r, field_x0, gy + gh + 4.0, 1.2, th.text_muted, "0");

    ctx.draw_text_right(r, CW_REFERENCE - MODE_LABEL_MARGIN, MODE_LABEL_Y, MODE_LABEL_SCALE, th.text_muted, hud.mode_label);
    ctx.draw_text(r, 14.0, 14.0, 2.4, Color::WHITE, &format!("EX {}", hud.ex_score));
    if let Some(b) = hud.best_ex {
        ctx.draw_text(r, 14.0, 48.0, 1.4, Color::GREEN, &HudText::BestLine.fill(ctx.language, &[&b]));
    }
    if hud.green_number > 0.0 {
        ctx.draw_text(r, 14.0, 72.0, 1.4, Color::CYAN, &format!("GREEN {}", hud.green_number.round() as i32));
    }
    if hud.white_number > 0.0 {
        ctx.draw_text(r, 14.0, 92.0, 1.4, Color::WHITE, &format!("WHITE {}", hud.white_number.round() as i32));
    }
    if let Some(pace) = &hud.pace {
        let (delta, col) = crate::result::ex_delta_label(pace.delta);
        ctx.draw_text(r, 14.0, PACE_Y, PACE_SCALE, col, &format!("{} {delta}", pace.name));
    }

    if hud.combo > 0 {
        ctx.draw_text_centered(r, cx, (jy - skin.combo_y_offset).max(top), 5.0, Color::WHITE, &hud.combo.to_string());
    }

    if let Some(j) = hud.last_judge {
        let j = j as usize;
        ctx.draw_text_centered(r, cx, (jy - judge_text_offset(skin, hud.judge_text_y)).max(top), 3.0, skin.judge_colors[j], &skin.judge_labels[j]);
        if hud.perfect_called || (1..=3).contains(&j) {
            let (txt, col) = if hud.last_fast { ("FAST", Color::CYAN) } else { ("SLOW", Color::ORANGE) };
            ctx.draw_text_centered(r, cx, (jy - skin.fastslow_y_offset).max(top), 2.0, col, txt);
        }
    }

    let score_graph = score_graph_layout(skin, field_right, top, jy);
    if let Some(layout) = &score_graph {
        draw_score_graph(ctx, r, &ScoreGraph { rect: layout.rect, ex: hud.ex_score, max_ex: hud.max_ex, best: hud.best_ex }, skin.layout_frame);
    }

    if skin.layout_frame
        && let Some(bga) = skin.bga
    {
        draw_layout_outline(r, bga, skin.outline);
    }

    let tx =
        score_graph.as_ref().map(|layout| layout.text_x).unwrap_or_else(|| skin.bga.map(|bga| bga.x.max(field_right + 20.0)).unwrap_or(field_right + 20.0));
    let mut ty = top;
    for i in 0..6 {
        ctx.draw_text(r, tx, ty, 1.6, skin.judge_colors[i], &skin.judge_labels_short[i]);
        ctx.draw_text(r, tx + 26.0, ty, 1.6, Color::WHITE, &hud.counts[i].to_string());
        ty += 16.0;
    }
    ty += 8.0;
    for (label, counts, color) in [("FAST", hud.fast, Color::CYAN), ("SLOW", hud.slow, Color::ORANGE)] {
        ctx.draw_text(r, tx, ty, 1.6, color, &format!("{label} {}", lane_kind_total(counts)));
        if counts[SCRATCH_LANE_KIND] > 0 {
            let split = format!("{}/{}", counts[KEY_LANE_KIND], counts[SCRATCH_LANE_KIND]);
            ctx.draw_text(r, tx + FASTSLOW_SPLIT_X, ty, FASTSLOW_SPLIT_SCALE, th.text_muted, &split);
        }
        ty += 16.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CpuCanvas;
    use crate::text::testing::{differs_within, drawn_in};
    use rbms_model::{Language, Mode};

    fn skin() -> Skin {
        Skin::default_for(Mode::BEAT_7K, 1280.0, 720.0)
    }

    /// A single-field layout whose BGA sits in the middle of the screen, to the right of a field
    /// kept against the left edge, rather than in the right-hand column the built-in layouts use.
    const CENTER_BGA_FIELD: &str = "(field_x: 0.065, field_width: 0.30, top_y: 48.0, judge_y: 626.0, bga: Some((500.0, 150.0, 420.0, 315.0)))";

    fn single_field_skin() -> Skin {
        let cfg: crate::SkinConfig = ron::from_str(CENTER_BGA_FIELD).expect("single-field config parses");
        Skin::build(&cfg, Mode::BEAT_7K, 1280.0, 720.0)
    }

    fn hud() -> HudView<'static> {
        HudView {
            mode_label: "7K",
            pace: None,
            combo: 12,
            last_judge: Some(1),
            last_fast: true,
            perfect_called: false,
            fast: [8, 3],
            slow: [5, 2],
            counts: [10, 4, 2, 1, 0, 0],
            ex_score: 24,
            gauge: 74.0,
            green_number: 300.0,
            white_number: 0.0,
            judge_text_y: JUDGE_TEXT_FROM_SKIN,
            max_ex: 34,
            best_ex: Some(20),
        }
    }

    fn drawn(hud: &HudView<'_>) -> Vec<u8> {
        crate::font::use_embedded_fonts_only();
        let mut canvas = CpuCanvas::new(1280, 720);
        canvas.clear(Color::BLACK);
        render_hud(&mut canvas, &skin(), hud);
        canvas.pixels().to_vec()
    }

    /// A player who has not moved the row keeps the placement the skin was authored with, which is
    /// what makes the row an override rather than a replacement.
    #[test]
    fn a_judge_text_position_of_zero_keeps_the_skins_own_placement() {
        let skin = skin();
        assert_eq!(judge_text_offset(&skin, JUDGE_TEXT_FROM_SKIN), skin.judge_text_y_offset);
        assert_eq!(judge_text_offset(&skin, -1.0), skin.judge_text_y_offset, "a value below the range is not a position either");
    }

    /// The row is a fraction of the field, so half of it puts the label halfway up.
    #[test]
    fn a_judge_text_position_is_a_fraction_of_the_field_height() {
        let skin = skin();
        let height = skin.judge_y - skin.top_y;
        assert_eq!(judge_text_offset(&skin, 0.5), height * 0.5);
        assert_eq!(judge_text_offset(&skin, 1.0), height, "the whole field puts it at the top edge");
    }

    /// Moving the label has to reach the painted frame, or the row is wired to nothing.
    #[test]
    fn moving_the_judge_text_changes_the_painted_frame() {
        let base = drawn(&hud());
        let moved = drawn(&HudView { judge_text_y: 0.6, ..hud() });
        assert_ne!(base, moved, "the judge text position does not reach the screen");
    }

    /// The headline number is the sum of the two columns, so a run reads the same total it always
    /// did while the split is available underneath it.
    #[test]
    fn the_headline_fast_and_slow_numbers_are_the_sums_of_their_columns() {
        let hud = hud();
        assert_eq!(lane_kind_total(hud.fast), 11);
        assert_eq!(lane_kind_total(hud.slow), 7);
        assert_eq!(hud.fast[KEY_LANE_KIND] + hud.fast[SCRATCH_LANE_KIND], lane_kind_total(hud.fast));
    }

    /// Two runs with the same totals but different splits have to look different, or the breakdown
    /// is not being drawn.
    #[test]
    fn the_key_and_scratch_split_reaches_the_painted_frame() {
        let all_keys = drawn(&HudView { fast: [11, 0], slow: [7, 0], ..hud() });
        let split = drawn(&hud());
        assert_ne!(all_keys, split, "a run with scratch timing looks the same as one without");
    }

    /// The layout a chart is being played on is on the HUD, so a five-key run says so while it is
    /// running rather than only in the browser.
    /// A run being paced reports how it stands right now, and one that is not adds nothing to the
    /// column.
    #[test]
    fn the_pacemaker_line_reaches_the_painted_frame() {
        let quiet = drawn(&hud());
        let ahead = drawn(&HudView { pace: Some(HudPace { name: "RANK AAA", delta: 40 }), ..hud() });
        let behind = drawn(&HudView { pace: Some(HudPace { name: "RANK AAA", delta: -40 }), ..hud() });
        assert_ne!(quiet, ahead, "the pacemaker line is not drawn");
        assert_ne!(ahead, behind, "the sign of the pace does not reach the screen");
    }

    #[test]
    fn the_layout_name_reaches_the_painted_frame() {
        let seven = drawn(&hud());
        let five = drawn(&HudView { mode_label: "5K", ..hud() });
        assert_ne!(seven, five, "the layout name does not reach the screen");
    }

    /// The white number is the time a note spends under the cover, so a run with no cover has none
    /// and drawing it would put a stray zero on the HUD.
    #[test]
    fn the_white_number_is_only_drawn_when_there_is_one() {
        let none = drawn(&hud());
        let shown = drawn(&HudView { white_number: 120.0, ..hud() });
        assert_ne!(none, shown, "the white number does not reach the screen");
        assert_eq!(none, drawn(&HudView { white_number: 0.0, ..hud() }), "a run with no cover draws no white number");
    }

    #[test]
    fn a_center_bga_places_the_graph_and_counts_on_the_opposite_side_of_a_single_field() {
        let skin = single_field_skin();
        let field_right = skin.x.iter().zip(&skin.w).map(|(x, width)| x + width).fold(f32::MIN, f32::max);
        let layout = score_graph_layout(&skin, field_right, skin.top_y, skin.judge_y).expect("single-field skin has graph space");
        let bga = skin.bga.expect("single-field skin has BGA");
        assert!(layout.rect.x >= bga.x + bga.w + GRAPH_BGA_GAP, "the graph overlays the BGA");
        assert_eq!(layout.text_x, layout.rect.x, "the counts do not occupy the graph column");
        assert!(layout.rect.y > skin.top_y + GRAPH_DEFAULT_TOP_OFFSET, "the graph leaves no room for the counts");
    }

    #[test]
    fn an_existing_right_bga_keeps_its_graph_in_the_gap_after_the_field() {
        let skin = skin();
        let field_right = skin.x.iter().zip(&skin.w).map(|(x, width)| x + width).fold(f32::MIN, f32::max);
        let layout = score_graph_layout(&skin, field_right, skin.top_y, skin.judge_y).expect("default skin has graph space");
        let bga = skin.bga.expect("default skin has BGA");
        assert!(layout.rect.x >= field_right + GRAPH_FIELD_GAP, "the graph moves over the field");
        assert!(layout.rect.x + layout.rect.w <= bga.x - GRAPH_BGA_GAP, "the graph moves over the BGA");
        assert_eq!(layout.rect.y, skin.top_y + GRAPH_DEFAULT_TOP_OFFSET, "the existing graph vertical placement changes");
    }

    fn in_language(language: Language, hud: &HudView<'_>) -> CpuCanvas {
        drawn_in(language, SCREEN_W, SCREEN_H, |ctx, canvas| {
            canvas.clear(Color::BLACK);
            render_hud_ctx(ctx, canvas, &skin(), hud);
        })
    }

    /// The size of the screen the HUD is drawn on, the column on the left that carries the best
    /// score, how tall a line of it is, and how far above and below the score graph its figure for
    /// the difference and its two labels stand.
    const SCREEN_W: u32 = 1280;
    const SCREEN_H: u32 = 720;
    const BEST_LINE_Y: f32 = 48.0;
    const HUD_LINE_H: f32 = 18.0;
    const GRAPH_DIFFERENCE_ABOVE: f32 = 20.0;
    const GRAPH_LABELS_BELOW: f32 = 2.0;

    #[test]
    fn the_best_score_and_the_score_graph_are_written_in_the_language_asked_for() {
        let skin = skin();
        let field_right = skin.x.iter().zip(&skin.w).map(|(x, width)| x + width).fold(f32::MIN, f32::max);
        let graph = score_graph_layout(&skin, field_right, skin.top_y, skin.judge_y).expect("the default skin has graph space").rect;
        let best_line = Rect::new(0.0, BEST_LINE_Y, graph.x, HUD_LINE_H);
        let difference = Rect::new(graph.x, graph.y - GRAPH_DIFFERENCE_ABOVE, graph.w, HUD_LINE_H);
        let labels = Rect::new(graph.x, graph.y + graph.h + GRAPH_LABELS_BELOW, graph.w, HUD_LINE_H);
        let english = in_language(Language::English, &hud());
        let unbeaten = in_language(Language::English, &HudView { best_ex: None, ..hud() });
        for language in [Language::Korean, Language::Japanese] {
            let drawn = in_language(language, &hud());
            assert!(differs_within(&english, &drawn, best_line), "{language:?}: the best score is still English");
            assert!(differs_within(&english, &drawn, difference), "{language:?}: the difference from the best is still English");
            assert!(differs_within(&english, &drawn, labels), "{language:?}: the graph's labels are still English");
            let no_best = in_language(language, &HudView { best_ex: None, ..hud() });
            assert!(differs_within(&unbeaten, &no_best, labels), "{language:?}: the label of a graph with no best is still English");
        }
    }

    #[test]
    fn a_hud_in_english_is_drawn_as_the_screen_always_was() {
        let through_the_context = in_language(Language::English, &hud());
        assert_eq!(drawn(&hud()), through_the_context.pixels(), "an explicit English context draws what the thread's default does");
    }
}
