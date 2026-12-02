//! An open path has no inside or outside: offsetting it is a no-op instead of making it
//! disappear, and setting the offset on a selection leaves open shapes alone.

use gcodekit6_designer::model::DesignerShape;
use gcodekit6_designer::ops::perform_offset;
use gcodekit6_designer::{DesignerState, PathShape, Point, Shape};

fn open_polyline() -> Shape {
    let points = [
        Point::new(0.0, 0.0),
        Point::new(20.0, 0.0),
        Point::new(20.0, 10.0),
    ];
    Shape::Path(PathShape::from_points(&points, false))
}

#[test]
fn test_offset_open_path_is_unchanged() {
    let shape = open_polyline();
    assert!(shape.is_open());
    for distance in [-2.0, 2.0] {
        let offset = perform_offset(&shape, distance);
        assert_eq!(offset.bounds(), shape.bounds(), "distance {distance}");
    }
}

#[test]
fn test_offset_open_path_set_offset_selected_skips_open() {
    let mut state = DesignerState::new();
    let open = state.canvas.add_shape(open_polyline());
    let square = [
        Point::new(30.0, 0.0),
        Point::new(40.0, 0.0),
        Point::new(40.0, 10.0),
        Point::new(30.0, 10.0),
    ];
    let closed = state
        .canvas
        .add_shape(Shape::Path(PathShape::from_points(&square, true)));
    state.canvas.select_shape(open, false);
    state.canvas.select_shape(closed, true);
    state.set_offset_selected(-1.0);
    let offset_of = |id| state.canvas.get_shape(id).expect("shape exists").offset;
    assert_eq!(offset_of(open), 0.0);
    assert_eq!(offset_of(closed), -1.0);
}
