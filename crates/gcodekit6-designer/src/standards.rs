//! Mechanical standards for the parametric gears, sprockets and timing pulleys: the
//! standard gear modules and pressure angles, the ISO/ANSI roller chains and the timing
//! belt profiles (ported from gcodekit5-design `standards.json`).
//!
//! A timing pulley is drawn from its pitch alone, so belt profiles of one pitch are one
//! entry (for example GT3 and HTD 3M).
//!
//! Dependencies: none.

/// Standard gear modules in mm (ISO 54, first and second choice).
pub const GEAR_MODULES: [f64; 13] = [
    0.5, 0.6, 0.7, 0.8, 1.0, 1.25, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0,
];

/// Standard gear pressure angles in degrees.
pub const PRESSURE_ANGLES: [f64; 3] = [14.5, 20.0, 25.0];

/// A roller chain standard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChainStandard {
    /// The name shown, with its pitch.
    pub name: &'static str,
    /// Chain pitch in mm.
    pub pitch: f64,
    /// Roller diameter in mm.
    pub roller_diameter: f64,
}

/// The roller chain standards, by pitch.
pub const CHAIN_STANDARDS: [ChainStandard; 12] = [
    chain("ISO 04B (6 mm)", 6.0, 4.0),
    chain("ANSI 25 (1/4\" - 6.35 mm)", 6.35, 3.30),
    chain("ISO 05B (8 mm)", 8.0, 5.0),
    chain("ISO 06B (3/8\" - 9.525 mm)", 9.525, 6.35),
    chain("ANSI 35 (3/8\" - 9.525 mm)", 9.525, 5.08),
    chain("ISO 08B (1/2\" - 12.7 mm)", 12.7, 8.51),
    chain("ANSI 40 (1/2\" - 12.7 mm)", 12.7, 7.95),
    chain("ANSI 41 (1/2\" - 12.7 mm)", 12.7, 7.77),
    chain("ISO 10B (5/8\" - 15.875 mm)", 15.875, 10.16),
    chain("ISO 12B (3/4\" - 19.05 mm)", 19.05, 12.07),
    chain("ANSI 60 (3/4\" - 19.05 mm)", 19.05, 11.91),
    chain("ISO 16B (1\" - 25.4 mm)", 25.4, 15.88),
];

/// A [`ChainStandard`].
const fn chain(name: &'static str, pitch: f64, roller_diameter: f64) -> ChainStandard {
    ChainStandard {
        name,
        pitch,
        roller_diameter,
    }
}

/// A timing belt profile (or the profiles sharing one pitch).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeltProfile {
    /// The name shown, with its pitch.
    pub name: &'static str,
    /// Belt pitch in mm.
    pub pitch: f64,
}

/// The timing belt profiles, by pitch.
pub const BELT_PROFILES: [BeltProfile; 9] = [
    belt("GT2 / 2GT (2.0 mm)", 2.0),
    belt("MXL (0.080\" - 2.032 mm)", 2.032),
    belt("T2.5 (2.5 mm)", 2.5),
    belt("GT3 / 3GT / HTD 3M (3.0 mm)", 3.0),
    belt("HTD 5M / T5 (5.0 mm)", 5.0),
    belt("XL (0.200\" - 5.08 mm)", 5.08),
    belt("HTD 8M (8.0 mm)", 8.0),
    belt("L (0.375\" - 9.525 mm)", 9.525),
    belt("T10 (10.0 mm)", 10.0),
];

/// A [`BeltProfile`].
const fn belt(name: &'static str, pitch: f64) -> BeltProfile {
    BeltProfile { name, pitch }
}

/// Values closer than this (mm) are the same.
const MATCH_MM: f64 = 0.005;

/// The chain standard with this pitch and roller diameter, if any.
///
/// # Arguments
/// * `pitch` - Chain pitch in mm.
/// * `roller_diameter` - Roller diameter in mm.
///
/// # Returns
/// The matching standard, or `None` for a custom chain.
pub fn chain_standard(pitch: f64, roller_diameter: f64) -> Option<&'static ChainStandard> {
    CHAIN_STANDARDS.iter().find(|c| {
        (c.pitch - pitch).abs() < MATCH_MM && (c.roller_diameter - roller_diameter).abs() < MATCH_MM
    })
}

/// The belt profile with this pitch, if any.
///
/// # Arguments
/// * `pitch` - Belt pitch in mm.
///
/// # Returns
/// The matching profile, or `None` for a custom pitch.
pub fn belt_profile(pitch: f64) -> Option<&'static BeltProfile> {
    BELT_PROFILES
        .iter()
        .find(|b| (b.pitch - pitch).abs() < MATCH_MM)
}
