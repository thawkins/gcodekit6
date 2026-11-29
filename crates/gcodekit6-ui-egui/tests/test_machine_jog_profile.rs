//! Machine Control's jog step, jog feed and X/Y/Z travel (the jog clamp and the Machine
//! Limits readout) come from the active device profile, and from a profile's defaults
//! without one; `$130`-`$132` still win once reported.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gcodekit6_app::test_support::{LoopbackShared, Wrote};
use gcodekit6_devicedb::{AxisLimits, DeviceProfile};
use gcodekit6_ui_egui::GcodeKitApp;

use crate::machine_support::{
    app_harness, connect, loopback_config, loopback_state_with, step_until, wait_until,
};
use crate::test_machine_pane::{pointer_button, report_state};

/// A profiles file in a fresh `target/temp/egui_jog_profile/<name>-<pid>` folder, holding
/// `profile` as the active one.
fn devices_file(name: &str, profile: &DeviceProfile) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/temp/egui_jog_profile")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    let file = dir.join("devices.json");
    let json = serde_json::json!({
        "active_id": profile.id,
        "profiles": [profile],
    });
    std::fs::write(&file, json.to_string()).expect("write devices.json");
    file
}

/// A router: jog step 5 mm at 2500 mm/min, X -150..250 (400 mm), Y 0..300, Z -80..0.
fn router() -> DeviceProfile {
    let axis = |min: f64, max: f64| AxisLimits {
        min,
        max,
        enabled: true,
    };
    DeviceProfile {
        id: "router".to_string(),
        name: "Router".to_string(),
        x_axis: axis(-150.0, 250.0),
        y_axis: axis(0.0, 300.0),
        z_axis: axis(-80.0, 0.0),
        jog_step_mm: 5.0,
        jog_feed_rate: 2500.0,
        ..DeviceProfile::default()
    }
}

/// A connected app whose active profile is `profile` (none when `None`), idle at
/// machine position X-100.
fn app(
    name: &str,
    profile: Option<&DeviceProfile>,
) -> (Harness<'static, GcodeKitApp>, Arc<LoopbackShared>) {
    let (mut state, shared) = loopback_state_with(loopback_config(), Duration::from_millis(1));
    if let Some(profile) = profile {
        state = state.with_device_file(devices_file(name, profile));
    }
    connect(&mut state);
    let mut harness = app_harness(GcodeKitApp::from_state(state));
    harness.step();
    harness.step();
    report_state(
        &mut harness,
        &shared,
        "<Idle|MPos:-100.000,0.000,0.000|FS:0,0>",
        "Idle",
    );
    (harness, shared)
}

/// The `$J` lines written so far.
fn jog_lines(shared: &LoopbackShared) -> Vec<String> {
    shared
        .log()
        .into_iter()
        .filter_map(|w| match w {
            Wrote::Line(line) if line.starts_with("$J=") => Some(line),
            Wrote::Line(_) | Wrote::Realtime(_) => None,
        })
        .collect()
}

/// Clicks the jog button `label` (step mode) and returns the jog line it wrote.
fn step_jog(
    harness: &mut Harness<'_, GcodeKitApp>,
    shared: &LoopbackShared,
    label: &str,
) -> String {
    let before = jog_lines(shared).len();
    harness.get_by_label(label).click();
    harness.step();
    assert!(
        wait_until(|| jog_lines(shared).len() == before + 1),
        "{:?}",
        shared.log()
    );
    jog_lines(shared).pop().expect("a jog line")
}

/// Holds the jog button `label` (continuous mode) and returns the jog line it wrote.
fn hold_jog(
    harness: &mut Harness<'_, GcodeKitApp>,
    shared: &LoopbackShared,
    label: &str,
) -> String {
    harness.get_by_label("Continuous").click();
    harness.step();
    let before = jog_lines(shared).len();
    let at = harness.get_by_label(label).rect().center();
    pointer_button(harness, at, true);
    harness.step();
    assert!(
        wait_until(|| jog_lines(shared).len() == before + 1),
        "{:?}",
        shared.log()
    );
    pointer_button(harness, at, false);
    harness.step();
    jog_lines(shared).pop().expect("a jog line")
}

#[test]
fn test_jog_step_feed_and_travel_come_from_the_active_profile() {
    let (mut harness, shared) = app("router", Some(&router()));
    assert_eq!(
        step_jog(&mut harness, &shared, "Jog X+"),
        "$J=G91 G21 X5.00 F2500"
    );
    // Machine Limits: the profile's min - max until `$130`-`$132` are read.
    assert!(
        harness.query_by_label("-150.00 - 250.00 mm").is_some(),
        "X range"
    );
    assert!(
        harness.query_by_label("0.00 - 300.00 mm").is_some(),
        "Y range"
    );
    assert!(
        harness.query_by_label("-80.00 - 0.00 mm").is_some(),
        "Z range"
    );
    // A hold toward X- moves at most the travel left: 400 - 100 = 300 mm.
    assert_eq!(
        hold_jog(&mut harness, &shared, "Jog X-"),
        "$J=G91 G21 X-300.00 F2500"
    );
}

#[test]
fn test_jog_without_a_profile_uses_the_profile_defaults() {
    let (mut harness, shared) = app("none", None);
    assert_eq!(
        step_jog(&mut harness, &shared, "Jog X+"),
        "$J=G91 G21 X1.00 F1000"
    );
    // DeviceProfile::default(): X 0..200, Y 0..200, Z 0..100.
    assert_eq!(harness.query_all_by_label("0.00 - 200.00 mm").count(), 2);
    assert!(harness.query_by_label("0.00 - 100.00 mm").is_some());
}

#[test]
fn test_reported_travel_wins_over_the_profile() {
    let (mut harness, shared) = app("reported", Some(&router()));
    shared.inject("$130=120.000\n");
    assert!(
        step_until(&mut harness, |app| app.state().machine.status().grbl_travel
            [0]
            == Some(120.0)),
        "$130 not read"
    );
    harness.step();
    assert!(harness.query_by_label("0 - 120.00 mm").is_some());
    // The hold toward X- is clamped to the reported travel: 120 - 100 = 20 mm.
    assert_eq!(
        hold_jog(&mut harness, &shared, "Jog X-"),
        "$J=G91 G21 X-20.00 F2500"
    );
}

#[test]
fn test_picked_step_kept_until_the_profiles_jog_values_change() {
    let (mut harness, shared) = app("picked", Some(&router()));
    harness.get_by_label("Step").click();
    // The popup's items appear in the accessibility tree a frame after it opens.
    harness.step();
    harness.step();
    harness.get_by_label("10 mm").click();
    harness.step();
    // The same profile again (saved with its jog values unchanged): the picked step stays.
    let mut profile = router();
    profile.x_axis.max = 350.0;
    harness
        .state_mut()
        .workspace_mut()
        .set_device(Some(&profile));
    assert_eq!(
        step_jog(&mut harness, &shared, "Jog X+"),
        "$J=G91 G21 X10.00 F2500"
    );
    // New jog values in the profile: Machine Control takes them.
    profile.jog_step_mm = 0.5;
    harness
        .state_mut()
        .workspace_mut()
        .set_device(Some(&profile));
    assert_eq!(
        step_jog(&mut harness, &shared, "Jog X+"),
        "$J=G91 G21 X0.50 F2500"
    );
}
