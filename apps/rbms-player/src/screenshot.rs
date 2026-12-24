//! The picture a player saves of what is on the screen: where it goes, and what it is called.
//!
//! The key is read on every screen before the screen sees it ([`crate::stage::Stage::handle_key`]).
//! The frame drawn next is read back from the GPU ([`crate::gpu::Gpu::ask_for_picture`]), so the
//! picture has the background and everything else only the GPU holds, and it is unpacked, packed
//! as a PNG and written on the save thread.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rbms_skin::lua::{LocalTime, local_time};
use rbms_store::StagedWrite;

use crate::AppShared;
use crate::gpu::{FrameRead, GpuError, Pixels};
use crate::notify::{Level, notify_text};
use crate::text::notices::NoticeText;

/// The folder every desktop keeps pictures in, inside the home folder, and the one inside it that
/// is this application's.
const PICTURES_FOLDER: &str = "Pictures";
const APP_FOLDER: &str = "R-BMS";

/// The folder pictures go to beside the settings, for a home with no pictures folder.
const FALLBACK_FOLDER: &str = "screenshots";

/// What a picture is called when the clock cannot be read as a date.
const UNDATED: &str = "screenshot";

const EXTENSION: &str = "png";

/// How many pictures of one second are told apart by a number.
const PICTURES_A_SECOND: u32 = 1000;

/// Where pictures are kept: the player's own pictures folder when the home has one, where they are
/// easy to find, and beside the settings otherwise.
pub(crate) fn folder(home: Option<&Path>, config_dir: &Path) -> PathBuf {
    home.map(|home| home.join(PICTURES_FOLDER))
        .filter(|pictures| pictures.is_dir())
        .map_or_else(|| config_dir.join(FALLBACK_FOLDER), |pictures| pictures.join(APP_FOLDER))
}

/// The player's home folder, as the settings folder is found from.
fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from)
}

/// The name of a picture taken at `at`, without its extension.
fn stem(at: &LocalTime) -> String {
    format!("{:04}{:02}{:02}-{:02}{:02}{:02}", at.year, at.month, at.day, at.hour, at.minute, at.second)
}

/// The first name of `stem`'s that no file in `folder` has.
fn free_path(folder: &Path, stem: &str) -> PathBuf {
    let numbered = (2..PICTURES_A_SECOND).map(|number| format!("{stem}-{number}"));
    let names = std::iter::once(stem.to_string()).chain(numbered);
    let mut paths = names.map(|name| folder.join(name).with_extension(EXTENSION));
    paths.find(|path| !path.exists()).unwrap_or_else(|| folder.join(stem).with_extension(EXTENSION))
}

/// Write `pixels` into `folder` as a PNG named after the moment it was taken. Returns where it went.
pub(crate) fn write(folder: &Path, taken: SystemTime, pixels: Pixels) -> std::io::Result<PathBuf> {
    let Pixels { width, height, rgba } = pixels.opaque();
    let mut png = Cursor::new(Vec::new());
    image::write_buffer_with_format(&mut png, &rgba, width, height, image::ExtendedColorType::Rgba8, image::ImageFormat::Png).map_err(std::io::Error::other)?;
    let seconds = taken.duration_since(UNIX_EPOCH).ok().and_then(|since| i64::try_from(since.as_secs()).ok());
    let stem = seconds.and_then(local_time).map_or_else(|| UNDATED.to_string(), |at| stem(&at));
    let path = free_path(folder, &stem);
    StagedWrite::create(&path)?.finish(png.get_ref())?;
    Ok(path)
}

impl AppShared {
    /// Hand a picture whose pixels are back to the save thread, which says where it went.
    pub(crate) fn save_screenshot(&self, picture: Result<FrameRead, GpuError>) {
        match picture {
            Ok(read) => {
                let config_dir = self.settings_path.parent().unwrap_or(Path::new("."));
                self.saves.save_screenshot(folder(home().as_deref(), config_dir), SystemTime::now(), move || read.into_pixels());
            }
            Err(error) => notify_text(Level::Error, NoticeText::ScreenshotNotSaved, &[&error]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2023-11-14 22:13:20 UTC.
    const TAKEN: u64 = 1_700_000_000;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rbms-screenshot-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).expect("a temp folder is made");
        dir
    }

    #[test]
    fn pictures_go_to_the_pictures_folder_and_beside_the_settings_without_one() {
        let home = temp_dir("home");
        let settings = home.join("settings");
        assert_eq!(folder(Some(&home), &settings), settings.join("screenshots"));
        std::fs::create_dir(home.join(PICTURES_FOLDER)).expect("a pictures folder is made");
        assert_eq!(folder(Some(&home), &settings), home.join("Pictures").join("R-BMS"));
        assert_eq!(folder(None, &settings), settings.join("screenshots"));
    }

    #[test]
    fn a_picture_is_named_after_its_moment() {
        assert_eq!(stem(&LocalTime { year: 2026, month: 1, day: 2, hour: 3, minute: 4, second: 5 }), "20260102-030405");
    }

    /// Two pictures of one second are two files, and what is written reads back as what was drawn
    /// with nothing of it see-through.
    #[test]
    fn a_picture_written_reads_back_and_never_replaces_another() {
        let dir = temp_dir("write").join("made");
        let taken = UNIX_EPOCH + std::time::Duration::from_secs(TAKEN);
        let pixels = Pixels { width: 2, height: 1, rgba: vec![10, 20, 30, 0, 40, 50, 60, 255] };
        let first = write(&dir, taken, pixels.clone()).expect("the first is written");
        let second = write(&dir, taken, pixels).expect("the second is written");
        assert_ne!(first, second);
        let read = image::open(&second).expect("a png reads").to_rgba8();
        assert_eq!((read.width(), read.height(), read.into_raw()), (2, 1, vec![10, 20, 30, 255, 40, 50, 60, 255]));
        assert_eq!(first.extension().and_then(|e| e.to_str()), Some("png"));
    }
}
