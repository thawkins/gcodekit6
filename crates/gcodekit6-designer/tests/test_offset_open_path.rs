//! Offsetting an open path makes a parallel open polyline (ported from gcodekit5-design
//! `offset_open_points`): a positive distance moves it to the left of its drawing
//! direction, a negative one to the right; corners meet on the bisector (mitred), and a
//! corner whose miter would reach past 4x the distance is bevelled so each leg stays
//! parallel. A line, or an open path of several pieces, is left as it is. Clicking selects
//! the offset path where it is drawn.

use gcodekit6_designer::model::{DesignLine, DesignerShape};
use gcodekit6_designer::ops::{can_offset, perform_offset};
use gcodekit6_designer::{DesignerState, PathShape, Point, Shape};

/// An L: right 20 mm, then up 10 mm.
fn open_polyline() -> Shape {
    let points = [
        Point::new(0.0, 0.0),
        Point::new(20.0, 0.0),
        Point::new(20.0, 10.0),
    ];
    Shape::Path(PathShape::from_points(&points, false))
}

/// The vertices of an open path, in order.
fn vertices(shape: &Shape) -> Vec<(f64, f64)> {
    let Shape::Path(path) = shape else {
        panic!("a path: {shape:?}");
    };
    path.render()
        .iter()
        .filter_map(|event| match event {
            lyon::path::Event::Begin { at } => Some((at.x as f64, at.y as f64)),
            lyon::path::Event::Line { to, .. } => Some((to.x as f64, to.y as f64)),
            _ => None,
        })
        .collect()
}

fn assert_points(actual: &[(f64, f64)], expected: &[(f64, f64)]) {
    assert_eq!(actual.len(), expected.len(), "{actual:?}");
    for (a, e) in actual.iter().zip(expected) {
        assert!(
            (a.0 - e.0).abs() < 1e-4 && (a.1 - e.1).abs() < 1e-4,
            "{actual:?} != {expected:?}"
        );
    }
}

#[test]
fn test_offset_open_path_makes_a_parallel_polyline() {
    let shape = open_polyline();
    assert!(shape.is_open() && can_offset(&shape));
    // Left of the direction of travel: above the first leg, inside the corner.
    let left = perform_offset(&shape, 2.0);
    assert!(left.is_open(), "still open");
    assert_points(&vertices(&left), &[(0.0, 2.0), (18.0, 2.0), (18.0, 10.0)]);
    // Right: below the first leg, outside the corner (mitred).
    let right = perform_offset(&shape, -2.0);
    assert_points(
        &vertices(&right),
        &[(0.0, -2.0), (22.0, -2.0), (22.0, 10.0)],
    );
}

/// Distance from `p` to the infinite line through `a` and `b`.
fn line_distance(p: (f64, f64), a: Point, b: Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    ((p.0 - a.x) * dy - (p.1 - a.y) * dx).abs() / dx.hypot(dy)
}

#[test]
fn test_offset_open_path_bevels_sharp_corners() {
    // A hairpin: a miter would reach far out, so the corner is bevelled.
    let points = [
        Point::new(0.0, 0.0),
        Point::new(20.0, 0.0),
        Point::new(0.0, 1.0),
    ];
    let shape = Shape::Path(PathShape::from_points(&points, false));
    let offset = vertices(&perform_offset(&shape, -1.0));
    assert_eq!(offset.len(), 4, "a bevel adds a vertex: {offset:?}");
    for corner in &offset[1..3] {
        let reach = (corner.0 - 20.0).hypot(corner.1);
        assert!(reach <= 4.0 + 1e-6, "{corner:?}");
    }
    // Both legs stay 1 mm from their source segments, end to end.
    for (leg, source) in [
        (&offset[0..2], (points[0], points[1])),
        (&offset[2..4], (points[1], points[2])),
    ] {
        for &p in leg {
            let distance = line_distance(p, source.0, source.1);
            assert!((distance - 1.0).abs() < 1e-4, "{p:?} is {distance} mm off");
        }
    }
}

#[test]
fn test_offset_open_path_is_clicked_where_drawn() {
    let mut state = DesignerState::new();
    let id = state.canvas.add_shape(open_polyline());
    state.canvas.select_shape(id, false);
    state.set_offset_selected(5.0);
    let object = state.canvas.get_shape(id).expect("shape exists").clone();
    let (drawn, old) = (Point::new(10.0, 5.0), Point::new(10.0, 0.0));
    assert!(object.contains_point(&drawn, 0.5), "the offset path");
    assert!(!object.contains_point(&old, 0.5), "not where it was");
    let mut kept = object.clone();
    kept.keep_original = true;
    assert!(kept.contains_point(&drawn, 0.5));
    assert!(kept.contains_point(&old, 0.5), "the kept original is drawn");
}

#[test]
fn test_offset_open_path_zero_and_lines_unchanged() {
    let shape = open_polyline();
    assert_eq!(perform_offset(&shape, 0.0).bounds(), shape.bounds());
    let line = Shape::Line(DesignLine::new(Point::new(0.0, 0.0), Point::new(10.0, 0.0)));
    assert!(!can_offset(&line));
    assert_eq!(perform_offset(&line, 2.0).bounds(), line.bounds());
}

#[test]
fn test_offset_open_path_set_offset_selected_includes_open_paths() {
    let mut state = DesignerState::new();
    let open = state.canvas.add_shape(open_polyline());
    let line = state.canvas.add_shape(Shape::Line(DesignLine::new(
        Point::new(0.0, 20.0),
        Point::new(10.0, 20.0),
    )));
    let square = [
        Point::new(30.0, 0.0),
        Point::new(40.0, 0.0),
        Point::new(40.0, 10.0),
        Point::new(30.0, 10.0),
    ];
    let closed = state
        .canvas
        .add_shape(Shape::Path(PathShape::from_points(&square, true)));
    for id in [open, line, closed] {
        state.canvas.select_shape(id, true);
    }
    state.set_offset_selected(-1.0);
    let offset_of = |id| state.canvas.get_shape(id).expect("shape exists").offset;
    assert_eq!(offset_of(open), -1.0);
    assert_eq!(offset_of(line), 0.0, "a line has no offset");
    assert_eq!(offset_of(closed), -1.0);
    // The effective shape is the parallel polyline.
    let effective = state
        .canvas
        .get_shape(open)
        .expect("open")
        .get_effective_shape();
    assert_points(
        &vertices(&effective),
        &[(0.0, -1.0), (21.0, -1.0), (21.0, 10.0)],
    );
}
