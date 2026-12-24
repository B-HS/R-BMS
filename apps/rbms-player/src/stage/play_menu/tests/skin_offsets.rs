//! The offsets of the previewed play skin on the play menu: that the ones it declares for a group of
//! the menu are listed at the end of that group and no other is listed at all, that an opacity and a
//! nudge are read and stepped here as the skin menu reads and steps them and stored in the same
//! place, and that the preview is drawn with one on the frame after its row moved.
//!
//! The menu is opened over the fading play document of the skin menu's fixtures, a seven-key play
//! skin made of flat parts that each name an offset of their own, so a part of a frame can be told
//! by its colour.

use rbms_render::Color;

use super::*;
use crate::skin_select::fixtures::{
    FADING_GLOW, FADING_GROUND_OPACITY, FADING_GROUND_ROW, FADING_MARK, FADING_MARK_PLACE, FADING_PANEL, FADING_PANEL_OPACITY, FADING_PANEL_ROW,
    write_fading_play,
};
use crate::skin_select::{OffsetAxis, SkinRowKind, opacity_alpha, skin_root};
use crate::stage::skin_menu::skin_row_help;

/// The size the fading play document is authored at.
const AUTHORED: (f32, f32) = (1280.0, 720.0);

/// A point of the fading document's panel that none of its other parts covers, in the document's
/// own pixels, measured up from its foot.
const ON_THE_PANEL: (f32, f32) = (500.0, 100.0);

/// The alpha a part is left with at half of its opacity.
const HALF_ALPHA: u32 = 127;

/// The offsets of the fading document that are declared for the menu here, each by the name the
/// document gives it, with the group it is declared for. The rest of its offsets name none.
const DECLARED: [(&str, &str); 4] = [("Mark Place", "lane"), ("Lane Background Opacity", "judge"), ("Glow", "judge"), ("Panel Opacity", "info")];

/// How far the mark is raised to see which way a positive Y goes, in pixels of the
/// document, which a preview draws smaller.
const RAISED: i32 = 60;

/// An app whose skin folder holds the fading play document, chosen for the seven-key play screen.
/// The skin menu is left configuring the song browser, so a row read through the screen it
/// configures is not read by accident.
fn app_with_fading_play(tag: &str) -> App {
    let mut app = bare_app(tag);
    let folder = skin_root(&app.shared.settings_path, &app.shared.config);
    let path = write_fading_play(&folder);
    let mut document = std::fs::read_to_string(&path).expect("the fading document was written");
    for (name, group) in DECLARED {
        let named = format!(r#""name": "{name}""#);
        assert!(document.contains(&named), "the fading document declares no {name}");
        document = document.replace(&named, &format!(r#"{named}, "play": "{group}""#));
    }
    std::fs::write(&path, document).expect("the document is written");
    app.shared.config.skin.screen = SKIN_TYPE_MUSIC_SELECT;
    app.shared.config.skin.select(PREVIEW_MODES[0].0, Some(path.to_string_lossy().into_owned()));
    app
}

impl Menu {
    /// The row of the list whose label is exactly `label`.
    fn row_called(&self, label: &str) -> Row {
        let found = self.state.rows.iter().copied().find(|row| self.line(*row).label == label);
        found.unwrap_or_else(|| panic!("no row is called {label} among {:?}", self.state.rows.iter().map(|row| self.line(*row).label).collect::<Vec<_>>()))
    }

    /// The offset stored under `id` for the document of the previewed mode.
    fn stored(&self, id: i32) -> Option<rbms_skin::dst::SkinOffset> {
        let config = &self.app.shared.config;
        let path = self.app.shared.skins.document_path(config, self.state.target().screen)?;
        config.skin.customisation(path)?.offsets.get(&id).copied()
    }

    /// What the skin menu would read for the row of the previewed play skin called `label`, were it
    /// configuring that screen.
    fn as_the_skin_menu_reads(&self, label: &str) -> String {
        let screen = self.state.target().screen;
        let config = Config { skin: rbms_config::SkinOptions { screen, ..self.app.shared.config.skin.clone() }, ..self.app.shared.config.clone() };
        let skins = &self.app.shared.skins;
        let row = skins.rows(&config).into_iter().find(|row| skins.line(&config, *row).0 == label).unwrap_or_else(|| panic!("the skin menu has no {label}"));
        skins.line(&config, row).1
    }

    /// The pixel of the frame drawn last that shows a point of the previewed document, given in the
    /// document's own pixels and measured up from its foot.
    fn previewed(&self, at: (f32, f32)) -> Color {
        let across = PREVIEW_RECT.x + at.0 * PREVIEW_RECT.w / AUTHORED.0;
        let down = PREVIEW_RECT.y + (AUTHORED.1 - at.1) * PREVIEW_RECT.h / AUTHORED.1;
        self.pixels.pixel_at(across as u32, down as u32)
    }
}

/// The colour a part of the fading play document is tinted, opaque.
fn tint_of(color: (u8, u8, u8)) -> Color {
    Color::rgb(color.0, color.1, color.2)
}

/// What a part tinted `color` comes to over black at `alpha`, by the canvas's own arithmetic.
fn over_black(color: (u8, u8, u8), alpha: u32) -> Color {
    let dim = |channel: u8| (u32::from(channel) * alpha / u32::from(u8::MAX)) as u8;
    Color::rgb(dim(color.0), dim(color.1), dim(color.2))
}

/// An offset the play skin declares for a group of the menu is listed at the end of the group, the
/// ones that move before the ones that fade, whatever order the document has them in. One that names
/// no group is not listed, and neither is one the game adds to every play skin: those are the skin
/// menu's.
#[test]
fn only_the_offsets_declared_for_a_group_are_listed_and_at_the_end_of_it() {
    let menu = Menu::over(app_with_fading_play("groups"));
    let listed: Vec<String> = menu.state.rows.iter().filter(|row| matches!(row, Row::Skin(_))).map(|row| menu.line(*row).label).collect();
    assert_eq!(listed, ["MARK PLACE X", "MARK PLACE Y", "GLOW Y", "GLOW ALPHA", FADING_GROUND_ROW, FADING_PANEL_ROW]);
    let above = |label: &str| menu.state.rows[menu.at(menu.row_called(label)) - 1];
    assert_eq!(above("MARK PLACE X"), Row::Setting(*LANE_ROWS.last().expect("the lane group has rows")));
    assert_eq!(above("GLOW Y"), Row::Setting(*JUDGE_ROWS.last().expect("the judge group has rows")));
    assert_eq!(above(FADING_PANEL_ROW), Row::Group("INFO"), "the group that has no row but a skin's is not named over them");
    assert_eq!(menu.state.focused(), Some(Row::PreviewBpm), "the cursor does not open where it always did");

    let bare = Menu::over(bare_app("groups-none"));
    assert_eq!(bare.state.rows, rows_without_skin_options(), "a menu with no play skin lists a group for its rows");
}

/// An opacity is read and stepped here as the skin menu reads and steps it -- one percent a step,
/// ten with Shift, never past a hundred, back to a hundred with the zero key -- and is stored for the
/// play skin's document as the alpha offset the skin menu reads, with the screen the skin menu
/// configures left alone and nothing read again.
#[test]
fn an_opacity_is_stepped_here_and_read_by_the_skin_menu_from_the_same_place() {
    let mut menu = Menu::over(app_with_fading_play("opacity"));
    let screen = PREVIEW_MODES[0].0;
    assert_eq!(menu.until_said(), PreviewStatus::Drawn, "{:?}", menu.app.shared.skin_failure(screen));
    let build = menu.app.shared.skins.build_of(screen);
    let row = menu.row_called(FADING_GROUND_ROW);
    assert_eq!(menu.line(row).value, "100%");
    assert_eq!(menu.state.help_of(&menu.app.shared, row), skin_row_help(SkinRowKind::Opacity), "an opacity is not said as the skin menu says it");

    menu.focus(row);
    menu.key(KeyCode::ArrowRight);
    assert_eq!((menu.line(row).value.as_str(), menu.stored(FADING_GROUND_OPACITY)), ("100%", None), "an opacity went past all of it");
    menu.keys(KeyCode::ArrowLeft, 5);
    assert_eq!(menu.line(row).value, "95%", "one press is not one percent");
    menu.shifted(KeyCode::ArrowLeft);
    menu.shifted(KeyCode::ArrowLeft);
    menu.keys(KeyCode::ArrowLeft, 5);
    assert_eq!(menu.line(row).value, "70%", "Shift is not ten percent");
    assert_eq!(menu.stored(FADING_GROUND_OPACITY).map(|offset| offset.a), Some(opacity_alpha(70)));
    assert_eq!(menu.as_the_skin_menu_reads(FADING_GROUND_ROW), "70%", "the skin menu reads the opacity from somewhere else");
    assert_eq!(menu.app.shared.config.skin.screen, SKIN_TYPE_MUSIC_SELECT, "the screen the skin menu configures moved");

    for expected in ["60%", "50%", "40%", "30%", "20%", "10%", "0%", "0%"] {
        menu.shifted(KeyCode::ArrowLeft);
        assert_eq!(menu.line(row).value, expected);
    }
    assert_eq!(menu.stored(FADING_GROUND_OPACITY).map(|offset| offset.a), Some(-255.0));
    menu.key(KeyCode::ArrowRight);
    assert_eq!(menu.line(row).value, "1%");
    menu.frame();
    let on_row = menu.on_the_label_of(row);
    menu.click(on_row, MouseButton::Left);
    menu.click(on_row, MouseButton::Right);
    menu.click(on_row, MouseButton::Right);
    assert_eq!(menu.line(row).value, "0%", "a press of the right button did not step the opacity back");

    menu.key(KeyCode::Digit0);
    assert_eq!(
        (menu.line(row).value.as_str(), menu.stored(FADING_GROUND_OPACITY).map(|offset| offset.a)),
        ("100%", Some(0.0)),
        "the zero key did not put it back"
    );
    assert_eq!(menu.as_the_skin_menu_reads(FADING_GROUND_ROW), "100%");
    assert_eq!(menu.app.shared.skins.build_of(screen), build, "an opacity had the document read again");
    assert!(!menu.app.shared.skins.needs_reload_for(&menu.app.shared.config, screen));
}

/// What the skin menu stored is what this menu reads: an opacity and a nudge written for the play
/// skin's document before the menu was opened are on its rows as it opens.
#[test]
fn what_the_skin_menu_stored_is_read_here() {
    let mut app = app_with_fading_play("stored");
    let screen = PREVIEW_MODES[0].0;
    let path = app.shared.config.skin.document(screen).expect("the fading document is chosen").to_owned();
    let offsets = &mut app.shared.config.skin.customise(&path).offsets;
    offsets.insert(FADING_PANEL_OPACITY, rbms_skin::dst::SkinOffset { a: opacity_alpha(35), ..Default::default() });
    offsets.insert(FADING_GLOW, rbms_skin::dst::SkinOffset { y: -5.0, a: -90.0, ..Default::default() });
    let menu = Menu::over(app);
    assert_eq!(menu.line(menu.row_called(FADING_PANEL_ROW)).value, "35%");
    let glow = ["GLOW Y", "GLOW ALPHA"].map(|label| menu.line(menu.row_called(label)).value);
    assert_eq!(glow, ["-5", "-90"], "the alpha of an offset that also moves is not read as a number");
    for label in [FADING_PANEL_ROW, "GLOW Y", "GLOW ALPHA"] {
        assert_eq!(menu.line(menu.row_called(label)).value, menu.as_the_skin_menu_reads(label), "{label}");
    }
}

/// An offset that moves is stepped one pixel a press and ten with Shift held, put back by the zero
/// key, and said as the skin menu says it. An offset raises what names it when its Y is
/// positive: the preview shows it higher on the frame after the row moved.
#[test]
fn a_nudge_is_stepped_here_and_a_positive_y_raises_what_names_it() {
    let mut menu = Menu::over(app_with_fading_play("nudge"));
    let screen = PREVIEW_MODES[0].0;
    assert_eq!(menu.until_said(), PreviewStatus::Drawn, "{:?}", menu.app.shared.skin_failure(screen));
    let build = menu.app.shared.skins.build_of(screen);
    let ((x, y, w, h), color) = FADING_MARK;
    let middle = ((x + w / 2) as f32, (y + h / 2) as f32);
    let raised = (middle.0, middle.1 + RAISED as f32);
    let lowered = (middle.0, middle.1 - RAISED as f32);
    assert_eq!((menu.previewed(middle), menu.previewed(raised)), (tint_of(color), tint_of(FADING_PANEL.1)), "the mark is not where the skin put it");

    let row = menu.row_called("MARK PLACE Y");
    assert_eq!(
        menu.state.help_of(&menu.app.shared, row),
        skin_row_help(SkinRowKind::Offset(OffsetAxis::Y)),
        "an offset of the skin is not said as the skin menu says it"
    );
    menu.focus(row);
    menu.key(KeyCode::ArrowRight);
    assert_eq!(menu.line(row).value, "+1");
    for _ in 0..RAISED / SHIFT_STEPS {
        menu.shifted(KeyCode::ArrowRight);
    }
    menu.key(KeyCode::ArrowLeft);
    assert_eq!((menu.line(row).value, menu.stored(FADING_MARK_PLACE).map(|offset| offset.y)), (format!("+{RAISED}"), Some(RAISED as f32)));
    assert_eq!(menu.as_the_skin_menu_reads("MARK PLACE Y"), format!("+{RAISED}"));

    menu.frame();
    assert_eq!(*menu.state.preview.status(), PreviewStatus::Drawn, "a nudge cost a frame of the preview");
    assert_eq!(menu.previewed(raised), tint_of(color), "a positive Y did not raise the mark");
    assert_eq!(menu.previewed(middle), tint_of(FADING_PANEL.1), "it was also left where it had been");
    assert_eq!(menu.previewed(lowered), tint_of(FADING_PANEL.1));

    for _ in 0..2 * RAISED / SHIFT_STEPS {
        menu.shifted(KeyCode::ArrowLeft);
    }
    menu.frame();
    assert_eq!(menu.line(row).value, format!("-{RAISED}"));
    assert_eq!(menu.previewed(lowered), tint_of(color), "a negative Y did not lower it");

    menu.key(KeyCode::Digit0);
    menu.frame();
    assert_eq!((menu.line(row).value.as_str(), menu.previewed(middle)), ("+0", tint_of(color)), "the zero key did not put the nudge back");
    assert_eq!(menu.app.shared.skins.build_of(screen), build, "a nudge had the document read again");
}

/// The preview is drawn with an opacity on the frame after its row moved, with the document
/// neither read nor compiled again.
#[test]
fn the_preview_is_drawn_with_an_opacity_on_the_frame_after_its_row_moved() {
    let mut menu = Menu::over(app_with_fading_play("opacity-preview"));
    let screen = PREVIEW_MODES[0].0;
    assert_eq!(menu.until_said(), PreviewStatus::Drawn, "{:?}", menu.app.shared.skin_failure(screen));
    let build = menu.app.shared.skins.build_of(screen);
    assert_eq!(menu.previewed(ON_THE_PANEL), tint_of(FADING_PANEL.1), "the panel is not where the skin put it");

    menu.focus(menu.row_called(FADING_PANEL_ROW));
    (0..5).for_each(|_| menu.shifted(KeyCode::ArrowLeft));
    menu.frame();
    assert_eq!(*menu.state.preview.status(), PreviewStatus::Drawn, "a step of an opacity cost a frame of the preview");
    assert_eq!(menu.previewed(ON_THE_PANEL), over_black(FADING_PANEL.1, HALF_ALPHA), "the panel is not at half on the frame after its row moved");

    (0..5).for_each(|_| menu.shifted(KeyCode::ArrowLeft));
    menu.frame();
    assert_eq!(menu.previewed(ON_THE_PANEL), Color::rgb(0, 0, 0), "a panel with none of its opacity left is drawn");
    assert_eq!(menu.app.shared.skins.build_of(screen), build, "an opacity had the document read again");
}

/// What the menu writes fits where it is written: the name and the value of every row in its row, and what is said of each on one line under the preview.
#[test]
fn what_the_rows_of_a_play_skin_write_fits_where_it_is_written() {
    rbms_render::font::use_embedded_fonts_only();
    let menu = Menu::over(app_with_fading_play("offsets-fit"));
    let room = row_room();
    for row in menu.state.rows.clone() {
        let line = menu.line(row);
        if line.look == RowLook::Heading {
            continue;
        }
        let value = fitted_value(&line.value);
        assert_eq!(value, line.value, "the value of {} is cut short", line.label);
        let label_room = room - text_width(&value, VALUE_SCALE) - LABEL_GAP;
        assert_eq!(fit_text(&line.label, LABEL_SCALE, label_room), line.label, "the name of {} is cut short", line.label);
        let said = menu.state.help_of(&menu.app.shared, row);
        assert_eq!(fit_text(said, INFO_SCALE, INFO_RECT.w - INFO_PAD * 2.0), said, "what is said of {} is cut short", line.label);
    }
    assert_eq!(
        fit_text(PlayMenuText::Hint.get(language()), HINT_SCALE, CW as f32 - MARGIN * 2.0),
        PlayMenuText::Hint.get(language()),
        "the line of keys is cut short"
    );
}

/// Where the shipped pack's seven-key play skin writes its judgement and whether it writes it are
/// rows of the judge group: the offset it declares for that after its options. The offset is stepped a pixel a press and ten with Shift held,
/// stored for the skin's document under the offset's own id with nothing read again, and the
/// preview is drawn on the frame after; the option that hides the judgement has its document read
/// again and drawn. A pack that declares neither has nothing to step here.
#[test]
fn the_judgement_of_the_shipped_play_skin_is_moved_and_hidden_from_the_judge_rows() {
    /// The rows of the shipped pack's play skin this is about, and how far the judgement is raised.
    const POSITION_ROW: &str = "JUDGE POSITION Y";
    const DISPLAY_OPTION: &str = "JUDGE DISPLAY";
    const RAISED_BY: i32 = 100;
    let mut menu = Menu::over(app_with_shipped_pack("shipped-judge"));
    let screen = PREVIEW_MODES[0].0;
    assert_eq!(menu.until_said(), PreviewStatus::Drawn, "{:?}", menu.app.shared.skin_failure(screen));
    let Some(position) = menu.state.rows.iter().copied().find(|row| menu.line(*row).label == POSITION_ROW) else {
        return;
    };
    let display = menu.skin_option(DISPLAY_OPTION);
    assert!(
        menu.at(Row::Setting(SettingId::AutoCal)) < menu.at(display) && menu.at(display) < menu.at(position) && menu.at(position) < menu.at(Row::Group("INFO")),
        "the judgement's rows are not the end of the judge group"
    );
    assert_eq!((menu.line(position).value.as_str(), menu.line(display).value.as_str()), ("+0", "SHOW"));
    assert_eq!(menu.state.help_of(&menu.app.shared, position), skin_row_help(SkinRowKind::Offset(OffsetAxis::Y)));

    let build = menu.app.shared.skins.build_of(screen);
    menu.focus(position);
    menu.key(KeyCode::ArrowRight);
    assert_eq!(menu.line(position).value, "+1");
    menu.key(KeyCode::ArrowLeft);
    for _ in 0..RAISED_BY / SHIFT_STEPS {
        menu.shifted(KeyCode::ArrowRight);
    }
    assert_eq!(menu.line(position).value, format!("+{RAISED_BY}"));
    assert_eq!(menu.as_the_skin_menu_reads(POSITION_ROW), format!("+{RAISED_BY}"), "the skin menu reads the position from somewhere else");
    let Row::Skin(SkinRow::Offset(at, _)) = position else {
        panic!("{POSITION_ROW} is listed as {position:?}");
    };
    let id = menu.app.shared.skins.header_of(&menu.app.shared.config, screen).map(|header| header.offsets[at].id).expect("the play skin has its header");
    assert_eq!(menu.stored(id).map(|offset| offset.y), Some(RAISED_BY as f32));
    menu.frame();
    assert_eq!(*menu.state.preview.status(), PreviewStatus::Drawn, "moving the judgement cost a frame of the preview");
    assert_eq!(menu.app.shared.skins.build_of(screen), build, "moving the judgement had the document read again");
    menu.capture_at("play-menu-shipped-judge-raised", RUN_SECONDS);

    menu.focus(display);
    menu.key(KeyCode::ArrowRight);
    assert_eq!(menu.line(display).value, "HIDE");
    assert_eq!(menu.until_said(), PreviewStatus::Drawn, "the preview did not come back with the judgement hidden");
    menu.capture_at("play-menu-shipped-judge-hidden", RUN_SECONDS);

    menu.key(KeyCode::Digit0);
    menu.focus(position);
    menu.key(KeyCode::Digit0);
    assert_eq!((menu.line(position).value.as_str(), menu.line(display).value.as_str()), ("+0", "SHOW"), "the zero key did not put the judgement back");
}
