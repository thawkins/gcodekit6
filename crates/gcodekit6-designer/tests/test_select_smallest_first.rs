//! `Canvas::select_at` picks the smallest shape under the point (by bounding-box area), so
//! a shape nested inside a bigger one drawn over it can be selected; equal areas keep the
//! topmost.

use gcodekit6_designer::DesignerState;
use gcodekit6_designer::model::{DesignRectangle, Point, Shape};

#[test]
fn test_select_smallest_first_nested_shape_is_picked() {
    let mut state = DesignerState::new();
    let small = state
        .canvas
        .add_shape(Shape::Rectangle(DesignRectangle::new(
            40.0, 40.0, 20.0, 20.0,
        )));
    let big = state
        .canvas
        .add_shape(Shape::Rectangle(DesignRectangle::new(
            0.0, 0.0, 100.0, 100.0,
        )));
    let hit = state
        .canvas
        .select_at(&Point::new(50.0, 50.0), 0.5, false, false);
    assert_eq!(hit, Some(small));
    let hit = state
        .canvas
        .select_at(&Point::new(90.0, 90.0), 0.5, false, false);
    assert_eq!(hit, Some(big));
}

#[test]
fn test_select_smallest_first_equal_areas_keep_topmost() {
    let mut state = DesignerState::new();
    state
        .canvas
        .add_shape(Shape::Rectangle(DesignRectangle::new(0.0, 0.0, 20.0, 20.0)));
    let top = state
        .canvas
        .add_shape(Shape::Rectangle(DesignRectangle::new(
            10.0, 10.0, 20.0, 20.0,
        )));
    let hit = state
        .canvas
        .select_at(&Point::new(15.0, 15.0), 0.5, false, false);
    assert_eq!(hit, Some(top));
}
