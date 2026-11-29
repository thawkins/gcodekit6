//! [`DeviceProfile::adopt_legacy_jog`]: the old Preferences > Machine jog step, jog feed and
//! X/Y/Z travel land only in fields that still hold the profile defaults.

use gcodekit6_devicedb::{AxisLimits, DeviceProfile};

#[test]
fn test_legacy_jog_fills_default_fields() {
    let mut profile = DeviceProfile::default();
    let changed = profile.adopt_legacy_jog(
        Some(2.5),
        Some(1500.0),
        [Some(420.0), Some(300.0), Some(90.0)],
    );
    assert!(changed);
    assert_eq!(profile.jog_step_mm, 2.5);
    assert_eq!(profile.jog_feed_rate, 1500.0);
    assert_eq!((profile.x_axis.min, profile.x_axis.max), (0.0, 420.0));
    assert_eq!((profile.y_axis.min, profile.y_axis.max), (0.0, 300.0));
    assert_eq!((profile.z_axis.min, profile.z_axis.max), (0.0, 90.0));
}

#[test]
fn test_legacy_jog_keeps_values_set_in_the_profile() {
    let mut profile = DeviceProfile {
        jog_step_mm: 5.0,
        x_axis: AxisLimits {
            min: -150.0,
            max: 250.0,
            enabled: true,
        },
        ..DeviceProfile::default()
    };
    let changed = profile.adopt_legacy_jog(Some(2.5), None, [Some(420.0), None, None]);
    assert!(!changed);
    assert_eq!(profile.jog_step_mm, 5.0);
    assert_eq!((profile.x_axis.min, profile.x_axis.max), (-150.0, 250.0));
}

#[test]
fn test_legacy_jog_ignores_non_positive_values() {
    let mut profile = DeviceProfile::default();
    assert!(!profile.adopt_legacy_jog(Some(0.0), Some(-1.0), [Some(0.0), None, None]));
    assert_eq!(profile.jog_step_mm, 1.0);
    assert_eq!(profile.x_axis.max, 200.0);
}
