//! The small frame rate plate of the DISPLAY tab's FPS DISPLAY row: the number alone, in one corner,
//! on every screen. The debug panel ([`crate`]'s DEBUG MODE) shows the same rate among everything
//! else; this one is for playing with, so it draws two quads and a short word and nothing more.

use rbms_config::FpsDisplay;
use rbms_render::{Color, Rect, Renderer, draw_text_right, text_width, theme};

use crate::stage::Canvas;
use crate::stage::canvas::UI_SIZE;

/// How far the plate stands from the edges of the screen.
const EDGE_GAP: f32 = 8.0;

/// How far it stands from the right edge at the top, where the server's connection dot is.
const TOP_RIGHT_GAP: f32 = 30.0;

/// The size of the number.
const TEXT_SCALE: f32 = 1.3;

/// The plate around the number: its height, what it leaves on either side of the text, and where
/// the text begins under its top edge.
const PLATE_H: f32 = 22.0;
const PLATE_PAD_X: f32 = 8.0;
const TEXT_Y: f32 = 5.0;

/// The rate the plate keeps room for, so it does not change its width as the number does.
const WIDEST: &str = "888 FPS";

/// Dark enough to read the number over any picture and clear enough not to hide it.
const PLATE_COLOR: Color = Color { r: 0, g: 0, b: 0, a: 150 };

/// Where a plate `width` wide stands for a corner, or nowhere for OFF.
fn plate(corner: FpsDisplay, width: f32) -> Option<Rect> {
    let (screen_w, screen_h) = (UI_SIZE.0 as f32, UI_SIZE.1 as f32);
    let bottom = screen_h - EDGE_GAP - PLATE_H;
    let (x, y) = match corner {
        FpsDisplay::Off => return None,
        FpsDisplay::TopLeft => (EDGE_GAP, EDGE_GAP),
        FpsDisplay::TopRight => (screen_w - TOP_RIGHT_GAP - width, EDGE_GAP),
        FpsDisplay::BottomLeft => (EDGE_GAP, bottom),
        FpsDisplay::BottomRight => (screen_w - EDGE_GAP - width, bottom),
    };
    Some(Rect::new(x, y, width, PLATE_H))
}

/// Draw `rate` in the corner chosen. Nothing is drawn for OFF, nor in the top left corner while the
/// debug panel, which begins with the same number, stands there.
pub(crate) fn draw(corner: FpsDisplay, rate: f32, debug_panel: bool, canvas: &mut Canvas<'_>) {
    if debug_panel && corner == FpsDisplay::TopLeft {
        return;
    }
    let Some(plate) = plate(corner, text_width(WIDEST, TEXT_SCALE) + PLATE_PAD_X * 2.0) else {
        return;
    };
    canvas.fill_rect(plate, PLATE_COLOR);
    draw_text_right(canvas, plate.x + plate.w - PLATE_PAD_X, plate.y + TEXT_Y, TEXT_SCALE, theme().text, &format!("{rate:.0} FPS"));
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLATE_W: f32 = 70.0;

    #[test]
    fn every_corner_keeps_the_plate_on_the_screen_and_off_draws_none() {
        assert_eq!(plate(FpsDisplay::Off, PLATE_W), None);
        for corner in FpsDisplay::ALL.into_iter().filter(|corner| *corner != FpsDisplay::Off) {
            let plate = plate(corner, PLATE_W).expect("a corner has a plate");
            assert!(plate.x >= EDGE_GAP && plate.x + plate.w <= UI_SIZE.0 as f32 - EDGE_GAP, "{corner:?} runs off the side");
            assert!(plate.y >= EDGE_GAP && plate.y + plate.h <= UI_SIZE.1 as f32 - EDGE_GAP, "{corner:?} runs off the top or the bottom");
        }
    }
}
