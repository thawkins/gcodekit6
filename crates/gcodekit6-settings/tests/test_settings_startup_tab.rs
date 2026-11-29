//! The Startup Tab setting (`ui.startup_tab`): it is saved and loaded back, and settings
//! files written before it came back (without the key) or by the GTK build (with its page
//! names) still load.
//!
//! Every test works in a directory of its own under `target/temp`.

use gcodekit6_settings::migrate::ConfigDirs;
use gcodekit6_settings::{Config, SettingsManager, StartupTab};
use std::path::PathBuf;

/// A fresh `target/temp/settings_startup_tab/<test>-<pid>` directory.
fn scratch(test: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/temp/settings_startup_tab")
        .join(format!("{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

/// The settings a `config.toml` holding `toml` loads to.
fn load_toml(test: &str, toml: &str) -> Config {
    let path = scratch(test).join("config.toml");
    std::fs::write(&path, toml).expect("write config.toml");
    Config::load_from_file(&path).expect("config.toml loads")
}

#[test]
fn test_startup_tab_round_trips() {
    let root = scratch("test_startup_tab_round_trips");
    let dirs = ConfigDirs::new(root.join("legacy"), root.join("new"));
    let mut config = Config::default();
    assert_eq!(config.ui.startup_tab, StartupTab::Machine);
    config.ui.startup_tab = StartupTab::Designer;
    SettingsManager::save(&dirs, &config).expect("save");

    let (reloaded, error) = SettingsManager::load(&dirs);
    assert!(error.is_none(), "{error:?}");
    assert_eq!(reloaded.ui.startup_tab, StartupTab::Designer);
}

#[test]
fn test_startup_tab_missing_key_is_machine_control() {
    let config = load_toml(
        "test_startup_tab_missing_key_is_machine_control",
        "[ui]\nlanguage = \"de\"\n",
    );
    assert_eq!(config.ui.startup_tab, StartupTab::Machine);
    assert_eq!(config.ui.language, "de");
}

#[test]
fn test_startup_tab_gtk_names_load() {
    for (name, tab) in [
        ("machine", StartupTab::Machine),
        ("console", StartupTab::Machine),
        ("editor", StartupTab::Machine),
        ("visualizer", StartupTab::Visualizer),
        ("camtools", StartupTab::CamTools),
        ("designer", StartupTab::Designer),
        ("deviceinfo", StartupTab::Config),
        ("config", StartupTab::Config),
        ("devices", StartupTab::Devices),
        ("tools", StartupTab::Tools),
        ("materials", StartupTab::Materials),
    ] {
        let config = load_toml(
            &format!("test_startup_tab_gtk_names_load-{name}"),
            &format!("[ui]\nstartup_tab = \"{name}\"\n"),
        );
        assert_eq!(config.ui.startup_tab, tab, "{name}");
    }

    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/gtk_config/config.json");
    let config = Config::load_from_file(&fixture).expect("legacy config.json loads");
    assert_eq!(config.ui.startup_tab, StartupTab::Machine);
}
