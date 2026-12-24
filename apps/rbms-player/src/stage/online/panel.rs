//! What a match draws over other screens: the standings over the song, and the line over the song
//! list that says a room or a wait is still on.

use std::time::Instant;

use rbms_match::{LiveState, RoomKind, StandingRow};
use rbms_model::translations::Catalog;
use rbms_render::text::language;
use rbms_render::{Color, Rect, Renderer, draw_text, draw_text_centered, draw_text_right, fit_text, text_width, theme};

use super::draw::{centred, clock_text, live_note};
use crate::keyconfig::Shortcut;
use crate::online::{MatchSong, OnlineMatch, StartCue, Step};
use crate::stage::Canvas;
use crate::text::online::OnlineText;
use crate::{AppShared, CW};

/// Where the standings are, and how large.
const PANEL_W: f32 = 236.0;
const PANEL_RIGHT: f32 = 52.0;
const PANEL_TOP: f32 = 92.0;
const HEAD_H: f32 = 24.0;
const ROW_H: f32 = 38.0;
const PAD: f32 = 10.0;

const PLACE_W: f32 = 24.0;
const NAME_W: f32 = 108.0;
const PLACE_SCALE: f32 = 1.5;
const NAME_SCALE: f32 = 1.2;
const EX_SCALE: f32 = 1.5;
const SMALL_SCALE: f32 = 1.0;
const SMALL_LINE: f32 = 14.0;

/// The gauge under a name.
const GAUGE_H: f32 = 3.0;
const GAUGE_FULL: f32 = 100.0;

/// The ground of the panel, which the screen under it is seen through, and the player's own row.
const GROUND: Color = Color { r: 0, g: 0, b: 0, a: 190 };
const OWN_ROW: Color = Color { r: 255, g: 255, b: 255, a: 36 };
const AHEAD: Color = Color::rgb(95, 208, 138);
const BEHIND: Color = Color::rgb(255, 107, 94);
const GAUGE: Color = Color::rgb(242, 179, 61);

/// The line over the song list.
const STRIP_H: f32 = 28.0;
const STRIP_SCALE: f32 = 1.2;
const STRIP_PAD: f32 = 18.0;

/// The standings of the song in progress, and before it starts, who it waits for.
pub(crate) fn draw(shared: &AppShared, canvas: &mut Canvas<'_>) {
    let online = &shared.online;
    let Some(song) = online.song_under_way() else {
        return;
    };
    let head = match (song.step, online.start_cue()) {
        (Step::Playing, _) => String::new(),
        (_, Some(StartCue::At(start))) => (start.saturating_duration_since(shared.scene_instant()).as_secs() + 1).to_string(),
        _ => OnlineText::WaitingForOthers.get(language()).to_owned(),
    };
    if song.rows.is_empty() {
        draw_waiting(online, song, &head, canvas);
    } else {
        draw_standings(online, song, &head, canvas);
    }
}

/// The panel's ground and heading for `rows` rows. Answers where its first row is.
fn draw_ground(canvas: &mut Canvas<'_>, rows: usize, head: &str) -> (f32, f32) {
    let colors = theme();
    let x = CW as f32 - PANEL_RIGHT - PANEL_W;
    canvas.fill_rect(Rect::new(x, PANEL_TOP, PANEL_W, HEAD_H + rows as f32 * ROW_H), GROUND);
    let y = centred(PANEL_TOP, HEAD_H, SMALL_SCALE);
    draw_text(canvas, x + PAD, y, SMALL_SCALE, colors.text_dim, OnlineText::Title.get(language()));
    draw_text_right(canvas, x + PANEL_W - PAD, y, SMALL_SCALE, colors.text, head);
    (x, PANEL_TOP + HEAD_H)
}

fn draw_waiting(online: &OnlineMatch, song: &MatchSong, head: &str, canvas: &mut Canvas<'_>) {
    let colors = theme();
    let players = online.room.as_ref().map(|room| room.players.as_slice()).unwrap_or_default();
    let playing: Vec<_> = players.iter().filter(|player| song.order.players.contains(&player.player)).collect();
    let (x, top) = draw_ground(canvas, playing.len(), head);
    for (at, player) in playing.into_iter().enumerate() {
        let y = centred(top + at as f32 * ROW_H, ROW_H, NAME_SCALE);
        draw_text(canvas, x + PAD, y, NAME_SCALE, colors.text, &fit_text(&player.name, NAME_SCALE, NAME_W));
        let (standing, color) = if player.loaded { (OnlineText::Loaded, AHEAD) } else { (OnlineText::LoadingChart, colors.text_dim) };
        draw_text_right(canvas, x + PANEL_W - PAD, y, SMALL_SCALE, color, standing.get(language()));
    }
}

/// What stands under a player's EX SCORE: the player's lead over them, or why they have none.
fn note_of(song: &MatchSong, row: &StandingRow, is_me: bool) -> (String, Color) {
    let colors = theme();
    if is_me {
        return (OnlineText::You.get(language()).to_owned(), colors.text_dim);
    }
    if !matches!(row.state, LiveState::Playing | LiveState::Finished | LiveState::Other) {
        let (note, color) = live_note(row.state, &colors);
        return (note.to_owned(), color);
    }
    let lead = song.lead_over(row);
    (format!("{lead:+}"), if lead >= 0 { AHEAD } else { BEHIND })
}

fn draw_standings(online: &OnlineMatch, song: &MatchSong, head: &str, canvas: &mut Canvas<'_>) {
    let colors = theme();
    let (x, top) = draw_ground(canvas, song.rows.len(), head);
    for (at, row) in song.rows.iter().enumerate() {
        let y = top + at as f32 * ROW_H;
        let is_me = row.player == online.me;
        if is_me {
            canvas.fill_rect(Rect::new(x, y, PANEL_W, ROW_H), OWN_ROW);
        }
        let place = row.rank.map_or_else(|| "-".to_owned(), |rank| rank.to_string());
        draw_text(canvas, x + PAD, centred(y, ROW_H, PLACE_SCALE), PLACE_SCALE, colors.text, &place);
        let name_x = x + PAD + PLACE_W;
        draw_text(canvas, name_x, y + PAD * 0.6, NAME_SCALE, colors.text, &fit_text(online.name_of(row.player), NAME_SCALE, NAME_W));
        let gauge_y = y + ROW_H - PAD * 0.8;
        let gauge = NAME_W * (row.score.gauge / GAUGE_FULL).clamp(0.0, 1.0);
        canvas.fill_rect(Rect::new(name_x, gauge_y, NAME_W, GAUGE_H), colors.divider);
        canvas.fill_rect(Rect::new(name_x, gauge_y, gauge, GAUGE_H), if row.score.failed { BEHIND } else { GAUGE });
        let right = x + PANEL_W - PAD;
        draw_text_right(canvas, right, y + PAD * 0.3, EX_SCALE, colors.text, &row.score.ex.to_string());
        let (note, color) = note_of(song, row, is_me);
        draw_text_right(canvas, right, y + ROW_H - SMALL_LINE, SMALL_SCALE, color, &note);
    }
}

/// The line over the song list while the player is in a room or waits for a match.
pub(crate) fn draw_strip(shared: &AppShared, now: Instant, canvas: &mut Canvas<'_>) {
    let online = &shared.online;
    let key = shared.shortcut_key_name(Shortcut::OnlineMatch);
    let words = match (&online.room, &online.queue) {
        (Some(_), _) if online.picks_the_chart() => OnlineText::StripPick.fill(language(), &[&key]),
        (Some(room), _) => {
            let code = if room.kind == RoomKind::Random { OnlineText::RandomRoom.get(language()).to_owned() } else { room.code.to_string() };
            OnlineText::StripRoom.fill(language(), &[&code, &room.players.len(), &room.rules.max_players, &key])
        }
        (None, Some(queue)) => OnlineText::StripQueue.fill(language(), &[&clock_text(now.saturating_duration_since(queue.since).as_secs()), &key]),
        (None, None) => return,
    };
    let colors = theme();
    let width = text_width(&words, STRIP_SCALE) + STRIP_PAD * 2.0;
    let middle = CW as f32 * 0.5;
    canvas.fill_rect(Rect::new(middle - width * 0.5, 0.0, width, STRIP_H), colors.button);
    draw_text_centered(canvas, middle, centred(0.0, STRIP_H, STRIP_SCALE), STRIP_SCALE, colors.title_focus, &words);
}
