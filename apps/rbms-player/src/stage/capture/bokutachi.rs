//! The rows of the settings screen that send runs to Bokutachi, switched on and with a key typed. The
//! key is a secret, so the screen shows neither it nor how long it is, which is held wherever the
//! tests run.

use rbms_config::{SettingId, UNSET_VALUE};

use super::*;
use crate::ir_panel::PASSWORD_MASK_MAX;

#[test]
fn the_rows_for_bokutachi_show_that_there_is_a_key_and_not_the_key() {
    let mut app = browse_app(&default_pack(), "bokutachi").expect("the library is scanned");
    assert_eq!(app.shared.setting_line(SettingId::BokutachiKey).1, UNSET_VALUE);
    app.shared.config.network.bokutachi_send = true;
    app.shared.config.network.bokutachi_token = Some("0123456789".repeat(4));
    assert_eq!(app.shared.setting_line(SettingId::BokutachiKey).1, "*".repeat(PASSWORD_MASK_MAX));
    capture_setting(&mut app, SettingId::BokutachiKey, "bokutachi-settings");
}
