//! Telling the player that a rival went past their score.
//!
//! The score server works out which charts a rival took ([`rbms_ir::ScoreServer::rival_overtakes`]);
//! this asks for them on a worker while the song select is up, never during a run, and says each one
//! once: one overtake by the rival, the chart and the margin, several by their number and the latest.
//! What has been said is kept in a file beside the settings, so a start of the game does not say it
//! again, and goes with the account when it signs out. A server that cannot be reached, or does not
//! tell overtakes, is no news.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use rbms_ir::{IrError, PlayerId, RivalOvertake, RivalOvertakeList};
use serde::{Deserialize, Serialize};

use crate::AppShared;
use crate::notify::{Level, notify_text};
use crate::text::notices::NoticeText;
use crate::user_folders::FolderAccount;

/// How long after an answer the server is asked again.
const ASK_EVERY: Duration = Duration::from_secs(600);

/// The file, beside the settings, that keeps which overtakes the player has been told of.
const TOLD_FILE: &str = "rival-overtakes.ron";

/// How much of a name or a title a notice carries.
const NAME_MAX_CHARS: usize = 40;

/// The overtakes one account has been told of, as the file keeps them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Told {
    server: String,
    player_id: String,
    overtakes: Vec<String>,
}

/// The overtakes asked for, and when they are asked for next.
#[derive(Default)]
pub(crate) struct RivalOvertakes {
    account: Option<FolderAccount>,
    asked: Option<Receiver<Result<RivalOvertakeList, IrError>>>,
    ask_at: Option<Instant>,
}

/// What tells one overtake from another: the same rival going past the player on the same chart again
/// is another one, as the player took it back in between.
fn key_of(overtake: &RivalOvertake) -> String {
    format!("{}/{}/{}/{}", overtake.player.id, overtake.chart.sha256, u8::from(overtake.scratch_auto), overtake.overtaken_at)
}

/// Where the file is, for the settings file at `settings_path`.
fn told_path(settings_path: &Path) -> PathBuf {
    settings_path.with_file_name(TOLD_FILE)
}

/// The overtakes `account` has been told of; none when the file is missing, unreadable or another
/// account's.
fn told_to(account: &FolderAccount, settings_path: &Path) -> Vec<String> {
    let told: Option<Told> = std::fs::read_to_string(told_path(settings_path)).ok().and_then(|text| ron::from_str(&text).ok());
    told.filter(|told| account.named() == (told.server.as_str(), told.player_id.as_str())).map(|told| told.overtakes).unwrap_or_default()
}

/// Words a server sent, without control characters and cut to what a notice has room for.
fn tidy(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(NAME_MAX_CHARS).collect::<String>().trim().to_string()
}

/// What is said of the overtakes in `news`, latest first, in one line; nothing for none.
fn line_of(news: &[&RivalOvertake]) -> Option<(NoticeText, [String; 3])> {
    let latest = news.first()?;
    let rival = Some(tidy(&latest.player.name)).filter(|name| !name.is_empty()).unwrap_or_else(|| tidy(&latest.player.id));
    let title = tidy(&latest.chart.title);
    if news.len() == 1 {
        let margin = latest.ex_score.saturating_sub(latest.your_ex_score);
        return Some((NoticeText::RivalPassedYou, [rival, title, margin.to_string()]));
    }
    Some((NoticeText::RivalsPassedYou, [news.len().to_string(), rival, title]))
}

/// Take in what the server answered: keep that its overtakes are told, and answer what is said of
/// those that were not. The file keeps the answer's overtakes alone, so it never grows past what one
/// answer holds.
fn take(settings_path: &Path, account: &FolderAccount, answer: &RivalOvertakeList) -> Option<(NoticeText, [String; 3])> {
    let before = told_to(account, settings_path);
    let news: Vec<&RivalOvertake> = answer.overtakes.iter().filter(|overtake| !before.contains(&key_of(overtake))).collect();
    let line = line_of(&news);
    let overtakes: Vec<String> = answer.overtakes.iter().map(key_of).collect();
    if overtakes == before {
        return line;
    }
    let (server, player_id) = account.named();
    let told = Told { server: server.to_string(), player_id: player_id.to_string(), overtakes };
    let written =
        ron::to_string(&told).map_err(|e| e.to_string()).and_then(|text| crate::write_atomic(&told_path(settings_path), &text).map_err(|e| e.to_string()));
    if let Err(reason) = written {
        println!("the overtakes told are not kept: {reason}");
    }
    line
}

/// Follow who is signed in, take an answer that has come back, and ask again when it is time. Called
/// each frame of the song select, so a run is never interrupted: an answer that comes back during one
/// waits for the song select.
pub(crate) fn follow(shared: &mut AppShared, now: Instant) {
    let account = FolderAccount::of(shared);
    if account != shared.rival_overtakes.account {
        if shared.rival_overtakes.account.is_some() {
            let _ = std::fs::remove_file(told_path(&shared.settings_path));
        }
        shared.rival_overtakes = RivalOvertakes { account, asked: None, ask_at: Some(now) };
    }
    let Some(account) = shared.rival_overtakes.account.clone() else {
        return;
    };
    if let Some(rx) = shared.rival_overtakes.asked.take() {
        match rx.try_recv() {
            Ok(answer) => {
                shared.rival_overtakes.ask_at = Some(now + ASK_EVERY);
                if let Some((notice, [first, second, third])) = answer.ok().and_then(|list| take(&shared.settings_path, &account, &list)) {
                    notify_text(Level::Info, notice, &[&first, &second, &third]);
                }
            }
            Err(TryRecvError::Empty) => shared.rival_overtakes.asked = Some(rx),
            Err(TryRecvError::Disconnected) => shared.rival_overtakes.ask_at = Some(now + ASK_EVERY),
        }
        return;
    }
    if shared.config.network.rivals.is_empty() || shared.rival_overtakes.ask_at.is_some_and(|at| now < at) {
        return;
    }
    let player = PlayerId { id: account.named().1.to_string() };
    shared.rival_overtakes.asked = Some(rbms_ir::spawn_query(shared.server.clone(), move |server| server.rival_overtakes(&player)));
}

#[cfg(test)]
mod tests;
