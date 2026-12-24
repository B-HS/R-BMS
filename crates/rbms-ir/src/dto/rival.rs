use serde::{Deserialize, Serialize};

/// Who a rival is, as an overtake names them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OvertakingPlayer {
    pub id: String,
    #[serde(default)]
    pub name: String,
}

/// The chart an overtake happened on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OvertakenChart {
    #[serde(default)]
    pub md5: String,
    pub sha256: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
}

/// A chart on which a rival's score went past the player's, while it still is past it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RivalOvertake {
    pub player: OvertakingPlayer,
    pub chart: OvertakenChart,
    pub ex_score: u32,
    pub your_ex_score: u32,
    /// Whether both scores were played with SCRATCH AUTO; otherwise both were played without.
    #[serde(default)]
    pub scratch_auto: bool,
    /// When the rival first went past the player's score, in milliseconds since the Unix epoch.
    pub overtaken_at: i64,
}

/// `GET /players/{id}/rival-overtakes`: the overtakes of the last while, latest first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RivalOvertakeList {
    #[serde(default)]
    pub overtakes: Vec<RivalOvertake>,
}
