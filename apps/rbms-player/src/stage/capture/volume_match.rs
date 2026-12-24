//! The row of the settings screen that plays every chart about equally loud, switched on.

use rbms_config::SettingId;

use super::*;

#[test]
fn the_row_that_matches_the_volume_of_charts_is_under_the_volumes() {
    let mut app = browse_app(&default_pack(), "volume-match").expect("the library is scanned");
    app.shared.config.audio.volume_match = true;
    capture_setting(&mut app, SettingId::VolumeMatch, "volume-match");
}
