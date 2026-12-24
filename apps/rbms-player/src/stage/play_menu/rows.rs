//! The rows of the play menu: which there are, what each reads, what a step does to one, and what
//! puts one back to what it ships as.
//!
//! Three kinds of row are listed under the names of their groups. The tempo of the sample chart is
//! the menu's own and is stored nowhere. A row of the settings table (`rbms_config::SETTINGS`) is
//! one of the groups [`SettingTab::PLAY_MENU`] names, read and stepped through the calls the
//! settings screen has always used, so it lands in the same field of the same file. A row the
//! play skin of the previewed mode declares for a group of this menu ([`PlayGroup`]) is listed at
//! the end of that group, and is that document's: stored where every other choice made in the
//! document is.
//!
//! Which rows of a play skin those are is the document's to say, and each is a row of one menu
//! alone: what changes how the player plays -- the lanes, what is said of a judgement and where --
//! is here, and what changes how the skin looks is in the skin menu, as is every row of a document
//! that says nothing of it.
//!
//! Two rows of the table change places with KEEP GREEN NUMBER. While a green number is held the
//! scroll speed is worked out from it, so HI-SPEED shows what it comes to and cannot be stepped;
//! while none is held the green number is what the stored speed comes to, and it is the one that
//! cannot. What either comes to is read from the one place the preview's own scroll is
//! ([`SpeedReadout`]).
//!
//! The colour the notes SCRATCH AUTO plays are drawn in is two more kinds of row, listed under the
//! row that turns SCRATCH AUTO on: one row read as the colour, and a fold of its red, green, blue
//! and alpha ([`Row::AutoChannels`]). The colour is the player's alone, stored in the play
//! options and drawn on every skin, so unlike a colour of a skin it is not that document's.

use rbms_config::{
    AdjustOutcome, Config, FAST_SLOW_FROM_OFF_MS, HISPEED_DECIMALS, MILLISECOND_UNIT, OFF_VALUE, PlayOptions, SettingId, SettingTab, adjust, descriptor,
    move_number_steps, number_spec, tab_rows,
};

use rbms_model::translations::Catalog;
use rbms_render::text::language;
use rbms_skin::model::PlayGroup;

use crate::AppShared;
use crate::app_play::{SCRATCH_AUTO_SHIPPED_COLOR, scratch_auto_color};
use crate::number_row::NumberValue;
use crate::skin_preview::target::SpeedReadout;
use crate::skin_select::{CHANNEL_STEPS, ColorChannel, SkinRow, SkinRowKind};
use crate::stage::preview_menu::{ONE_STEP, RowLook, SHIFT_STEPS};
use crate::stage::skin_menu::skin_row_help;
use crate::text::menus::play_menu::PlayMenuText;
use crate::text::settings::descriptions::RowDescriptionText;
use crate::text::settings::shown_value;

/// The group the rows that are no setting are listed under.
pub(super) fn group_preview() -> &'static str {
    PlayMenuText::GroupPreview.get(language())
}

/// Which rows of a play skin are listed at the end of a group of the menu, or `None` for a group a
/// skin has no rows in.
fn skin_group(tab: SettingTab) -> Option<PlayGroup> {
    match tab {
        SettingTab::PlayLane => Some(PlayGroup::Lane),
        SettingTab::PlayJudge => Some(PlayGroup::Judge),
        SettingTab::PlayInfo => Some(PlayGroup::Info),
        _ => None,
    }
}

/// The group the rows of the SCRATCH AUTO colour are listed in, under the row of SCRATCH AUTO itself.
const SCRATCH_AUTO_COLOR_GROUP: SettingTab = SettingTab::PlayChart;

/// What the row of the SCRATCH AUTO colour is called, and what its channel rows begin with.
pub(super) fn scratch_auto_color_label() -> &'static str {
    PlayMenuText::ScratchAutoColor.get(language())
}

/// The row of the tempo of the sample chart.
pub(super) fn preview_bpm_label() -> &'static str {
    PlayMenuText::PreviewBpm.get(language())
}

/// What a tempo is written with after it.
pub(super) const BPM_UNIT: &str = "BPM";

/// What a scroll speed is written with after it.
const HISPEED_UNIT: &str = "x";

/// What is written after the value of a row that is worked out from the others, so the list says
/// why the arrows leave it alone before the cursor is put on it.
const WORKED_OUT_MARK: &str = " AUTO";

/// What the lane cover's row names the number after its share of the lane.
const WHITE_NUMBER_NAME: &str = "WHITE";

/// What a share of the lane is multiplied by to read it in the white number's units, and how many
/// places after the point the fine step is written to in them: its smallest is a tenth of one.
const WHITE_NUMBER_PER_LANE: f32 = 1000.0;
const FINE_STEP_WHITE_DECIMALS: usize = 1;

/// What one entry of the list is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Row {
    /// The name of a group. The cursor never stands on one.
    Group(&'static str),
    /// The tempo of the sample chart.
    PreviewBpm,
    /// The set of play settings in use ([`rbms_config::PresetOptions`]).
    Preset,
    /// A row of the settings table.
    Setting(SettingId),
    /// A row the play skin of the previewed mode declares for this menu: an option, or one of its
    /// offsets.
    Skin(SkinRow),
    /// The colour the notes SCRATCH AUTO plays are drawn in, read as a colour.
    AutoColor,
    /// The row that shows or hides the channels of that colour.
    AutoChannels,
    /// One channel of that colour, read as a number from 0 to 255.
    AutoChannel(ColorChannel),
}

impl Row {
    /// Whether the entry is the name of a group rather than a row.
    pub(super) fn is_heading(self) -> bool {
        matches!(self, Row::Group(_))
    }
}

/// One entry of the list as it is written, in full.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Line {
    pub(super) label: String,
    pub(super) value: String,
    pub(super) look: RowLook,
}

/// The list, top to bottom, for a preview of `screen`: the tempo of the sample chart, then every
/// group of the play menu with the rows the settings table offers in it and, after them, the ones
/// the play skin of that screen declares for it ([`declared`]). The channels of the SCRATCH AUTO
/// colour are listed under their row while `channels_open` says so.
///
/// A group with neither is not listed.
pub(super) fn listed(shared: &AppShared, screen: i32, channels_open: bool) -> Vec<Row> {
    let mut rows = vec![Row::Group(group_preview()), Row::PreviewBpm, Row::Preset];
    for tab in SettingTab::PLAY_MENU {
        let mut held: Vec<Row> = tab_rows(tab, &shared.config).into_iter().map(Row::Setting).collect();
        if tab == SCRATCH_AUTO_COLOR_GROUP {
            let after_scratch_auto = held.iter().position(|row| *row == Row::Setting(SettingId::ScratchAuto)).map_or(held.len(), |at| at + 1);
            let channels = channels_open.then(|| ColorChannel::ALL.map(Row::AutoChannel)).into_iter().flatten();
            held.splice(after_scratch_auto..after_scratch_auto, [Row::AutoColor, Row::AutoChannels].into_iter().chain(channels));
        }
        if let Some(group) = skin_group(tab) {
            held.extend(declared(shared, screen, group).into_iter().map(Row::Skin));
        }
        if !held.is_empty() {
            rows.push(Row::Group(tab.label()));
            rows.extend(held);
        }
    }
    rows
}

/// The rows the play skin of `screen` declares for one group of the menu, in the order the skin
/// menu lists the rest of them: its options, then each axis of its offsets.
pub(super) fn declared(shared: &AppShared, screen: i32, group: PlayGroup) -> Vec<SkinRow> {
    let skins = &shared.skins;
    skins.rows_for(&shared.config, screen).into_iter().filter(|row| skins.play_group_for(&shared.config, screen, *row) == Some(group)).collect()
}

/// Whether a row shows a value worked out from the others, which stepping it does nothing to.
pub(super) fn is_read_only(play: &PlayOptions, row: Row) -> bool {
    match row {
        Row::Setting(SettingId::HiSpeed) => play.keep_green_number,
        Row::Setting(SettingId::GreenNumber) => !play.keep_green_number,
        _ => false,
    }
}

/// A tempo as it is written.
pub(super) fn bpm_value(bpm: u32) -> String {
    format!("{bpm} {BPM_UNIT}")
}

/// A scroll speed as the menu writes one, without its unit.
pub(super) fn hispeed_figure(hispeed: f64) -> String {
    format!("{:.*}", usize::from(HISPEED_DECIMALS), hispeed)
}

/// What a row of the settings table reads on this menu: what the settings table shows for it, with
/// the unit a row of this menu carries after it.
///
/// A speed is a multiple. The green number is written with the travel time it stands for, the lane
/// cover with the white number it reads as, and the fine step of the covers with how much of a
/// white number one press of it is. A target that names a score is written with what stands in for
/// it where the chart has none (`LOCAL BEST > AAA`), which is what the sample chart under the
/// preview is. The two rows KEEP GREEN NUMBER switches between show what `readout` came
/// to while they are the one worked out, and say that they are.
pub(super) fn setting_value(shared: &AppShared, readout: &SpeedReadout, id: SettingId) -> String {
    let play = &shared.config.play;
    let stored = shared.setting_line(id).1;
    match id {
        SettingId::HiSpeed if play.keep_green_number => {
            let limit = if readout.limited { format!(" {}", PlayMenuText::LimitMark.get(language())) } else { String::new() };
            format!("{}{HISPEED_UNIT}{limit}{WORKED_OUT_MARK}", hispeed_figure(readout.hispeed))
        }
        SettingId::HiSpeed | SettingId::HiSpeedStep => format!("{stored}{HISPEED_UNIT}"),
        SettingId::GreenNumber if play.keep_green_number => format!("{stored} ({}{MILLISECOND_UNIT})", play.duration_ms),
        SettingId::GreenNumber => format!("{} ({}{MILLISECOND_UNIT}){WORKED_OUT_MARK}", readout.green_number, readout.duration_ms),
        SettingId::Target => shared.config.judge.target.label_then(shared.config.judge.target_fallback, shared.config.judge.target_rate_percent),
        SettingId::LaneCover => format!("{stored} ({WHITE_NUMBER_NAME} {})", readout.white_number),
        SettingId::LaneCoverFineStep => {
            format!("{stored} ({WHITE_NUMBER_NAME} {:.*})", FINE_STEP_WHITE_DECIMALS, play.lanecover_step_fine * WHITE_NUMBER_PER_LANE)
        }
        _ => shown_value(id, &stored),
    }
}

/// What is said of one row under the preview. `kind` is the kind of row a row of a skin is, which
/// an offset is said by as the skin menu says it; an option is said as this menu's own.
pub(super) fn help(play: &PlayOptions, row: Row, kind: Option<SkinRowKind>) -> &'static str {
    match row {
        Row::Group(_) => "",
        Row::PreviewBpm => PlayMenuText::PreviewBpmHelp.get(language()),
        Row::Preset => PlayMenuText::PresetHelp.get(language()),
        Row::Setting(SettingId::HiSpeed) if play.keep_green_number => PlayMenuText::HispeedWorkedOutHelp.get(language()),
        Row::Setting(SettingId::GreenNumber) if !play.keep_green_number => PlayMenuText::GreenNumberWorkedOutHelp.get(language()),
        Row::Setting(SettingId::PlaybackRate) => RowDescriptionText::PlaybackRate.get(language()),
        Row::Setting(SettingId::GradeGauge) => RowDescriptionText::GradeGauge.get(language()),
        Row::Setting(SettingId::CarryGauge) => RowDescriptionText::CarryGauge.get(language()),
        Row::Setting(SettingId::SpeedPerChart) => RowDescriptionText::SpeedPerChart.get(language()),
        Row::Setting(SettingId::OffsetPerChart) => RowDescriptionText::OffsetPerChart.get(language()),
        Row::Setting(SettingId::FastSlowKeyFrom) => RowDescriptionText::FastSlowKeyFrom.get(language()),
        Row::Setting(SettingId::FastSlowScratchFrom) => RowDescriptionText::FastSlowScratchFrom.get(language()),
        Row::Setting(id) => descriptor(id).help,
        Row::Skin(_) => match kind {
            Some(kind @ (SkinRowKind::Offset(_) | SkinRowKind::Opacity)) => skin_row_help(kind),
            Some(SkinRowKind::Property | SkinRowKind::File | SkinRowKind::Color | SkinRowKind::ColorChannel(_)) | None => {
                PlayMenuText::SkinOptionHelp.get(language())
            }
        },
        Row::AutoColor => PlayMenuText::ScratchAutoColorHelp.get(language()),
        Row::AutoChannels => PlayMenuText::ScratchAutoChannelsHelp.get(language()),
        Row::AutoChannel(_) => PlayMenuText::ScratchAutoChannelHelp.get(language()),
    }
}

/// Whether a row of the settings table holds a number, which is what is moved a step of its
/// smallest change at a time and ten with Shift, dragged along a slider and typed: a switch has two
/// places and a list is walked one name at a time.
pub(super) fn holds_a_number(id: SettingId) -> bool {
    number_spec(id).is_some()
}

/// The number one row holds, or `None` for a row that holds none: a row of the settings table that
/// holds one, or an offset of the play skin of `screen`.
///
/// A row whose value is worked out from the others is locked, and stands where `readout` has it:
/// the scroll speed a held green number comes to, or the green number a stored speed comes to.
pub(super) fn number_of(shared: &AppShared, readout: &SpeedReadout, screen: i32, row: Row) -> Option<NumberValue> {
    match row {
        Row::Setting(id) => {
            let stored = shared.setting_number(id)?;
            if !is_read_only(&shared.config.play, row) {
                return Some(stored);
            }
            let steps = match id {
                SettingId::HiSpeed => stored.spec.steps_of(readout.hispeed),
                SettingId::GreenNumber => stored.spec.clamp(i64::from(readout.green_number)),
                _ => stored.steps,
            };
            Some(NumberValue { steps, locked: true, ..stored })
        }
        Row::Skin(skin_row) => shared.skins.number_for(&shared.config, screen, skin_row),
        Row::AutoChannel(channel) => {
            let held = scratch_auto_color(&shared.config.play);
            Some(NumberValue::of(CHANNEL_STEPS, i64::from(channel.get(held)), i64::from(channel.get(SCRATCH_AUTO_SHIPPED_COLOR))))
        }
        Row::Group(_) | Row::PreviewBpm | Row::Preset | Row::AutoColor | Row::AutoChannels => None,
    }
}

/// What a row that holds a number reads in the list, in the room a number has beside its slider:
/// the number and its unit, without what the row says of it under the preview -- the travel time a
/// green number stands for, the white number a cover reads as.
pub(super) fn number_figure(row: Row, value: &NumberValue) -> String {
    let figure = value.spec.text(value.steps);
    match row {
        Row::Setting(SettingId::HiSpeed | SettingId::HiSpeedStep) => format!("{figure}{HISPEED_UNIT}"),
        Row::Setting(SettingId::FastSlowKeyFrom | SettingId::FastSlowScratchFrom) if value.steps <= i64::from(FAST_SLOW_FROM_OFF_MS) => OFF_VALUE.to_string(),
        _ => figure,
    }
}

/// Step one row of the settings table, and report whether it moved. A row that holds a number
/// moves one step of the smallest change it can hold, and ten when `wide` asks, stopping at the
/// end of its range; a row that holds none is stepped once, whatever is asked.
pub(super) fn step_setting(config: &mut Config, id: SettingId, delta: i32, wide: bool) -> bool {
    if !holds_a_number(id) {
        return adjust(config, id, delta) == AdjustOutcome::Changed;
    }
    let steps = if wide { SHIFT_STEPS } else { ONE_STEP };
    move_number_steps(config, id, i64::from(delta.signum()) * i64::from(steps)) == AdjustOutcome::Changed
}

/// Put one row of the settings table back to what a fresh configuration holds for it, and report
/// whether it moved. A row this menu does not list is left alone.
pub(super) fn reset_setting(config: &mut Config, id: SettingId) -> bool {
    let shipped = Config::default();
    match id {
        SettingId::KeepGreenNumber => put(&mut config.play.keep_green_number, shipped.play.keep_green_number),
        SettingId::GreenNumber => put(&mut config.play.duration_ms, shipped.play.duration_ms),
        SettingId::HiSpeed => put(&mut config.play.hispeed, shipped.play.hispeed),
        SettingId::HiSpeedStep => put(&mut config.play.hispeed_step, shipped.play.hispeed_step),
        SettingId::FixHiSpeed => put(&mut config.play.fix_hispeed, shipped.play.fix_hispeed),
        SettingId::SpeedFix => put(&mut config.play.constant_speed, shipped.play.constant_speed),
        SettingId::EnableCover => put(&mut config.play.enable_cover, shipped.play.enable_cover),
        SettingId::LaneCover => put(&mut config.play.cover, shipped.play.cover),
        SettingId::EnableLift => put(&mut config.play.enable_lift, shipped.play.enable_lift),
        SettingId::Lift => put(&mut config.play.lift, shipped.play.lift),
        SettingId::EnableHidden => put(&mut config.play.enable_hidden, shipped.play.enable_hidden),
        SettingId::Hidden => put(&mut config.play.hidden, shipped.play.hidden),
        SettingId::LaneCoverFineStep => put(&mut config.play.lanecover_step_fine, shipped.play.lanecover_step_fine),
        SettingId::JudgeOffset => put(&mut config.judge.offset_ms, shipped.judge.offset_ms),
        SettingId::AutoCal => put(&mut config.judge.auto_offset, shipped.judge.auto_offset),
        SettingId::FastSlowKeyFrom => put(&mut config.judge.fast_slow_key_ms, shipped.judge.fast_slow_key_ms),
        SettingId::FastSlowScratchFrom => put(&mut config.judge.fast_slow_scratch_ms, shipped.judge.fast_slow_scratch_ms),
        SettingId::Random => put(&mut config.play.random, shipped.play.random),
        SettingId::LaneOption => put(&mut config.play.lane_option, shipped.play.lane_option),
        SettingId::Gauge => put(&mut config.play.gauge, shipped.play.gauge),
        SettingId::LegacyNote => put(&mut config.play.legacy_note, shipped.play.legacy_note),
        SettingId::NoMine => put(&mut config.play.no_mine, shipped.play.no_mine),
        SettingId::GradeGauge => put(&mut config.play.grade_gauge, shipped.play.grade_gauge),
        SettingId::CarryGauge => put(&mut config.play.carry_gauge, shipped.play.carry_gauge),
        SettingId::SpeedPerChart => put(&mut config.play.speed_per_chart, shipped.play.speed_per_chart),
        SettingId::OffsetPerChart => put(&mut config.play.offset_per_chart, shipped.play.offset_per_chart),
        SettingId::BpmGuide => put(&mut config.play.bpm_guide, shipped.play.bpm_guide),
        SettingId::JudgeArea => put(&mut config.play.judge_area, shipped.play.judge_area),
        SettingId::Target => put(&mut config.judge.target, shipped.judge.target),
        SettingId::TargetFallback => put(&mut config.judge.target_fallback, shipped.judge.target_fallback),
        SettingId::TargetRate => put(&mut config.judge.target_rate_percent, shipped.judge.target_rate_percent),
        SettingId::Autoplay => put(&mut config.play.autoplay, shipped.play.autoplay),
        SettingId::ScratchAuto => put(&mut config.play.scratch_auto, shipped.play.scratch_auto),
        SettingId::PlaybackRate => put(&mut config.play.playback_percent, shipped.play.playback_percent),
        SettingId::AutoReplay => put(&mut config.play.auto_replay, shipped.play.auto_replay),
        SettingId::PlayEscapeMode => put(&mut config.play.play_escape, shipped.play.play_escape),
        _ => false,
    }
}

/// Store `value` in `slot`, and report whether that changed what it held.
fn put<T: PartialEq>(slot: &mut T, value: T) -> bool {
    if *slot == value {
        return false;
    }
    *slot = value;
    true
}
