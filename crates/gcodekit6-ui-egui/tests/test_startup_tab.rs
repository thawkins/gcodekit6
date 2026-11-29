//! The app opens on the page the Startup Tab setting (Preferences > User Interface) names,
//! and on Machine Control without it.

use std::path::{Path, PathBuf};

use gcodekit6_settings::SettingsManager;
use gcodekit6_settings::config::{Config, StartupTab};
use gcodekit6_ui_egui::workspace::Page;
use gcodekit6_ui_egui::{AppState, GcodeKitApp};

/// A fresh scratch folder `target/temp/egui_startup_tab/<name>-<pid>`.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/temp/egui_startup_tab")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

/// The page the app opens on with `config`, its libraries in a scratch folder.
fn start_page(name: &str, config: Config) -> Page {
    let dir = scratch(name);
    let state = AppState::new(
        SettingsManager::detached(config),
        crate::test_smoke::native_decision(),
    )
    .with_device_file(dir.join("devices.json"))
    .with_tools_file(dir.join("custom_tools.json"))
    .with_materials_file(dir.join("custom_materials.json"));
    GcodeKitApp::from_state(state).page()
}

#[test]
fn test_startup_tab_default_opens_machine_control() {
    assert_eq!(
        start_page("default", Config::default()),
        Page::MachineControl
    );
}

#[test]
fn test_startup_tab_opens_the_chosen_page() {
    for page in Page::ALL {
        let mut config = Config::default();
        config.ui.startup_tab = page.startup_tab();
        let name = format!("{page:?}");
        assert_eq!(start_page(&name, config), page);
    }
    let mut config = Config::default();
    config.ui.startup_tab = StartupTab::Devices;
    assert_eq!(start_page("devices", config), Page::DeviceManager);
}
