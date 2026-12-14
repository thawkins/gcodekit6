//! Gear (module, teeth, pressure angle), Sprocket (pitch, teeth, roller diameter) and
//! Timing Pulley (pitch, teeth, belt width, hole radius).
//!
//! The standards (`gcodekit6_designer::standards`) are offered as drop-downs: a gear's
//! Module and Pressure Angle pick from the standard values (a non-standard value of the
//! shape is listed too), a sprocket's Chain Standard sets its pitch and roller and a
//! pulley's Belt Profile its pitch, each as one undo step; "Custom" stands for values no
//! standard has.
//!
//! The values are millimetres and degrees, shown unconverted. These limits apply:
//! a gear's at least 3 teeth;
//! a sprocket's pitch and roller above 0 and at least 3 teeth (a new pitch also sets the
//! standard roller diameter for it, in the same step); a pulley's pitch and belt width
//! above 0, at least 6 teeth and a hole radius of 0 or more. The other parameters keep the
//! shape's values.
//!
//! Dependencies: `egui`, `gcodekit6-designer` (model, standards).

use gcodekit6_designer::model::{DesignSprocket, Shape};
use gcodekit6_designer::standards::{
    BELT_PROFILES, CHAIN_STANDARDS, GEAR_MODULES, PRESSURE_ANGLES, belt_profile, chain_standard,
};

use super::super::builders::{
    Check, E_RANGE, combo, entry, non_negative, number, positive, section, whole,
};
use super::Ctx;

/// The msgids of these sections.
pub fn msgids() -> Vec<&'static str> {
    vec![
        n_!("Gear"),
        n_!("Module:"),
        n_!("Teeth:"),
        n_!("Pressure Angle:"),
        n_!("Sprocket"),
        n_!("Pitch:"),
        n_!("Roller Dia:"),
        n_!("Timing Pulley"),
        n_!("Belt Width:"),
        n_!("Hole Radius:"),
        n_!("Chain Standard:"),
        n_!("Belt Profile:"),
        n_!("Custom"),
    ]
}

/// The standard `values` with `current` added in order when it is not one of them, shown
/// with `decimals`, and the index of `current`.
fn value_options(values: &[f64], current: f64, decimals: usize) -> (Vec<f64>, Vec<String>, usize) {
    let mut list = values.to_vec();
    if !list.iter().any(|v| (v - current).abs() < 1e-9) {
        list.push(current);
        list.sort_by(f64::total_cmp);
    }
    let selected = list
        .iter()
        .position(|v| (v - current).abs() < 1e-9)
        .unwrap_or_default();
    let shown = list.iter().map(|v| format!("{v:.decimals$}")).collect();
    (list, shown, selected)
}

/// Named standards and "Custom" last, and the index of `current` (Custom for `None`).
fn named_options(names: &[&str], current: Option<usize>, cx: &Ctx<'_>) -> (Vec<String>, usize) {
    let mut options: Vec<String> = names.iter().map(|n| (*n).to_string()).collect();
    options.push(cx.tr.tr("Custom").into_owned());
    (options, current.unwrap_or(names.len()))
}

/// A number above 0.
fn pos(text: &str) -> Result<f64, &'static str> {
    number(text).and_then(positive)
}

/// Applies the committed `text` of field `key`, if it is one of these sections'.
///
/// # Arguments
/// * `cx` - The frame's context, for the shapes the edit belongs to.
/// * `key` - The field.
/// * `text` - The committed text.
pub fn apply(cx: &mut Ctx<'_>, key: &str, text: &str) -> Option<Check> {
    let single = cx.summary.single().cloned();
    let pulley = cx.summary.timing_pulley();
    let state = cx.state();
    let result = match (key, &single) {
        ("gear_teeth", Some(Shape::Gear(g))) => whole(text, 3, E_RANGE)
            .map(|n| state.set_selected_gear_properties(g.module, n, g.pressure_angle_deg)),
        ("sprocket_pitch", Some(Shape::Sprocket(s))) => pos(text).map(|p| {
            // A new pitch also takes its standard roller, in the same step.
            let roller = DesignSprocket::standard_roller_diameter(p);
            state.set_selected_sprocket_properties(p, s.teeth, roller);
        }),
        ("sprocket_teeth", Some(Shape::Sprocket(s))) => whole(text, 3, E_RANGE)
            .map(|n| state.set_selected_sprocket_properties(s.pitch, n, s.roller_diameter)),
        ("sprocket_roller", Some(Shape::Sprocket(s))) => {
            pos(text).map(|r| state.set_selected_sprocket_properties(s.pitch, s.teeth, r))
        }
        (k, _) if k.starts_with("pulley_") => {
            let Some((pitch, teeth, belt, hole)) = pulley else {
                return Some(Ok(()));
            };
            match k {
                "pulley_pitch" => pos(text).map(|p| (p, teeth, belt, hole)),
                "pulley_teeth" => whole(text, 6, E_RANGE).map(|n| (pitch, n, belt, hole)),
                "pulley_belt" => pos(text).map(|b| (pitch, teeth, b, hole)),
                _ => number(text)
                    .and_then(non_negative)
                    .map(|h| (pitch, teeth, belt, h)),
            }
            .map(|(p, n, b, h)| state.set_selected_timing_pulley_properties(p, n, b, h))
        }
        (k, _) if k.starts_with("gear_") || k.starts_with("sprocket_") => Ok(()),
        _ => return None,
    };
    Some(result)
}

/// One numeric row: label msgid, key and shown value.
fn row(ui: &mut egui::Ui, cx: &mut Ctx<'_>, msgid: &str, key: &'static str, shown: &str) {
    let tr = cx.tr;
    entry(ui, &mut cx.fields(), key, &tr.tr(msgid), shown, "", true);
}

/// The Gear section.
pub fn gear(ui: &mut egui::Ui, cx: &mut Ctx<'_>) {
    let Some(Shape::Gear(g)) = cx.summary.single() else {
        return;
    };
    let (module, teeth, angle) = (g.module, g.teeth, g.pressure_angle_deg);
    let tr = cx.tr;
    section(ui, &tr.tr("Gear"), |ui| {
        let (modules, shown, selected) = value_options(&GEAR_MODULES, module, 2);
        if let Some(i) = combo(ui, &tr.tr("Module:"), &shown, selected, true) {
            cx.state()
                .set_selected_gear_properties(modules[i], teeth, angle);
        }
        row(ui, cx, "Teeth:", "gear_teeth", &teeth.to_string());
        let (angles, shown, selected) = value_options(&PRESSURE_ANGLES, angle, 1);
        if let Some(i) = combo(ui, &tr.tr("Pressure Angle:"), &shown, selected, true) {
            cx.state()
                .set_selected_gear_properties(module, teeth, angles[i]);
        }
    });
}

/// The Sprocket section.
pub fn sprocket(ui: &mut egui::Ui, cx: &mut Ctx<'_>) {
    let Some(Shape::Sprocket(s)) = cx.summary.single() else {
        return;
    };
    let (pitch, teeth, roller) = (s.pitch, s.teeth, s.roller_diameter);
    let tr = cx.tr;
    section(ui, &tr.tr("Sprocket"), |ui| {
        let names: Vec<&str> = CHAIN_STANDARDS.iter().map(|c| c.name).collect();
        let current =
            chain_standard(pitch, roller).and_then(|c| CHAIN_STANDARDS.iter().position(|s| s == c));
        let (options, selected) = named_options(&names, current, cx);
        if let Some(chain) = combo(ui, &tr.tr("Chain Standard:"), &options, selected, true)
            .and_then(|i| CHAIN_STANDARDS.get(i))
        {
            cx.state()
                .set_selected_sprocket_properties(chain.pitch, teeth, chain.roller_diameter);
        }
        row(ui, cx, "Pitch:", "sprocket_pitch", &format!("{pitch:.2}"));
        row(ui, cx, "Teeth:", "sprocket_teeth", &teeth.to_string());
        row(
            ui,
            cx,
            "Roller Dia:",
            "sprocket_roller",
            &format!("{roller:.2}"),
        );
    });
}

/// The Timing Pulley section.
pub fn timing_pulley(ui: &mut egui::Ui, cx: &mut Ctx<'_>) {
    let Some((pitch, teeth, belt, hole)) = cx.summary.timing_pulley() else {
        return;
    };
    let tr = cx.tr;
    section(ui, &tr.tr("Timing Pulley"), |ui| {
        let names: Vec<&str> = BELT_PROFILES.iter().map(|b| b.name).collect();
        let current = belt_profile(pitch).and_then(|b| BELT_PROFILES.iter().position(|p| p == b));
        let (options, selected) = named_options(&names, current, cx);
        if let Some(profile) = combo(ui, &tr.tr("Belt Profile:"), &options, selected, true)
            .and_then(|i| BELT_PROFILES.get(i))
        {
            cx.state()
                .set_selected_timing_pulley_properties(profile.pitch, teeth, belt, hole);
        }
        row(ui, cx, "Pitch:", "pulley_pitch", &format!("{pitch:.2}"));
        row(ui, cx, "Teeth:", "pulley_teeth", &teeth.to_string());
        row(ui, cx, "Belt Width:", "pulley_belt", &format!("{belt:.2}"));
        row(ui, cx, "Hole Radius:", "pulley_hole", &format!("{hole:.2}"));
    });
}
