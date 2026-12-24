use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::dto::{ChartId, ClearLamp, GaugeType, JudgeBreakdown, PlayOptions, PlayerId, RandomOption};

/// The chart a score is submitted for: its two hashes, and what the chart says it is called and how
/// hard it is.
///
/// The hashes are the key. The words travel with them because the server knows a chart only once
/// somebody has played it, and fills the title, artist and level of a chart it has never seen from
/// the first submission that names them (it never overwrites a value it already holds). Each word
/// is left out of the body when the chart has none, so a server that predates them reads exactly
/// the body it always read.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SubmittedChart {
    #[serde(flatten)]
    pub id: ChartId,
    /// `#TITLE`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// `#ARTIST`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    /// `#PLAYLEVEL`, when the chart writes it as a whole number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
}

impl SubmittedChart {
    /// The chart `id`, called `title` by `artist` at the level `play_level` as the chart writes it.
    ///
    /// A blank title or artist is no word at all, and a level that is not a whole number (`12+`, `?`,
    /// empty) is no level: the server keeps only whole numbers, and leaving one out is what lets it
    /// fill the level from a later submission that has one.
    pub fn described(id: ChartId, title: &str, artist: &str, play_level: &str) -> SubmittedChart {
        let word = |text: &str| Some(text.trim()).filter(|text| !text.is_empty()).map(str::to_string);
        SubmittedChart { id, title: word(title), artist: word(artist), level: play_level.trim().parse().ok() }
    }
}

impl From<ChartId> for SubmittedChart {
    fn from(id: ChartId) -> SubmittedChart {
        SubmittedChart { id, title: None, artist: None, level: None }
    }
}

/// A score upload. `api_version` + `extra` keep this forward-compatible as the IR superset grows.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreSubmission {
    pub api_version: u32,
    pub chart: SubmittedChart,
    pub player: PlayerId,
    pub mode: String,
    pub clear: ClearLamp,
    pub ex_score: u32,
    pub max_ex_score: u32,
    pub judge: JudgeBreakdown,
    pub max_combo: u32,
    pub total_notes: u32,
    /// Notes the run actually resolved (a failed run stops short of `total_notes`). Mirrors the
    /// reference implementation's `IRScoreData.passnotes`; defaults to 0 for a server or a client
    /// that predates the field.
    #[serde(default)]
    pub passnotes: u32,
    pub minbp: u32,
    pub gauge_value: f32,
    pub options: PlayOptions,
    pub played_at: i64,
    pub client: String,
    pub replay_id: Option<String>,
    /// RNG seed the shuffle used (lets a server reproduce the exact lane layout for verification).
    #[serde(default)]
    pub seed: u64,
    /// Reference implementation `JudgeAlgorithm` ("Combo"/"Duration"/"Lowest"/"Score"); empty = client default.
    #[serde(default)]
    pub judge_algorithm: String,
    /// Reference implementation `BMSPlayerRule` the run used; empty = client default.
    #[serde(default)]
    pub rule: String,
    /// Skin identifier the run used (presentation only; recorded for completeness).
    #[serde(default)]
    pub skin: String,
    /// SHA-256 of the running client binary, for build-integrity / ranked eligibility. `None` when
    /// the client could not hash itself (the server decides how to treat an unknown build).
    #[serde(default)]
    pub client_build_sha256: Option<String>,
    /// Client platform as `OS-ARCH` (e.g. `macos-aarch64`), pairing with the build hash.
    #[serde(default)]
    pub client_platform: Option<String>,
    #[serde(default)]
    pub extra: HashMap<String, serde_json::Value>,
}

/// Key of the `extra` entry [`ScoreSubmission::mark_reconstructed`] writes.
pub const RECONSTRUCTED_EXTRA_KEY: &str = "reconstructed";

/// Key of the `extra` entry [`ScoreSubmission::state_mean_offset`] writes: the mean signed offset of
/// the run's hits in µs, positive when the player was early on average. It is how far the run
/// leaned, which `avgjudge` (a mean distance) cannot say.
pub const MEAN_OFFSET_EXTRA_KEY: &str = "mean_offset_us";

/// Key of the `extra` entry [`ScoreSubmission::state_rule_version`] writes: the client's own
/// judging-rule generation the run was recorded under, so a server can tell which meaning a figure
/// of the body has where a generation changed it (`avgjudge` from generation 4 on).
pub const RULE_VERSION_EXTRA_KEY: &str = "rule_version";

/// Lowest `played_at` the server's schema accepts (`z.number().int().min(0)`); a clock that
/// reports a pre-epoch instant is clamped to it instead of drawing a 400.
pub const MIN_PLAYED_AT_MS: i64 = 0;

/// Gauge value substituted when a run reports a non-finite one. `f32::NAN` serialises to JSON
/// `null`, which the server's `z.number()` rejects (a zod default only fills in `undefined`).
pub const FALLBACK_GAUGE_VALUE: f32 = 0.0;

impl ScoreSubmission {
    /// The submission as the JSON body it is sent as, kept so the same run can be sent again later
    /// exactly as it was played. `None` only when serialisation fails, which a submission built by
    /// this crate's types never does.
    pub fn to_json(&self) -> Option<String> {
        serde_json::to_string(self).ok()
    }

    /// A submission read back from [`ScoreSubmission::to_json`], or `None` when the text is not one.
    pub fn from_json(text: &str) -> Option<ScoreSubmission> {
        serde_json::from_str(text).ok()
    }

    /// Say in `extra` that this submission was rebuilt from a local record of the run rather than
    /// built when the run ended, so the server can tell a body that lacks what the record never kept
    /// (fast/slow, the options, the build) from one that left them out.
    pub fn mark_reconstructed(&mut self) {
        self.extra.insert(RECONSTRUCTED_EXTRA_KEY.to_string(), serde_json::Value::Bool(true));
    }

    /// Whether [`ScoreSubmission::mark_reconstructed`] marked this submission.
    pub fn is_reconstructed(&self) -> bool {
        self.extra.get(RECONSTRUCTED_EXTRA_KEY).and_then(serde_json::Value::as_bool).unwrap_or(false)
    }

    /// State in `extra` how far the run's hits leaned on average ([`MEAN_OFFSET_EXTRA_KEY`]).
    pub fn state_mean_offset(&mut self, mean_offset_us: i64) {
        self.extra.insert(MEAN_OFFSET_EXTRA_KEY.to_string(), serde_json::Value::from(mean_offset_us));
    }

    /// The mean offset [`ScoreSubmission::state_mean_offset`] stated, if it did.
    pub fn mean_offset(&self) -> Option<i64> {
        self.extra.get(MEAN_OFFSET_EXTRA_KEY).and_then(serde_json::Value::as_i64)
    }

    /// State in `extra` the judging-rule generation the run was recorded under
    /// ([`RULE_VERSION_EXTRA_KEY`]).
    pub fn state_rule_version(&mut self, rule_version: u32) {
        self.extra.insert(RULE_VERSION_EXTRA_KEY.to_string(), serde_json::Value::from(rule_version));
    }

    /// The rule generation [`ScoreSubmission::state_rule_version`] stated, if it did.
    pub fn rule_version(&self) -> Option<u32> {
        self.extra.get(RULE_VERSION_EXTRA_KEY).and_then(serde_json::Value::as_u64).and_then(|v| u32::try_from(v).ok())
    }

    /// Bring the two fields whose server schema is narrower than the Rust type into range, so a
    /// value that would come back as a 400 `VALIDATION_ERROR` never leaves the client.
    pub fn clamp_to_server_bounds(&mut self) {
        self.played_at = self.played_at.max(MIN_PLAYED_AT_MS);
        if !self.gauge_value.is_finite() {
            self.gauge_value = FALLBACK_GAUGE_VALUE;
        }
    }
}

/// One leaderboard row. The first block is the basic IR ranking payload; the trailing fields are
/// the superset extras a client needs to render reference-style ranking panels (`RankingData`
/// lamp histogram, per-row judge detail, option/LN-type badges). They mirror
/// the reference implementation's `IRScoreData` `lntype` / `notes` / `option` / `epg..lms` and all carry a serde
/// default, so a server that only speaks the basic payload still decodes unchanged.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreRecord {
    pub player: PlayerId,
    pub player_name: String,
    pub clear: ClearLamp,
    pub ex_score: u32,
    pub max_combo: u32,
    pub minbp: u32,
    pub rank: Option<u32>,
    pub played_at: i64,
    /// LN handling the run used (reference implementation `IRScoreData.lntype`: 0 = LN, 1 = CN, 2 = HCN).
    #[serde(default)]
    pub lntype: i32,
    /// Raw reference implementation option bitmask the run used (`IRScoreData.option`); 0 = unknown/none.
    #[serde(default)]
    pub option: i64,
    /// Chart note count the row was scored against (reference implementation `IRScoreData.notes`); 0 = unknown.
    #[serde(default)]
    pub total_notes: u32,
    /// Full judge tally for the row when the server exposes it; `None` = ranking-only payload.
    #[serde(default)]
    pub judge: Option<JudgeBreakdown>,
    /// Assist grade inside the row's lamp: 0 for none, 1 to 4 for a light-assist clear graded by the
    /// gauge it was cleared on (ASSIST EASY, ASSIST CLEAR, ASSIST HARD, ASSIST EXHARD). A server
    /// that does not grade lamps leaves it out, which reads as 0.
    #[serde(default)]
    pub assist_grade: u8,
    #[serde(default)]
    pub extra: HashMap<String, serde_json::Value>,
}

/// Key of the `extra` entry that names the replay linked to the row's score. Left out of a row whose
/// score has no replay.
pub const REPLAY_ID_EXTRA_KEY: &str = "replay_id";

/// Key of the `extra` entry that marks a row played with SCRATCH AUTO. Left out of any other row.
pub const SCRATCH_AUTO_EXTRA_KEY: &str = "scratch_auto";

/// Key of the `extra` entry that lists the dans the row's player shows, one [`DisplayedDan`] per dan
/// system, the same list a player profile carries. Left out of a row by a server that predates it.
pub const DANS_EXTRA_KEY: &str = "dans";

/// One dan a player shows beside the name: the system it belongs to, the system's display name and
/// the dan reached in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayedDan {
    pub system: String,
    pub name: String,
    pub label: String,
}

impl ScoreRecord {
    /// The replay linked to this row's score ([`REPLAY_ID_EXTRA_KEY`]), if it has one.
    pub fn replay_id(&self) -> Option<&str> {
        self.extra.get(REPLAY_ID_EXTRA_KEY).and_then(serde_json::Value::as_str).filter(|id| !id.is_empty())
    }

    /// Whether the run behind this row used SCRATCH AUTO ([`SCRATCH_AUTO_EXTRA_KEY`]).
    pub fn is_scratch_auto(&self) -> bool {
        self.extra.get(SCRATCH_AUTO_EXTRA_KEY).and_then(serde_json::Value::as_bool).unwrap_or(false)
    }

    /// The dans the row's player shows ([`DANS_EXTRA_KEY`]). A server that does not send them, and
    /// an entry that is not a dan, give nothing.
    pub fn dans(&self) -> Vec<DisplayedDan> {
        self.extra
            .get(DANS_EXTRA_KEY)
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|entry| DisplayedDan::deserialize(entry).ok())
            .collect()
    }
}

/// A condition the server attached to a submission while deciding whether it counts for ranking.
/// The wire form is the server's `SCORE_FLAG` string; unknown future flags stay as raw strings in
/// [`SubmitResponse::flags`] rather than being dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScoreFlag {
    Autoplay,
    ScratchAuto,
    Assist,
    JudgeWidth,
    TotalOverride,
    JudgeRule,
    UnknownBuild,
    Guest,
}

impl ScoreFlag {
    /// Every flag this client understands, in the server's declaration order.
    pub const ALL: [ScoreFlag; 8] = [
        ScoreFlag::Autoplay,
        ScoreFlag::ScratchAuto,
        ScoreFlag::Assist,
        ScoreFlag::JudgeWidth,
        ScoreFlag::TotalOverride,
        ScoreFlag::JudgeRule,
        ScoreFlag::UnknownBuild,
        ScoreFlag::Guest,
    ];

    /// The exact string the server sends.
    pub const fn as_wire(self) -> &'static str {
        match self {
            ScoreFlag::Autoplay => "AUTOPLAY",
            ScoreFlag::ScratchAuto => "SCRATCH_AUTO",
            ScoreFlag::Assist => "ASSIST",
            ScoreFlag::JudgeWidth => "JUDGE_WIDTH",
            ScoreFlag::TotalOverride => "TOTAL_OVERRIDE",
            ScoreFlag::JudgeRule => "JUDGE_RULE",
            ScoreFlag::UnknownBuild => "UNKNOWN_BUILD",
            ScoreFlag::Guest => "GUEST",
        }
    }

    /// Recognise a wire string, or `None` when the server sent a flag this build predates.
    pub fn from_wire(flag: &str) -> Option<ScoreFlag> {
        ScoreFlag::ALL.into_iter().find(|known| known.as_wire() == flag)
    }

    /// Whether the flag alone keeps a score out of the ranking. `UnknownBuild` does not: the server
    /// only blocks an unrecognised build when it is configured to require a trusted one. Nor does
    /// `ScratchAuto`: a SCRATCH AUTO run is ranked, on the list that includes SCRATCH AUTO runs, and
    /// the flag only marks it as such.
    pub const fn blocks_ranking(self) -> bool {
        !matches!(self, ScoreFlag::UnknownBuild | ScoreFlag::ScratchAuto)
    }

    /// Short player-facing reason, for the result screen.
    pub const fn describe(self) -> &'static str {
        match self {
            ScoreFlag::Autoplay => "autoplay",
            ScoreFlag::ScratchAuto => "auto scratch",
            ScoreFlag::Assist => "assist options",
            ScoreFlag::JudgeWidth => "widened judge",
            ScoreFlag::TotalOverride => "TOTAL override",
            ScoreFlag::JudgeRule => "another judge rule",
            ScoreFlag::UnknownBuild => "unrecognised client build",
            ScoreFlag::Guest => "guest submission",
        }
    }
}

impl std::fmt::Display for ScoreFlag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_wire())
    }
}

/// The server's answer to a score or course submission. Only `accepted`/`rank`/`previous_best`/
/// `message` are guaranteed; everything below carries a serde default so a server that predates a
/// field still decodes, and so the client can be rolled out ahead of the backend.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SubmitResponse {
    pub accepted: bool,
    pub rank: Option<u32>,
    pub previous_best: Option<u32>,
    pub message: Option<String>,
    /// Whether the submission counts towards the leaderboard.
    #[serde(default)]
    pub ranked: bool,
    /// Raw `SCORE_FLAG` strings the server attached; see [`SubmitResponse::unranked_reasons`].
    #[serde(default)]
    pub flags: Vec<String>,
    /// Whether this submission became the player's best on the chart.
    #[serde(default)]
    pub is_new_best: bool,
    /// Server-side id of the stored score, used to link a replay upload to it.
    #[serde(default)]
    pub score_id: Option<String>,
    #[serde(default)]
    pub extra: HashMap<String, serde_json::Value>,
}

/// The `message` the server answers a submission with when it already holds the same run (same
/// player, chart and moment): it keeps the score it has and answers with that score's id. A client
/// counts such an answer as "already on the server" rather than as a new score.
pub const DUPLICATE_SUBMISSION_MESSAGE: &str = "duplicate submission ignored";

impl SubmitResponse {
    /// Whether the server answered that it already held this run ([`DUPLICATE_SUBMISSION_MESSAGE`]).
    pub fn is_duplicate(&self) -> bool {
        self.message.as_deref().is_some_and(|message| message.trim() == DUPLICATE_SUBMISSION_MESSAGE)
    }

    /// The flags this build recognises, in the order the server sent them.
    pub fn known_flags(&self) -> Vec<ScoreFlag> {
        self.flags.iter().filter_map(|flag| ScoreFlag::from_wire(flag)).collect()
    }

    /// Flags this build does not recognise, kept so the UI can still show them.
    pub fn unknown_flags(&self) -> Vec<&str> {
        self.flags.iter().filter(|flag| ScoreFlag::from_wire(flag).is_none()).map(String::as_str).collect()
    }

    /// The recognised flags that keep the score out of the ranking.
    pub fn unranked_reasons(&self) -> Vec<ScoreFlag> {
        self.known_flags().into_iter().filter(|flag| flag.blocks_ranking()).collect()
    }

    /// True when the server reported this exact flag.
    pub fn has_flag(&self, flag: ScoreFlag) -> bool {
        self.flags.iter().any(|raw| raw == flag.as_wire())
    }

    /// One line naming why the score is unranked, or `None` when nothing blocks it.
    pub fn unranked_summary(&self) -> Option<String> {
        let reasons = self.unranked_reasons();
        if reasons.is_empty() {
            return None;
        }
        Some(reasons.iter().map(|flag| flag.describe()).collect::<Vec<_>>().join(", "))
    }
}

/// The gauge table rule a course was played under: the COURSE GAUGE setting, which outranks the
/// course's own gauge constraint.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum CourseGaugeType {
    Lr2,
    Beatoraja,
    Iidx,
}

/// What one played stage of a course was played with, as that stage's own score submission states
/// it ([`PlayOptions`]): the gauge it finished on, its arrangement after the course's constraints
/// narrowed it, and the long-note flavour it was judged in.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct CourseStagePlay {
    pub gauge: GaugeType,
    pub random: RandomOption,
    /// LN handling the stage ran under (0 = LN, 1 = CN, 2 = HCN).
    pub lntype: i32,
}

impl CourseStagePlay {
    /// The stage as the score submission of its run states it.
    pub fn of(options: &PlayOptions) -> CourseStagePlay {
        CourseStagePlay { gauge: options.gauge, random: options.random, lntype: options.lntype }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CourseSubmission {
    pub api_version: u32,
    pub course_hash: String,
    pub player: PlayerId,
    pub clear: ClearLamp,
    pub ex_score: u32,
    pub judge: JudgeBreakdown,
    pub max_combo: u32,
    pub gauge_value: f32,
    pub charts: Vec<ChartId>,
    pub played_at: i64,
    /// LN handling the course ran under (0 = LN, 1 = CN, 2 = HCN).
    #[serde(default)]
    pub lntype: i32,
    /// Theoretical maximum EX over the whole course; 0 = not reported.
    #[serde(default)]
    pub max_ex_score: u32,
    #[serde(default)]
    pub minbp: u32,
    /// Course trophy the run earned, when the constraint set awards one.
    #[serde(default)]
    pub trophy: Option<String>,
    /// Whether SCRATCH AUTO played any stage of the course: the course-wide reading of
    /// [`PlayOptions::scratch_auto`].
    ///
    /// Left out of the body when no stage had it, so a course played without an assist sends the
    /// body it always sent; a server that predates the field ignores it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub scratch_auto: bool,
    /// Every assist tag any stage of the course reported, once each and in the order the `mapping`
    /// feature's `assist_flags` names them (`AUTO_SCRATCH`, `CUSTOM_JUDGE`): the course-wide reading of
    /// [`PlayOptions::assist`]. The server decides ranking off the course as a whole, so which stage
    /// had which assist is not sent. Left out of the body when empty, for the same reason as
    /// [`CourseSubmission::scratch_auto`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assist: Vec<String>,
    /// The judge rule the stages were judged by, as [`ScoreSubmission::rule`] names it. Left out of
    /// the body for the reference's own, for the same reason as [`CourseSubmission::scratch_auto`].
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rule: String,
    /// The course gauge the course finished on: its last played stage's.
    ///
    /// This and the two fields after it are left out of the body when absent: a course kept by a
    /// build that predates them is sent again as it was kept, and a server that predates them
    /// ignores them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gauge: Option<GaugeType>,
    /// The COURSE GAUGE rule the course was played under.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub course_gauge: Option<CourseGaugeType>,
    /// One entry per stage played, in the order they were played.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stages: Vec<CourseStagePlay>,
    #[serde(default)]
    pub extra: HashMap<String, serde_json::Value>,
}

impl CourseSubmission {
    /// The same clamp as [`ScoreSubmission::clamp_to_server_bounds`]: the course schema narrows
    /// `played_at` and `gauge_value` in exactly the same way.
    pub fn clamp_to_server_bounds(&mut self) {
        self.played_at = self.played_at.max(MIN_PLAYED_AT_MS);
        if !self.gauge_value.is_finite() {
            self.gauge_value = FALLBACK_GAUGE_VALUE;
        }
    }

    /// The submission as the JSON it is kept as until a server holds it, or `None` when it does not
    /// serialise.
    pub fn to_json(&self) -> Option<String> {
        serde_json::to_string(self).ok()
    }

    /// A submission read back from [`CourseSubmission::to_json`], or `None` when the text is not one.
    pub fn from_json(text: &str) -> Option<CourseSubmission> {
        serde_json::from_str(text).ok()
    }
}

#[cfg(test)]
mod tests;
