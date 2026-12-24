//! The player's persisted configuration: one versioned document for everything the settings screen
//! edits, plus the migration that folds the pre-version `settings.ron` / `folders.ron` /
//! `tables.ron` trio into it.
//!
//! There is a single runtime type — [`Config`] — rather than a persisted shape and a runtime shape
//! kept in step by hand. Values that used to be stored as free text (the gauge, the note option)
//! travel through serde adapters, so the file keeps the vocabulary it always had while the program
//! works with the engine's own enums.
//!
//! The crate deliberately stays free of the window, audio and network stacks: it depends on the
//! engine crates that own the two enums it stores, and on the store crate for the durable write.

#![forbid(unsafe_code)]

mod audio;
mod error;
mod gauge;
mod io;
mod judge;
mod language;
mod legacy;
mod number;
mod options;
mod presets;
mod schema;
mod settings;
mod sort;
mod speed;
mod tables;
mod window;

#[cfg(test)]
mod tests;

pub use audio::{
    AUDIO_BUFFER_FRAMES_CHOICES, AUDIO_POLYPHONY_MAX_VOICES, AUDIO_POLYPHONY_MIN_VOICES, AUDIO_POLYPHONY_STEP_VOICES, AUDIO_SAMPLE_RATE_HZ_CHOICES,
    AUDIO_VOLUME_MAX_GAIN, AUDIO_VOLUME_MAX_PERCENT, AUDIO_VOLUME_MIN_GAIN, AUDIO_VOLUME_STEP_PERCENT, AudioOptions, DEFAULT_BUS_VOLUME, DEFAULT_MASTER_VOLUME,
    DEFAULT_POLYPHONY_VOICES, clamp_volume, cycle_device, cycle_optional_u32, step_polyphony, step_volume, volume_percent,
};
pub use error::ConfigError;
pub use gauge::{gauge_from_name, gauge_token};
pub use io::{LoadOutcome, load, migrate, save};
pub use judge::{
    COURSE_GAUGE_LABELS, GAUGE_AUTO_SHIFT_LABELS, GAUGE_SET_CYCLE, GAUGE_SET_LABELS, JUDGE_ALGORITHM_LABELS, JUDGE_RULE_LABELS, LN_MODE_LABELS, ScoreTarget,
    TARGET_FALLBACK_COUNT, TARGET_FALLBACK_LABELS, TARGET_LABELS, algorithm_from_token, algorithm_token, course_gauge_from_token, course_gauge_token,
    gauge_auto_shift_from_token, gauge_auto_shift_token, gauge_set_from_token, gauge_set_token, judge_rule_from_token, judge_rule_token, ln_mode_from_token,
    ln_mode_token, target_fallback_from_token, target_from_token,
};
pub use language::{LANGUAGE_CHOICE_COUNT, LANGUAGE_LABELS, LanguageChoice};
pub use legacy::{LEGACY_FOLDERS_FILE, LEGACY_TABLES_FILE, LegacyV0, merge_legacy_lists};
pub use number::NumberSpec;
pub use options::{
    FIX_HISPEED_COUNT, FixHiSpeed, GRADE_GAUGE_COUNT, GradeGauge, LANE_OPTION_COUNT, LaneOption, PLAY_ESCAPE_COUNT, PLAY_ESCAPE_DOUBLE_MS, PLAY_ESCAPE_HOLD_MS,
    PlayEscape,
};
pub use presets::{
    PRESET_BPM_MAX, PRESET_COUNT_MAX, PRESET_KEYS, PRESET_LEVEL_MAX, PRESET_NAME_CHARS, Preset, PresetChart, PresetCodeError, PresetOptions, PresetValues,
    preset_from_code,
};
pub use rbms_store::write_atomic;
pub use schema::{
    BUNDLED_SKIN_SCHEMA_VERSION, CURRENT_SCHEMA_VERSION, Config, DEFAULT_DURATION_MS, DEFAULT_HISPEED, DEFAULT_KEY_DEBOUNCE_MS, DEFAULT_LANE_SHADE_FINE_STEP,
    DEFAULT_LETTERBOX, DEFAULT_PAD_DEBOUNCE_MS, DEFAULT_PLAYER_ID, DEFAULT_PREVIEW_FADE_MS, DEFAULT_PREVIEW_VOLUME, DEFAULT_SERVER_URL, DEFAULT_SKIN,
    DEFAULT_SKIN_FOLDER, DEFAULT_SKIN_SCREEN, DURATION_MAX_MS, DURATION_MIN_MS, DisplayOptions, FAST_SLOW_FROM_MAX_MS, FAST_SLOW_FROM_OFF_MS,
    FAST_SLOW_FROM_STEP_MS, HISPEED_MAX, HISPEED_MIN, HISPEED_STEP, HISPEED_STEP_MAX, HISPEED_STEP_MIN, HISPEED_STEP_STEP, INPUT_JUDGE_OFFSET_SCHEMA_VERSION,
    IrProfile, JUDGE_OFFSET_MAX_MS, JUDGE_OFFSET_MIN_MS, JUDGE_OFFSET_STEP_MS, JUDGE_RATE_DEFAULT_PERCENT, JUDGE_RATE_MAX_PERCENT, JUDGE_RATE_MIN_PERCENT,
    JUDGE_RATE_STEP_PERCENT, JUDGE_TEXT_Y_FROM_SKIN, JUDGE_TEXT_Y_MAX, JUDGE_TEXT_Y_MIN, JUDGE_TEXT_Y_STEP, JUDGE_WIDTH_TIER_COUNT, JudgeOptions,
    KEY_DEBOUNCE_MAX_MS, KEY_DEBOUNCE_MIN_MS, KEY_DEBOUNCE_STEP_MS, LANE_SHADE_FINE_STEP_MAX, LANE_SHADE_FINE_STEP_MIN, LANE_SHADE_FINE_STEP_STEP,
    LANE_SHADE_MAX, LANE_SHADE_MIN, LANE_SHADE_STEP, LEGACY_SCHEMA_VERSION, LN_MARGIN_DEFAULT_PERCENT, LN_MARGIN_MAX_PERCENT, LN_MARGIN_MIN_PERCENT,
    LN_MARGIN_STEP_PERCENT, LibraryOptions, NO_DEFAULT_SERVER_SCHEMA_VERSION, NetworkOptions, PAD_DEBOUNCE_MAX_MS, PAD_DEBOUNCE_MIN_MS, PAD_DEBOUNCE_STEP_MS,
    PLAYBACK_RATE_MAX_PERCENT, PLAYBACK_RATE_MIN_PERCENT, PLAYBACK_RATE_STEP_PERCENT, PLAYBACK_RATE_UNCHANGED_PERCENT, PREVIEW_FADE_MAX_MS,
    PREVIEW_FADE_MIN_MS, PREVIEW_FADE_STEP_MS, PREVIEW_VOLUME_MAX, PREVIEW_VOLUME_MIN, PREVIEW_VOLUME_STEP, PlayOptions, SINGLE_JUDGE_WIDTH_SCHEMA_VERSION,
    SKIN_SCREEN_LABELS, SkinCustomisation, SkinOptions, TARGET_RATE_DEFAULT_PERCENT, TARGET_RATE_MAX_PERCENT, TARGET_RATE_MIN_PERCENT,
    TARGET_RATE_STEP_PERCENT, TOTAL_FROM_CHART, TOTAL_STEP, TableSource, UNCHOSEN_LETTERBOX_SCHEMA_VERSION, UNMODIFIED_JUDGE_RATES, skin_screen_label,
    stepped_hispeed,
};
pub use settings::{
    ACTION_VALUE, AUDIO_VOLUME_STEP_GAIN, AUTO_VALUE, AdjustOutcome, BUILT_IN_ONLY_NOTE, CUSTOM_VALUE, DEFAULT_VALUE, EMAIL_MAX_LEN, GAUGE_CYCLE, GAUGE_LABELS,
    GREEN_NUMBER_ROW_STEP, HISPEED_DECIMALS, LANE_SHADE_FINE_DECIMALS, MILLISECOND_UNIT, NO_UNIT, NONE_VALUE, OFF_VALUE, ON_VALUE, PASSWORD_MAX_LEN,
    PERCENT_SCALE, PERCENT_UNIT, PLAYER_ID_MAX_LEN, SERVER_URL_MAX_LEN, SETTING_COUNT, SETTINGS, SKIN_OPTION_NOTE, SettingDescriptor, SettingId, SettingKind,
    SettingTab, SkinnedRow, TOTAL_DECIMALS, TOTAL_MAX, TOTAL_ROW_MAX, UNSET_VALUE, adjust, cycle_values, descriptor, display_value, move_number_steps,
    number_spec, number_steps, set_number_steps, shipped_number_steps, skin_document_label, skinned_note, step_skin, tab_rows,
};
pub use sort::{SORT_CYCLE_COUNT, SORT_MODE_COUNT, SORT_SELECTABLE_COUNT, SortMode};
pub use speed::{
    GREEN_NUMBER_FINE_STEP, GREEN_NUMBER_MAX, GREEN_NUMBER_MIN, GREEN_NUMBER_STEP, HeldSpeed, HeldTravel, duration_of_green, duration_stepped,
    duration_stepped_by_green, green_of_duration, held_speed, travel_duration_ms,
};
pub use tables::{DEFAULT_TABLES, DefaultTable, INSANE_TABLE_ID, SATELLITE_TABLE_ID, STELLA_TABLE_ID, table_address_key};
pub use window::{
    FPS_DISPLAY_COUNT, FPS_DISPLAY_LABELS, FpsDisplay, WINDOW_MODE_COUNT, WINDOW_MODE_LABELS, WINDOW_RESOLUTION_COUNT, WINDOW_RESOLUTION_LABELS, WindowMode,
    WindowResolution,
};
