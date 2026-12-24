//! What a room's rules do to the player's settings while its song is played.
//!
//! Only what changes the meaning of a score is taken over: how long notes and presses are judged,
//! the assists, the speed of the chart, and a gauge that would end the song early. Everything else
//! stays the player's, and what they change of it during the song is kept, as in a course
//! ([`crate::course_ui::CourseOverrides`]). The settings file never sees the room's values.

use rbms_config::{Config, GradeGauge, JudgeOptions, LaneOption, PLAYBACK_RATE_UNCHANGED_PERCENT, PlayOptions};
use rbms_judge::gauge::GaugeAutoShift;
use rbms_match::{JudgeRule, LongNoteRule, RoomRules};

/// The player's own values of everything a room takes over.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OwnSettings {
    play: PlayOptions,
    judge: JudgeOptions,
}

fn ln_mode(rule: LongNoteRule) -> rbms_judge::ln::LnMode {
    match rule {
        LongNoteRule::Ln => rbms_judge::ln::LnMode::LongNote,
        LongNoteRule::Cn => rbms_judge::ln::LnMode::ChargeNote,
        LongNoteRule::Hcn => rbms_judge::ln::LnMode::HellChargeNote,
    }
}

fn judge_rule(rule: JudgeRule) -> rbms_judge::JudgeRule {
    match rule {
        JudgeRule::Beatoraja => rbms_judge::JudgeRule::Beatoraja,
        JudgeRule::Lr2 => rbms_judge::JudgeRule::Lr2,
    }
}

/// A LANE OPTION as a match allows it: a battle makes another chart of the one everyone plays.
fn allowed_lane_option(option: LaneOption) -> LaneOption {
    match option {
        LaneOption::Battle | LaneOption::BattleAutoScratch => LaneOption::Off,
        LaneOption::Off | LaneOption::Flip => option,
    }
}

impl OwnSettings {
    /// Have `config` hold what `rules` ask for, and answer what the player had there.
    pub(crate) fn give_way_to(rules: &RoomRules, config: &mut Config) -> OwnSettings {
        let own = OwnSettings { play: config.play.clone(), judge: config.judge.clone() };
        let shipped = JudgeOptions::default();
        let play = &mut config.play;
        play.autoplay = false;
        play.scratch_auto &= rules.scratch_auto;
        play.lane_option = allowed_lane_option(play.lane_option);
        play.no_mine = false;
        play.bpm_guide = false;
        play.total_override = PlayOptions::default().total_override;
        play.playback_percent = PLAYBACK_RATE_UNCHANGED_PERCENT;
        play.grade_gauge = GradeGauge::Off;
        let judge = &mut config.judge;
        judge.ln_mode = ln_mode(rules.long_notes);
        judge.judge_rule = judge_rule(rules.judge);
        judge.judge_rate_key = shipped.judge_rate_key;
        judge.judge_rate_scratch = shipped.judge_rate_scratch;
        judge.longnote_margin_rate = shipped.longnote_margin_rate;
        if judge.gauge_auto_shift == GaugeAutoShift::None {
            judge.gauge_auto_shift = GaugeAutoShift::Continue;
        }
        own
    }

    /// Put the player's own values back into `config`, of what the rules took over and nothing else.
    pub(crate) fn put_back_into(&self, config: &mut Config) {
        let (own, play) = (&self.play, &mut config.play);
        play.autoplay = own.autoplay;
        play.scratch_auto = own.scratch_auto;
        play.lane_option = own.lane_option;
        play.no_mine = own.no_mine;
        play.bpm_guide = own.bpm_guide;
        play.total_override = own.total_override;
        play.playback_percent = own.playback_percent;
        play.grade_gauge = own.grade_gauge;
        let (own, judge) = (&self.judge, &mut config.judge);
        judge.ln_mode = own.ln_mode;
        judge.judge_rule = own.judge_rule;
        judge.judge_rate_key = own.judge_rate_key;
        judge.judge_rate_scratch = own.judge_rate_scratch;
        judge.longnote_margin_rate = own.longnote_margin_rate;
        judge.gauge_auto_shift = own.gauge_auto_shift;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn odd_settings() -> Config {
        let mut config = Config::default();
        config.play.autoplay = true;
        config.play.scratch_auto = true;
        config.play.lane_option = LaneOption::Battle;
        config.play.grade_gauge = GradeGauge::Grade;
        config.play.no_mine = true;
        config.play.bpm_guide = true;
        config.play.total_override = 500.0;
        config.play.playback_percent = 80;
        config.judge.ln_mode = rbms_judge::ln::LnMode::ChargeNote;
        config.judge.judge_rule = rbms_judge::JudgeRule::Lr2;
        config.judge.judge_rate_key = [200; 3];
        config.judge.judge_rate_scratch = [150; 3];
        config.judge.longnote_margin_rate = 130;
        config
    }

    #[test]
    fn the_rules_take_over_what_changes_a_score_and_leave_the_rest() {
        let mut config = odd_settings();
        config.play.hispeed = 4.5;
        config.judge.offset_ms = 7;
        OwnSettings::give_way_to(&RoomRules::default(), &mut config);
        let shipped = Config::default();
        assert!(!(config.play.autoplay || config.play.scratch_auto || config.play.no_mine || config.play.bpm_guide));
        assert_eq!((config.play.lane_option, config.play.playback_percent), (LaneOption::Off, PLAYBACK_RATE_UNCHANGED_PERCENT));
        assert_eq!(config.play.grade_gauge, GradeGauge::Off, "a run on a course gauge is not kept");
        assert_eq!(config.play.total_override, shipped.play.total_override);
        assert_eq!((config.judge.ln_mode, config.judge.judge_rule), (rbms_judge::ln::LnMode::LongNote, rbms_judge::JudgeRule::Beatoraja));
        assert_eq!((config.judge.judge_rate_key, config.judge.judge_rate_scratch), (shipped.judge.judge_rate_key, shipped.judge.judge_rate_scratch));
        assert_eq!(config.judge.gauge_auto_shift, GaugeAutoShift::Continue, "an empty gauge does not end the song");
        assert_eq!((config.play.hispeed, config.judge.offset_ms), (4.5, 7));
    }

    #[test]
    fn scratch_auto_stays_with_who_uses_it_when_the_room_allows_it() {
        let allowed = RoomRules { scratch_auto: true, ..RoomRules::default() };
        let mut uses_it = odd_settings();
        OwnSettings::give_way_to(&allowed, &mut uses_it);
        let mut does_not = Config::default();
        OwnSettings::give_way_to(&allowed, &mut does_not);
        assert_eq!((uses_it.play.scratch_auto, does_not.play.scratch_auto), (true, false));
    }

    #[test]
    fn the_players_values_come_back_and_what_was_changed_during_the_song_stays() {
        let before = odd_settings();
        let mut config = before.clone();
        let own = OwnSettings::give_way_to(&RoomRules { judge: JudgeRule::Lr2, ..RoomRules::default() }, &mut config);
        config.play.hispeed = 3.25;
        config.judge.offset_ms = -4;
        own.put_back_into(&mut config);
        assert_eq!((config.play.hispeed, config.judge.offset_ms), (3.25, -4));
        config.play.hispeed = before.play.hispeed;
        config.judge.offset_ms = before.judge.offset_ms;
        assert_eq!((config.play, config.judge), (before.play, before.judge));
    }

    #[test]
    fn a_gauge_that_shifts_keeps_its_way() {
        let mut config = Config::default();
        config.judge.gauge_auto_shift = GaugeAutoShift::BestClear;
        OwnSettings::give_way_to(&RoomRules::default(), &mut config);
        assert_eq!(config.judge.gauge_auto_shift, GaugeAutoShift::BestClear);
    }
}
