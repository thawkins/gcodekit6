//! The canvas context menu's Divide (one selected path, at the vertex right-clicked),
//! Shade (one selected closed path) and Join (two selected paths, at matching open
//! endpoints), and the operations bar's Image Mask (one raster image and one closed
//! boundary): each one undo step, and a refusal shown as the pane's notice.

use egui::{Modifiers, PointerButton};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use gcodekit6_designer::model::{DesignCircle, DesignPath, Point, RasterImage, Shape};
use gcodekit6_ui_egui::panes::designer::DesignerPane;

use crate::test_designer_canvas::{click_with, harness, ids, screen};

/// A pane holding the SVG paths `paths`, all selected.
fn pane_with_paths(paths: &[&str]) -> DesignerPane {
    let mut pane = DesignerPane::new();
    for d in paths {
        let path = DesignPath::from_svg_path(d).expect("valid SVG path");
        pane.state_mut().add_shape_with_undo(Shape::Path(path));
    }
    pane.state_mut().select_all();
    pane
}

/// Right-clicks world `(x, y)`, keeping the selection, and clicks `item` in the menu.
fn right_click_item(h: &mut Harness<'_, DesignerPane>, x: f32, y: f32, item: &str) {
    let p = screen(h, x, y);
    click_with(h, p, PointerButton::Secondary, Modifiers::NONE);
    h.get_by_label(item).click();
    h.run();
}

#[test]
fn test_designer_path_edit_divide_at_right_clicked_vertex() {
    let mut h = harness(pane_with_paths(&["M 0 0 L 20 0 L 20 20"]));
    let original = ids(h.state());
    right_click_item(&mut h, 20.0, 0.0, "Divide");
    assert_eq!(ids(h.state()).len(), 2);
    assert_eq!(h.state().state().selected_count(), 2);
    h.state_mut().undo();
    h.run();
    assert_eq!(ids(h.state()), original);
}

#[test]
fn test_designer_path_edit_divide_away_from_vertex_shows_notice() {
    let mut h = harness(pane_with_paths(&["M 0 0 L 20 0 L 20 20"]));
    right_click_item(&mut h, 10.0, 0.0, "Divide");
    assert_eq!(ids(h.state()).len(), 1);
    assert!(
        h.query_by_label_contains("Right-click on a vertex")
            .is_some()
    );
}

#[test]
fn test_designer_path_edit_join_two_paths_and_refusal_notice() {
    let mut h = harness(pane_with_paths(&["M 0 0 L 20 0", "M 20 0 L 20 20"]));
    right_click_item(&mut h, 10.0, 0.0, "Join");
    assert_eq!(ids(h.state()).len(), 1);
    h.state_mut().undo();
    h.run();
    assert_eq!(ids(h.state()).len(), 2);

    let mut h = harness(pane_with_paths(&["M 0 0 L 20 0", "M 40 0 L 60 0"]));
    right_click_item(&mut h, 10.0, 0.0, "Join");
    assert_eq!(ids(h.state()).len(), 2);
    assert!(
        h.query_by_label_contains("no open endpoints within 0.1 mm")
            .is_some()
    );
}

#[test]
fn test_designer_path_edit_shade_closed_path_and_open_path_notice() {
    let mut h = harness(pane_with_paths(&["M 0 0 L 20 0 L 20 20 L 0 20 Z"]));
    right_click_item(&mut h, 20.0, 0.0, "Shade");
    let shapes: Vec<bool> = h
        .state()
        .state()
        .canvas
        .shapes()
        .map(|o| matches!(o.shape, Shape::Shade(_)))
        .collect();
    assert_eq!(shapes, [false, true]);

    let mut h = harness(pane_with_paths(&["M 0 0 L 20 0 L 20 20"]));
    right_click_item(&mut h, 20.0, 0.0, "Shade");
    assert_eq!(ids(h.state()).len(), 1);
    assert!(
        h.query_by_label_contains("contours are all closed")
            .is_some()
    );
}

#[test]
fn test_designer_path_edit_image_mask_groups_image_and_boundary() {
    let mut pane = DesignerPane::new();
    let raster = RasterImage {
        center: Point::new(20.0, 20.0),
        width_mm: 20.0,
        height_mm: 20.0,
        ..RasterImage::default()
    };
    let image = pane
        .state_mut()
        .add_shape_with_undo(Shape::RasterImage(raster));
    let circle = Shape::Circle(DesignCircle::new(Point::new(20.0, 20.0), 5.0));
    let boundary = pane.state_mut().add_shape_with_undo(circle);
    pane.state_mut().select_all();
    let mut h = harness(pane);
    // The operations bar's button: one raster image and one closed boundary enable it.
    assert!(!h.get_by_label("Image Mask").accesskit_node().is_disabled());
    h.get_by_label("Image Mask").click();
    h.run();
    let state = h.state().state();
    let mask = state.mask_boundary(image).expect("valid mask");
    assert_eq!(mask.map(|o| o.id), Some(boundary));
    h.state_mut().undo();
    h.run();
    assert_eq!(
        h.state()
            .state()
            .mask_boundary(image)
            .ok()
            .flatten()
            .map(|o| o.id),
        None
    );
}
