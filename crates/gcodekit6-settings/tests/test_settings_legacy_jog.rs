//! The old Preferences > Machine keys (`jog_increment`, `jog_feed_rate`, `x_limit`..`z_limit`)
//! load into `MachineSettings::legacy`; `legacy_jog_moved` records that a profile took them.

use std::path::PathBuf;

use gcodekit6_settings::SettingsManager;
use gcodekit6_settings::migrate::ConfigDirs;

/// A fresh `target/temp/settings_legacy_jog/<test>-<pid>` folder holding `config.toml`.
fn dirs(test: &str, toml: &str) -> ConfigDirs {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/temp/settings_legacy_jog")
        .join(format!("{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    std::fs::write(dir.join("config.toml"), toml).expect("write config.toml");
    ConfigDirs::new(dir.join("legacy"), dir)
}

const OLD: &str =
    "[machine]\njog_increment = 2.5\njog_feed_rate = 1500.0\nx_limit = 420.0\na_limit = 270.0\n";

#[test]
fn test_settings_legacy_jog_keys_load_and_persist_until_cleared() {
    let dirs = dirs("persist", OLD);
    let (config, problem) = SettingsManager::load(&dirs);
    assert!(problem.is_none(), "{problem:?}");
    let legacy = &config.machine.legacy;
    assert_eq!(legacy.jog_increment, Some(2.5));
    assert_eq!(legacy.jog_feed_rate, Some(1500.0));
    assert_eq!(legacy.x_limit, Some(420.0));
    assert_eq!(legacy.y_limit, None);
    assert!(!config.machine.legacy_jog_moved);
    // Marked as moved: the mark is saved, and the old keys still load.
    let mut moved = config.clone();
    moved.machine.legacy_jog_moved = true;
    SettingsManager::save(&dirs, &moved).expect("save");
    let (again, _) = SettingsManager::load(&dirs);
    assert!(again.machine.legacy_jog_moved);
    assert_eq!(again.machine.legacy, config.machine.legacy);
    assert_eq!(again.machine.a_limit, 270.0);
}

#[test]
fn test_settings_legacy_jog_empty_without_old_keys() {
    let dirs = dirs("empty", "[machine]\na_limit = 270.0\n");
    let (config, _) = SettingsManager::load(&dirs);
    assert!(config.machine.legacy.is_empty());
    assert!(!config.machine.legacy_jog_moved);
}
