//! Account-side settings sync: what goes into the synced blob, what stays on this machine, and how
//! a lost optimistic lock is reported.
//!
//! One blob carries both the play settings and the key config, so a fresh install restores the
//! whole configuration in a single round trip.

use rbms_ir::{IrError, SettingsBlob, SettingsPutResult};
use serde::{Deserialize, Serialize};

use rbms_config::{BUNDLED_SKIN_SCHEMA_VERSION, CURRENT_SCHEMA_VERSION, Config, LEGACY_SCHEMA_VERSION, LegacyV0, SINGLE_JUDGE_WIDTH_SCHEMA_VERSION};

use crate::keyconfig::KeyConfig;
use crate::text::notices::{StatusText, installed};

/// Blob name the client stores its configuration under (`/players/{id}/settings/{name}`).
pub(crate) const SETTINGS_BLOB_NAME: &str = "player";

/// Free-form format tag stored with the blob; the server keeps it unread.
pub(crate) const SETTINGS_BLOB_FORMAT: &str = "ron";

/// What [`sync_error_message`] says in English when the server rejected an upload because its copy
/// moved on since the last download.
#[cfg(test)]
pub(crate) const SYNC_CONFLICT_MESSAGE: &str = "conflict: server newer, download first";

/// Everything the account syncs. Both halves carry a serde default, so a blob written by an older
/// or newer build still loads with the missing half falling back to this machine's defaults.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct SyncPayload {
    pub(crate) settings: Config,
    pub(crate) keyconfig: KeyConfig,
}

/// Fields that describe *this machine or this session*, not the player's preferences, and are
/// therefore never uploaded and never overwritten by a download: the bearer token and the identity
/// it belongs to, the server it was issued by, and the local file paths — the song folders, the
/// difficulty tables and everything the skin menu stores among them, since all of it is paths into
/// this machine's disk.
///
/// The extra score servers (`ir_profiles`) are the same thing several times over: each is a server
/// with the bearer token issued by it. The list stays on this machine as a whole, so no token of
/// theirs reaches the server's blob store and a download cannot swap the tokens held here for those
/// of another machine.
///
/// Which of the tables every player is given this machine has given already goes with its table
/// list: taken from another machine, it would put back a table removed here or never give one this
/// machine has not had.
///
/// The skin menu is local as a whole. The pack folder and the skin folder are paths, the document
/// each screen is drawn with is an absolute path, and what was chosen inside a document is keyed by
/// that same path: on another machine the keys name files that are not there, and a screen pointed
/// at one would fall back to the built-in drawing with a read failure. The screen the tab was last
/// left on goes with them, being nothing but where this machine's cursor stood.
///
/// The system sound folder is a folder picked on this machine's disk too. Taken onto another one, it
/// names a folder that is not there and every system sound there falls silent. The download folder
/// is the same: charts unpacked into a folder that is not there would be lost. Whether the charts a
/// table lacks are listed is a preference, and goes with the rest.
fn keep_local(local: &Config, mut incoming: Config) -> Config {
    incoming.network.ir_token = local.network.ir_token.clone();
    incoming.network.ir_login_id = local.network.ir_login_id.clone();
    incoming.network.ir_email = local.network.ir_email.clone();
    incoming.network.player_id = local.network.player_id.clone();
    incoming.network.server_url = local.network.server_url.clone();
    incoming.network.ir_profiles = local.network.ir_profiles.clone();
    incoming.network.bokutachi_send = local.network.bokutachi_send;
    incoming.network.bokutachi_token = local.network.bokutachi_token.clone();
    incoming.library.songs_folder = local.library.songs_folder.clone();
    incoming.library.folders = local.library.folders.clone();
    incoming.library.download_folder = local.library.download_folder.clone();
    incoming.library.tables = local.library.tables.clone();
    incoming.library.seeded_default_tables = local.library.seeded_default_tables.clone();
    incoming.display.font_path = local.display.font_path.clone();
    incoming.audio.sound_folder = local.audio.sound_folder.clone();
    incoming.skin = local.skin.clone();
    incoming
}

/// The settings as they should leave this machine: play preferences only, with the credential and
/// the machine-local paths blanked so a token can never reach the server's blob store.
pub(crate) fn sanitise_for_upload(local: &Config) -> Config {
    keep_local(&Config::default(), local.clone())
}

/// Fold a downloaded copy into the local settings, keeping this machine's session and paths.
pub(crate) fn merge_downloaded(local: &Config, remote: Config) -> Config {
    keep_local(local, remote)
}

/// The line break of an uploaded blob: one byte on every platform, so the same settings leave
/// Windows, macOS and Linux as the same text and a blob written on one reads unchanged on another.
const BLOB_NEW_LINE: &str = "\n";

/// Serialise the payload into a blob ready for `put_settings`. `base_updated_at` is the
/// `updated_at` of the copy this edit was based on; `None` overwrites the server unconditionally,
/// which is what a first upload does.
pub(crate) fn build_blob(payload: &SyncPayload, updated_at: i64, base_updated_at: Option<i64>) -> Result<SettingsBlob, String> {
    let pretty = ron::ser::PrettyConfig::default().new_line(BLOB_NEW_LINE);
    let content = ron::ser::to_string_pretty(payload, pretty).map_err(|e| e.to_string())?;
    Ok(SettingsBlob { name: SETTINGS_BLOB_NAME.to_string(), content, updated_at, format: SETTINGS_BLOB_FORMAT.to_string(), base_updated_at })
}

/// The same payload as it was written before the settings became one versioned document. A blob an
/// account already holds is still in this shape, so a download after the upgrade restores the
/// player's preferences instead of resetting them.
#[derive(Default, Deserialize)]
#[serde(default)]
struct LegacySyncPayload {
    settings: LegacyV0,
    keyconfig: KeyConfig,
}

/// Reads only the schema version out of the settings half of a blob, the same way the
/// configuration loader probes a file before deciding how to parse it.
#[derive(Default, Deserialize)]
#[serde(default)]
struct BlobSchemaProbe {
    settings: SettingsSchemaProbe,
}

#[derive(Deserialize)]
#[serde(default)]
struct SettingsSchemaProbe {
    schema_version: u32,
}

/// Reads whether the settings half of a blob says anything of the sets of play settings. A build from
/// before there were sets says nothing, and its copy must not be read as a player with none.
#[derive(Default, Deserialize)]
#[serde(default)]
struct PresetsBlobProbe {
    settings: PresetsProbe,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct PresetsProbe {
    presets: Stated,
}

/// Whether a field was there, whatever it held.
#[derive(Default)]
struct Stated(bool);

impl<'de> Deserialize<'de> for Stated {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Stated, D::Error> {
        serde::de::IgnoredAny::deserialize(deserializer).map(|_| Stated(true))
    }
}

/// Whether the copy in `blob` says which sets of play settings the player has.
pub(crate) fn blob_states_presets(blob: &SettingsBlob) -> bool {
    ron::from_str::<PresetsBlobProbe>(&blob.content).is_ok_and(|probe| probe.settings.presets.0)
}

/// Reads the one JUDGE WIDTH percentage a schema-1 blob held out of the settings half, so the same
/// migration the file loader runs can be applied to a blob. Without it serde would drop the field it
/// no longer knows and the download would silently reset the width to 100%.
#[derive(Default, Deserialize)]
#[serde(default)]
struct SingleJudgeWidthBlobProbe {
    settings: SingleJudgeWidthSettings,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SingleJudgeWidthSettings {
    judge: SingleJudgeWidthGroup,
}

#[derive(Deserialize)]
#[serde(default)]
struct SingleJudgeWidthGroup {
    judge_rate: i32,
}

impl Default for SingleJudgeWidthGroup {
    fn default() -> Self {
        SingleJudgeWidthGroup { judge_rate: rbms_config::JUDGE_RATE_DEFAULT_PERCENT }
    }
}

impl Default for SettingsSchemaProbe {
    fn default() -> Self {
        SettingsSchemaProbe { schema_version: LEGACY_SCHEMA_VERSION }
    }
}

/// Reported for a blob a newer build wrote. The blob is left on the server and nothing local is
/// touched, the same way the configuration loader refuses a file from a newer schema.
pub(crate) const SETTINGS_BLOB_TOO_NEW: &str = "settings blob is from a newer build";

/// Read a blob fetched with `get_settings` back into a payload, running the same migrations the
/// configuration loader runs on a file: a blob written before the settings were versioned is
/// converted, one old JUDGE WIDTH is spread over every tier, and what a blob kept of the retired
/// skin bundle is dropped. A download is persisted on the current schema straight away, so a step
/// skipped here would never run again for that copy.
///
/// A blob that declares a schema past this build's is an error rather than a downgrade: parsing it
/// as the current schema would drop every field the newer build moved or added, and the caller
/// would then persist that stripped copy locally and upload it over the account's real settings.
pub(crate) fn parse_blob(blob: &SettingsBlob) -> Result<SyncPayload, String> {
    let probe: BlobSchemaProbe = ron::from_str(&blob.content).map_err(|e| e.to_string())?;
    let schema_version = probe.settings.schema_version;
    if schema_version > CURRENT_SCHEMA_VERSION {
        return Err(format!("{SETTINGS_BLOB_TOO_NEW} (schema version {schema_version})"));
    }
    let mut payload = if schema_version == LEGACY_SCHEMA_VERSION {
        let legacy: LegacySyncPayload = ron::from_str(&blob.content).map_err(|e| e.to_string())?;
        SyncPayload { settings: Config::from(legacy.settings), keyconfig: legacy.keyconfig }
    } else {
        ron::from_str::<SyncPayload>(&blob.content).map_err(|e| e.to_string())?
    };
    if schema_version == SINGLE_JUDGE_WIDTH_SCHEMA_VERSION {
        let single: SingleJudgeWidthBlobProbe = ron::from_str(&blob.content).map_err(|e| e.to_string())?;
        payload.settings.judge.spread_uniform_judge_rate(single.settings.judge.judge_rate);
    }
    if schema_version <= BUNDLED_SKIN_SCHEMA_VERSION {
        payload.settings.retire_bundled_skin();
    }
    payload.settings.restore_unchosen_letterbox(schema_version);
    payload.settings.sanitise();
    Ok(payload)
}

/// One finished settings-sync call, as far as the optimistic lock is concerned.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SyncOutcome {
    /// A copy with this `updated_at` was read from the server (a download, or the read-back an
    /// older server still forces after an upload).
    Read(i64),
    /// `PUT` succeeded and reported the `updated_at` it stored. Only a stamp that came from the
    /// server may be carried here; a body-less 204 teaches nothing and must go through
    /// [`SyncOutcome::Read`] once the read-back lands.
    Uploaded(i64),
    /// `PUT` lost the lock (409).
    Conflict,
    /// The account this lock belonged to is gone.
    SignedOut,
}

/// The `base_updated_at` the next conditional upload will send.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) struct SyncLock {
    base_updated_at: Option<i64>,
}

impl SyncLock {
    /// The lock to send with the next upload; `None` overwrites the server unconditionally, which
    /// is what a first upload does.
    pub(crate) fn base(self) -> Option<i64> {
        self.base_updated_at
    }

    /// Move the lock in response to one finished call.
    ///
    /// A conflict deliberately does **not** adopt the server copy's stamp. Adopting it would make
    /// the very next upload succeed and overwrite the newer server settings the conflict message
    /// just told the user to download first; leaving the stale lock in place makes the retry
    /// conflict again until a real download resolves it.
    pub(crate) fn apply(&mut self, outcome: SyncOutcome) {
        match outcome {
            SyncOutcome::Read(updated_at) | SyncOutcome::Uploaded(updated_at) => self.base_updated_at = Some(updated_at),
            SyncOutcome::Conflict => {}
            SyncOutcome::SignedOut => self.base_updated_at = None,
        }
    }
}

/// How one finished `put_settings` moves the lock: `Some(outcome)` when the server reported the
/// stamp it stored, `None` when it answered `204 No Content` and the caller must read the row back
/// instead. The echo the client would otherwise adopt is a guess — the server writes its own clock
/// — and adopting a guess would let the next upload overwrite a copy it never saw.
pub(crate) fn upload_outcome(stored: SettingsPutResult) -> Option<SyncOutcome> {
    stored.from_server.then_some(SyncOutcome::Uploaded(stored.updated_at))
}

/// The server's copy carried by a lost optimistic lock, so the client can show or apply it without
/// a second round trip.
pub(crate) fn conflict_server_copy(error: &IrError) -> Option<&SettingsBlob> {
    match error {
        IrError::SettingsConflict(conflict) => conflict.server.as_ref(),
        _ => None,
    }
}

/// Status-line text for a failed sync call, in the language the screens are drawn in. A lost lock
/// gets the fixed instruction; anything else reports the error itself.
pub(crate) fn sync_error_message(error: &IrError) -> String {
    match error {
        IrError::SettingsConflict(_) => installed(StatusText::SettingsConflict).to_string(),
        other => crate::ir_outcome::short_error(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rbms_config::{JUDGE_WIDTH_TIER_COUNT, TableSource, UNCHOSEN_LETTERBOX_SCHEMA_VERSION};
    use rbms_ir::SettingsConflict;
    use rbms_judge::GaugeKind;

    use crate::text::settings::InstalledLanguage;
    use crate::{SKIN_TYPE_MUSIC_SELECT, SKIN_TYPE_RESULT};

    /// The folder this machine looks for skin documents in, and a document it found there.
    const LOCAL_SKIN_FOLDER: &str = "/local/skins";
    const LOCAL_DOCUMENT: &str = "/local/skins/mine/select.luaskin";

    /// The same two paths on the machine that uploaded the account's copy.
    const REMOTE_SKIN_FOLDER: &str = "/their/skins";
    const REMOTE_DOCUMENT: &str = "/their/skins/theirs/select.luaskin";

    /// The system sound folder picked on this machine, and the one picked on the machine that
    /// uploaded the account's copy.
    const LOCAL_SOUND_FOLDER: &str = "/local/sounds";
    const REMOTE_SOUND_FOLDER: &str = "/their/sounds";

    /// The download folder picked on this machine, and the one picked on the machine that uploaded
    /// the account's copy.
    const LOCAL_DOWNLOAD_FOLDER: &str = "/local/downloads";
    const REMOTE_DOWNLOAD_FOLDER: &str = "/their/downloads";

    /// The option id this machine chose for [`STORED_PROPERTY`] in a document of its own.
    const LOCAL_PROPERTY_OPTION: i32 = 912;

    fn local_settings() -> Config {
        let mut c = Config::default();
        c.play.hispeed = 4.5;
        c.play.gauge = GaugeKind::Hard;
        c.judge.judge_rate_key = [90; JUDGE_WIDTH_TIER_COUNT];
        c.network.ir_token = Some("secret-token".into());
        c.network.ir_login_id = Some("dj".into());
        c.network.ir_email = Some("dj@example.test".into());
        c.network.player_id = "dj".into();
        c.network.server_url = Some("https://ir.example/api".into());
        c.library.songs_folder = Some("/local/songs".into());
        c.library.folders = vec!["/local/songs".into()];
        c.library.tables = vec![TableSource { name: "mine".into(), location: "/local/table.json".into(), group: String::new() }];
        c.library.seeded_default_tables = vec![rbms_config::INSANE_TABLE_ID.into()];
        c.display.font_path = Some("/local/font.ttf".into());
        c.audio.sound_folder = Some(LOCAL_SOUND_FOLDER.into());
        c.skin.pack = Some("/local/skins/pack".into());
        c.skin.folder = Some(LOCAL_SKIN_FOLDER.into());
        c.skin.screen = SKIN_TYPE_RESULT;
        c.skin.select(SKIN_TYPE_MUSIC_SELECT, Some(LOCAL_DOCUMENT.into()));
        c.skin.customise(LOCAL_DOCUMENT).properties.insert(STORED_PROPERTY.into(), LOCAL_PROPERTY_OPTION);
        c
    }

    /// The settings another machine uploaded before the skin menu was kept local, as an account may
    /// still hold them: its own skin folder, a document chosen for two screens, and choices stored
    /// under those documents' paths.
    fn remote_skin_settings() -> Config {
        let mut c = Config::default();
        c.skin.pack = Some("/their/skins/pack".into());
        c.skin.folder = Some(REMOTE_SKIN_FOLDER.into());
        c.skin.screen = SKIN_TYPE_MUSIC_SELECT;
        c.skin.select(SKIN_TYPE_MUSIC_SELECT, Some(REMOTE_DOCUMENT.into()));
        c.skin.select(SKIN_TYPE_RESULT, Some(REMOTE_DOCUMENT.into()));
        c.skin.customise(REMOTE_DOCUMENT).properties.insert(STORED_PROPERTY.into(), STORED_PROPERTY_OPTION);
        c
    }

    fn payload_of(settings: Config) -> SyncPayload {
        SyncPayload { settings, keyconfig: KeyConfig::default() }
    }

    #[test]
    fn a_blob_round_trips_through_serialisation() {
        let payload = payload_of(local_settings());
        let blob = build_blob(&payload, 1_700, None).unwrap();
        assert_eq!(blob.name, SETTINGS_BLOB_NAME);
        assert_eq!(blob.format, SETTINGS_BLOB_FORMAT);
        assert_eq!(blob.updated_at, 1_700);
        assert_eq!(blob.base_updated_at, None, "a first upload overwrites unconditionally");

        let back = parse_blob(&blob).unwrap();
        assert!((back.settings.play.hispeed - 4.5).abs() < 1e-9);
        assert_eq!(back.settings.judge.judge_rate_key, [90; JUDGE_WIDTH_TIER_COUNT]);
        assert_eq!(back.keyconfig.lanes.len(), KeyConfig::default().lanes.len(), "the key config rides along");
    }

    #[test]
    fn an_upload_never_carries_the_credential_or_a_machine_path() {
        let sanitised = sanitise_for_upload(&local_settings());
        assert_eq!(sanitised.network.ir_token, None, "the bearer token never leaves the machine");
        assert_eq!(sanitised.network.ir_login_id, None);
        assert_eq!(sanitised.network.ir_email, None);
        assert_eq!(sanitised.network.server_url, None);
        assert_eq!(sanitised.library.songs_folder, None);
        assert!(sanitised.library.folders.is_empty(), "the song folders are this machine's paths");
        assert!(sanitised.library.tables.is_empty());
        assert!(sanitised.library.seeded_default_tables.is_empty(), "the tables given on this machine go with its table list");
        assert_eq!(sanitised.display.font_path, None);
        assert_eq!(sanitised.audio.sound_folder, None, "the system sound folder is a folder on this machine's disk");
        assert_eq!(sanitised.skin.pack, None, "the skin pack is a folder on this machine's disk");
        assert_eq!(sanitised.skin.folder, None, "the skin folder is a folder on this machine's disk");
        assert_eq!(sanitised.skin.document(SKIN_TYPE_MUSIC_SELECT), None, "a screen's document is a path on this machine's disk");
        assert_eq!(sanitised.skin.customisation(LOCAL_DOCUMENT), None, "the choices made in a document are stored under its path");
        assert_eq!(sanitised.skin, rbms_config::SkinOptions::default(), "nothing the skin menu stores goes up");
        assert_eq!(sanitised.network.player_id, Config::default().network.player_id);
        assert!((sanitised.play.hispeed - 4.5).abs() < 1e-9, "the play preferences do go up");
        assert_eq!(sanitised.judge.judge_rate_key, [90; JUDGE_WIDTH_TIER_COUNT]);

        let blob = build_blob(&payload_of(sanitised), 1, None).unwrap();
        assert!(!blob.content.contains("secret-token"), "the serialised blob cannot leak the token");
        assert!(!blob.content.contains("/local/songs"), "the serialised blob cannot leak a local path");
        assert!(!blob.content.contains("/local/table.json"));
        assert!(!blob.content.contains("/local/skins/pack"), "the serialised blob cannot leak the skin pack folder");
        assert!(!blob.content.contains(LOCAL_SKIN_FOLDER), "the serialised blob cannot leak the skin folder or a document under it");
        assert!(!blob.content.contains(LOCAL_SOUND_FOLDER), "the serialised blob cannot leak the system sound folder");
    }

    /// The extra server profiles a machine holds, each with the token issued by its server.
    const PROFILE_TOKEN: &str = "profile-secret-token";
    const OTHER_MACHINE_PROFILE_TOKEN: &str = "other-machine-profile-token";

    fn profile(name: &str, base_url: &str, token: &str) -> rbms_config::IrProfile {
        rbms_config::IrProfile { name: name.into(), base_url: base_url.into(), token: Some(token.into()), enabled: true }
    }

    #[test]
    fn the_extra_profile_tokens_never_leave_the_machine() {
        let mut local = local_settings();
        local.network.ir_profiles = vec![profile("EXTRA", "https://extra.example/api", PROFILE_TOKEN)];

        let sanitised = sanitise_for_upload(&local);
        assert!(sanitised.network.ir_profiles.is_empty(), "the extra servers are this machine's connections");

        let blob = build_blob(&payload_of(sanitised), 1, None).unwrap();
        assert!(!blob.content.contains(PROFILE_TOKEN), "the serialised blob leaked the token of an extra server");
        assert!(!blob.content.contains("extra.example"), "the serialised blob names the extra server");
        assert!(!blob.content.contains("secret-token"), "the serialised blob leaked the token of the main server");
    }

    /// Words that name a credential in a field of the configuration, and the fields that carry one
    /// today: the main server's token, the token of each extra profile and the Bokutachi key. A field this build gains
    /// that names a credential fails the test below until `keep_local` keeps it off the wire.
    const CREDENTIAL_WORDS: [&str; 3] = ["token", "secret", "password"];
    const CREDENTIAL_FIELDS_KEPT_LOCAL: [&str; 3] = ["bokutachi_token", "ir_token", "token"];

    #[test]
    fn a_field_of_the_configuration_that_names_a_credential_is_one_the_upload_blanks() {
        let mut config = Config::default();
        config.network.ir_profiles.push(rbms_config::IrProfile::default());
        let text = ron::ser::to_string_pretty(&config, ron::ser::PrettyConfig::default()).unwrap();
        let mut fields: Vec<&str> = text
            .lines()
            .filter_map(|line| line.trim().split_once(':').map(|(name, _)| name.trim()))
            .filter(|name| CREDENTIAL_WORDS.iter().any(|word| name.contains(word)))
            .collect();
        fields.sort_unstable();
        fields.dedup();
        assert_eq!(fields, CREDENTIAL_FIELDS_KEPT_LOCAL, "a new credential field must be added to `keep_local` and to this list");
    }

    /// Words that name a place on this machine's disk in a field of the configuration, and the fields
    /// that carry one today (`ir_profiles` only by the letters of "profiles"). Every one of them is
    /// kept on this machine by `keep_local`, either alone or with the list or section it sits in (the
    /// table list, the skin menu). A field this build gains that names a place on
    /// disk fails the test below until `keep_local` keeps it and it is added to this list.
    const PATH_WORDS: [&str; 5] = ["folder", "path", "dir", "location", "file"];
    const PATH_FIELDS_KEPT_LOCAL: [&str; 8] = ["download_folder", "folder", "folders", "font_path", "ir_profiles", "location", "songs_folder", "sound_folder"];

    #[test]
    fn a_field_of_the_configuration_that_names_a_place_on_disk_is_one_the_upload_blanks() {
        let mut config = Config::default();
        config.library.tables.push(TableSource { name: String::new(), location: String::new(), group: String::new() });
        config.network.ir_profiles.push(rbms_config::IrProfile::default());
        let text = ron::ser::to_string_pretty(&config, ron::ser::PrettyConfig::default()).unwrap();
        let mut fields: Vec<&str> = text
            .lines()
            .filter_map(|line| line.trim().split_once(':').map(|(name, _)| name.trim()))
            .filter(|name| PATH_WORDS.iter().any(|word| name.contains(word)))
            .collect();
        fields.sort_unstable();
        fields.dedup();
        assert_eq!(fields, PATH_FIELDS_KEPT_LOCAL, "a new field naming a place on disk must be added to `keep_local` and to this list");
    }

    #[test]
    fn the_download_folder_stays_on_this_machine() {
        let mut local = local_settings();
        local.library.download_folder = Some(LOCAL_DOWNLOAD_FOLDER.into());
        assert_eq!(sanitise_for_upload(&local).library.download_folder, None, "the download folder is a folder on this machine's disk");
        let sent = build_blob(&payload_of(sanitise_for_upload(&local)), 1_000, None).unwrap();
        assert!(!sent.content.contains(LOCAL_DOWNLOAD_FOLDER), "the download folder reached the blob");

        let mut remote = Config::default();
        remote.library.download_folder = Some(REMOTE_DOWNLOAD_FOLDER.into());
        remote.library.show_missing_charts = false;
        let merged = merge_downloaded(&local, remote.clone());
        assert_eq!(merged.library.download_folder.as_deref(), Some(LOCAL_DOWNLOAD_FOLDER), "a downloaded download folder replaced this machine's");
        assert!(!merged.library.show_missing_charts, "whether missing charts are listed is a preference and comes down with the rest");
        let fresh_machine = merge_downloaded(&Config::default(), remote);
        assert_eq!(fresh_machine.library.download_folder, None, "a machine with no download folder took another machine's");
    }

    #[test]
    fn a_download_keeps_the_extra_profiles_and_their_tokens_this_machine_holds() {
        let mut local = local_settings();
        local.network.ir_profiles = vec![profile("EXTRA", "https://extra.example/api", PROFILE_TOKEN)];
        let mut remote = Config::default();
        remote.network.ir_profiles =
            vec![profile("EXTRA", "https://extra.example/api", OTHER_MACHINE_PROFILE_TOKEN), profile("THEIRS", "https://theirs.example/api", "x")];

        let merged = merge_downloaded(&local, remote);
        assert_eq!(merged.network.ir_profiles, local.network.ir_profiles, "a download replaced the profiles held here");
        assert_eq!(merged.network.ir_profiles[0].token.as_deref(), Some(PROFILE_TOKEN));
    }

    #[test]
    fn a_blob_an_account_already_holds_with_a_profile_token_does_not_bring_it_down_and_is_not_sent_back() {
        let mut uploaded_before_the_fix = Config::default();
        uploaded_before_the_fix.network.ir_profiles = vec![profile("EXTRA", "https://extra.example/api", OTHER_MACHINE_PROFILE_TOKEN)];
        let held = build_blob(&payload_of(uploaded_before_the_fix), 1_000, None).unwrap();
        assert!(held.content.contains(OTHER_MACHINE_PROFILE_TOKEN), "the fixture is a blob that still carries a profile token");

        let local = local_settings();
        let merged = merge_downloaded(&local, parse_blob(&held).expect("a current blob parses").settings);
        assert!(merged.network.ir_profiles.is_empty(), "a token another machine uploaded came down");

        let next = build_blob(&payload_of(sanitise_for_upload(&merged)), 2_000, Some(1_000)).unwrap();
        assert!(!next.content.contains(OTHER_MACHINE_PROFILE_TOKEN), "the next upload carries the old token again");
    }

    #[test]
    fn a_download_applies_preferences_but_keeps_this_machine_session_and_paths() {
        let local = local_settings();
        let mut remote = Config::default();
        remote.play.hispeed = 1.25;
        remote.play.gauge = GaugeKind::Easy;
        remote.network.ir_token = Some("someone-elses-token".into());
        remote.network.player_id = "otherdj".into();
        remote.network.server_url = Some("https://elsewhere/api".into());
        remote.library.songs_folder = Some("/their/songs".into());
        remote.library.folders = vec!["/their/songs".into()];
        remote.library.tables = vec![TableSource { name: "theirs".into(), location: "/their/table.json".into(), group: String::new() }];
        remote.display.font_path = Some("/their/font.ttf".into());
        remote.audio.sound_folder = Some(REMOTE_SOUND_FOLDER.into());
        remote.skin = remote_skin_settings().skin;
        remote.library.seeded_default_tables = vec!["given-elsewhere".into()];
        let fresh_machine = merge_downloaded(&Config::default(), remote.clone());
        assert!(fresh_machine.library.seeded_default_tables.is_empty(), "a machine that has given no table is still due it after a download");

        let merged = merge_downloaded(&local, remote);
        assert_eq!(merged.library.seeded_default_tables, vec![rbms_config::INSANE_TABLE_ID.to_string()], "a download forgot the tables given here");
        assert!((merged.play.hispeed - 1.25).abs() < 1e-9, "preferences come from the server");
        assert_eq!(merged.play.gauge, GaugeKind::Easy);
        assert_eq!(merged.judge.judge_rate_key, Config::default().judge.judge_rate_key);
        assert_eq!(merged.network.ir_token.as_deref(), Some("secret-token"), "a downloaded token is discarded");
        assert_eq!(merged.network.player_id, "dj");
        assert_eq!(merged.network.server_url.as_deref(), Some("https://ir.example/api"));
        assert_eq!(merged.library.songs_folder.as_deref(), Some("/local/songs"));
        assert_eq!(merged.library.folders, vec!["/local/songs".to_string()], "a downloaded folder list does not replace this machine's");
        assert_eq!(merged.library.tables.len(), 1);
        assert_eq!(merged.library.tables[0].location, "/local/table.json");
        assert_eq!(merged.display.font_path.as_deref(), Some("/local/font.ttf"));
        assert_eq!(merged.audio.sound_folder.as_deref(), Some(LOCAL_SOUND_FOLDER), "a downloaded sound folder replaced this machine's");
        let fresh_machine_sounds = merge_downloaded(&Config::default(), {
            let mut theirs = Config::default();
            theirs.audio.sound_folder = Some(REMOTE_SOUND_FOLDER.into());
            theirs
        });
        assert_eq!(fresh_machine_sounds.audio.sound_folder, None, "a machine on the bundled sounds took another machine's folder");
        assert_eq!(merged.skin.pack.as_deref(), Some("/local/skins/pack"), "a downloaded pack folder does not replace this machine's");
        assert_eq!(merged.skin.folder.as_deref(), Some(LOCAL_SKIN_FOLDER), "a downloaded skin folder does not replace this machine's");
        assert_eq!(merged.skin.document(SKIN_TYPE_MUSIC_SELECT), Some(LOCAL_DOCUMENT), "a screen was pointed at another machine's file");
        assert_eq!(merged.skin.document(SKIN_TYPE_RESULT), None, "a screen this machine leaves to its pack took another machine's document");
        assert_eq!(merged.skin.user_config(LOCAL_DOCUMENT).properties.get(STORED_PROPERTY), Some(&LOCAL_PROPERTY_OPTION));
        assert_eq!(merged.skin.customisation(REMOTE_DOCUMENT), None, "choices came down for a document that is not on this machine");
        assert_eq!(merged.skin, local.skin, "the skin menu is this machine's as a whole");
    }

    #[test]
    fn a_download_onto_a_machine_without_a_pack_does_not_bring_one() {
        let mut remote = Config::default();
        remote.skin.pack = Some("/their/skins/pack".into());
        let merged = merge_downloaded(&Config::default(), remote);
        assert_eq!(merged.skin.pack, None, "another machine's pack folder was adopted");
    }

    /// A fresh install signing in to an account another machine filled in: every screen stays on
    /// the skin this machine installed, rather than being pointed at files that are not here.
    #[test]
    fn a_download_onto_a_fresh_machine_brings_no_skin_choices() {
        let merged = merge_downloaded(&Config::default(), remote_skin_settings());
        assert_eq!(merged.skin, rbms_config::SkinOptions::default(), "another machine's skin choices were adopted");
    }

    /// The copy an account already holds was uploaded while the document paths still went up. It
    /// comes down through the same route every blob does, and this machine's choices are what is
    /// left standing; the next upload then replaces the stored paths with nothing.
    #[test]
    fn skin_paths_an_account_already_holds_do_not_reach_this_machine_and_are_not_sent_back() {
        let held = build_blob(&payload_of(remote_skin_settings()), 1_000, None).unwrap();
        assert!(held.content.contains(REMOTE_DOCUMENT), "the fixture is a blob that still carries a document path");
        let downloaded = parse_blob(&held).expect("a blob at the current schema parses").settings;
        assert_eq!(downloaded.skin.document(SKIN_TYPE_RESULT), Some(REMOTE_DOCUMENT), "the blob is read as it was written");

        let local = local_settings();
        let merged = merge_downloaded(&local, downloaded);
        assert_eq!(merged.skin, local.skin, "a path another machine uploaded replaced this machine's");

        let next = build_blob(&payload_of(sanitise_for_upload(&merged)), 2_000, Some(1_000)).unwrap();
        assert!(!next.content.contains(REMOTE_DOCUMENT), "the other machine's path was uploaded again");
        assert!(!next.content.contains(LOCAL_DOCUMENT), "this machine's path was uploaded");
        assert_eq!(parse_blob(&next).expect("the next upload parses").settings.skin, rbms_config::SkinOptions::default());
    }

    #[test]
    fn an_upload_after_a_download_carries_the_optimistic_lock() {
        let blob = build_blob(&payload_of(Config::default()), 2_000, Some(1_900)).unwrap();
        assert_eq!(blob.base_updated_at, Some(1_900));
        assert_eq!(blob.updated_at, 2_000);
    }

    /// An upload is the same text on every platform: RON's own default breaks lines with CRLF on
    /// Windows, which made the blob a Windows machine sent differ from the one macOS sent.
    #[test]
    fn an_uploaded_blob_breaks_its_lines_the_same_way_on_every_platform() {
        let blob = build_blob(&payload_of(Config::default()), 2_000, None).unwrap();
        assert!(blob.content.contains(BLOB_NEW_LINE), "the blob is written over several lines");
        assert!(!blob.content.contains('\r'), "the blob carries a carriage return");
        assert_eq!(parse_blob(&blob).expect("the blob parses back").settings, Config::default());
    }

    #[test]
    fn a_lost_lock_reports_the_fixed_instruction_and_hands_back_the_server_copy() {
        let server = SettingsBlob {
            name: SETTINGS_BLOB_NAME.into(),
            content: ron::ser::to_string(&payload_of(Config { play: rbms_config::PlayOptions { hispeed: 7.0, ..Default::default() }, ..Config::default() }))
                .unwrap(),
            updated_at: 2_500,
            format: SETTINGS_BLOB_FORMAT.into(),
            base_updated_at: None,
        };
        let error = IrError::SettingsConflict(Box::new(SettingsConflict { conflict: true, server: Some(server) }));

        assert_eq!(sync_error_message(&error), SYNC_CONFLICT_MESSAGE);
        let copy = conflict_server_copy(&error).expect("the 409 body carries the server copy");
        assert_eq!(copy.updated_at, 2_500);
        let payload = parse_blob(copy).expect("the server copy parses without a second round trip");
        assert!((payload.settings.play.hispeed - 7.0).abs() < 1e-9);
    }

    #[test]
    fn a_conflict_without_a_body_still_reports_the_instruction() {
        let error = IrError::SettingsConflict(Box::<SettingsConflict>::default());
        assert_eq!(sync_error_message(&error), SYNC_CONFLICT_MESSAGE);
        assert!(conflict_server_copy(&error).is_none());
    }

    #[test]
    fn the_instruction_after_a_lost_lock_is_written_in_the_language_of_the_screens() {
        let error = IrError::SettingsConflict(Box::<SettingsConflict>::default());
        let _korean = InstalledLanguage::new(rbms_model::Language::Korean);
        assert_eq!(sync_error_message(&error), "충돌: 서버 쪽이 더 최신입니다. 먼저 다운로드해 주세요");
        let other = IrError::Unauthorized("sign in first".into());
        assert!(sync_error_message(&other).contains("sign in first"), "the text of another failure is the server's own");
    }

    #[test]
    fn other_failures_report_themselves_rather_than_the_conflict_instruction() {
        let error = IrError::Unauthorized("sign in first".into());
        let message = sync_error_message(&error);
        assert_ne!(message, SYNC_CONFLICT_MESSAGE);
        assert!(message.contains("sign in first"), "{message}");
        assert!(conflict_server_copy(&error).is_none());
    }

    #[test]
    fn a_malformed_blob_is_an_error_not_a_panic() {
        let blob = SettingsBlob { name: SETTINGS_BLOB_NAME.into(), content: ">>> not ron <<<".into(), ..Default::default() };
        assert!(parse_blob(&blob).is_err());
    }

    #[test]
    fn a_blob_written_before_the_settings_were_versioned_still_restores_the_preferences() {
        let legacy = r#"(settings: (hispeed: 3.0, gauge: "hard", judge_rate: 120, preview: false, rivals: ["friend"]))"#;
        let blob = SettingsBlob { name: SETTINGS_BLOB_NAME.into(), content: legacy.into(), ..Default::default() };
        let payload = parse_blob(&blob).expect("a pre-schema blob is migrated, not discarded");
        assert!((payload.settings.play.hispeed - 3.0).abs() < 1e-9);
        assert_eq!(payload.settings.play.gauge, GaugeKind::Hard);
        assert_eq!(payload.settings.judge.judge_rate_key, [120; JUDGE_WIDTH_TIER_COUNT], "the one width the flat blob held covers every tier");
        assert!(!payload.settings.library.preview);
        assert_eq!(payload.settings.network.rivals, vec!["friend".to_string()]);
        assert_eq!(payload.settings.schema_version, rbms_config::CURRENT_SCHEMA_VERSION);
        assert_eq!(payload.keyconfig.lanes.len(), KeyConfig::default().lanes.len(), "the key config half still defaults");
    }

    #[test]
    fn a_blob_with_the_one_old_judge_width_spreads_it_over_every_tier() {
        let single = format!("(settings: (schema_version: {SINGLE_JUDGE_WIDTH_SCHEMA_VERSION}, play: (hispeed: 3.0), judge: (judge_rate: 80)))");
        let blob = SettingsBlob { name: SETTINGS_BLOB_NAME.into(), content: single, ..Default::default() };
        let payload = parse_blob(&blob).expect("a schema-1 blob is migrated, not read as the current schema");
        assert_eq!(payload.settings.judge.judge_rate_key, [80; JUDGE_WIDTH_TIER_COUNT], "downloading must not reset the width the account holds");
        assert_eq!(payload.settings.judge.judge_rate_scratch, [80; JUDGE_WIDTH_TIER_COUNT]);
        assert!((payload.settings.play.hispeed - 3.0).abs() < 1e-9, "the rest of the blob still loads");
    }

    #[test]
    fn a_blob_from_a_schema_that_never_let_the_player_choose_turns_the_letterbox_on_and_a_current_one_keeps_its_own() {
        for stated in ["false", "true"] {
            let older = format!("(settings: (schema_version: {UNCHOSEN_LETTERBOX_SCHEMA_VERSION}, display: (letterbox: {stated})))");
            let blob = SettingsBlob { name: SETTINGS_BLOB_NAME.into(), content: older, ..Default::default() };
            assert!(parse_blob(&blob).expect("an older blob migrates").settings.display.letterbox, "an older blob stating {stated} stayed off");
        }
        let current = format!("(settings: (schema_version: {CURRENT_SCHEMA_VERSION}, display: (letterbox: false)))");
        let blob = SettingsBlob { name: SETTINGS_BLOB_NAME.into(), content: current, ..Default::default() };
        assert!(!parse_blob(&blob).expect("a current blob parses").settings.display.letterbox, "a choice stored under the current schema was overridden");
    }

    #[test]
    fn a_blob_at_the_current_schema_keeps_its_own_per_tier_widths() {
        let current = format!("(settings: (schema_version: {CURRENT_SCHEMA_VERSION}, judge: (judge_rate_key: (95, 90, 85))))");
        let blob = SettingsBlob { name: SETTINGS_BLOB_NAME.into(), content: current, ..Default::default() };
        let payload = parse_blob(&blob).expect("a current blob needs no migration");
        assert_eq!(payload.settings.judge.judge_rate_key, [95, 90, 85]);
    }

    /// The DISPLAY preset the retired skin bundle was switched on with, as the builds that offered
    /// it uploaded it.
    const RETIRED_BUNDLE_PRESET: &str = "STEEL NEON";

    /// A document of the retired bundle's last generation, below the skin folder a configuration
    /// that names none looks in.
    const RETIRED_BUNDLE_DOCUMENT: &str = "/home/p/.config/rbms/skin/steel-neon-v3/select.json5";

    /// A document of the retired bundle no screen was drawn with, which still had choices stored.
    const RETIRED_BUNDLE_UNSELECTED_DOCUMENT: &str = "/home/p/.config/rbms/skin/steel-neon/decide.json5";

    /// A document the player keeps outside every skin folder.
    const PLAYER_DOCUMENT: &str = "/elsewhere/mine/result.json5";

    /// A customisation property the fixtures store for a document, and the option id chosen for it.
    const STORED_PROPERTY: &str = "BACKGROUND";
    const STORED_PROPERTY_OPTION: i32 = 911;

    /// The settings half of a blob a build that still shipped the bundle uploaded: the bundle's
    /// preset, one screen drawn with a bundle document, one with the player's own, and choices
    /// stored for all three documents.
    fn bundled_skin_settings(schema_version: u32) -> String {
        format!(
            r#"(
                schema_version: {schema_version},
                play: (hispeed: 3.5),
                display: (skin: "{RETIRED_BUNDLE_PRESET}"),
                skin: (
                    selected: {{ {SKIN_TYPE_MUSIC_SELECT}: "{RETIRED_BUNDLE_DOCUMENT}", {SKIN_TYPE_RESULT}: "{PLAYER_DOCUMENT}" }},
                    custom: {{
                        "{RETIRED_BUNDLE_DOCUMENT}": (properties: {{ "{STORED_PROPERTY}": {STORED_PROPERTY_OPTION} }}),
                        "{RETIRED_BUNDLE_UNSELECTED_DOCUMENT}": (properties: {{ "{STORED_PROPERTY}": {STORED_PROPERTY_OPTION} }}),
                        "{PLAYER_DOCUMENT}": (properties: {{ "{STORED_PROPERTY}": {STORED_PROPERTY_OPTION} }}),
                    }},
                    shared: {{ "steel-neon-v3": (properties: {{ "PLAY SIDE": 901 }}) }},
                    default_skin_installed: true,
                ),
            )"#
        )
    }

    fn blob_of_settings(settings: &str) -> SettingsBlob {
        SettingsBlob { name: SETTINGS_BLOB_NAME.into(), content: format!("(settings: {settings})"), ..Default::default() }
    }

    #[test]
    fn a_blob_from_a_build_that_shipped_the_skin_bundle_comes_down_without_it() {
        let blob = blob_of_settings(&bundled_skin_settings(BUNDLED_SKIN_SCHEMA_VERSION));
        let payload = parse_blob(&blob).expect("a schema 2 blob is migrated, not read as the current schema");
        let read = &payload.settings.skin;
        assert_eq!(read.document(SKIN_TYPE_MUSIC_SELECT), None, "a screen is drawn alone by a document written to be layered");
        assert_eq!(read.customisation(RETIRED_BUNDLE_DOCUMENT), None, "choices were kept for a document of the retired bundle");
        assert_eq!(read.customisation(RETIRED_BUNDLE_UNSELECTED_DOCUMENT), None, "choices were kept for a retired document no screen used");
        assert_eq!(read.document(SKIN_TYPE_RESULT), Some(PLAYER_DOCUMENT), "the player's own document was dropped by the migration");
        assert_eq!(read.user_config(PLAYER_DOCUMENT).properties.get(STORED_PROPERTY), Some(&STORED_PROPERTY_OPTION));

        let local = local_settings();
        let merged = merge_downloaded(&local, payload.settings);
        assert_eq!(merged.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(merged.display.skin, rbms_config::DEFAULT_SKIN, "the download brought the retired preset back");
        assert!((merged.play.hispeed - 3.5).abs() < 1e-9, "the rest of the blob still loads");
        assert_eq!(merged.skin, local.skin, "the documents another machine chose replaced this machine's");

        let stored = build_blob(&payload_of(sanitise_for_upload(&merged)), 1, None).unwrap();
        let again = parse_blob(&stored).expect("the copy this build uploads parses").settings;
        assert_eq!(again.display.skin, merged.display.skin);
        assert_eq!(
            again.skin,
            rbms_config::SkinOptions::default(),
            "the next upload carries the retired bundle, or one of this machine's skin paths, to the account"
        );
    }

    #[test]
    fn the_retired_preset_is_dropped_from_a_blob_of_every_older_schema() {
        for version in [SINGLE_JUDGE_WIDTH_SCHEMA_VERSION, BUNDLED_SKIN_SCHEMA_VERSION] {
            let payload = parse_blob(&blob_of_settings(&bundled_skin_settings(version))).expect("an older blob is migrated");
            assert_eq!(payload.settings.display.skin, rbms_config::DEFAULT_SKIN, "schema {version} kept the retired preset");
            assert_eq!(payload.settings.skin.document(SKIN_TYPE_MUSIC_SELECT), None, "schema {version} kept a retired document");
        }
        let flat = blob_of_settings(&format!(r#"(hispeed: 3.0, skin: "{RETIRED_BUNDLE_PRESET}")"#));
        let payload = parse_blob(&flat).expect("a pre-schema blob is migrated");
        assert_eq!(payload.settings.display.skin, rbms_config::DEFAULT_SKIN, "the flat schema kept the retired preset");
        assert!((payload.settings.play.hispeed - 3.0).abs() < 1e-9, "the rest of the flat blob still loads");
    }

    #[test]
    fn a_blob_at_the_current_schema_keeps_the_documents_it_selects() {
        let blob = blob_of_settings(&bundled_skin_settings(CURRENT_SCHEMA_VERSION));
        let payload = parse_blob(&blob).expect("a current blob needs no migration");
        assert_eq!(payload.settings.skin.document(SKIN_TYPE_MUSIC_SELECT), Some(RETIRED_BUNDLE_DOCUMENT), "the retirement ran on a blob this build wrote");
        assert_eq!(payload.settings.skin.document(SKIN_TYPE_RESULT), Some(PLAYER_DOCUMENT));
    }

    #[test]
    fn a_blob_from_a_newer_build_is_refused_rather_than_read_as_this_schema() {
        let newer = format!("(settings: (schema_version: {}, play: (hispeed: 6.0)))", CURRENT_SCHEMA_VERSION + 1);
        let blob = SettingsBlob { name: SETTINGS_BLOB_NAME.into(), content: newer, ..Default::default() };
        let error = match parse_blob(&blob) {
            Ok(_) => panic!("reading it as this schema would strip every field the newer build added"),
            Err(e) => e,
        };
        assert!(error.contains(SETTINGS_BLOB_TOO_NEW), "{error}");
        assert!(error.contains(&(CURRENT_SCHEMA_VERSION + 1).to_string()), "the refusal names the schema it saw: {error}");
    }

    #[test]
    fn a_blob_missing_the_keyconfig_half_still_loads() {
        let blob =
            SettingsBlob { name: SETTINGS_BLOB_NAME.into(), content: "(settings: (schema_version: 1, play: (hispeed: 6.0)))".into(), ..Default::default() };
        let payload = parse_blob(&blob).expect("serde defaults fill the missing half");
        assert!((payload.settings.play.hispeed - 6.0).abs() < 1e-9);
        assert_eq!(payload.keyconfig.lanes.len(), KeyConfig::default().lanes.len());
    }

    fn conflict_error(server_updated_at: i64) -> IrError {
        let server = SettingsBlob {
            name: SETTINGS_BLOB_NAME.into(),
            content: ron::ser::to_string(&payload_of(Config::default())).unwrap(),
            updated_at: server_updated_at,
            format: SETTINGS_BLOB_FORMAT.into(),
            base_updated_at: None,
        };
        IrError::SettingsConflict(Box::new(SettingsConflict { conflict: true, server: Some(server) }))
    }

    #[test]
    fn a_fresh_lock_uploads_unconditionally() {
        assert_eq!(SyncLock::default().base(), None);
    }

    #[test]
    fn a_read_copy_sets_the_lock_and_a_later_read_replaces_it() {
        let mut lock = SyncLock::default();
        lock.apply(SyncOutcome::Read(1_000));
        assert_eq!(lock.base(), Some(1_000));
        lock.apply(SyncOutcome::Read(2_000));
        assert_eq!(lock.base(), Some(2_000), "a later read replaces it");
    }

    #[test]
    fn an_upload_that_learned_the_server_stamp_moves_the_lock_without_a_read_back() {
        let outcome = upload_outcome(SettingsPutResult { updated_at: 2_200, from_server: true });
        assert_eq!(outcome, Some(SyncOutcome::Uploaded(2_200)));
    }

    #[test]
    fn a_body_less_upload_leaves_the_lock_to_the_read_back() {
        let outcome = upload_outcome(SettingsPutResult { updated_at: 2_200, from_server: false });
        assert_eq!(outcome, None, "the echoed stamp is a guess; adopting it could clobber the server copy");
    }

    #[test]
    fn an_upload_adopts_the_stamp_the_server_reported() {
        let mut lock = SyncLock::default();
        lock.apply(SyncOutcome::Read(1_000));
        lock.apply(SyncOutcome::Uploaded(1_200));
        assert_eq!(lock.base(), Some(1_200), "the PUT body carries the stored stamp, so no read-back is needed");

        let next = build_blob(&payload_of(Config::default()), 1_300, lock.base()).unwrap();
        assert_eq!(next.base_updated_at, Some(1_200), "the second save of a session no longer conflicts");
    }

    #[test]
    fn a_204_upload_teaches_the_lock_nothing_until_the_read_back_lands() {
        let mut lock = SyncLock::default();
        lock.apply(SyncOutcome::Read(1_000));
        if let Some(outcome) = upload_outcome(SettingsPutResult { updated_at: 1_400, from_server: false }) {
            lock.apply(outcome);
        }
        assert_eq!(lock.base(), Some(1_000), "an older server ignored the client stamp, so the old base is all we know");
        lock.apply(SyncOutcome::Read(1_500));
        assert_eq!(lock.base(), Some(1_500), "the read-back is what refreshes it");
    }

    #[test]
    fn a_conflict_never_advances_the_lock_to_the_server_copy() {
        let mut lock = SyncLock::default();
        lock.apply(SyncOutcome::Read(1_000));
        let error = conflict_error(2_500);
        assert_eq!(conflict_server_copy(&error).map(|copy| copy.updated_at), Some(2_500));

        lock.apply(SyncOutcome::Conflict);
        assert_eq!(lock.base(), Some(1_000), "adopting 2500 would let the next upload clobber the newer server copy");

        let retry = build_blob(&payload_of(Config::default()), 3_000, lock.base()).unwrap();
        assert_eq!(retry.base_updated_at, Some(1_000), "the retry conflicts again instead of overwriting");
    }

    #[test]
    fn signing_out_clears_the_lock_so_the_next_account_starts_clean() {
        let mut lock = SyncLock::default();
        lock.apply(SyncOutcome::Read(1_000));
        lock.apply(SyncOutcome::SignedOut);
        assert_eq!(lock.base(), None);
    }
}
