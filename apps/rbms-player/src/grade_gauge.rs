//! A chart of its own played on a course's gauge (GRADE GAUGE), and what of that gauge is left for the
//! next one (CARRY GAUGE).
//!
//! The gauge is the one a course's stage is played on ([`crate::course_ui::course_stage_gauge`]): the
//! table the COURSE GAUGE setting picks, started on the course gauge the row names. A clear on it is no
//! clear on a gauge a chart's lamp is won on, so nothing of the run is kept or sent
//! ([`crate::unsaved::UnsavedRun`]), as with a run at another PLAYBACK RATE.

use rbms_config::{Config, GradeGauge};
use rbms_judge::GaugeKind;
use rbms_judge::gauge::GaugeIndex;

use crate::course_ui::CourseStageGauge;

/// Every gauge's value, in [`GaugeIndex::ALL`] order.
pub(crate) type GaugeValues = [f32; GaugeIndex::COUNT];

/// A run played on the grade gauge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GradedRun {
    /// What the run before had left it: `None` when it started on a full gauge.
    pub(crate) started: Option<GaugeValues>,
}

/// What the last run on the grade gauge left.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct GradeCarry {
    /// The chart it was played on.
    md5: String,
    /// What it had started on: `None` when it started on a full gauge.
    started: Option<GaugeValues>,
    /// What was left of it.
    left: GaugeValues,
}

impl GradeCarry {
    /// What a run of `md5` that was started on `started` leaves behind when it ends with `left`:
    /// nothing when it did not clear, so the next one starts on a full gauge.
    pub(crate) fn of(md5: &str, started: Option<GaugeValues>, left: GaugeValues, cleared: bool) -> Option<GradeCarry> {
        cleared.then(|| GradeCarry { md5: md5.to_owned(), started, left })
    }

    /// What a run of `md5` starts on after it. The same chart played again starts where it did the time
    /// before, since it stands in the same place.
    fn start_of(&self, md5: &str) -> Option<GaugeValues> {
        if self.md5 == md5 { self.started } else { Some(self.left) }
    }
}

/// The selectable gauge whose course counterpart the row names, or `None` with the row off.
fn counterpart(chosen: GradeGauge) -> Option<GaugeKind> {
    match chosen {
        GradeGauge::Off => None,
        GradeGauge::Grade => Some(GaugeKind::Normal),
        GradeGauge::ExGrade => Some(GaugeKind::Hard),
        GradeGauge::ExHardGrade => Some(GaugeKind::ExHard),
    }
}

/// How a run of the chart `md5`, of `mode`, starts its gauge when it is played on the grade gauge:
/// `None` with the row off. `carry` is what the run before left.
pub(crate) fn grade_gauge(config: &Config, mode: &rbms_model::Mode, md5: &str, carry: Option<&GradeCarry>) -> Option<CourseStageGauge> {
    let chosen = counterpart(config.play.grade_gauge)?;
    let set = config.judge.course_gauge.gauge_set(mode);
    let start = set.course_gauge_for(chosen);
    let carried = carry.filter(|_| config.play.carry_gauge).and_then(|carry| carry.start_of(md5));
    let value = carried.map_or_else(|| crate::course_start_gauge(set, start), |values| values[start.index()]);
    Some(CourseStageGauge { set, start, value, carried })
}

#[cfg(test)]
mod tests {
    use rbms_judge::gauge_tables::CourseGaugeMode;
    use rbms_judge::gauge_tables::GaugeSetId;
    use rbms_model::Mode;

    use super::*;

    const FULL: f32 = 100.0;

    fn config(grade_gauge: GradeGauge, carry_gauge: bool) -> Config {
        let mut config = Config::default();
        (config.play.grade_gauge, config.play.carry_gauge) = (grade_gauge, carry_gauge);
        config
    }

    #[test]
    fn the_row_names_a_gauge_of_the_table_courses_are_played_on() {
        assert_eq!(grade_gauge(&config(GradeGauge::Off, true), &Mode::BEAT_7K, "a", None), None);
        let mut chosen = config(GradeGauge::ExHardGrade, false);
        for (rule, set, start) in
            [(CourseGaugeMode::Lr2, GaugeSetId::Lr2, GaugeIndex::ExHardClass), (CourseGaugeMode::Iidx, GaugeSetId::Iidx, GaugeIndex::ExClass)]
        {
            chosen.judge.course_gauge = rule;
            let gauge = grade_gauge(&chosen, &Mode::BEAT_7K, "a", None).expect("the row is on");
            assert_eq!((gauge.set, gauge.start, gauge.value, gauge.carried), (set, start, FULL, None));
        }
    }

    #[test]
    fn what_is_left_is_carried_to_the_next_chart_and_not_to_the_same_one_again() {
        let left = GradeCarry::of("first", None, [64.0; GaugeIndex::COUNT], true);
        let carrying = config(GradeGauge::Grade, true);
        let started = |md5: &str, carry: &Option<GradeCarry>| grade_gauge(&carrying, &Mode::BEAT_7K, md5, carry.as_ref()).map(|gauge| gauge.value);
        assert_eq!(started("second", &left), Some(64.0));
        assert_eq!(started("first", &left), Some(FULL), "the first chart again starts where it had");

        let on_second = grade_gauge(&carrying, &Mode::BEAT_7K, "second", left.as_ref()).and_then(|gauge| gauge.carried);
        let after_second = GradeCarry::of("second", on_second, [20.0; GaugeIndex::COUNT], true);
        assert_eq!((started("second", &after_second), started("third", &after_second)), (Some(64.0), Some(20.0)));
        assert_eq!(GradeCarry::of("second", on_second, [0.0; GaugeIndex::COUNT], false), None, "a failure leaves a full gauge");

        let kept_apart = config(GradeGauge::Grade, false);
        assert_eq!(grade_gauge(&kept_apart, &Mode::BEAT_7K, "second", left.as_ref()).map(|gauge| gauge.value), Some(FULL));
    }
}
