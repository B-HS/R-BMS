//! Sending runs to Bokutachi, the BMS ranking that runs on Tachi, through the import Tachi has for
//! clients of its own (`POST /ir/direct-manual/import`), under an API key the player made there.
//!
//! What goes out is the run as Tachi writes a score down ([`TachiScore`]), made from the submission the
//! run is sent to the player's own server as ([`tachi_score`]). Bokutachi ranks 7KEYS and 14KEYS runs
//! judged and gauged as LR2 does it and 9KEYS runs judged and gauged as beatoraja does it, and takes
//! no run on charge notes, on a chart that picks its notes at random or with an assist; a run it does
//! not rank is not sent, and says why ([`TachiRefusal`]).
//!
//! Tachi answers an import with a number and does it in its own time, so its outcome is asked for until
//! it is there ([`TachiServer::import`]).

use std::collections::BTreeMap;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::IrError;
use crate::dto::{ClearLamp, GaugeType, RandomOption, ScoreSubmission};
use crate::http::REQUEST_TIMEOUT;

#[cfg(test)]
mod tests;

/// Where Bokutachi is.
pub const BOKUTACHI_URL: &str = "https://boku.tachi.ac";

/// Who the scores say they are from, which Tachi shows beside them.
const SERVICE_NAME: &str = "R-BMS";

/// How Tachi is told that a chart is named by its hash.
const MATCH_BY_CHART_HASH: &str = "bmsChartHash";

/// How long to wait before asking how an import went, and how many times to ask.
const POLL_EVERY: Duration = Duration::from_secs(2);
const POLL_TIMES: usize = 15;

/// What Tachi calls an import that is over.
const IMPORT_COMPLETED: &str = "completed";

/// What Tachi calls a score of a chart it does not have. It keeps the score until it has the chart.
const CHART_NOT_FOUND: &str = "SongOrChartNotFound";

/// The gauge a run ends on is a percentage to Tachi.
const FULL_GAUGE_PERCENT: f32 = 100.0;

/// The rankings Tachi keeps apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TachiGame {
    #[serde(rename = "bms-7k")]
    SevenKeys,
    #[serde(rename = "bms-14k")]
    FourteenKeys,
    #[serde(rename = "pms-controller")]
    NineButtonController,
    #[serde(rename = "pms-keyboard")]
    NineButtonKeyboard,
}

impl TachiGame {
    fn of_mode(mode: &str, by_controller: bool) -> Option<TachiGame> {
        match mode {
            "BEAT_7K" => Some(TachiGame::SevenKeys),
            "BEAT_14K" => Some(TachiGame::FourteenKeys),
            "POPN_9K" if by_controller => Some(TachiGame::NineButtonController),
            "POPN_9K" => Some(TachiGame::NineButtonKeyboard),
            _ => None,
        }
    }

    fn is_nine_button(self) -> bool {
        matches!(self, TachiGame::NineButtonController | TachiGame::NineButtonKeyboard)
    }

    /// What the most accurate judgement is called there.
    fn best_judgement(self) -> &'static str {
        if self.is_nine_button() { "cool" } else { "pgreat" }
    }
}

/// How a run was played, where its submission does not say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TachiRun {
    /// It was judged by LR2's rule rather than beatoraja's.
    pub lr2_judge: bool,
    /// Its gauge moved as LR2's does rather than as beatoraja's of its key mode does.
    pub lr2_gauge: bool,
    /// Its gauge moved as beatoraja's of its key mode does.
    pub native_gauge: bool,
    /// Some of its long notes were judged as charge notes or hell charge notes.
    pub charge_notes: bool,
    /// Its notes were hit on a controller rather than on the keyboard.
    pub by_controller: bool,
    /// It was a stage of a course, whose gauge is the course's. Its lamp says nothing of the chart.
    pub course_stage: bool,
}

/// Why Bokutachi does not rank a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TachiRefusal {
    /// It ranks 7KEYS, 14KEYS and 9KEYS.
    KeyMode,
    /// The run was played with an assist, a wider judge or a TOTAL of the player's own.
    Assisted,
    /// 7KEYS and 14KEYS are ranked under LR2's judge and gauge.
    NotAsLr2,
    /// 9KEYS is ranked under beatoraja's judge and gauge.
    NotAsBeatoraja,
    ChargeNotes,
}

/// A score as Tachi's BATCH-MANUAL format has it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TachiScore {
    pub score: u32,
    pub lamp: String,
    pub match_type: String,
    /// The chart's SHA-256, or its MD5 when that is all there is.
    pub identifier: String,
    /// Epoch milliseconds.
    pub time_achieved: i64,
    pub judgements: BTreeMap<String, u32>,
    pub optional: TachiDetails,
    pub score_meta: TachiScoreMeta,
}

/// What Tachi keeps of a score besides.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TachiDetails {
    pub bp: u32,
    pub gauge: f32,
    pub fast: u32,
    pub slow: u32,
    pub epg: u32,
    pub lpg: u32,
    pub egr: u32,
    pub lgr: u32,
    pub egd: u32,
    pub lgd: u32,
    pub ebd: u32,
    pub lbd: u32,
    pub epr: u32,
    pub lpr: u32,
}

/// The options Tachi names. One it has no name for is left out.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TachiScoreMeta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub random: Option<TachiRandom>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gauge: Option<String>,
}

/// The arrangement of a run, or of each side of a 14KEYS one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TachiRandom {
    Single(String),
    Sides([String; 2]),
}

/// The lamp by Tachi's name. It has one for everything past a full combo.
fn lamp_name(lamp: ClearLamp) -> &'static str {
    match lamp {
        ClearLamp::NoPlay => "NO PLAY",
        ClearLamp::Failed => "FAILED",
        ClearLamp::AssistEasy | ClearLamp::LightAssistEasy => "ASSIST CLEAR",
        ClearLamp::Easy => "EASY CLEAR",
        ClearLamp::Normal => "CLEAR",
        ClearLamp::Hard => "HARD CLEAR",
        ClearLamp::ExHard => "EX HARD CLEAR",
        ClearLamp::FullCombo | ClearLamp::Perfect | ClearLamp::Max => "FULL COMBO",
    }
}

fn gauge_name(gauge: GaugeType) -> Option<&'static str> {
    match gauge {
        GaugeType::Easy => Some("EASY"),
        GaugeType::Normal => Some("NORMAL"),
        GaugeType::Hard => Some("HARD"),
        GaugeType::ExHard => Some("EX-HARD"),
        _ => None,
    }
}

fn random_name(random: RandomOption) -> Option<&'static str> {
    match random {
        RandomOption::Off => Some("NONRAN"),
        RandomOption::Mirror => Some("MIRROR"),
        RandomOption::Random => Some("RANDOM"),
        RandomOption::RRandom => Some("R-RANDOM"),
        RandomOption::SRandom => Some("S-RANDOM"),
        _ => None,
    }
}

/// The score Bokutachi is sent of a run and the ranking it goes into, or why it is not sent.
pub fn tachi_score(submission: &ScoreSubmission, run: TachiRun) -> Result<(TachiGame, TachiScore), TachiRefusal> {
    let game = TachiGame::of_mode(&submission.mode, run.by_controller).ok_or(TachiRefusal::KeyMode)?;
    let options = &submission.options;
    if !options.assist.is_empty() || options.scratch_auto || options.autoplay || options.constant {
        return Err(TachiRefusal::Assisted);
    }
    if run.charge_notes {
        return Err(TachiRefusal::ChargeNotes);
    }
    if game.is_nine_button() {
        if run.lr2_judge || !run.native_gauge {
            return Err(TachiRefusal::NotAsBeatoraja);
        }
    } else if !run.lr2_judge || !run.lr2_gauge {
        return Err(TachiRefusal::NotAsLr2);
    }
    let judge = &submission.judge;
    let judgements =
        [(game.best_judgement(), judge.pgreat), ("great", judge.great), ("good", judge.good), ("bad", judge.bad), ("poor", judge.poor + judge.miss)];
    let random = random_name(options.random).map(str::to_owned).map(|name| match game {
        TachiGame::FourteenKeys => TachiRandom::Sides([name.clone(), name]),
        _ => TachiRandom::Single(name),
    });
    let hash = if submission.chart.id.sha256.is_empty() { &submission.chart.id.md5 } else { &submission.chart.id.sha256 };
    let score = TachiScore {
        score: submission.ex_score,
        lamp: lamp_name(if run.course_stage { ClearLamp::NoPlay } else { submission.clear }).to_owned(),
        match_type: MATCH_BY_CHART_HASH.to_owned(),
        identifier: hash.to_ascii_lowercase(),
        time_achieved: submission.played_at,
        judgements: judgements.into_iter().map(|(name, count)| (name.to_owned(), count)).collect(),
        optional: TachiDetails {
            bp: submission.minbp,
            gauge: if submission.gauge_value.is_finite() { submission.gauge_value.clamp(0.0, FULL_GAUGE_PERCENT) } else { 0.0 },
            fast: judge.fast,
            slow: judge.slow,
            epg: judge.epg,
            lpg: judge.lpg,
            egr: judge.egr,
            lgr: judge.lgr,
            egd: judge.egd,
            lgd: judge.lgd,
            ebd: judge.ebd,
            lbd: judge.lbd,
            epr: judge.epr + judge.ems,
            lpr: judge.lpr + judge.lms,
        },
        score_meta: TachiScoreMeta { random, gauge: gauge_name(options.gauge).filter(|_| !run.course_stage).map(str::to_owned) },
    };
    Ok((game, score))
}

/// What became of the scores of an import.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TachiOutcome {
    /// Scores it took.
    pub taken: usize,
    /// Scores of charts it does not have. It holds them, and takes them once it has the chart.
    pub held: usize,
    /// What it said of each score it refused.
    pub refused: Vec<String>,
    /// It has the scores and had not gone through them by the time it was last asked.
    pub still_working: bool,
}

#[derive(Serialize)]
struct BatchManual<'a> {
    meta: BatchManualMeta,
    scores: &'a [TachiScore],
}

#[derive(Serialize)]
struct BatchManualMeta {
    game: TachiGame,
    service: &'static str,
}

#[derive(Deserialize)]
struct Envelope<T> {
    body: T,
}

/// What Tachi answers a request it does not take.
#[derive(Deserialize)]
struct Refusal {
    description: String,
}

#[derive(Deserialize)]
struct Queued {
    #[serde(rename = "importID")]
    import_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PollStatus {
    import_status: String,
    #[serde(default)]
    import: Option<Import>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Import {
    #[serde(rename = "scoreIDs")]
    score_ids: Vec<serde::de::IgnoredAny>,
    errors: Vec<ImportError>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ImportError {
    #[serde(rename = "type")]
    kind: String,
    message: String,
}

impl From<Import> for TachiOutcome {
    fn from(import: Import) -> TachiOutcome {
        let (held, refused): (Vec<_>, Vec<_>) = import.errors.into_iter().partition(|error| error.kind == CHART_NOT_FOUND);
        TachiOutcome {
            taken: import.score_ids.len(),
            held: held.len(),
            refused: refused.into_iter().map(|error| error.message).collect(),
            still_working: false,
        }
    }
}

/// A Tachi, reached under a player's API key.
pub struct TachiServer {
    client: reqwest::blocking::Client,
    base: String,
    key: String,
    poll_every: Duration,
}

impl TachiServer {
    /// The key is sent to `base_url` and nowhere else: no redirect is followed.
    pub fn try_new(base_url: &str, key: &str) -> Result<TachiServer, IrError> {
        let client = reqwest::blocking::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|error| IrError::Network(error.to_string()))?;
        Ok(TachiServer { client, base: base_url.trim_end_matches('/').to_owned(), key: key.trim().to_owned(), poll_every: POLL_EVERY })
    }

    /// Hands `scores` in as `game`'s and waits for what became of them. Blocks for as long as Tachi
    /// takes over them, up to half a minute, so it belongs on a worker.
    pub fn import(&self, game: TachiGame, scores: &[TachiScore]) -> Result<TachiOutcome, IrError> {
        let batch = BatchManual { meta: BatchManualMeta { game, service: SERVICE_NAME }, scores };
        let queued: Envelope<Queued> = self.answer(self.client.post(format!("{}/ir/direct-manual/import", self.base)).json(&batch))?;
        let import_id = queued.body.import_id;
        if import_id.is_empty() || !import_id.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
            return Err(IrError::Decode("the import has no number".to_owned()));
        }
        for _ in 0..POLL_TIMES {
            std::thread::sleep(self.poll_every);
            let status: Envelope<PollStatus> = match self.answer(self.client.get(format!("{}/api/v1/imports/{import_id}/poll-status", self.base))) {
                Ok(status) => status,
                Err(IrError::Network(_) | IrError::NotFound(_) | IrError::RateLimited(_)) => continue,
                Err(error) => return Err(error),
            };
            if status.body.import_status == IMPORT_COMPLETED {
                return Ok(status.body.import.unwrap_or_default().into());
            }
        }
        Ok(TachiOutcome { still_working: true, ..TachiOutcome::default() })
    }

    fn answer<T: serde::de::DeserializeOwned>(&self, request: reqwest::blocking::RequestBuilder) -> Result<T, IrError> {
        let response = request.bearer_auth(&self.key).send().map_err(|error| IrError::Network(error.to_string()))?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().unwrap_or_default();
            let said = serde_json::from_str::<Refusal>(&body).map(|refusal| refusal.description);
            return Err(IrError::from_status(status.as_u16(), said.unwrap_or(body)));
        }
        response.json().map_err(|error| IrError::Decode(error.to_string()))
    }
}
