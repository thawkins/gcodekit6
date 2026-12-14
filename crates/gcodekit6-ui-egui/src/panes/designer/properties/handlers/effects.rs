//! Geometry Operations: offset and chamfer, with a live preview.
//!
//! While the user types a distance the canvas previews every selected shape with it (in
//! the warning colour); committing applies it as one step, and only when it differs from a
//! shape's value by more than the shown precision (so moving through the field records
//! nothing, and a path's fillet is kept). A chamfer is 0 or more and clears a path's
//! fillet, as in the model; an offset may be negative (inward). An open path offsets to a
//! parallel polyline (positive to the left of its direction); the offset field is disabled
//! while a line is selected.
//! "Keep original" (one undo step) also draws and cuts each shape without its offset.
//!
//! Dependencies: `egui`, `gcodekit6-designer` (model, `ops`).

use gcodekit6_core::units::MeasurementSystem;
use gcodekit6_designer::DesignerState;
use gcodekit6_designer::canvas::DrawingObject;
use gcodekit6_designer::model::Shape;

use super::super::builders::{
    Check, FieldEvent, check, entry, length, length_text, length_unit, non_negative, section,
};
use super::Ctx;

/// The keys of the two fields; the panel clears the preview when neither is being edited.
pub const KEYS: [&str; 2] = ["offset", "chamfer"];

/// The msgids of this section.
pub fn msgids() -> Vec<&'static str> {
    vec![
        n_!("Geometry Operations"),
        n_!("Offset:"),
        n_!("Keep original"),
        n_!("Chamfer:"),
    ]
}

/// The parts of an effect that differ.
struct Effect {
    key: &'static str,
    msgid: &'static str,
    /// Sets the effect on a copy of an object, whose effective shape is the preview.
    set: fn(&mut DrawingObject, f64),
    current: fn(&DrawingObject) -> f64,
    apply: fn(&mut DesignerState, f64),
    valid: fn(f64) -> Result<f64, &'static str>,
    /// Whether the effect applies to a shape; the field is disabled when a selected
    /// shape does not take it.
    applies: fn(&Shape) -> bool,
}

/// Half the last shown digit in `units`, mm: a smaller difference is display rounding.
fn tolerance_mm(units: MeasurementSystem) -> f64 {
    match units {
        MeasurementSystem::Metric => 0.005 + 1e-9,
        MeasurementSystem::Imperial => 0.005 * 25.4 + 1e-9,
    }
}

/// The two effects.
fn effects() -> [Effect; 2] {
    [
        Effect {
            key: KEYS[0],
            msgid: n_!("Offset:"),
            set: |o, d| o.offset = d,
            current: |o| o.offset,
            apply: DesignerState::set_offset_selected,
            valid: Ok,
            // A line has no offset; an open path offsets to a parallel polyline.
            applies: gcodekit6_designer::ops::can_offset,
        },
        Effect {
            key: KEYS[1],
            msgid: n_!("Chamfer:"),
            // As committed: a chamfer clears a path's fillet.
            set: |o, d| {
                o.chamfer = d;
                if matches!(o.shape, Shape::Path(_)) {
                    o.fillet = 0.0;
                }
            },
            current: |o| o.chamfer,
            apply: DesignerState::set_chamfer_selected,
            valid: non_negative,
            applies: |_| true,
        },
    ]
}

/// Applies the committed `text` of field `key`, if it is an effect: only when it differs
/// from a shape's value by more than the shown precision.
///
/// # Arguments
/// * `cx` - The frame's context, for the shapes the edit belongs to.
/// * `key` - The field.
/// * `text` - The committed text.
pub fn apply(cx: &mut Ctx<'_>, key: &str, text: &str) -> Option<Check> {
    let effect = effects().into_iter().find(|e| e.key == key)?;
    let units = cx.units;
    cx.designer.set_effect_preview(Vec::new());
    Some(length(text, units).and_then(effect.valid).map(|d| {
        let state = cx.state();
        let changed = state
            .canvas
            .shapes()
            .filter(|s| s.selected)
            .any(|s| ((effect.current)(s) - d).abs() > tolerance_mm(units));
        if changed {
            (effect.apply)(state, d);
        }
    }))
}

/// The Geometry Operations section.
pub fn show(ui: &mut egui::Ui, cx: &mut Ctx<'_>) {
    let tr = cx.tr;
    section(ui, &tr.tr("Geometry Operations"), |ui| {
        for effect in effects() {
            effect_row(ui, cx, &effect);
            if effect.key == KEYS[0] {
                keep_original_row(ui, cx);
            }
        }
    });
}

/// The "Keep original" row under the offset: enabled where the offset is.
fn keep_original_row(ui: &mut egui::Ui, cx: &mut Ctx<'_>) {
    let label = cx.tr.tr("Keep original");
    let enabled = cx
        .designer
        .state()
        .canvas
        .shapes()
        .filter(|s| s.selected)
        .all(|s| gcodekit6_designer::ops::can_offset(&s.shape));
    if let Some(keep) = check(ui, &label, cx.summary.first.keep_original, enabled) {
        cx.state().set_keep_original_selected(keep);
    }
}

/// One effect's row: a live preview while typing (the panel applies the commit).
fn effect_row(ui: &mut egui::Ui, cx: &mut Ctx<'_>, effect: &Effect) {
    let units = cx.units;
    let tr = cx.tr;
    let shown = length_text((effect.current)(&cx.summary.first), units);
    let enabled = cx
        .designer
        .state()
        .canvas
        .shapes()
        .filter(|s| s.selected)
        .all(|s| (effect.applies)(&s.shape));
    let event = entry(
        ui,
        &mut cx.fields(),
        effect.key,
        &tr.tr(effect.msgid),
        &shown,
        length_unit(units),
        enabled,
    );
    if let FieldEvent::Typed(text) = event {
        let shapes = length(&text, units).map_or_else(
            |_| Vec::new(),
            |d| {
                cx.designer
                    .state()
                    .canvas
                    .shapes()
                    .filter(|s| s.selected)
                    .map(|s| {
                        // As committed: with the object's other corner effects.
                        let mut proposed = s.clone();
                        (effect.set)(&mut proposed, d);
                        proposed.get_effective_shape()
                    })
                    .collect()
            },
        );
        cx.designer.set_effect_preview(shapes);
    }
}
