//! An older settings file's Preferences > Machine jog step, jog feed and X/Y/Z travel move
//! into the active device profile once, only into fields that still hold the defaults.

use std::path::{Path, PathBuf};

use gcodekit6_devicedb::DeviceProfile;
use gcodekit6_settings::SettingsManager;
use gcodekit6_settings::migrate::ConfigDirs;
use gcodekit6_ui_egui::{AppState, GcodeKitApp};

use crate::machine_support::app_harness;

const OLD: &str = "[machine]\njog_increment = 2.5\njog_feed_rate = 1500.0\nx_limit = 420.0\n";

/// A fresh `target/temp/egui_legacy_jog/<name>-<pid>` folder with `config.toml` holding
/// `toml` and `devices.json` holding `profile` as the active one.
fn folder(name: &str, toml: &str, profile: &DeviceProfile) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/temp/egui_legacy_jog")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    std::fs::write(dir.join("config.toml"), toml).expect("write config.toml");
    let json = serde_json::json!({ "active_id": profile.id, "profiles": [profile] });
    std::fs::write(dir.join("devices.json"), json.to_string()).expect("write devices.json");
    dir
}

/// Starts the app over `dir` for two frames and returns the active profile it saved and
/// whether the settings now mark the old keys as moved.
fn run(dir: &Path) -> (DeviceProfile, bool) {
    let (settings, _) =
        SettingsManager::open(ConfigDirs::new(dir.join("legacy"), dir.to_path_buf()));
    let state = AppState::new(settings, crate::test_smoke::native_decision())
        .with_device_file(dir.join("devices.json"));
    let mut harness = app_harness(GcodeKitApp::from_state(state));
    harness.step();
    harness.step();
    let app = harness.state();
    let profile = app
        .device_manager()
        .active_profile()
        .expect("an active profile");
    (profile, app.state().config().machine.legacy_jog_moved)
}

fn profile() -> DeviceProfile {
    DeviceProfile {
        id: "router".to_string(),
        name: "Router".to_string(),
        ..DeviceProfile::default()
    }
}

#[test]
fn test_legacy_jog_moves_into_the_active_profile_once() {
    let dir = folder("once", OLD, &profile());
    let (moved, marked) = run(&dir);
    assert!(marked, "the move is not recorded");
    assert_eq!(moved.jog_step_mm, 2.5);
    assert_eq!(moved.jog_feed_rate, 1500.0);
    assert_eq!((moved.x_axis.min, moved.x_axis.max), (0.0, 420.0));
    // Set back to the default in the Device Manager: the old keys do not come back.
    let json = serde_json::json!({ "active_id": "router", "profiles": [profile()] });
    std::fs::write(dir.join("devices.json"), json.to_string()).expect("rewrite devices.json");
    let (again, _) = run(&dir);
    assert_eq!(again.jog_step_mm, 1.0);
}

#[test]
fn test_legacy_jog_keeps_the_profiles_own_values() {
    let own = DeviceProfile {
        jog_step_mm: 5.0,
        ..profile()
    };
    let dir = folder("own", OLD, &own);
    let (kept, marked) = run(&dir);
    assert!(marked);
    assert_eq!(kept.jog_step_mm, 5.0);
    assert_eq!(kept.jog_feed_rate, 1500.0);
}
