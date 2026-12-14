//! A click picks the smallest shape under the pointer (by bounding-box area), so a shape
//! nested inside a bigger one can be picked even when the bigger one is drawn on top; equal
//! areas keep the topmost.

use gcodekit6_designer::model::Point;
use gcodekit6_ui_egui::panes::designer::canvas::picking::{select_at, shape_at};

use crate::test_designer_canvas::{ids, pane_with_rects, selected};

#[test]
fn test_designer_nested_pick_smallest_wins_over_topmost() {
    // The small square is drawn first, the big one over it.
    let mut pane = pane_with_rects(&[(40.0, 40.0, 20.0, 20.0), (0.0, 0.0, 100.0, 100.0)]);
    let s = ids(&pane);
    let inside_both = Point::new(50.0, 50.0);
    assert_eq!(
        shape_at(pane.state(), pane.flags(), &inside_both, 0.5),
        Some(s[0])
    );
    let only_big = Point::new(90.0, 90.0);
    assert_eq!(
        shape_at(pane.state(), pane.flags(), &only_big, 0.5),
        Some(s[1])
    );

    let flags = pane.flags().clone();
    select_at(pane.state_mut(), &flags, &inside_both, 0.5, false, false);
    assert_eq!(selected(&pane), vec![s[0]]);
}

#[test]
fn test_designer_nested_pick_equal_areas_keep_topmost() {
    let pane = pane_with_rects(&[(0.0, 0.0, 20.0, 20.0), (10.0, 10.0, 20.0, 20.0)]);
    let s = ids(&pane);
    let overlap = Point::new(15.0, 15.0);
    assert_eq!(
        shape_at(pane.state(), pane.flags(), &overlap, 0.5),
        Some(s[1])
    );
}
