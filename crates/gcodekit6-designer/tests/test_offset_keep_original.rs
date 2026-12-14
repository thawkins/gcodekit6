//! Corner treatment and offset: the chamfer (or a path's fillet) is applied first and the
//! offset to that outline, so both accumulate. "Keep original" cuts and draws the shape
//! without its offset next to the offset result.

use gcodekit6_designer::canvas::DrawingObject;
use gcodekit6_designer::model::DesignerShape;
use gcodekit6_designer::ops::{perform_chamfer, perform_offset};
use gcodekit6_designer::{DesignerState, PathShape, Point, Shape};

/// A closed 20 x 10 mm rectangle path at the origin.
fn rectangle() -> Shape {
    let points = [
        Point::new(0.0, 0.0),
        Point::new(20.0, 0.0),
        Point::new(20.0, 10.0),
        Point::new(0.0, 10.0),
    ];
    Shape::Path(PathShape::from_points(&points, true))
}

/// The rendered vertices of `shape`.
fn vertices(shape: &Shape) -> Vec<(f32, f32)> {
    shape
        .render()
        .iter()
        .map(|e| {
            let p = e.to();
            (p.x, p.y)
        })
        .collect()
}

#[test]
fn test_offset_keep_original_offset_applies_after_chamfer() {
    let mut obj = DrawingObject::new(1, rectangle());
    obj.chamfer = 2.0;
    obj.offset = 1.0;
    let want = perform_offset(&perform_chamfer(&rectangle(), 2.0), 1.0);
    assert_eq!(vertices(&obj.get_effective_shape()), vertices(&want));
}

#[test]
fn test_offset_keep_original_copy_only_with_offset_and_flag() {
    let mut obj = DrawingObject::new(1, rectangle());
    obj.chamfer = 2.0;
    assert!(obj.original_copy().is_none(), "flag off, no offset");
    obj.keep_original = true;
    assert!(obj.original_copy().is_none(), "flag on, no offset");
    obj.offset = 1.0;
    let copy = obj.original_copy().expect("flag on with an offset");
    assert_eq!(copy.offset, 0.0);
    assert!(!copy.keep_original);
    assert_eq!(copy.chamfer, 2.0, "the original keeps its chamfer");
    obj.keep_original = false;
    assert!(obj.original_copy().is_none(), "flag off with an offset");
}

#[test]
fn test_offset_keep_original_setter_is_one_undo_step() {
    let mut state = DesignerState::new();
    let id = state.canvas.add_shape(rectangle());
    state.canvas.select_shape(id, false);
    state.set_keep_original_selected(true);
    let flag = |s: &DesignerState| s.canvas.get_shape(id).expect("shape").keep_original;
    assert!(flag(&state));
    state.undo();
    assert!(!flag(&state));
}

#[test]
fn test_offset_keep_original_gcode_cuts_both_outlines() {
    let gcode_lines = |keep: bool| {
        let mut state = DesignerState::new();
        let id = state.canvas.add_shape(rectangle());
        state.canvas.select_shape(id, false);
        state.set_offset_selected(2.0);
        state.set_keep_original_selected(keep);
        state.canvas.deselect_all();
        state.generate_gcode(None).lines().count()
    };
    assert!(gcode_lines(true) > gcode_lines(false));
}
