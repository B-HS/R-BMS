//! The rows of the skin menu: the documents found on disk, the one each screen is drawn with, and the
//! customisation rows the chosen document declares.
//!
//! A document declares its own rows — a list of named options, a file slot filled from a wildcard,
//! a nudge applied to one destination — so the skin menu cannot be a fixed table the way a tab of the
//! settings screen is. The six rows that are always there (the pack folder, the screen, the document, what
//! loaded, reload and reset) stay in `rbms_config::SETTINGS` with the settings screen's own; the rows
//! below them are built here from the chosen document's header and are addressed by [`SkinRow`].
//!
//! Only the header is read to build the rows, which is one parse and one directory scan per
//! document rather than a whole load; the whole document is read when the player asks for it, or
//! when a choice that changes what is drawn moves. A Lua skin's header is a program run in an
//! interpreter of its own with no game behind it (`load_lua_header`), so what it answered is kept
//! against the file's modification time and the folder can be walked again without running it.
//!
//! Documents come from two places. The skin folder is walked a few directories deep and offers
//! everything in it to the SKIN row. A skin pack is one folder holding a document for each screen:
//! naming one -- on the PACK FOLDER row, or for one run with [`SKIN_PACK_ENV`] -- gives every screen
//! the player has not chosen a document for by hand the pack's document that declares it.
//!
//! One pack is in effect at a time ([`pack_in_effect`]): the one the run was started with, else the
//! one the row names, else the player's own default pack, which every run installs beside the
//! settings file. A screen the pack in effect has no document for is drawn by its built-in layout;
//! the default pack does not fill in for a pack the player chose.
//!
//! A document is read whole in one of two ways. One that is only data is read the moment it is
//! asked for. A Lua skin builds its screen by reading the game while it runs (`load_lua_skin`), so
//! it waits until the screen it draws is on its first frame and is read against that screen's own
//! state; the library holds the request until then.
//!
//! A pack may come with adjustments of its own ([`adjustments`]): the choices somebody made in its
//! documents before exporting it ([`export`]). They are read with the pack and laid under what the
//! player stored for the same documents ([`SkinLibrary::customisation`]), so a row the player has
//! not touched stands where the pack put it, and one the player moved stands where the player put
//! it. Nothing of the pack's is ever written into the settings file.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rbms_config::{
    ACTION_VALUE, Config, DEFAULT_SKIN_FOLDER, DEFAULT_VALUE, NO_UNIT, NONE_VALUE, NumberSpec, SKIN_SCREEN_LABELS, SkinCustomisation, skin_document_label,
};
use rbms_model::Language;
use rbms_model::translations::Catalog;
use rbms_render::text::language;
use rbms_skin::dst::{SkinColor, SkinOffset};
use rbms_skin::loader::{
    LoadedSkin, ParserKind, SkinHeader, SkinLoadOptions, SkinUserConfig, automatic_offsets, is_lua_skin, is_supported_skin_type, load_header,
    load_skin_with_host, selected_option, skin_type_mode,
};
use rbms_skin::model::{ColorDef, OffsetDef, PlayGroup, PropertyDef};
use rbms_skin::property::{DefaultState, SkinHost};
use rbms_skin::resolve::{CustomFile, RANDOM_SELECTION, plain_path};

use crate::assets::{installed_default_pack, skin_overlay_folder};
use crate::number_row::NumberValue;
use crate::text::menus::skin_info::SkinInfoText;
use crate::text::menus::skin_menu::SkinMenuText;

pub(crate) mod adjustments;
pub(crate) mod export;

use adjustments::{ADJUSTMENTS_FILE, DocumentAdjustments};
use export::{ExportLimits, ExportRequest};

/// Environment variable naming a skin pack folder for this run only. It outranks the pack the
/// settings file names and is never written back to it.
pub(crate) const SKIN_PACK_ENV: &str = "RBMS_SKIN_PACK";

/// The launch option that names a layout for the built-in note field. A run started with it draws
/// its play screens with that field whatever document is chosen for them, and the SKIN row says so
/// with this name.
pub(crate) const LAUNCH_LAYOUT_FLAG: &str = "--skin";

/// How deep under the skin folder documents are looked for: the folder itself, one directory per
/// skin, and one more for the skins that group their variants in a subdirectory.
const SCAN_MAX_DEPTH: usize = 3;

/// How many documents one walk of the skin folder will collect. A folder with more than this is
/// almost certainly the wrong folder, and the row could not be cycled through them anyway.
const SCAN_MAX_DOCUMENTS: usize = 512;

/// How deep a skin pack is looked into: the pack is one folder, and the documents are in it.
const PACK_SCAN_DEPTH: usize = 1;

/// The extensions a skin document is written with: a Lua skin's entry file, then the two dialects
/// of a document, strict parser first.
const DOCUMENT_EXTENSIONS: [&str; 3] = ["luaskin", "json", "json5"];

/// Furthest an offset row moves or resizes a destination along one axis, in the document's own
/// pixels. Wide enough to push an object right off a screen of any size the loader accepts.
const OFFSET_POSITION_LIMIT: f32 = 2000.0;

/// Furthest an offset row turns a destination, in degrees.
const OFFSET_ANGLE_LIMIT: f32 = 360.0;

/// Furthest an offset row shifts a destination's alpha, in the same 0..=255 units the document
/// writes colours in.
const OFFSET_ALPHA_LIMIT: f32 = 255.0;

/// The value an offset row is put back to.
const OFFSET_RESET: f32 = 0.0;

/// An opacity row in percent: the whole alpha range taken away, the opacity an offset of nothing
/// leaves a part at, and the whole alpha range added.
///
/// The row's slider and its arrows run from none of a part to all of it. What is past all of it is
/// an offset that adds alpha, which does nothing to a part its skin already draws whole and is how
/// a skin lights a part it draws with no alpha at all -- a cover over the lanes, a shade over the
/// background -- so the row holds it, a typed figure reaches it, and one a settings file brings is
/// shown for what it is.
const OPACITY_NONE_PERCENT: i32 = 0;
const OPACITY_FULL_PERCENT: i32 = 100;
const OPACITY_MOST_PERCENT: i32 = 200;

/// What an opacity is written with after it.
const OPACITY_UNIT: &str = "%";

/// How an opacity row is counted: in whole percent, from a part that is gone, through the part as
/// its skin draws it, to the part with the whole alpha range added.
const OPACITY_STEPS: NumberSpec = NumberSpec::whole(OPACITY_NONE_PERCENT as i64, OPACITY_MOST_PERCENT as i64, OPACITY_UNIT);

/// Separator between a customisation row's category and its own name.
const CATEGORY_SEPARATOR: &str = " > ";

/// What the LOADED row says in English while the built-in screen is being drawn, for a document that
/// has been chosen but not read yet, when the chosen document declares a screen this build does not
/// draw, and for a Lua skin that is read when the screen it draws next opens. The words in the
/// language the screens are drawn in are [`SkinInfoText`].
#[cfg(test)]
const BUILT_IN_INFO: &str = "BUILT-IN SCREEN";
#[cfg(test)]
const NOT_READ_INFO: &str = "NOT READ YET";
#[cfg(test)]
const UNSUPPORTED_INFO: &str = "SCREEN NOT SUPPORTED - DRAWING THE BUILT-IN ONE";
#[cfg(test)]
const WAITING_INFO: &str = "READ WHEN ITS SCREEN OPENS";

/// What a path is cut at, on any platform: a reason may spell a path either way.
const PATH_SEPARATORS: [char; 2] = ['/', '\\'];

/// What the PACK FOLDER row puts before a folder that is not on the disk, in English. It goes first
/// because a row that has no room for a whole path gives up part of the path, not what comes before
/// it.
#[cfg(test)]
const MISSING_PACK_PREFIX: &str = "(MISSING) ";

/// What is said of a pack whose folder is not on the disk, in English, which is why no screen is
/// drawn with it.
#[cfg(test)]
const MISSING_PACK_NOTE: &str = "THE PACK FOLDER IS NOT THERE";

/// What is said, between its file's name and why, of a Lua skin of the pack that could not be read
/// far enough to say which screen it draws, in English. The reason a loader gives begins with the
/// file and the pass that failed, so with the file's name taken off its front it reads on from here:
/// `decide.luaskin DID NOT READ (header pass): ...`.
#[cfg(test)]
const UNREAD_SKIN_NOTE: &str = " DID NOT READ";

/// What separates a row's name from its value where the two are said on one line.
const ROW_VALUE_SEPARATOR: &str = ": ";

/// How a channel row of a colour is counted: one of the 256 values a channel holds.
pub(crate) const CHANNEL_STEPS: NumberSpec = NumberSpec::whole(0, u8::MAX as i64, NO_UNIT);

/// What is written before the digits of a colour.
pub(crate) const HEX_MARK: &str = "#";

/// What the row that shows or hides the channels of every colour is called, in the language the
/// screens are drawn in.
pub(crate) fn color_channels_label() -> &'static str {
    SkinInfoText::ColorChannelsRow.get(language())
}

/// The colours the arrows of a colour row go round, as red, green and blue: white to black in
/// greys, then round the hues. The alpha the row stands at is kept as it steps.
const COLOR_PRESETS: [(u8, u8, u8); 16] = [
    (0xFF, 0xFF, 0xFF),
    (0xC0, 0xC0, 0xC0),
    (0x80, 0x80, 0x80),
    (0x40, 0x40, 0x40),
    (0x00, 0x00, 0x00),
    (0xFF, 0x40, 0x40),
    (0xFF, 0x90, 0x20),
    (0xFF, 0xE0, 0x40),
    (0xA0, 0xFF, 0x40),
    (0x30, 0xE0, 0x50),
    (0x40, 0xE0, 0xFF),
    (0x40, 0xA0, 0xFF),
    (0x40, 0x60, 0xFF),
    (0xA0, 0x60, 0xFF),
    (0xFF, 0x40, 0xC0),
    (0xFF, 0x90, 0xC0),
];

/// One channel of a colour row, which the row's channel rows set one at a time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ColorChannel {
    R,
    G,
    B,
    A,
}

impl ColorChannel {
    /// Every channel, in the order the rows are listed.
    pub(crate) const ALL: [ColorChannel; 4] = [ColorChannel::R, ColorChannel::G, ColorChannel::B, ColorChannel::A];

    /// What the row calls this channel.
    pub(crate) fn label(self) -> &'static str {
        match self {
            ColorChannel::R => "R",
            ColorChannel::G => "G",
            ColorChannel::B => "B",
            ColorChannel::A => "A",
        }
    }

    /// The value of this channel of `color`.
    pub(crate) fn get(self, color: SkinColor) -> u8 {
        match self {
            ColorChannel::R => color.r,
            ColorChannel::G => color.g,
            ColorChannel::B => color.b,
            ColorChannel::A => color.a,
        }
    }

    /// `color` with this channel at `value`.
    pub(crate) fn set(self, color: SkinColor, value: u8) -> SkinColor {
        match self {
            ColorChannel::R => SkinColor { r: value, ..color },
            ColorChannel::G => SkinColor { g: value, ..color },
            ColorChannel::B => SkinColor { b: value, ..color },
            ColorChannel::A => SkinColor { a: value, ..color },
        }
    }
}

/// The preset one step round the list from `current`, with the alpha `current` has. A colour that is
/// on no preset goes to the first on the way forward and to the last on the way back.
pub(crate) fn preset_after(current: SkinColor, delta: i32) -> Option<SkinColor> {
    let found = COLOR_PRESETS.iter().position(|(r, g, b)| (current.r, current.g, current.b) == (*r, *g, *b));
    let next = match found {
        Some(found) => stepped(Some(found), COLOR_PRESETS.len(), delta),
        None if delta < 0 => COLOR_PRESETS.len().checked_sub(1),
        None => Some(0),
    };
    let (r, g, b) = next.and_then(|next| COLOR_PRESETS.get(next).copied())?;
    Some(SkinColor::rgba(r, g, b, current.a))
}

/// A colour as a colour row writes it: `#RRGGBBAA`, which a typed figure is read back from.
pub(crate) fn hex_color(color: SkinColor) -> String {
    format!("{HEX_MARK}{}", color.to_hex())
}

/// One axis of a skin offset, which a document says one by one whether the player may nudge.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum OffsetAxis {
    X,
    Y,
    W,
    H,
    R,
    A,
}

impl OffsetAxis {
    /// Every axis, in the order the rows are listed.
    pub(crate) const ALL: [OffsetAxis; 6] = [OffsetAxis::X, OffsetAxis::Y, OffsetAxis::W, OffsetAxis::H, OffsetAxis::R, OffsetAxis::A];

    /// What the row calls this axis.
    fn label(self) -> &'static str {
        match self {
            OffsetAxis::X => "X",
            OffsetAxis::Y => "Y",
            OffsetAxis::W => "W",
            OffsetAxis::H => "H",
            OffsetAxis::R => SkinInfoText::AngleAxis.get(language()),
            OffsetAxis::A => SkinInfoText::AlphaAxis.get(language()),
        }
    }

    /// Whether the document lets the player nudge this axis.
    fn allowed(self, def: &OffsetDef) -> bool {
        match self {
            OffsetAxis::X => def.x,
            OffsetAxis::Y => def.y,
            OffsetAxis::W => def.w,
            OffsetAxis::H => def.h,
            OffsetAxis::R => def.r,
            OffsetAxis::A => def.a,
        }
    }

    /// The nudge currently applied along this axis.
    fn get(self, offset: SkinOffset) -> f32 {
        match self {
            OffsetAxis::X => offset.x,
            OffsetAxis::Y => offset.y,
            OffsetAxis::W => offset.w,
            OffsetAxis::H => offset.h,
            OffsetAxis::R => offset.r,
            OffsetAxis::A => offset.a,
        }
    }

    fn set(self, offset: &mut SkinOffset, value: f32) {
        let slot = match self {
            OffsetAxis::X => &mut offset.x,
            OffsetAxis::Y => &mut offset.y,
            OffsetAxis::W => &mut offset.w,
            OffsetAxis::H => &mut offset.h,
            OffsetAxis::R => &mut offset.r,
            OffsetAxis::A => &mut offset.a,
        };
        *slot = value;
    }

    /// How far either way this axis may be nudged.
    fn limit(self) -> f32 {
        match self {
            OffsetAxis::X | OffsetAxis::Y | OffsetAxis::W | OffsetAxis::H => OFFSET_POSITION_LIMIT,
            OffsetAxis::R => OFFSET_ANGLE_LIMIT,
            OffsetAxis::A => OFFSET_ALPHA_LIMIT,
        }
    }

    /// How a row of this axis is counted: in whole units of the document -- a pixel, a degree, one
    /// of an alpha's 255 -- as far either way as the axis may be nudged, written with its sign.
    fn steps(self) -> NumberSpec {
        let limit = self.limit() as i64;
        NumberSpec::whole(-limit, limit, NO_UNIT).with_sign()
    }
}

/// Whether an offset is an opacity: one the document lets the player move along its alpha and along
/// nothing else. The destinations that name it are then faded by it and neither moved nor turned,
/// so its one row is shown as how opaque they are left rather than as a number added to an alpha.
///
/// It is told by the axes alone, whatever the document calls the offset.
fn is_opacity(def: &OffsetDef) -> bool {
    OffsetAxis::ALL.into_iter().all(|axis| axis.allowed(def) == (axis == OffsetAxis::A))
}

/// The opacity an alpha offset leaves an opaque part at, in whole percent: none of it at an offset
/// that takes the whole alpha range away, all of it at an offset of nothing, and twice that at an
/// offset that adds the whole range.
pub(crate) fn opacity_percent(alpha: f32) -> i32 {
    let percent = OPACITY_FULL_PERCENT as f32 + alpha * OPACITY_FULL_PERCENT as f32 / OFFSET_ALPHA_LIMIT;
    (percent.round() as i32).clamp(OPACITY_NONE_PERCENT, OPACITY_MOST_PERCENT)
}

/// The alpha offset an opacity of `percent` is stored as, in the whole units an offset is stored
/// in: nothing at a hundred, the whole alpha range taken away at none and added at two hundred.
/// Every whole percent is stored as an alpha of its own that reads back as that percent.
pub(crate) fn opacity_alpha(percent: i32) -> f32 {
    let percent = percent.clamp(OPACITY_NONE_PERCENT, OPACITY_MOST_PERCENT);
    ((percent - OPACITY_FULL_PERCENT) as f32 * OFFSET_ALPHA_LIMIT / OPACITY_FULL_PERCENT as f32).round()
}

/// What an opacity row reads for the alpha offset stored under it: the opacity it comes to, and
/// past all of it the alpha that is added, which is what a part its skin draws with no alpha of its
/// own is lit by.
fn opacity_value(alpha: f32) -> String {
    let percent = opacity_percent(alpha);
    let added = alpha.round().clamp(0.0, OFFSET_ALPHA_LIMIT) as i32;
    if added > 0 { format!("{percent}{OPACITY_UNIT} ({added:+})") } else { format!("{percent}{OPACITY_UNIT}") }
}

/// What kind of row a customisation row is, which is what a menu says of it and how far a wide step
/// of it goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SkinRowKind {
    /// A list of named options.
    Property,
    /// A slot filled by one of a document's files.
    File,
    /// One axis of an offset that moves, resizes, turns or fades the destinations that name it,
    /// shown as the number that is added.
    Offset(OffsetAxis),
    /// The one row of an offset that only fades, shown as how opaque it leaves its destinations.
    Opacity,
    /// A colour slot, shown as its colour: stepped round a list of colours, typed in hex and put
    /// back to the skin's own.
    Color,
    /// One channel of a colour slot, shown as a number from 0 to 255.
    ColorChannel(ColorChannel),
}

/// One row the skin library adds to a menu: a customisation row the chosen document declares,
/// addressed by its position in the document's own list so a document that is edited between two
/// runs keeps the rows it still has, or the one row that is the pack's rather than a document's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SkinRow {
    /// The `property[]` entry at this index: a list of named options, one of which is on.
    Property(usize),
    /// The `filepath[]` entry at this index: a slot filled by one of the files the pattern matches.
    File(usize),
    /// One axis of the `offset[]` entry at this index.
    Offset(usize, OffsetAxis),
    /// The `color[]` entry at this index: a colour the player sets, or leaves to the skin.
    Color(usize),
    /// One channel of the `color[]` entry at this index.
    ColorChannel(usize, ColorChannel),
    /// The row the skin menu shows or hides the channels of every colour with. No document declares
    /// it, and the library lists none: the skin menu puts it in place of the channel rows.
    ColorChannels,
    /// The row that exports the pack in effect with the choices made in it. No document declares
    /// it, and only the skin menu lists it ([`SkinLibrary::can_export`]).
    Export,
}

/// What putting one row's value on the other screens that declare the row came to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct AppliedToPeers {
    /// The row and the value that was applied, as a menu writes them.
    pub(crate) line: (String, String),
    /// How many other screens now stand on the value.
    pub(crate) applied: usize,
    /// How many other screens declare the row and could not take the value: an option there has no
    /// item of that name.
    pub(crate) skipped: usize,
}

impl AppliedToPeers {
    /// What is said of it, on one line, in `language`.
    pub(crate) fn message_in(&self, language: Language) -> String {
        let (label, value) = &self.line;
        let row = format!("{label}{ROW_VALUE_SEPARATOR}{value}");
        let applied = match self.applied {
            1 => SkinMenuText::AppliedToOneScreen.fill(language, &[&row]),
            count => SkinMenuText::AppliedToScreens.fill(language, &[&row, &count]),
        };
        match self.skipped {
            0 => applied,
            skipped => format!("{applied} {}", SkinMenuText::AppliedSkipped.fill(language, &[&skipped])),
        }
    }
}

/// What a pack's own adjustments and the player's choices come to for one document, kept so that
/// whatever draws a frame can borrow it.
struct Effective {
    /// What the player had stored for the document when this was worked out. While the settings
    /// still hold exactly this, `merged` is what the document is drawn with.
    own: Option<SkinCustomisation>,
    /// The pack's adjustments with the player's choices laid over them.
    merged: SkinCustomisation,
}

/// What a read of a whole document is made with, beyond the choices stored for it.
#[derive(Clone, Copy)]
pub(crate) struct SkinRead<'a> {
    /// Answers whatever the skin's Lua reads while it loads, which for a Lua skin is the state of
    /// the screen it is about to draw.
    pub(crate) host: &'a dyn SkinHost,
    /// Pins every draw the read makes -- a random option, a random file, a skin's own
    /// `math.random` -- or leaves them to chance with `None`.
    pub(crate) seed: Option<u64>,
}

impl SkinRead<'static> {
    /// A read with no game behind it, which is all a document with no scripts needs.
    pub(crate) fn unhosted(seed: Option<u64>) -> SkinRead<'static> {
        SkinRead { host: &DefaultState, seed }
    }
}

/// The documents on disk, and the one being drawn for the screen the skin menu is configuring.
///
/// The folder is walked once when the skin menu opens rather than every frame, so a folder on
/// a slow disk costs one pause rather than a stutter per row.
pub(crate) struct SkinLibrary {
    /// The settings file, beside which the skins' own writes are kept.
    settings_path: PathBuf,
    /// The directory documents are looked for in, which is also the only directory a document
    /// outside the pack may read files from.
    root: PathBuf,
    /// The pack this run was started with, which outranks the configured one.
    forced_pack: Option<PathBuf>,
    /// Whether this run was started with a layout for the built-in note field
    /// ([`LAUNCH_LAYOUT_FLAG`]), which leaves every play screen to that field: no document is
    /// answered for one, whoever chose it.
    built_in_play: bool,
    /// The installed default pack, drawn when neither the run nor the configuration names one.
    /// Looked for when the library is made and each time the folders are walked, not every frame.
    default_pack: Option<PathBuf>,
    /// The pack in effect when the folders were last walked.
    pack: Option<PathBuf>,
    /// Whether that pack's folder was not on the disk when it was walked.
    pack_missing: bool,
    /// The Lua skins directly in that pack whose header could not be read when it was walked: the
    /// file, and the first line of why. No screen is drawn with one, so a screen the pack has no
    /// document for may be a screen one of these was written for.
    pack_unread: Vec<(PathBuf, String)>,
    /// Every document found under the root and in the pack, by screen and then by name.
    documents: Vec<SkinHeader>,
    /// The pack's document for each screen it has one for.
    pack_documents: BTreeMap<i32, String>,
    /// The documents that were found in the pack, which are the ones read with the pack as their
    /// root, each in its plain spelling ([`plain_path`]).
    pack_paths: BTreeSet<PathBuf>,
    /// What the pack's own adjustments give each of its documents, by the document's path in its
    /// plain spelling. Empty for a pack that came with none.
    pack_given: BTreeMap<PathBuf, SkinCustomisation>,
    /// What each document the pack gives something to is drawn with, by the path the settings
    /// store its choices under ([`SkinLibrary::customisation`]).
    effective: BTreeMap<String, Effective>,
    /// What every header read so far answered.
    headers: HeaderCache,
    /// The document each screen is drawn with, once it has been read whole.
    ///
    /// One entry per screen rather than one for the whole library, because the screens outlive the
    /// menu that chose them: the browser is drawn with its own document while a run is being
    /// configured on another.
    loaded: BTreeMap<i32, LoadedDocument>,
    /// Why one screen's chosen document is not being drawn, when it is not, with the document that
    /// failed: a reason belongs to the file it was raised by, not to the screen.
    errors: BTreeMap<i32, ReadFailure>,
    /// The screens whose choices have moved since their document was last read.
    stale: BTreeSet<i32>,
    /// The Lua skins waiting for their screen's first frame, by screen, with the path asked for.
    waiting: BTreeMap<i32, String>,
    /// The waiting skins that have been read and not yet taken in.
    ///
    /// A frame is drawn through a shared borrow of the application, and the frame is the first place
    /// a screen's state exists to read a Lua skin against. So the read lands here, and the next
    /// frame's preparation, which holds the application exclusively, moves it into `loaded`.
    arrived: RefCell<BTreeMap<i32, Arrival>>,
    /// The failures nobody has been told about yet, by screen.
    unannounced: BTreeMap<i32, String>,
    /// The Lua skins of the pack whose header could not be read, which is why no screen is drawn
    /// with them, that nobody has been told about yet: the file, and the first line of why.
    unreadable: Vec<(PathBuf, String)>,
    /// The versions of the pack's unreadable skins that have been reported, so walking the folders
    /// again says nothing more about a file nobody has changed.
    reported: BTreeMap<PathBuf, Option<FileVersion>>,
    /// What every read is pinned with, or `None` to leave the draws to chance.
    seed: Option<u64>,
    /// Handed out to each read so a renderer that compiled a document notices it has been read
    /// again. Never reused, so a screen read twice is never mistaken for the same build.
    next_build: u64,
}

/// One screen's document, and what it was read from.
struct LoadedDocument {
    skin: Box<LoadedSkin>,
    /// The path it was read from, so a selection that moves is noticed.
    path: String,
    /// Which read produced it.
    build: u64,
}

/// A read of one screen's document that failed.
struct ReadFailure {
    /// The path that was read, so a screen that is since drawn with another document is not held to
    /// this one's failure.
    path: String,
    /// What the read said, whole.
    reason: String,
}

/// A waiting skin's read, on its way into the library.
struct Arrival {
    /// The path that was read, so a selection that moved in the meantime is noticed.
    path: String,
    outcome: Result<Box<LoadedSkin>, String>,
}

/// What tells one version of a document's file from the next: when it was last written, and how
/// long it is.
type FileVersion = (SystemTime, u64);

/// What a document's header answered, and the file it was answered from.
struct CachedHeader {
    /// The file's modification time and length when it was read. A file that cannot be stat'ed has
    /// neither and is never answered from memory.
    stamp: Option<FileVersion>,
    /// The header, or `None` for a file that is not a skin this build can read.
    header: Option<SkinHeader>,
    /// The first line of why the header could not be read, for a Lua skin: a file under that
    /// extension is a skin and nothing else, so one that does not answer is broken rather than
    /// something of the player's that happens to be in the folder.
    failure: Option<String>,
}

/// Every header read so far, by the path it was found under.
///
/// Reading a Lua skin's header runs its program, and a pack is a dozen of them; the folder is
/// walked again every time the skin menu opens. A header is therefore read once per version
/// of its file. What the header says about the files beside it -- the candidates of a file slot --
/// is as old as the read, which is why asking for a reload starts from nothing.
#[derive(Default)]
struct HeaderCache {
    entries: BTreeMap<PathBuf, CachedHeader>,
    /// How many headers were read from disk rather than answered from memory.
    reads: u64,
}

impl HeaderCache {
    /// The header of the document at `path`, read with `root` as the folder it may reach into.
    fn header(&mut self, path: &Path, root: &Path) -> Option<SkinHeader> {
        let stamp = std::fs::metadata(path).ok().and_then(|file| Some((file.modified().ok()?, file.len())));
        if let Some(known) = self.entries.get(path).filter(|known| stamp.is_some() && known.stamp == stamp) {
            return known.header.clone();
        }
        self.reads += 1;
        let user = SkinUserConfig::default();
        let read = load_header(path, SkinLoadOptions::new(root, &user, crate::MODE));
        let failure = read.as_ref().err().filter(|_| is_lua_skin(path)).map(|error| first_line(&error.to_string()));
        let header = read.ok();
        self.entries.insert(path.to_path_buf(), CachedHeader { stamp, header: header.clone(), failure });
        header
    }

    /// The Lua skins directly in `folder` whose header could not be read, each with the version of
    /// its file that was read and the first line of why.
    fn unreadable_in(&self, folder: &Path) -> Vec<(&Path, Option<FileVersion>, &str)> {
        let folder = plain_path(folder);
        let directly_inside = |path: &Path| path.parent().is_some_and(|parent| plain_path(parent) == folder);
        self.entries
            .iter()
            .filter(|(path, _)| directly_inside(path))
            .filter_map(|(path, known)| Some((path.as_path(), known.stamp, known.failure.as_deref()?)))
            .collect()
    }

    /// The header of every document under `root` that declares a screen, up to `max_depth` deep.
    ///
    /// A file that is not a skin, or is a skin this build cannot read, is passed over silently: the
    /// folder is the player's own and may hold anything.
    fn scan(&mut self, root: &Path, max_depth: usize) -> Vec<SkinHeader> {
        let mut found = Vec::new();
        let mut directories = vec![(root.to_path_buf(), 0usize)];
        while let Some((directory, depth)) = directories.pop() {
            let Ok(entries) = std::fs::read_dir(&directory) else {
                continue;
            };
            for entry in entries.flatten() {
                if found.len() >= SCAN_MAX_DOCUMENTS {
                    return found;
                }
                let path = entry.path();
                if path.is_dir() {
                    if depth + 1 < max_depth {
                        directories.push((path, depth + 1));
                    }
                    continue;
                }
                if !is_document(&path) {
                    continue;
                }
                if let Some(header) = self.header(&path, root) {
                    found.push(header);
                }
            }
        }
        found
    }
}

impl SkinLibrary {
    /// A library rooted where the configuration says, with the skin folder not walked yet. The pack
    /// the configuration names is read at once, because the screens it draws do not wait for the
    /// skin menu to be opened.
    pub(crate) fn new(settings_path: &Path, config: &Config) -> SkinLibrary {
        let mut library = SkinLibrary {
            settings_path: settings_path.to_path_buf(),
            root: skin_root(settings_path, config),
            forced_pack: None,
            built_in_play: false,
            default_pack: installed_default_pack(settings_path),
            pack: None,
            pack_missing: false,
            pack_unread: Vec::new(),
            documents: Vec::new(),
            pack_documents: BTreeMap::new(),
            pack_paths: BTreeSet::new(),
            pack_given: BTreeMap::new(),
            effective: BTreeMap::new(),
            headers: HeaderCache::default(),
            loaded: BTreeMap::new(),
            errors: BTreeMap::new(),
            stale: BTreeSet::new(),
            waiting: BTreeMap::new(),
            arrived: RefCell::new(BTreeMap::new()),
            unannounced: BTreeMap::new(),
            unreadable: Vec::new(),
            reported: BTreeMap::new(),
            seed: None,
            next_build: 0,
        };
        library.read_pack(config);
        library
    }

    /// The same library with `pack` drawn for this run whatever the configuration names, which is
    /// what [`SKIN_PACK_ENV`] asks for. `None` leaves the configuration in charge.
    pub(crate) fn forcing_pack(mut self, pack: Option<PathBuf>, config: &Config) -> SkinLibrary {
        self.forced_pack = pack;
        self.read_pack(config);
        self
    }

    /// The same library with every play screen left to the built-in note field when `forced`, which
    /// is what a run started with a layout for that field asks for ([`LAUNCH_LAYOUT_FLAG`]).
    pub(crate) fn drawing_play_built_in(mut self, forced: bool, config: &Config) -> SkinLibrary {
        self.set_built_in_play(forced, config);
        self
    }

    /// Leave every play screen to the built-in note field, or give them back to their documents.
    /// What was read for a screen that is no longer drawn with its document is let go of.
    pub(crate) fn set_built_in_play(&mut self, forced: bool, config: &Config) {
        self.built_in_play = forced;
        self.drop_moved(config);
    }

    /// Pin every read this library makes, for a test or a capture that has to come out the same each
    /// time. `None` leaves a random option and a random file to chance, which is what a player gets.
    #[cfg(test)]
    pub(crate) fn pin_seed(&mut self, seed: Option<u64>) {
        self.seed = seed;
    }

    /// What the screens' own reads are pinned with.
    pub(crate) fn seed(&self) -> Option<u64> {
        self.seed
    }

    /// The document one screen is drawn with, or `None` while the built-in screen is drawing.
    pub(crate) fn document(&self, screen: i32) -> Option<&LoadedSkin> {
        self.loaded.get(&screen).map(|entry| entry.skin.as_ref())
    }

    /// Which read produced the document one screen is drawn with. A renderer that holds a screen
    /// built from an earlier read compares this and rebuilds when it has moved.
    pub(crate) fn build_of(&self, screen: i32) -> Option<u64> {
        self.loaded.get(&screen).map(|entry| entry.build)
    }

    /// The path of the document one screen is to be drawn with: the one the player chose for it by
    /// hand, and otherwise the pack's. `None` leaves the screen to its built-in layout, which is
    /// every play screen's answer in a run started with a layout for the built-in note field.
    pub(crate) fn document_path<'a>(&'a self, config: &'a Config, screen: i32) -> Option<&'a str> {
        if self.plays_built_in(screen) {
            return None;
        }
        config.skin.document(screen).or_else(|| self.pack_documents.get(&screen).map(String::as_str))
    }

    /// Whether `screen` is a play screen this run draws with the built-in note field because it was
    /// started with a layout for it.
    fn plays_built_in(&self, screen: i32) -> bool {
        self.built_in_play && skin_type_mode(screen).is_some()
    }

    /// Whether the pack that should be in effect is not the one the folders were last walked for:
    /// the PACK FOLDER row moved, or a settings file arrived from somewhere else.
    pub(crate) fn pack_moved(&self, config: &Config) -> bool {
        self.wanted_pack(config) != self.pack.as_deref()
    }

    /// The pack that should be in effect, with the default pack as it was last looked for.
    fn wanted_pack<'a>(&'a self, config: &'a Config) -> Option<&'a Path> {
        wanted_pack(self.forced_pack.as_deref(), config, self.default_pack.as_deref())
    }

    /// What the PACK FOLDER row shows: the pack in effect, and where it came from when it is not the
    /// one the row stores. A row that stores nothing says that the default pack is drawn and then
    /// where it is -- in that order, because a value too long for its row gives up part of its path
    /// -- or that there is no pack when the default one is not installed. A named folder that is not
    /// on the disk is marked as missing, ahead of its path for the same reason.
    pub(crate) fn pack_value(&self, config: &Config) -> String {
        let missing = if self.pack_missing && !self.pack_moved(config) { SkinInfoText::MissingPackPrefix.get(language()) } else { "" };
        match (self.forced_pack.as_deref(), config.skin.pack_folder(), self.default_pack.as_deref()) {
            (Some(forced), _, _) => format!("{missing}{} ({SKIN_PACK_ENV})", forced.display()),
            (None, Some(pack), _) => format!("{missing}{pack}"),
            (None, None, Some(default)) => format!("{DEFAULT_VALUE} ({})", default.display()),
            (None, None, None) => NONE_VALUE.to_string(),
        }
    }

    /// Walk the skin folder and the pack again and read the header of every document in them.
    ///
    /// Called when the skin menu opens, so a skin dropped into the folder while the game is
    /// running is found without a restart. A header whose file has not changed is not read again.
    pub(crate) fn rescan(&mut self, settings_path: &Path, config: &Config) {
        self.settings_path = settings_path.to_path_buf();
        self.root = skin_root(settings_path, config);
        self.default_pack = installed_default_pack(settings_path);
        let mut documents = self.headers.scan(&self.root, SCAN_MAX_DEPTH);
        for header in self.read_pack(config) {
            if !documents.iter().any(|known| same_document(&known.path, &header.path)) {
                documents.push(header);
            }
        }
        documents.sort_by_cached_key(|header| (header.skin_type, header.name.to_ascii_uppercase(), header.path.clone()));
        self.documents = documents;
    }

    /// [`SkinLibrary::rescan`] with every header read from its file again, which is what the RELOAD
    /// row asks for: a file added beside a document changes what its header offers without touching
    /// the document itself.
    pub(crate) fn rescan_afresh(&mut self, settings_path: &Path, config: &Config) {
        self.headers.entries.clear();
        self.rescan(settings_path, config);
    }

    /// Read the headers of the pack in effect and settle which of its documents draws each screen:
    /// the one that declares the screen, and the first by file name when several do. Answers the
    /// headers it read.
    ///
    /// A Lua skin of the pack whose header does not answer is one of the pack's files all the same,
    /// read with the pack as its root when a screen names it. It is queued to be reported
    /// ([`SkinLibrary::take_unreadable`]) unless the player chose it for a screen by hand: that
    /// screen reads it and reports why it failed itself, and the one failure is said once.
    fn read_pack(&mut self, config: &Config) -> Vec<SkinHeader> {
        self.pack = self.wanted_pack(config).map(Path::to_path_buf);
        self.pack_missing = self.pack.as_deref().is_some_and(|pack| !pack.is_dir());
        self.pack_unread.clear();
        let mut found = match self.pack.clone() {
            Some(pack) => self.headers.scan(&pack, PACK_SCAN_DEPTH),
            None => Vec::new(),
        };
        found.sort_by_cached_key(|header| (file_name_key(&header.path), header.path.clone()));
        self.pack_paths = found.iter().map(|header| plain_path(&header.path)).collect();
        if let Some(pack) = self.pack.as_deref() {
            for (path, version, reason) in self.headers.unreadable_in(pack) {
                self.pack_paths.insert(plain_path(path));
                self.pack_unread.push((path.to_path_buf(), reason.to_owned()));
                let chosen_by_hand = config.skin.selected.values().any(|chosen| same_document(Path::new(chosen), path));
                if !chosen_by_hand && self.reported.get(path) != Some(&version) {
                    self.reported.insert(path.to_path_buf(), version);
                    self.unreadable.push((path.to_path_buf(), reason.to_owned()));
                }
            }
        }
        self.pack_documents.clear();
        for header in &found {
            self.pack_documents.entry(header.skin_type).or_insert_with(|| header.path.to_string_lossy().into_owned());
        }
        self.read_adjustments(&found);
        self.drop_moved(config);
        found
    }

    /// Read the adjustments the pack in effect came with, and settle what they give each of the
    /// pack's documents, whose headers are `found`.
    ///
    /// A file that is there and cannot be used gives nothing, and is queued to be reported with the
    /// pack's unreadable skins ([`SkinLibrary::take_unreadable`]), once for each version of it.
    fn read_adjustments(&mut self, found: &[SkinHeader]) {
        self.pack_given.clear();
        let Some(pack) = self.pack.clone().filter(|_| !self.pack_missing) else {
            return;
        };
        let file = pack.join(ADJUSTMENTS_FILE);
        let read = match adjustments::read(&pack) {
            Ok(Some(read)) => read,
            Ok(None) => return,
            Err(reason) => {
                let version = std::fs::symlink_metadata(&file).ok().and_then(|found| Some((found.modified().ok()?, found.len())));
                if self.reported.get(&file) != Some(&version) {
                    self.reported.insert(file.clone(), version);
                    self.unreadable.push((file, first_line(&reason)));
                }
                return;
            }
        };
        for header in found {
            let given =
                adjustments::document_name(header).and_then(|name| read.documents.get(&name)).map(|document| adjustments::given_by(header, &pack, document));
            if let Some(given) = given.filter(|given| *given != SkinCustomisation::default()) {
                self.pack_given.insert(plain_path(&header.path), given);
            }
        }
    }

    /// What the pack's own adjustments give the document at `path`, or `None` for a document they
    /// say nothing of.
    fn given(&self, path: &str) -> Option<&SkinCustomisation> {
        if self.pack_given.is_empty() {
            return None;
        }
        self.pack_given.get(&plain_path(Path::new(path)))
    }

    /// What the document at `path` is drawn with: what the player chose inside it, over what the
    /// pack's own adjustments give it. `None` for a document nothing is chosen in by either.
    ///
    /// A row the player stored a choice for stands on that choice; any other stands where the pack
    /// put it. This is what a loader is handed, what the rows of a menu show, and what a frame
    /// reads a document's offsets from. It is borrowed, as the stored choices themselves are, so
    /// the two are worked into one whenever the library is handed the configuration to change or
    /// to settle against ([`SkinLibrary::settle_effective`]) -- which a frame does before it draws.
    /// Between two of those, a configuration changed behind the library's back reads as the
    /// player's own choices alone.
    pub(crate) fn customisation<'a>(&'a self, config: &'a Config, path: &str) -> Option<&'a SkinCustomisation> {
        let own = config.skin.customisation(path);
        let Some(given) = self.given(path) else {
            return own;
        };
        match self.effective.get(path) {
            Some(held) if held.own.as_ref() == own => Some(&held.merged),
            _ => own.or(Some(given)),
        }
    }

    /// [`SkinLibrary::customisation`] for the document one screen is to be drawn with.
    pub(crate) fn customisation_for<'a>(&'a self, config: &'a Config, screen: i32) -> Option<&'a SkinCustomisation> {
        self.customisation(config, self.document_path(config, screen)?)
    }

    /// Work what the pack gives and what the player chose into one, for every document the pack
    /// gives something to that a screen may be drawn with. One that is still what it was worked
    /// out from is left as it is, so calling this every frame costs a comparison a document.
    fn settle_effective(&mut self, config: &Config) {
        if self.pack_given.is_empty() {
            self.effective.clear();
            return;
        }
        let paths: BTreeSet<&String> = self.pack_documents.values().chain(config.skin.selected.values()).chain(config.skin.custom.keys()).collect();
        let mut settled = BTreeMap::new();
        for path in paths {
            let Some(given) = self.pack_given.get(&plain_path(Path::new(path))) else {
                continue;
            };
            let own = config.skin.customisation(path);
            let held = self.effective.remove(path).filter(|held| held.own.as_ref() == own);
            settled.insert(path.clone(), held.unwrap_or_else(|| Effective { own: own.cloned(), merged: merged(given, own) }));
        }
        self.effective = settled;
    }

    /// Forget what was read for every screen that is no longer drawn with the document that read
    /// was of: the pack was changed or taken away, or a settings file arrived that chooses
    /// differently. This reaches the screens nobody is looking at, so a document the player has
    /// left behind does not keep its interpreter and its failure until its screen is next opened.
    pub(crate) fn drop_moved(&mut self, config: &Config) {
        let read = self.loaded.iter().map(|(screen, entry)| (*screen, entry.path.as_str()));
        let waiting = self.waiting.iter().map(|(screen, path)| (*screen, path.as_str()));
        let failed = self.errors.iter().map(|(screen, failure)| (*screen, failure.path.as_str()));
        let moved: BTreeSet<i32> =
            read.chain(waiting).chain(failed).filter(|(screen, path)| self.document_path(config, *screen) != Some(*path)).map(|(screen, _)| screen).collect();
        for screen in moved {
            self.forget_read(screen);
        }
        self.settle_effective(config);
    }

    /// The documents that declare the screen the menu is configuring, in the order the row cycles.
    fn candidates(&self, config: &Config) -> Vec<&SkinHeader> {
        self.documents.iter().filter(|header| header.skin_type == config.skin.screen).collect()
    }

    /// The header of the document one screen is to be drawn with.
    pub(crate) fn header_of(&self, config: &Config, screen: i32) -> Option<&SkinHeader> {
        let path = self.document_path(config, screen)?;
        self.documents.iter().find(|header| same_document(&header.path, Path::new(path)))
    }

    /// The header of the document the screen being configured is to be drawn with.
    fn chosen(&self, config: &Config) -> Option<&SkinHeader> {
        self.header_of(config, config.skin.screen)
    }

    /// What the SKIN row shows: the document's own name, marked when the pack rather than the player
    /// chose it, or the built-in screen -- with the launch option that asked for it, on a play
    /// screen of a run started with a layout for the built-in note field.
    pub(crate) fn document_value(&self, config: &Config) -> String {
        let by_hand = config.skin.document(config.skin.screen);
        if self.plays_built_in(config.skin.screen) {
            return format!("{DEFAULT_VALUE} ({LAUNCH_LAYOUT_FLAG})");
        }
        let Some(path) = self.document_path(config, config.skin.screen) else {
            return DEFAULT_VALUE.to_string();
        };
        let name = match self.chosen(config) {
            Some(header) if !header.name.trim().is_empty() => header.name.clone(),
            _ => skin_document_label(path),
        };
        if by_hand.is_some() { name } else { format!("{}{name}", SkinInfoText::PackDocumentPrefix.get(language())) }
    }

    /// What the LOADED row shows: the size, parser and warning count of the document being drawn,
    /// or why the built-in screen is being drawn instead.
    ///
    /// A document that could not be read is answered with the first line of why. The rest of what a
    /// Lua skin says as it fails is a traceback, which is no part of a line on a screen. A screen
    /// with no document says so, and what is wrong with the pack when something is
    /// ([`SkinLibrary::pack_trouble`]).
    pub(crate) fn info(&self, config: &Config) -> String {
        let screen = config.skin.screen;
        let Some(path) = self.document_path(config, screen) else {
            let built_in = SkinInfoText::BuiltInScreen.get(language());
            return match self.pack_trouble(config, screen) {
                Some(trouble) => format!("{built_in} - {trouble}"),
                None => built_in.to_string(),
            };
        };
        if let Some(failure) = self.errors.get(&screen).filter(|failure| failure.path == path) {
            return first_line(&failure.reason);
        }
        if !is_supported_skin_type(screen) {
            return SkinInfoText::ScreenNotSupported.get(language()).to_string();
        }
        if self.waiting.get(&screen).is_some_and(|waiting| waiting == path) {
            return SkinInfoText::ReadWhenOpens.get(language()).to_string();
        }
        let Some(skin) = self.loaded.get(&screen).filter(|entry| entry.path == path && !self.stale.contains(&screen)).map(|entry| &entry.skin) else {
            return SkinInfoText::NotReadYet.get(language()).to_string();
        };
        let parser = match skin.parser {
            ParserKind::Json => "JSON",
            ParserKind::Json5 => "JSON5",
            ParserKind::Lua => "Lua",
        };
        let lua = if uses_lua(skin) { format!(" - {}", SkinInfoText::Lua.get(language())) } else { String::new() };
        let author = if skin.def.author.trim().is_empty() { String::new() } else { format!(" - {}", skin.def.author) };
        SkinInfoText::Summary.fill(language(), &[&skin.def.w, &skin.def.h, &parser, &lua, &skin.warnings.len(), &author])
    }

    /// The customisation rows the skin menu shows, top to bottom, in the order the chosen document
    /// declares them: its properties, its file slots, its colours and their channels, one row per
    /// axis it lets the player nudge, and then its opacities.
    pub(crate) fn rows(&self, config: &Config) -> Vec<SkinRow> {
        self.rows_for(config, config.skin.screen)
    }

    /// The customisation rows of the document one screen is to be drawn with, whichever screen the
    /// skin menu happens to be configuring: what the play menu lists the options of the play screen
    /// it previews from.
    ///
    /// Each kind is listed in the order the document declares it. The opacities come after every
    /// other offset wherever the document declared them, so the rows that move and resize are read
    /// together and the rows that fade are read together. Every colour's one row comes before the
    /// channel rows of any, which follow colour by colour, so a menu that keeps the channels out of
    /// sight finds them together.
    pub(crate) fn rows_for(&self, config: &Config, screen: i32) -> Vec<SkinRow> {
        let Some(header) = self.header_of(config, screen) else {
            return Vec::new();
        };
        let properties = (0..header.properties.len()).map(SkinRow::Property);
        let files = (0..header.custom_files.len()).map(SkinRow::File);
        let axes = |fading: bool| {
            header
                .offsets
                .iter()
                .enumerate()
                .filter(move |(_, def)| is_opacity(def) == fading)
                .flat_map(|(at, def)| OffsetAxis::ALL.into_iter().filter(move |axis| axis.allowed(def)).map(move |axis| SkinRow::Offset(at, axis)))
        };
        let colors = (0..header.colors.len()).map(SkinRow::Color);
        let channels = (0..header.colors.len()).flat_map(|at| ColorChannel::ALL.into_iter().map(move |channel| SkinRow::ColorChannel(at, channel)));
        properties.chain(files).chain(colors).chain(channels).chain(axes(false)).chain(axes(true)).collect()
    }

    /// What kind of row one customisation row of the document one screen is to be drawn with is, or
    /// `None` for a row whose declaration is no longer there.
    pub(crate) fn kind_for(&self, config: &Config, screen: i32, row: SkinRow) -> Option<SkinRowKind> {
        let header = self.header_of(config, screen)?;
        match row {
            SkinRow::Property(at) => header.properties.get(at).map(|_| SkinRowKind::Property),
            SkinRow::File(at) => header.custom_files.get(at).map(|_| SkinRowKind::File),
            SkinRow::Offset(at, axis) => {
                let def = header.offsets.get(at)?;
                Some(if is_opacity(def) { SkinRowKind::Opacity } else { SkinRowKind::Offset(axis) })
            }
            SkinRow::Color(at) => header.colors.get(at).map(|_| SkinRowKind::Color),
            SkinRow::ColorChannel(at, channel) => header.colors.get(at).map(|_| SkinRowKind::ColorChannel(channel)),
            SkinRow::Export | SkinRow::ColorChannels => None,
        }
    }

    /// Whether one customisation row of the document one screen is to be drawn with is of an offset
    /// the game adds to every play skin rather than one the document declares. A header lists the
    /// offsets it declares first and the ones every play skin has after them.
    pub(crate) fn is_automatic_for(&self, config: &Config, screen: i32, row: SkinRow) -> bool {
        let SkinRow::Offset(at, _) = row else {
            return false;
        };
        self.header_of(config, screen)
            .is_some_and(|header| at < header.offsets.len() && at >= header.offsets.len().saturating_sub(automatic_offsets(header.skin_type).len()))
    }

    /// The group of the play menu one customisation row of the document one screen is to be drawn with
    /// is listed in, or `None` for a row of the skin menu.
    ///
    /// Only a play screen this build plays has rows there: the play menu previews every one of them. A
    /// document of any other screen that names a group is not taken at its word, or the row would be
    /// in neither menu.
    pub(crate) fn play_group_for(&self, config: &Config, screen: i32, row: SkinRow) -> Option<PlayGroup> {
        if skin_type_mode(screen).is_none() || !is_supported_skin_type(screen) {
            return None;
        }
        let header = self.header_of(config, screen)?;
        let named = match row {
            SkinRow::Property(at) => &header.properties.get(at)?.play,
            SkinRow::Offset(at, _) => &header.offsets.get(at)?.play,
            SkinRow::File(_) | SkinRow::Color(_) | SkinRow::ColorChannel(_, _) | SkinRow::Export | SkinRow::ColorChannels => return None,
        };
        PlayGroup::named(named)
    }

    /// What kind of row one customisation row of the chosen document is.
    pub(crate) fn kind(&self, config: &Config, row: SkinRow) -> Option<SkinRowKind> {
        self.kind_for(config, config.skin.screen, row)
    }

    /// How one customisation row of the document one screen is to be drawn with is counted, and the
    /// step it stands on, or `None` for a row that holds no number: an option, a file slot, or a
    /// row whose declaration is no longer there.
    ///
    /// An axis of an offset is counted in the whole units the document writes it in, and an opacity
    /// in whole percent. An offset stored between two units, or past the row's end, reads as the
    /// nearest step the row has.
    ///
    /// The step the row ships on is where the pack's own adjustments put it, and no offset at all
    /// when they say nothing of it, which for an opacity is the whole of it. All of an opacity is
    /// where its slider and its arrows end: only a typed figure takes one further.
    ///
    /// A channel of a colour is counted from 0 to 255, and stands where the colour the row shows has
    /// it: the player's, or the one the skin draws the part in while the player has set none. It
    /// ships where the pack put the colour, or on the colour the skin draws when the pack says
    /// nothing of it ([`SkinLibrary::unset_color`]).
    pub(crate) fn number_for(&self, config: &Config, screen: i32, row: SkinRow) -> Option<NumberValue> {
        if let SkinRow::ColorChannel(at, channel) = row {
            let def = self.header_of(config, screen)?.colors.get(at)?;
            let (held, _) = self.color_for(config, screen, at)?;
            let given = self.document_path(config, screen).and_then(|path| self.given(path)).and_then(|given| given.colors.get(&def.id).copied());
            let shipped = given.unwrap_or_else(|| self.unset_color(config, screen, def));
            return Some(NumberValue::of(CHANNEL_STEPS, i64::from(channel.get(held)), i64::from(channel.get(shipped))));
        }
        let SkinRow::Offset(at, axis) = row else {
            return None;
        };
        let def = self.header_of(config, screen)?.offsets.get(at)?;
        let stored = self.customisation_for(config, screen);
        let held = stored.and_then(|entry| entry.offsets.get(&def.id).copied()).unwrap_or_default();
        let given = self.document_path(config, screen).and_then(|path| self.given(path)).and_then(|given| given.offsets.get(&def.id).copied());
        let shipped = given.map_or(OFFSET_RESET, |given| axis.get(given));
        if is_opacity(def) {
            let (steps, shipped) = (i64::from(opacity_percent(held.a)), i64::from(opacity_percent(shipped)));
            return Some(NumberValue::of(OPACITY_STEPS, steps, shipped).with_slider_to(i64::from(OPACITY_FULL_PERCENT)));
        }
        let spec = axis.steps();
        Some(NumberValue::of(spec, spec.steps_of(f64::from(axis.get(held))), spec.steps_of(f64::from(shipped))))
    }

    /// [`SkinLibrary::number_for`] for a row of the chosen document.
    pub(crate) fn number(&self, config: &Config, row: SkinRow) -> Option<NumberValue> {
        self.number_for(config, config.skin.screen, row)
    }

    /// Put one customisation row that holds a number on the step `steps`, held to the row's two
    /// ends, and report whether what is stored moved. An offset is read live out of the stored
    /// choices, so nothing has to be read again.
    ///
    /// A row already on that step is left exactly as it is stored: an offset a settings file holds
    /// between two steps, or past the row's end, is not rewritten by setting the row to what it
    /// already reads. An offset the player had not stored begins from where the pack's own
    /// adjustments have it, so moving one of its axes keeps the others where they stood.
    ///
    /// A channel of a colour moves that channel of the colour the row shows and stores the colour
    /// whole ([`SkinLibrary::set_color_for`]).
    pub(crate) fn set_number_for(&mut self, config: &mut Config, screen: i32, row: SkinRow, steps: i64) -> bool {
        if let SkinRow::ColorChannel(at, channel) = row {
            let (Some(value), Some((held, _))) = (self.number_for(config, screen, row), self.color_for(config, screen, at)) else {
                return false;
            };
            let steps = value.spec.clamp(steps);
            let Ok(channel_value) = u8::try_from(steps) else {
                return false;
            };
            return steps != value.steps && self.put_color(config, screen, at, Some(channel.set(held, channel_value)));
        }
        let SkinRow::Offset(at, axis) = row else {
            return false;
        };
        let Some(path) = self.document_path(config, screen).map(str::to_owned) else {
            return false;
        };
        let Some(value) = self.number_for(config, screen, row) else {
            return false;
        };
        let Some((id, fading)) = self.header_of(config, screen).and_then(|header| header.offsets.get(at)).map(|def| (def.id, is_opacity(def))) else {
            return false;
        };
        let steps = value.spec.clamp(steps);
        if steps == value.steps {
            return false;
        }
        let next = if fading { opacity_alpha(steps as i32) } else { steps as f32 };
        let standing = self.customisation(config, &path).and_then(|entry| entry.offsets.get(&id).copied()).unwrap_or_default();
        axis.set(config.skin.customise(&path).offsets.entry(id).or_insert(standing), next);
        self.settle_effective(config);
        true
    }

    /// [`SkinLibrary::set_number_for`] for a row of the chosen document.
    pub(crate) fn set_number(&mut self, config: &mut Config, row: SkinRow, steps: i64) -> bool {
        self.set_number_for(config, config.skin.screen, row, steps)
    }

    /// The label and value of one customisation row.
    pub(crate) fn line(&self, config: &Config, row: SkinRow) -> (String, String) {
        self.line_for(config, config.skin.screen, row)
    }

    /// The label and value of one customisation row of the document one screen is to be drawn with.
    pub(crate) fn line_for(&self, config: &Config, screen: i32, row: SkinRow) -> (String, String) {
        if row == SkinRow::Export {
            return export_row();
        }
        let Some(header) = self.header_of(config, screen) else {
            return missing_row();
        };
        let stored = self.customisation_for(config, screen);
        match row {
            SkinRow::Export => export_row(),
            SkinRow::Property(at) => match header.properties.get(at) {
                Some(property) => (
                    labelled(&property.category, &property.name),
                    property_value(property, stored.and_then(|entry| entry.properties.get(&property.name).copied())),
                ),
                None => missing_row(),
            },
            SkinRow::File(at) => match header.custom_files.get(at) {
                Some(file) => {
                    (labelled(&file.category, &file.name), file_value(file, stored.and_then(|entry| entry.filepaths.get(&file.name)).map(String::as_str)))
                }
                None => missing_row(),
            },
            SkinRow::Offset(at, axis) => match header.offsets.get(at) {
                Some(def) => {
                    let nudge = stored.and_then(|entry| entry.offsets.get(&def.id).copied()).unwrap_or_default();
                    if is_opacity(def) {
                        return (labelled(&def.category, &def.name), opacity_value(nudge.a));
                    }
                    (format!("{} {}", labelled(&def.category, &def.name), axis.label()), format!("{:+}", axis.get(nudge) as i32))
                }
                None => missing_row(),
            },
            SkinRow::Color(at) => match header.colors.get(at) {
                Some(def) => (color_label(def), color_value(stored.and_then(|entry| entry.colors.get(&def.id).copied()))),
                None => missing_row(),
            },
            SkinRow::ColorChannel(at, channel) => match (header.colors.get(at), self.color_for(config, screen, at)) {
                (Some(def), Some((color, _))) => (format!("{} {}", color_label(def), channel.label()), channel.get(color).to_string()),
                _ => missing_row(),
            },
            SkinRow::ColorChannels => (color_channels_label().to_string(), String::new()),
        }
    }

    /// Step one customisation row, and report whether anything moved.
    ///
    /// A property or a file changes what is drawn and which files are read, so the document has to
    /// be read again; an offset is read live out of the stored choices, so it does not. A colour is
    /// read live too, except when it comes to be set or stops being set ([`SkinLibrary::set_color_for`]).
    pub(crate) fn step(&mut self, config: &mut Config, row: SkinRow, delta: i32) -> bool {
        self.step_for(config, config.skin.screen, row, delta)
    }

    /// Step one customisation row of the document one screen is to be drawn with, and report
    /// whether anything moved. The choice is stored for that document, and the screen the skin menu
    /// is configuring is neither read nor changed.
    pub(crate) fn step_for(&mut self, config: &mut Config, screen: i32, row: SkinRow, delta: i32) -> bool {
        let Some(path) = self.document_path(config, screen).map(str::to_owned) else {
            return false;
        };
        let Some(header) = self.header_of(config, screen) else {
            return false;
        };
        match row {
            SkinRow::Property(at) => {
                let Some(property) = header.properties.get(at).cloned() else {
                    return false;
                };
                let current = self.customisation(config, &path).and_then(|entry| entry.properties.get(&property.name).copied());
                let at = stepped(property.item.iter().position(|item| item.op == selected_option(&property, current)), property.item.len(), delta);
                let Some(item) = at.and_then(|at| property.item.get(at)) else {
                    return false;
                };
                config.skin.customise(&path).properties.insert(property.name.clone(), item.op);
                self.stale.insert(screen);
                self.settle_effective(config);
                true
            }
            SkinRow::File(at) => {
                let Some(file) = header.custom_files.get(at).cloned() else {
                    return false;
                };
                let current = self.customisation(config, &path).and_then(|entry| entry.filepaths.get(&file.name)).cloned();
                let chosen = current.unwrap_or_else(|| file_value(&file, None));
                let at = stepped(file.candidates.iter().position(|name| *name == chosen), file.candidates.len(), delta);
                let Some(name) = at.and_then(|at| file.candidates.get(at)) else {
                    return false;
                };
                config.skin.customise(&path).filepaths.insert(file.name.clone(), name.clone());
                self.stale.insert(screen);
                self.settle_effective(config);
                true
            }
            SkinRow::Offset(_, _) | SkinRow::ColorChannel(_, _) => match self.number_for(config, screen, row) {
                Some(value) => self.set_number_for(config, screen, row, value.stepped(delta, false)),
                None => false,
            },
            SkinRow::Color(at) => {
                let Some((current, _)) = self.color_for(config, screen, at) else {
                    return false;
                };
                let Some(next) = preset_after(current, delta) else {
                    return false;
                };
                self.put_color(config, screen, at, Some(next))
            }
            SkinRow::Export | SkinRow::ColorChannels => false,
        }
    }

    /// The colour one colour row of the document `screen` is to be drawn with stands on, and
    /// whether it is one that is set -- by the player, or by the pack's own adjustments -- rather
    /// than the skin's own ([`SkinLibrary::unset_color`]). `None` for a row whose declaration is no
    /// longer there.
    pub(crate) fn color_for(&self, config: &Config, screen: i32, at: usize) -> Option<(SkinColor, bool)> {
        let def = self.header_of(config, screen)?.colors.get(at)?;
        let set = self.customisation_for(config, screen).and_then(|entry| entry.colors.get(&def.id).copied());
        Some((set.unwrap_or_else(|| self.unset_color(config, screen, def)), set.is_some()))
    }

    /// The colour the document `screen` is to be drawn with draws the part of the colour row `def`
    /// in while nobody has set the row, which is where showing, stepping and typing the row start.
    ///
    /// The skin's own options can pick that colour -- a theme, a set of note colours -- so it is the
    /// one the document said when it was last read for the screen ([`ColorDef::drawn_color`]),
    /// which is what that screen is showing. A document not read yet, or one that does not say,
    /// answers the default its header declares ([`ColorDef::default_color`]).
    fn unset_color(&self, config: &Config, screen: i32, def: &ColorDef) -> SkinColor {
        let path = self.document_path(config, screen);
        let read = self.loaded.get(&screen).filter(|entry| Some(entry.path.as_str()) == path);
        let said = read.and_then(|entry| entry.skin.def.color.iter().find(|row| row.id == def.id)).and_then(ColorDef::drawn_color);
        said.unwrap_or_else(|| def.default_color())
    }

    /// Set one colour row of the document `screen` is to be drawn with to `color`, and report
    /// whether what is stored moved.
    ///
    /// A colour that was set already is read live out of the stored choices, as an offset is, so
    /// changing it reads nothing again. A colour that was not set is one the skin drew in its own
    /// colours when it was read -- a part the skin had no reason to tint -- so setting it has the
    /// document read again, once, for the skin to tint that part from then on.
    pub(crate) fn set_color_for(&mut self, config: &mut Config, screen: i32, at: usize, color: SkinColor) -> bool {
        self.put_color(config, screen, at, Some(color))
    }

    /// Drop the colour the player set for one colour row of the document `screen` is to be drawn
    /// with, so the row is back on the pack's colour, or the skin's own, and report whether there
    /// was a colour to drop. A row that is then set by nobody has the document read again, once,
    /// for the skin to draw that part in its own colours.
    pub(crate) fn reset_color_for(&mut self, config: &mut Config, screen: i32, at: usize) -> bool {
        self.put_color(config, screen, at, None)
    }

    /// Store `color` for one colour row, or drop what the player stored for it with `None`, and
    /// report whether that moved anything. The document is read again when the row comes to be set
    /// or stops being set, and not when a set colour changes.
    fn put_color(&mut self, config: &mut Config, screen: i32, at: usize, color: Option<SkinColor>) -> bool {
        let Some(path) = self.document_path(config, screen).map(str::to_owned) else {
            return false;
        };
        let Some(id) = self.header_of(config, screen).and_then(|header| header.colors.get(at)).map(|def| def.id) else {
            return false;
        };
        let was_set = self.customisation(config, &path).is_some_and(|entry| entry.colors.contains_key(&id));
        match color {
            Some(color) => {
                if config.skin.customisation(&path).and_then(|entry| entry.colors.get(&id)) == Some(&color) {
                    return false;
                }
                config.skin.customise(&path).colors.insert(id, color);
            }
            None => {
                if config.skin.customisation(&path).is_none_or(|entry| !entry.colors.contains_key(&id)) {
                    return false;
                }
                config.skin.customise(&path).colors.remove(&id);
                if config.skin.customisation(&path).is_some_and(|entry| *entry == SkinCustomisation::default()) {
                    config.skin.forget(&path);
                }
            }
        }
        self.settle_effective(config);
        if self.customisation(config, &path).is_some_and(|entry| entry.colors.contains_key(&id)) != was_set {
            self.stale.insert(screen);
        }
        true
    }

    /// Drop the choice made for one option of the document one screen is to be drawn with, so the
    /// option is back on the item the pack's own adjustments put it on, or the one its author chose
    /// when they say nothing of it, and report whether there was a choice to drop.
    ///
    /// An option changes what is drawn, so the document has to be read again.
    pub(crate) fn reset_property_for(&mut self, config: &mut Config, screen: i32, at: usize) -> bool {
        let Some(path) = self.document_path(config, screen).map(str::to_owned) else {
            return false;
        };
        let Some(name) = self.header_of(config, screen).and_then(|header| header.properties.get(at)).map(|property| property.name.clone()) else {
            return false;
        };
        if config.skin.customisation(&path).is_none_or(|entry| !entry.properties.contains_key(&name)) {
            return false;
        }
        config.skin.customise(&path).properties.remove(&name);
        if config.skin.customisation(&path).is_some_and(|entry| *entry == SkinCustomisation::default()) {
            config.skin.forget(&path);
        }
        self.stale.insert(screen);
        self.settle_effective(config);
        true
    }

    /// Whether there is a pack to export: one is in effect and its folder is on the disk.
    pub(crate) fn can_export(&self) -> bool {
        self.pack.is_some() && !self.pack_missing
    }

    /// What exporting the pack in effect into `destination` is to do: copy the pack, and write into
    /// the copy what each of its documents is drawn with here -- the player's choices over the
    /// pack's own adjustments. `None` when there is no pack to export, and `Err` with why when the
    /// choices cannot be written out.
    ///
    /// The documents are the ones the folders were last walked for, which the skin menu does on its
    /// way in. A document chosen by hand from outside the pack is not the pack's and is not written
    /// of.
    pub(crate) fn export_request(&self, config: &Config, destination: &Path) -> Option<Result<ExportRequest, String>> {
        let pack = self.pack.clone().filter(|_| self.can_export())?;
        let mut documents: BTreeMap<String, DocumentAdjustments> = BTreeMap::new();
        for header in self.documents.iter().filter(|header| self.pack_paths.contains(&plain_path(&header.path))) {
            let chosen = self.customisation(config, &header.path.to_string_lossy());
            let written = chosen.and_then(|chosen| adjustments::written_for(header, &pack, chosen));
            if let (Some(name), Some(written)) = (adjustments::document_name(header), written) {
                documents.insert(name, written);
            }
        }
        Some(adjustments::text(documents).map(|adjustments| ExportRequest {
            pack,
            destination: destination.to_path_buf(),
            adjustments,
            limits: ExportLimits::default(),
        }))
    }

    /// The other screens whose document declares the row `row` of the document `screen` is to be
    /// drawn with: an option of the same name, an offset of the same name that may be moved along
    /// the same axis, or a colour of the same name, whichever of its rows `row` is. Empty for a file
    /// slot, whose files are each document's own.
    ///
    /// Rows are matched by name and nothing else. Two documents of one pack that mean the same
    /// thing by an option call it the same; nothing here ties them together, and each keeps its own
    /// value until the player puts one on the others ([`SkinLibrary::apply_to_peers`]).
    pub(crate) fn peers_for(&self, config: &Config, screen: i32, row: SkinRow) -> Vec<i32> {
        let Some(header) = self.header_of(config, screen) else {
            return Vec::new();
        };
        let others = || (0..SKIN_SCREEN_LABELS.len() as i32).filter(move |other| *other != screen);
        match row {
            SkinRow::Property(at) => {
                let Some(property) = header.properties.get(at) else {
                    return Vec::new();
                };
                others()
                    .filter(|other| self.header_of(config, *other).is_some_and(|peer| peer.properties.iter().any(|entry| entry.name == property.name)))
                    .collect()
            }
            SkinRow::Offset(at, axis) => {
                let Some(def) = header.offsets.get(at) else {
                    return Vec::new();
                };
                let declares = |peer: &SkinHeader| peer.offsets.iter().any(|entry| entry.name == def.name && axis.allowed(entry));
                others().filter(|other| self.header_of(config, *other).is_some_and(declares)).collect()
            }
            SkinRow::Color(at) | SkinRow::ColorChannel(at, _) => {
                let Some(def) = header.colors.get(at) else {
                    return Vec::new();
                };
                let declares = |peer: &SkinHeader| peer.colors.iter().any(|entry| entry.name == def.name);
                others().filter(|other| self.header_of(config, *other).is_some_and(declares)).collect()
            }
            SkinRow::File(_) | SkinRow::Export | SkinRow::ColorChannels => Vec::new(),
        }
    }

    /// Put the value one row of the document `screen` is to be drawn with stands on onto every
    /// other screen that declares the row ([`SkinLibrary::peers_for`]), and answer what that came
    /// to, or `None` for a row no other screen declares.
    ///
    /// An option is put on the item of the same name, and a screen whose option has no item of that
    /// name is passed over. An offset is moved along the one axis the row is of. A colour is put on
    /// whole from any of its rows, and a colour the player left to the skin is left to each
    /// screen's skin. Each value is stored as the player's own choice for that screen's document,
    /// which is read again when its screen is next drawn.
    pub(crate) fn apply_to_peers(&mut self, config: &mut Config, screen: i32, row: SkinRow) -> Option<AppliedToPeers> {
        let peers = self.peers_for(config, screen, row);
        if peers.is_empty() {
            return None;
        }
        let header = self.header_of(config, screen)?.clone();
        let stored = self.customisation_for(config, screen).cloned().unwrap_or_default();
        let mut outcome = AppliedToPeers { line: self.line_for(config, screen, row), ..AppliedToPeers::default() };
        for peer in peers {
            let Some((path, declared)) = self.document_path(config, peer).map(str::to_owned).zip(self.header_of(config, peer).cloned()) else {
                continue;
            };
            let taken = match row {
                SkinRow::Property(at) => header.properties.get(at).is_some_and(|property| {
                    let op = selected_option(property, stored.properties.get(&property.name).copied());
                    let item = property.item.iter().find(|item| item.op == op);
                    let theirs = declared.properties.iter().find(|entry| entry.name == property.name);
                    let found = item.zip(theirs).and_then(|(item, theirs)| theirs.item.iter().find(|entry| entry.name == item.name));
                    found.is_some_and(|found| {
                        config.skin.customise(&path).properties.insert(property.name.clone(), found.op);
                        true
                    })
                }),
                SkinRow::Offset(at, axis) => header.offsets.get(at).is_some_and(|def| {
                    let figure = axis.get(stored.offsets.get(&def.id).copied().unwrap_or_default());
                    let theirs = declared.offsets.iter().find(|entry| entry.name == def.name && axis.allowed(entry));
                    theirs.is_some_and(|theirs| {
                        let standing = self.customisation(config, &path).and_then(|entry| entry.offsets.get(&theirs.id).copied()).unwrap_or_default();
                        axis.set(config.skin.customise(&path).offsets.entry(theirs.id).or_insert(standing), figure);
                        true
                    })
                }),
                SkinRow::Color(at) | SkinRow::ColorChannel(at, _) => header.colors.get(at).is_some_and(|def| {
                    let chosen = stored.colors.get(&def.id).copied();
                    let theirs = declared.colors.iter().find(|entry| entry.name == def.name);
                    theirs.is_some_and(|theirs| {
                        match chosen {
                            Some(color) => {
                                config.skin.customise(&path).colors.insert(theirs.id, color);
                            }
                            None => {
                                if config.skin.customisation(&path).is_some_and(|entry| entry.colors.contains_key(&theirs.id)) {
                                    config.skin.customise(&path).colors.remove(&theirs.id);
                                }
                            }
                        }
                        true
                    })
                }),
                SkinRow::File(_) | SkinRow::Export | SkinRow::ColorChannels => false,
            };
            if taken {
                outcome.applied += 1;
                self.stale.insert(peer);
            } else {
                outcome.skipped += 1;
            }
        }
        self.settle_effective(config);
        Some(outcome)
    }

    /// Step the SKIN row through leaving the screen alone -- which draws the pack's document for it,
    /// or the built-in screen -- and every document that declares this screen.
    pub(crate) fn cycle_document(&mut self, config: &mut Config, delta: i32) -> bool {
        let candidates: Vec<String> = self.candidates(config).iter().map(|header| header.path.to_string_lossy().into_owned()).collect();
        let current = config.skin.document(config.skin.screen).map(str::to_owned);
        let at = current.as_deref().and_then(|path| candidates.iter().position(|entry| Path::new(entry) == Path::new(path)));
        let Some(next) = stepped(Some(at.map_or(0, |at| at + 1)), candidates.len() + 1, delta) else {
            return false;
        };
        let chosen = if next == 0 { None } else { candidates.get(next - 1).cloned() };
        if chosen == current {
            return false;
        }
        config.skin.select(config.skin.screen, chosen);
        self.stale.insert(config.skin.screen);
        self.settle_effective(config);
        true
    }

    /// Drop every choice the player made in the chosen document, and report whether there was one
    /// to drop. The document is then drawn as the pack's own adjustments have it, or as its author
    /// shipped it when the pack came with none.
    pub(crate) fn forget(&mut self, config: &mut Config) -> bool {
        let Some(path) = self.document_path(config, config.skin.screen).map(str::to_owned) else {
            return false;
        };
        if config.skin.customisation(&path).is_none() {
            return false;
        }
        config.skin.forget(&path);
        self.stale.insert(config.skin.screen);
        self.settle_effective(config);
        true
    }

    /// Whether the document chosen for the open screen is not the one that has been read: nothing
    /// has been read yet, the selection points somewhere else, or a choice has moved since.
    ///
    /// A document that failed to read is not retried on its own — the reason stays on the LOADED
    /// row until the player moves a choice or asks for a reload — so a broken document costs one
    /// parse rather than one per entry to the screen. That holds for the document that failed and
    /// no other: a screen that is since drawn with a different one reads it.
    pub(crate) fn needs_reload(&self, config: &Config) -> bool {
        self.needs_reload_for(config, config.skin.screen)
    }

    /// The same question asked about a screen other than the one the menu is configuring, which is
    /// how a screen the player walks into gets its document read without the menu being opened.
    ///
    /// A Lua skin that is already waiting for its screen has been asked for and is not asked for
    /// again.
    pub(crate) fn needs_reload_for(&self, config: &Config, screen: i32) -> bool {
        let Some(path) = self.document_path(config, screen) else {
            return self.loaded.contains_key(&screen) || self.waiting.contains_key(&screen) || self.errors.contains_key(&screen);
        };
        if self.stale.contains(&screen) {
            return true;
        }
        if let Some(waiting) = self.waiting.get(&screen) {
            return waiting != path;
        }
        if let Some(failure) = self.errors.get(&screen) {
            return failure.path != path;
        }
        self.loaded.get(&screen).is_none_or(|entry| entry.path != path)
    }

    /// Ask for the chosen document to be read with the choices made for it, so what is on screen is
    /// what the rows say. A document that cannot be read leaves the built-in screen drawing and the
    /// reason on the LOADED row.
    pub(crate) fn reload(&mut self, config: &Config) {
        self.request_for(config, config.skin.screen);
    }

    /// Ask for one screen's document, whichever screen the menu happens to be configuring.
    ///
    /// A document that is only data is read here and now, with no game behind it. A Lua skin is left
    /// waiting: it is read by [`SkinLibrary::read_waiting`] on the first frame of the screen it
    /// draws, against that screen's state.
    pub(crate) fn request_for(&mut self, config: &Config, screen: i32) {
        self.settle_effective(config);
        self.forget_read(screen);
        let Some(path) = self.readable_path(config, screen) else {
            return;
        };
        if is_lua_skin(Path::new(&path)) {
            self.waiting.insert(screen, path);
            return;
        }
        let outcome = self.read(config, &path, screen, SkinRead::unhosted(self.seed));
        self.settle(screen, path, outcome);
    }

    /// Read one screen's document here and now, whatever kind it is, against the host and the seed
    /// the caller brings: what a test does in place of drawing the screen's first frame.
    #[cfg(test)]
    pub(crate) fn reload_for(&mut self, config: &Config, screen: i32, read: SkinRead<'_>) {
        self.settle_effective(config);
        self.forget_read(screen);
        let Some(path) = self.readable_path(config, screen) else {
            return;
        };
        let outcome = self.read(config, &path, screen, read);
        self.settle(screen, path, outcome);
    }

    /// Whether one screen's Lua skin is waiting for the screen's first frame, or has been read on it
    /// and not yet taken in.
    pub(crate) fn is_waiting(&self, screen: i32) -> bool {
        self.waiting.contains_key(&screen)
    }

    /// Read the Lua skin waiting for `screen`, against the state of the screen that is drawing its
    /// first frame. Does nothing when no skin is waiting or it has been read already, so a screen
    /// calls this every frame and pays for one read.
    ///
    /// The whole skin runs here, on the frame loop, which is where the reference runs it too: a
    /// screen change waits for its skin. What comes out is taken in by [`SkinLibrary::adopt`].
    pub(crate) fn read_waiting(&self, config: &Config, screen: i32, read: SkinRead<'_>) {
        let Some(path) = self.waiting.get(&screen) else {
            return;
        };
        if self.arrived.borrow().contains_key(&screen) {
            return;
        }
        let outcome = self.read(config, path, screen, read);
        self.arrived.borrow_mut().insert(screen, Arrival { path: path.clone(), outcome });
    }

    /// Take in what [`SkinLibrary::read_waiting`] read for one screen, if it has.
    ///
    /// A read of a path the screen is no longer waiting for -- the selection moved while the frame
    /// was being drawn -- is dropped.
    pub(crate) fn adopt(&mut self, screen: i32) {
        let Some(arrival) = self.arrived.get_mut().remove(&screen) else {
            return;
        };
        if self.waiting.get(&screen) != Some(&arrival.path) {
            return;
        }
        self.waiting.remove(&screen);
        self.settle(screen, arrival.path, arrival.outcome);
    }

    /// The first line of why one screen's document could not be read, the first time it is asked
    /// for after the read failed, and `None` every time after: the reason is shown once, not once a
    /// frame.
    pub(crate) fn take_failure(&mut self, screen: i32) -> Option<String> {
        self.unannounced.remove(&screen)
    }

    /// The Lua skins of the pack in effect that could not be read far enough to say which screen
    /// they draw, each with the first line of why, the first time this is asked after the pack was
    /// read and nothing every time after. No screen is drawn with such a skin, so nothing else would
    /// ever say that it is there and broken. One the player chose for a screen by hand is not among
    /// them: the screen it was chosen for says so ([`SkinLibrary::take_failure`]).
    pub(crate) fn take_unreadable(&mut self) -> Vec<(PathBuf, String)> {
        std::mem::take(&mut self.unreadable)
    }

    /// Whether the document `screen` is to be drawn with was read and could not be, which leaves
    /// the built-in screen drawing until the file is fixed or another is chosen. A failure of a
    /// document the screen is no longer drawn with does not count.
    pub(crate) fn has_failed(&self, config: &Config, screen: i32) -> bool {
        let chosen = self.document_path(config, screen);
        self.errors.get(&screen).is_some_and(|failure| chosen == Some(failure.path.as_str()))
    }

    /// Why the document `screen` is to be drawn with could not be read, short enough to be read where
    /// there is little room: the first line of the reason, with the folder the document is in left
    /// out of every path in it. So it begins with the document's file name, and a file the document
    /// loads is named from the document's folder down. `None` unless [`SkinLibrary::has_failed`].
    pub(crate) fn failure_line(&self, config: &Config, screen: i32) -> Option<String> {
        let chosen = self.document_path(config, screen)?;
        let failure = self.errors.get(&screen).filter(|failure| failure.path == chosen)?;
        Some(reason_beside(&first_line(&failure.reason), Path::new(&failure.path)))
    }

    /// What is wrong with the pack in effect that may be why `screen` has no document: its folder is
    /// not on the disk, or a Lua skin in it could not be read far enough to say which screen it
    /// draws -- the first such file by name, why with the pack's folder left out of it, and how many
    /// more there are. `None` when the
    /// screen has a document, when it is a play screen this run leaves to the built-in note field,
    /// or when nothing is wrong with the pack.
    pub(crate) fn pack_trouble(&self, config: &Config, screen: i32) -> Option<String> {
        if self.plays_built_in(screen) || self.document_path(config, screen).is_some() || self.pack_moved(config) {
            return None;
        }
        if self.pack_missing {
            return Some(SkinInfoText::PackFolderMissing.get(language()).to_string());
        }
        let (file, reason) = self.pack_unread.iter().min_by_key(|(file, _)| file_name_key(file))?;
        let name = file.file_name().map_or_else(|| file.to_string_lossy(), |name| name.to_string_lossy());
        let reason = reason_beside(reason, file);
        let said = match reason.strip_prefix(name.as_ref()) {
            Some(after_the_name) => format!(" {}", after_the_name.trim_start()),
            None => format!(": {reason}"),
        };
        let more = match self.pack_unread.len() - 1 {
            0 => String::new(),
            more => SkinInfoText::AndMore.fill(language(), &[&more]),
        };
        Some(format!("{name}{}{said}{more}", SkinInfoText::DidNotRead.get(language())))
    }

    /// Why one screen's document could not be read.
    #[cfg(test)]
    pub(crate) fn failure(&self, screen: i32) -> Option<&str> {
        self.errors.get(&screen).map(|failure| failure.reason.as_str())
    }

    /// How many headers have been read from their files rather than answered from memory.
    #[cfg(test)]
    pub(crate) fn header_reads(&self) -> u64 {
        self.headers.reads
    }

    /// Mark every Lua skin that has been read as needing to be read again.
    ///
    /// A Lua skin builds its screen from the state the game was in when it ran, so one read for an
    /// earlier visit to a screen describes that visit. Called when a scene begins, which makes the
    /// next frame of each such screen ask for its skin afresh. A skin that failed to read is left
    /// alone: it is not run again on every entry to its screen.
    pub(crate) fn expire_scripted(&mut self) {
        let scripted = self.loaded.iter().filter(|(_, entry)| entry.skin.parser == ParserKind::Lua).map(|(screen, _)| *screen);
        self.stale.extend(scripted);
    }

    /// Mark the Lua skin read for one screen as needing to be read again, and no other screen's:
    /// what [`SkinLibrary::expire_scripted`] does for every screen, for the one screen whose state a
    /// read was made against and is no longer the state it is drawn from.
    pub(crate) fn expire_scripted_for(&mut self, screen: i32) {
        if self.loaded.get(&screen).is_some_and(|entry| entry.skin.parser == ParserKind::Lua) {
            self.stale.insert(screen);
        }
    }

    /// Let go of the Lua skin read for one screen, interpreter and all, so whatever draws the screen
    /// next reads it against its own state. A document that is only data holds no state and is kept,
    /// and so is a failure: a skin that could not be read is not read again for being looked at.
    pub(crate) fn drop_scripted_for(&mut self, screen: i32) {
        if self.loaded.get(&screen).is_some_and(|entry| entry.skin.parser == ParserKind::Lua) {
            self.forget_read(screen);
        }
    }

    /// Forget everything one screen's last read left behind.
    fn forget_read(&mut self, screen: i32) {
        self.stale.remove(&screen);
        self.errors.remove(&screen);
        self.loaded.remove(&screen);
        self.waiting.remove(&screen);
        self.unannounced.remove(&screen);
        self.arrived.get_mut().remove(&screen);
    }

    /// The path of the document `screen` is to be drawn with, when this build has a screen to draw
    /// it on.
    fn readable_path(&self, config: &Config, screen: i32) -> Option<String> {
        let path = self.document_path(config, screen)?;
        is_supported_skin_type(screen).then(|| path.to_owned())
    }

    /// The folder `document` may read files from: the pack's for a document found in the pack, and
    /// the skin folder for any other.
    ///
    /// A document is found in the pack whichever way its path spells Windows' verbatim prefix. The
    /// pack's own documents come back from their headers in more than one spelling -- a Lua skin's
    /// without the prefix, whatever the pack was named with -- and a path stored by hand may carry
    /// it or not.
    fn reading_root(&self, document: &Path) -> &Path {
        match self.pack.as_deref() {
            Some(pack) if self.pack_paths.contains(&plain_path(document)) => pack,
            _ => self.root.as_path(),
        }
    }

    /// Read the document at `path` whole, for `screen`.
    ///
    /// A document found in the pack may read the pack's folder and nothing above it; any other may
    /// read the skin folder ([`SkinLibrary::reading_root`]). Whatever the skin writes goes to the
    /// overlay kept for its pack beside the settings file, never into the skin's own folder. The
    /// choices it is read with are the player's over the pack's own ([`SkinLibrary::customisation`]).
    fn read(&self, config: &Config, path: &str, screen: i32, read: SkinRead<'_>) -> Result<Box<LoadedSkin>, String> {
        let document = Path::new(path);
        let root = self.reading_root(document);
        let chosen = self.customisation(config, path).cloned().unwrap_or_default();
        let user = SkinUserConfig {
            path: path.to_owned(),
            properties: chosen.properties,
            filepaths: chosen.filepaths,
            offsets: chosen.offsets,
            colors: chosen.colors,
        };
        let overlay = skin_overlay_folder(&self.settings_path, document);
        let mode = skin_type_mode(screen).unwrap_or(crate::MODE);
        let options = SkinLoadOptions { rng_seed: read.seed, write_overlay: Some(&overlay), ..SkinLoadOptions::new(root, &user, mode) };
        load_skin_with_host(document, options, read.host).map(Box::new).map_err(|error| error.to_string())
    }

    /// Record what a read of one screen's document came to.
    fn settle(&mut self, screen: i32, path: String, outcome: Result<Box<LoadedSkin>, String>) {
        match outcome {
            Ok(skin) => {
                let build = self.next_build;
                self.next_build += 1;
                self.loaded.insert(screen, LoadedDocument { skin, path, build });
            }
            Err(reason) => {
                self.unannounced.insert(screen, first_line(&reason));
                self.errors.insert(screen, ReadFailure { path, reason });
            }
        }
    }
}

/// The pack that should be in effect: the one the run was started with, otherwise the one the
/// configuration names, and otherwise the installed default pack.
fn wanted_pack<'a>(forced: Option<&'a Path>, config: &'a Config, default: Option<&'a Path>) -> Option<&'a Path> {
    forced.or_else(|| config.skin.pack_folder().map(Path::new)).or(default)
}

/// The pack a run draws, for a caller that holds no [`SkinLibrary`]: `forced` is the pack the run
/// was started with, and the default pack is looked for beside `settings_path` when it is needed.
pub(crate) fn pack_in_effect(forced: Option<&Path>, config: &Config, settings_path: &Path) -> Option<PathBuf> {
    match wanted_pack(forced, config, None) {
        Some(named) => Some(named.to_path_buf()),
        None => installed_default_pack(settings_path),
    }
}

/// A reason a document could not be read, with the folder the document is in left out of every path
/// in it: the document is named by its file's name, and a file it loads from its folder down.
///
/// The folder is looked for as the document's path spells it and without Windows' verbatim prefix
/// ([`plain_path`]): a path that was made canonical carries the prefix there, and the reason a
/// loader gives spells the same folder without it.
fn reason_beside(reason: &str, document: &Path) -> String {
    let Some(folder) = document.parent().filter(|folder| !folder.as_os_str().is_empty()) else {
        return reason.to_owned();
    };
    let spellings = [folder.to_string_lossy().into_owned(), plain_path(folder).to_string_lossy().into_owned()];
    spellings
        .iter()
        .fold(reason.to_owned(), |reason, folder| PATH_SEPARATORS.iter().fold(reason, |reason, separator| reason.replace(&format!("{folder}{separator}"), "")))
}

/// The first line of a reason, which is the part of it that is said on screen, with nothing in it a
/// line cannot be written with: a tab or any other control character is a space.
fn first_line(reason: &str) -> String {
    let line = reason.lines().next().unwrap_or_default();
    line.chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect::<String>().trim().to_owned()
}

/// The pack an environment names, or `None` for a variable that is unset or blank.
pub(crate) fn pack_from_environment(value: Option<OsString>) -> Option<PathBuf> {
    value.filter(|value| !value.to_string_lossy().trim().is_empty()).map(PathBuf::from)
}

/// What a pack's documents are ordered by when two of them declare the same screen: the file name,
/// ignoring case.
fn file_name_key(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().to_ascii_uppercase()).unwrap_or_default()
}

/// Whether two paths name one document, however each spells Windows' verbatim prefix
/// ([`plain_path`]): `\\?\C:\skins\pack\play.luaskin` is `C:\skins\pack\play.luaskin`.
fn same_document(one: &Path, other: &Path) -> bool {
    plain_path(one) == plain_path(other)
}

/// Whether the skin leaves any decision to Lua -- a function a Lua skin handed over, or a script a
/// document wrote as a string -- which is worth saying on the LOADED row because it is the one part
/// of a skin that runs rather than being read.
fn uses_lua(skin: &LoadedSkin) -> bool {
    skin.runtime().is_some_and(|runtime| runtime.function_count() > 0)
}

/// The directory documents are looked for in: the one the row names, or [`DEFAULT_SKIN_FOLDER`]
/// beside the settings file.
pub(crate) fn skin_root(settings_path: &Path, config: &Config) -> PathBuf {
    match config.skin.folder.as_deref() {
        Some(folder) => PathBuf::from(folder),
        None => settings_path.parent().unwrap_or(Path::new(".")).join(DEFAULT_SKIN_FOLDER),
    }
}

/// Whether a file name is one a skin document is written under.
fn is_document(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| DOCUMENT_EXTENSIONS.iter().any(|known| extension.eq_ignore_ascii_case(known)))
}

/// What the skin menu shows for a row whose declaration is no longer there, which is what a document
/// edited between two runs leaves behind.
fn missing_row() -> (String, String) {
    (NONE_VALUE.to_string(), NONE_VALUE.to_string())
}

/// One row's label: its category and its own name, or its own name when the document gave it no
/// category.
fn labelled(category: &str, name: &str) -> String {
    let name = if name.trim().is_empty() { NONE_VALUE } else { name };
    if category.trim().is_empty() {
        name.to_ascii_uppercase()
    } else {
        format!("{}{CATEGORY_SEPARATOR}{}", category.to_ascii_uppercase(), name.to_ascii_uppercase())
    }
}

/// What a colour row is called: its category and the name the document shows for it.
fn color_label(def: &ColorDef) -> String {
    labelled(&def.category, def.display_name())
}

/// What a colour row reads: the colour that is set for it, or that the skin's own is in force.
pub(crate) fn color_value(set: Option<SkinColor>) -> String {
    set.map_or_else(|| DEFAULT_VALUE.to_string(), hex_color)
}

/// What the EXPORT row shows.
fn export_row() -> (String, String) {
    (SkinInfoText::ExportRow.get(language()).to_string(), ACTION_VALUE.to_string())
}

/// What a pack's own adjustments and the player's choices come to for one document: every row the
/// player stored a choice for stands on it, and every other stands where the pack put it. An offset
/// is one row for this, whichever of its axes the player moved: it is stored whole, begun from
/// where the pack had it ([`SkinLibrary::set_number_for`]).
fn merged(given: &SkinCustomisation, own: Option<&SkinCustomisation>) -> SkinCustomisation {
    let mut merged = given.clone();
    if let Some(own) = own {
        merged.properties.extend(own.properties.iter().map(|(name, op)| (name.clone(), *op)));
        merged.filepaths.extend(own.filepaths.iter().map(|(name, file)| (name.clone(), file.clone())));
        merged.offsets.extend(own.offsets.iter().map(|(id, offset)| (*id, *offset)));
        merged.colors.extend(own.colors.iter().map(|(id, color)| (*id, *color)));
    }
    merged
}

/// The name of the option a customisation row is switched to.
fn property_value(property: &PropertyDef, chosen: Option<i32>) -> String {
    let op = selected_option(property, chosen);
    property.item.iter().find(|item| item.op == op).map_or_else(|| NONE_VALUE.to_string(), |item| item.name.to_ascii_uppercase())
}

/// The file a slot is filled with: the player's choice, the document's own suggestion, or the first
/// candidate the pattern matched.
fn file_value(file: &CustomFile, chosen: Option<&str>) -> String {
    if let Some(chosen) = chosen.filter(|name| file.candidates.iter().any(|candidate| candidate == name)) {
        return chosen.to_owned();
    }
    if let Some(default) = file.default.as_deref().filter(|name| file.candidates.iter().any(|candidate| candidate == name)) {
        return default.to_owned();
    }
    file.candidates.first().cloned().unwrap_or_else(|| RANDOM_SELECTION.to_owned())
}

/// One step around a list, or `None` when the list is empty or nothing is on it yet.
fn stepped(at: Option<usize>, len: usize, delta: i32) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let at = at.unwrap_or_default();
    Some((at as i32 + delta).rem_euclid(len as i32) as usize)
}

#[cfg(test)]
pub(crate) mod color_fixtures;
#[cfg(test)]
mod color_tests;
#[cfg(test)]
mod default_pack_tests;
#[cfg(test)]
mod export_tests;
#[cfg(test)]
pub(crate) mod fixtures;
#[cfg(test)]
mod tests;
