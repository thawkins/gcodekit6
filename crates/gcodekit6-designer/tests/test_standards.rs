//! The mechanical standards the gear, sprocket and timing pulley properties offer (ported
//! from gcodekit5-design `standards.json`), and the stock edge lines of the edges-only
//! view.

use gcodekit6_designer::standards::{
    BELT_PROFILES, CHAIN_STANDARDS, GEAR_MODULES, PRESSURE_ANGLES, belt_profile, chain_standard,
};

#[test]
fn test_standards_tables_are_sorted_and_positive() {
    assert!(GEAR_MODULES.windows(2).all(|w| w[0] < w[1]));
    assert!(PRESSURE_ANGLES.windows(2).all(|w| w[0] < w[1]));
    assert!(GEAR_MODULES.contains(&2.0) && PRESSURE_ANGLES.contains(&20.0));
    for chain in CHAIN_STANDARDS {
        assert!(
            chain.pitch > 0.0 && chain.roller_diameter > 0.0,
            "{}",
            chain.name
        );
        assert!(chain.roller_diameter < chain.pitch, "{}", chain.name);
    }
    // One entry per pitch: the pulley is drawn from its pitch alone.
    for (i, a) in BELT_PROFILES.iter().enumerate() {
        assert!(a.pitch > 0.0);
        assert!(
            BELT_PROFILES[i + 1..].iter().all(|b| b.pitch != a.pitch),
            "{}",
            a.name
        );
    }
}

#[test]
fn test_standards_match_by_value() {
    let ansi_40 = chain_standard(12.7, 7.95).expect("ANSI 40");
    assert!(ansi_40.name.starts_with("ANSI 40"));
    let iso_08b = chain_standard(12.7, 8.51).expect("ISO 08B");
    assert!(iso_08b.name.starts_with("ISO 08B"));
    assert!(chain_standard(12.7, 9.0).is_none(), "a custom roller");
    let gt2 = belt_profile(2.0).expect("GT2");
    assert!(gt2.name.contains("GT2"));
    let three = belt_profile(3.0).expect("3 mm");
    assert!(three.name.contains("GT3") && three.name.contains("HTD 3M"));
    assert!(belt_profile(4.2).is_none());
}
