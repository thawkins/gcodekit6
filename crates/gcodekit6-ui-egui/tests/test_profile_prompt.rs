//! The startup "Choose a device profile" prompt: shown once when the profiles file names
//! no valid active profile, Set Active makes the chosen profile active (Machine Control
//! then uses it), Open Device Manager shows that page, Not now closes it for the run, and a
//! quit is never held up by it. A first start (no file yet) shows it with the new default
//! profile preselected; no prompt when a profile is active.

use std::path::{Path, PathBuf};

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gcodekit6_settings::SettingsManager;
use gcodekit6_settings::config::Config;
use gcodekit6_ui_egui::commands::Command;
use gcodekit6_ui_egui::workspace::Page;
use gcodekit6_ui_egui::{AppState, GcodeKitApp};

use crate::machine_support::prompt_harness;
use crate::test_device_manager::GTK_DEVICES;

const TITLE: &str = "Choose a device profile";

/// `devices.json` in a fresh scratch folder, holding `content` when given.
fn devices_file(name: &str, content: Option<&str>) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/temp/egui_profile_prompt")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    let file = dir.join("devices.json");
    if let Some(content) = content {
        std::fs::write(&file, content).expect("write devices.json");
    }
    file
}

/// The GTK fixture's two profiles with no active one.
fn without_active() -> String {
    GTK_DEVICES.replace("\"active_id\": \"b-laser\"", "\"active_id\": null")
}

/// The app over `file`, a few frames in.
fn app(file: &Path) -> Harness<'static, GcodeKitApp> {
    let state = AppState::new(
        SettingsManager::detached(Config::default()),
        crate::test_smoke::native_decision(),
    )
    .with_device_file(file.to_path_buf());
    let mut h = prompt_harness(GcodeKitApp::from_state(state));
    h.run_steps(3);
    h
}

fn shown(h: &Harness<'_, GcodeKitApp>) -> bool {
    h.query_by_label(TITLE).is_some()
}

fn click(h: &mut Harness<'_, GcodeKitApp>, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(3);
}

#[test]
fn test_profile_prompt_shows_without_an_active_profile() {
    let file = devices_file("shows", Some(&without_active()));
    let h = app(&file);
    assert!(shown(&h), "prompt not shown");
    for label in ["Set Active", "Open Device Manager", "Not now"] {
        assert!(h.query_by_label(label).is_some(), "{label} missing");
    }
    // The first profile by name is preselected (and was made active meanwhile).
    let device = h.get_by_role_and_label(Role::ComboBox, "Device:");
    assert_eq!(device.value().as_deref(), Some("Diode Laser"));
}

#[test]
fn test_profile_prompt_set_active_sets_the_chosen_profile_and_closes() {
    let file = devices_file("set_active", Some(&without_active()));
    let mut h = app(&file);
    h.get_by_role_and_label(Role::ComboBox, "Device:").click();
    h.run_steps(3);
    click(&mut h, "Router 4040");
    click(&mut h, "Set Active");
    assert!(!shown(&h), "prompt still shown");
    assert_eq!(
        h.state().active_device().map(|p| p.name).as_deref(),
        Some("Router 4040")
    );
    let manager = gcodekit6_devicedb::DeviceManager::new(file.clone());
    manager.load().expect("devices.json loads");
    assert_eq!(
        manager.get_active_profile().map(|p| p.id).as_deref(),
        Some("a-router")
    );
    // The status bar shows the new active profile.
    assert!(
        h.query_all_by_value("Router 4040 | GrblHal | CncMill")
            .next()
            .is_some(),
        "status bar does not show the router"
    );
    // The Designer takes the router's work area, as after the Device Manager's Set Active.
    assert_eq!(
        h.state().designer().borrow().work_area(),
        (0.0, 0.0, 400.0, 400.0)
    );
}

#[test]
fn test_profile_prompt_open_device_manager_shows_the_page() {
    let file = devices_file("open_manager", Some(&without_active()));
    let mut h = app(&file);
    click(&mut h, "Open Device Manager");
    assert!(!shown(&h), "prompt still shown");
    assert_eq!(h.state().page(), Page::DeviceManager);
}

#[test]
fn test_profile_prompt_not_now_stays_dismissed() {
    let file = devices_file("not_now", Some(&without_active()));
    let mut h = app(&file);
    click(&mut h, "Not now");
    assert!(!shown(&h), "prompt still shown");
    h.state_mut().dispatch(Command::OpenDeviceManager);
    h.run_steps(3);
    h.state_mut().show_page(Page::MachineControl);
    h.run_steps(3);
    assert!(!shown(&h), "prompt shown again in the same run");
}

#[test]
fn test_profile_prompt_does_not_hold_up_a_quit() {
    let file = devices_file("quit", Some(&without_active()));
    let mut h = app(&file);
    assert!(shown(&h), "prompt not shown");
    h.state_mut().dispatch(Command::Quit);
    h.run_steps(3);
    assert!(!shown(&h), "prompt still shown after quit");
    assert!(h.state().quit_confirmed(), "quit held up");
}

#[test]
fn test_profile_prompt_not_shown_with_an_active_profile() {
    let file = devices_file("active", Some(GTK_DEVICES));
    let h = app(&file);
    assert!(!shown(&h), "prompt shown");
    assert!(h.state().active_device().is_some());
}

#[test]
fn test_profile_prompt_first_start_preselects_the_new_default_profile() {
    let file = devices_file("first_start", None);
    let h = app(&file);
    assert!(shown(&h), "prompt not shown on first start");
    // The default profile was created and made active (no file is ever left without one).
    let default = h.state().active_device().expect("default profile active");
    assert_eq!(h.state().device_manager().profiles().len(), 1);
    let device = h.get_by_role_and_label(Role::ComboBox, "Device:");
    assert_eq!(device.value().as_deref(), Some(default.name.as_str()));
}
