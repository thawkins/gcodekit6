//! Shade Engraving, for one shade: feed and travel rates (mm/min), power (%), resolution
//! (PPI, lines `25.4 / PPI` mm apart) and scan direction.
//!
//! Every change applies to all selected shades as one undo step. These limits apply: rates
//! 1 mm/min or more (GRBL rejects `F0`), power 0 to 100, resolution 1 to 1000 PPI.
//!
//! Dependencies: `egui`, `gcodekit6-designer` (model).

use gcodekit6_designer::model::{DesignShade, Shape};

use super::super::builders::{self, Check, entry, number, section};
use super::{Ctx, change_selected, set_f64, set_value};

/// The scan directions: model value and label msgid.
const SCANS: [(&str, &str); 2] = [
    ("horizontal", n_!("Horizontal")),
    ("vertical", n_!("Vertical")),
];

/// The msgids of this section.
pub fn msgids() -> Vec<&'static str> {
    vec![n_!("Shade Engraving"), n_!("Power:")]
}

/// Applies `modify` to every selected shade as one undo step named `name`.
fn change_shades(cx: &mut Ctx<'_>, name: &str, modify: impl Fn(&mut DesignShade) -> bool) {
    change_selected(cx.state(), name, |obj| match &mut obj.shape {
        Shape::Shade(shade) => modify(shade),
        _ => false,
    });
}

/// A numeric field row: commits a clamped value through `store`.
struct Numeric {
    key: &'static str,
    msgid: &'static str,
    unit: &'static str,
    undo: &'static str,
    value: f64,
    clamp: fn(f64) -> f64,
    store: fn(&mut DesignShade, f64) -> bool,
}

/// The numeric fields of shade `s`.
fn numerics(s: &DesignShade) -> [Numeric; 4] {
    [
        Numeric {
            key: "shade_feed",
            msgid: n_!("Feed Rate:"),
            unit: "mm/min",
            undo: "Change Shade Feed Rate",
            value: s.feed_rate,
            clamp: |v| v.max(1.0),
            store: |shade, v| set_f64(&mut shade.feed_rate, v),
        },
        Numeric {
            key: "shade_travel",
            msgid: n_!("Travel Rate:"),
            unit: "mm/min",
            undo: "Change Shade Travel Rate",
            value: s.travel_rate,
            clamp: |v| v.max(1.0),
            store: |shade, v| set_f64(&mut shade.travel_rate, v),
        },
        Numeric {
            key: "shade_power",
            msgid: n_!("Power:"),
            unit: "%",
            undo: "Change Shade Power",
            value: s.power_percent,
            clamp: |v| v.clamp(0.0, 100.0),
            store: |shade, v| set_f64(&mut shade.power_percent, v),
        },
        Numeric {
            key: "shade_ppi",
            msgid: n_!("Resolution:"),
            unit: "PPI",
            undo: "Change Shade PPI",
            value: s.ppi,
            clamp: |v| v.clamp(1.0, 1000.0),
            store: |shade, v| set_f64(&mut shade.ppi, v),
        },
    ]
}

/// Applies the committed `text` of field `key`, if it is one of this section's: a number,
/// clamped to its field's range.
///
/// # Arguments
/// * `cx` - The frame's context, for the shapes the edit belongs to.
/// * `key` - The field.
/// * `text` - The committed text.
pub fn apply(cx: &mut Ctx<'_>, key: &str, text: &str) -> Option<Check> {
    if !key.starts_with("shade_") {
        return None;
    }
    let Some(Shape::Shade(s)) = cx.summary.single() else {
        return Some(Ok(()));
    };
    let n = numerics(s).into_iter().find(|n| n.key == key)?;
    Some(number(text).map(|v| {
        let v = (n.clamp)(v);
        change_shades(cx, n.undo, |shade| (n.store)(shade, v));
    }))
}

/// The Shade Engraving section.
pub fn show(ui: &mut egui::Ui, cx: &mut Ctx<'_>) {
    let Some(Shape::Shade(s)) = cx.summary.single() else {
        return;
    };
    let tr = cx.tr;
    let numerics = numerics(s);
    let scan = SCANS
        .iter()
        .position(|(v, _)| *v == s.scan_direction)
        .unwrap_or(0);
    section(ui, &tr.tr("Shade Engraving"), |ui| {
        for n in numerics {
            entry(
                ui,
                &mut cx.fields(),
                n.key,
                &tr.tr(n.msgid),
                &n.value.to_string(),
                n.unit,
                true,
            );
        }
        let scans: Vec<String> = SCANS.iter().map(|(_, m)| tr.tr(m).into_owned()).collect();
        if let Some(i) = builders::combo(ui, &tr.tr("Scan:"), &scans, scan, true) {
            let value = SCANS[i].0.to_string();
            change_shades(cx, "Change Shade Scan Direction", |shade| {
                set_value(&mut shade.scan_direction, value.clone())
            });
        }
    });
}
