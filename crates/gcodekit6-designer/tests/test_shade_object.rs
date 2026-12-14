//! Shade objects: creation from one closed path (undoable, the path kept), save and load,
//! and the Laser 2D scan-line fill (spacing 25.4 / PPI, even-odd holes, one power).
//! Ported from gcodekit5-design `test_shade_object.rs`.

use gcodekit6_designer::DesignerState;
use gcodekit6_designer::designer_state::CreateShadeError;
use gcodekit6_designer::designer_state::MachineMode;
use gcodekit6_designer::model::{DesignPath, DesignerShape, Shape};
use gcodekit6_designer::serialization::DesignFile;

fn make_path(data: &str) -> DesignPath {
    DesignPath::from_svg_path(data).expect("valid SVG path")
}

fn state_with_selected_path(data: &str) -> (DesignerState, u64) {
    let mut state = DesignerState::new();
    let id = state.add_shape_with_undo(Shape::Path(make_path(data)));
    state.canvas.select_shape(id, false);
    (state, id)
}

#[test]
fn test_shade_create_from_closed_path_keeps_original_and_undoes() {
    let (mut state, path_id) = state_with_selected_path("M 0 0 L 10 0 L 10 10 L 0 10 Z");
    let shade_id = state.create_shade().expect("closed path shades");
    assert_eq!(state.canvas.shape_count(), 2);
    assert!(state.canvas.get_shape(path_id).is_some());
    assert!(matches!(
        state.canvas.get_shape(shade_id).expect("shade").shape,
        Shape::Shade(_)
    ));
    state.undo();
    assert_eq!(state.canvas.shape_count(), 1);
}

#[test]
fn test_shade_create_rejects_open_path_and_bad_selection() {
    let (mut state, _) = state_with_selected_path("M 0 0 L 10 0 L 10 10");
    assert_eq!(state.create_shade(), Err(CreateShadeError::OpenContour));

    let mut state = DesignerState::new();
    assert_eq!(
        state.create_shade(),
        Err(CreateShadeError::InvalidSelection)
    );

    let rect = state.canvas.add_rectangle(0.0, 0.0, 10.0, 10.0);
    state.canvas.select_shape(rect, false);
    assert_eq!(
        state.create_shade(),
        Err(CreateShadeError::InvalidSelection)
    );
}

#[test]
fn test_shade_survives_serialization_round_trip() {
    let (mut state, _) = state_with_selected_path("M 0 0 L 10 0 L 10 10 L 0 10 Z");
    let shade_id = state.create_shade().expect("closed path shades");
    if let Shape::Shade(shade) = &mut state.canvas.get_shape_mut(shade_id).expect("shade").shape {
        shade.power_percent = 42.0;
        shade.ppi = 127.0;
        shade.scan_direction = "vertical".to_string();
    }
    let obj = state.canvas.get_shape(shade_id).expect("shade");
    let data = DesignFile::from_drawing_object(obj);
    assert_eq!(data.shape_type, "shade");
    let restored = DesignFile::to_drawing_object(&data, 7).expect("shade loads");
    let Shape::Shade(shade) = restored.shape else {
        panic!("expected shade");
    };
    assert_eq!(shade.power_percent, 42.0);
    assert_eq!(shade.ppi, 127.0);
    assert_eq!(shade.scan_direction, "vertical");
}

fn shade_gcode(data: &str, edit: impl Fn(&mut gcodekit6_designer::model::DesignShade)) -> String {
    let (mut state, path_id) = state_with_selected_path(data);
    state.set_machine_mode(MachineMode::Laser2D);
    let shade_id = state.create_shade().expect("closed path shades");
    state.canvas.remove_shape(path_id);
    state.canvas.deselect_all();
    if let Some(obj) = state.canvas.get_shape_mut(shade_id)
        && let Shape::Shade(s) = &mut obj.shape
    {
        edit(s);
    }
    state.generate_gcode(None)
}

fn count_lines(gcode: &str, prefix: &str) -> usize {
    gcode.lines().filter(|l| l.starts_with(prefix)).count()
}

#[test]
fn test_shade_gcode_line_count_and_power() {
    // 10 mm square at 254 PPI (0.1 mm) -> 100 scan lines, power 20% -> S200.
    let gcode = shade_gcode("M 0 0 L 10 0 L 10 10 L 0 10 Z", |s| s.power_percent = 20.0);
    assert_eq!(count_lines(&gcode, "G1 X"), 100, "{gcode}");
    assert!(gcode.contains("S200"), "{gcode}");
}

#[test]
fn test_shade_gcode_vertical_scans_along_y() {
    let gcode = shade_gcode("M 0 0 L 10 0 L 10 10 L 0 10 Z", |s| {
        s.scan_direction = "vertical".to_string();
    });
    assert_eq!(count_lines(&gcode, "G1 Y"), 100, "{gcode}");
}

#[test]
fn test_shade_gcode_excludes_holes() {
    let solid = shade_gcode("M 0 0 L 10 0 L 10 10 L 0 10 Z", |_| {});
    let holed = shade_gcode(
        "M 0 0 L 10 0 L 10 10 L 0 10 Z M 3 3 L 7 3 L 7 7 L 3 7 Z",
        |_| {},
    );
    // Lines crossing the hole carry an extra laser-off gap move.
    assert!(
        count_lines(&holed, "G1 X") > count_lines(&solid, "G1 X"),
        "{holed}"
    );
}

#[test]
fn test_shade_gcode_skipped_in_cnc_mode() {
    let (mut state, path_id) = state_with_selected_path("M 0 0 L 10 0 L 10 10 L 0 10 Z");
    state.set_machine_mode(MachineMode::Cnc3D);
    state.create_shade().expect("closed path shades");
    state.canvas.remove_shape(path_id);
    state.canvas.deselect_all();
    let gcode = state.generate_gcode(None);
    assert_eq!(count_lines(&gcode, "G1 X"), 0, "{gcode}");
    assert!(!gcode.contains("Shade"), "{gcode}");
}

#[test]
fn test_shade_outside_the_machine_limits_is_reported() {
    use gcodekit6_designer::gcode_gen::MachineLimits;
    let (mut state, path_id) = state_with_selected_path("M 90 0 L 110 0 L 110 10 L 90 10 Z");
    state.set_machine_mode(MachineMode::Laser2D);
    state.create_shade().expect("closed path shades");
    state.canvas.remove_shape(path_id);
    state.canvas.deselect_all();
    let limits = |x_max| MachineLimits {
        x_min: 0.0,
        x_max,
        y_min: 0.0,
        y_max: 100.0,
    };
    let (gcode, out) = state.generate_gcode_with_warning_info(Some(limits(100.0)));
    assert!(out, "the fill reaches X 110: {gcode}");
    assert!(gcode.contains("WARNING: OUT OF LIMITS"));
    let (_, out) = state.generate_gcode_with_warning_info(Some(limits(200.0)));
    assert!(!out, "inside the limits");
}

#[test]
fn test_shade_gcode_never_writes_a_zero_feed() {
    let gcode = shade_gcode("M 0 0 L 10 0 L 10 10 L 0 10 Z", |s| {
        s.feed_rate = 0.0;
        s.travel_rate = 0.2;
    });
    assert!(
        !gcode.contains(" F0\n") && !gcode.contains(" F0 "),
        "{gcode}"
    );
}

#[test]
fn test_shade_create_bakes_the_source_effects() {
    let (mut state, path_id) = state_with_selected_path("M 0 0 L 10 0 L 10 10 L 0 10 Z");
    {
        let obj = state.canvas.get_shape_mut(path_id).expect("path");
        obj.offset = 2.0;
        obj.keep_original = true;
    }
    let drawn = state
        .canvas
        .get_shape(path_id)
        .expect("path")
        .get_effective_shape()
        .bounds();
    assert!(
        (drawn.2 - drawn.0 - 10.0).abs() > 1.0,
        "the offset changes the outline"
    );
    let shade_id = state.create_shade().expect("closed path shades");
    let shade = state.canvas.get_shape(shade_id).expect("shade");
    assert_eq!((shade.offset, shade.keep_original), (0.0, false));
    assert!(shade.original_copy().is_none(), "not engraved twice");
    let filled = shade.shape.bounds();
    let pairs = [
        (drawn.0, filled.0),
        (drawn.1, filled.1),
        (drawn.2, filled.2),
        (drawn.3, filled.3),
    ];
    assert!(
        pairs.iter().all(|(a, b)| (a - b).abs() < 0.05),
        "{drawn:?} {filled:?}"
    );
}

#[test]
fn test_shade_hit_test_follows_rotation_and_fill() {
    use gcodekit6_designer::model::Point;
    let (mut state, path_id) = state_with_selected_path("M 0 9 L 20 9 L 20 11 L 0 11 Z");
    let shade_id = state.create_shade().expect("closed path shades");
    state.canvas.remove_shape(path_id);
    let obj = state.canvas.get_shape_mut(shade_id).expect("shade");
    let Shape::Shade(shade) = &mut obj.shape else {
        panic!("shade");
    };
    shade.boundary.rotation = 90.0;
    let obj = state.canvas.get_shape(shade_id).expect("shade");
    // Rotated about (10, 10): the bar now runs from y 0 to 20 at x 9..11.
    assert!(
        obj.contains_point(&Point::new(10.0, 2.0), 0.1),
        "in the rotated fill"
    );
    assert!(
        !obj.contains_point(&Point::new(2.0, 10.0), 0.1),
        "where it was"
    );
}
