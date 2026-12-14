//! The stock's edge lines (ported from gcodekit5-design `get_edge_lines`): the outline of
//! the stock top and, around each cut, the rim and the floor, merged into runs.

use gcodekit6_visualizer::{StockSimulator3D, ToolpathSegment, ToolpathSegmentType};

/// Straight plunge from above the stock down to `z`.
fn plunge(x: f32, y: f32, z: f32) -> ToolpathSegment {
    ToolpathSegment {
        segment_type: ToolpathSegmentType::LinearMove,
        start: (x, y, 20.0),
        end: (x, y, z),
        center: None,
    }
}

#[test]
fn test_stock_edges_of_uncut_stock_are_its_top_outline() {
    let sim = StockSimulator3D::new(10.0, 8.0, 5.0, 1.0, 1.0).expect("valid stock");
    let lines = sim.edge_lines();
    assert_eq!(lines.len(), 8, "four merged sides: {lines:?}");
    let top = sim.stock_top_z();
    assert!(lines.iter().all(|p| (p[2] - top).abs() < 1e-5), "{lines:?}");
    let length: f32 = lines
        .as_chunks::<2>()
        .0
        .iter()
        .map(|s| glam::Vec3::from(s[0]).distance(glam::Vec3::from(s[1])))
        .sum();
    assert!((length - 36.0).abs() < 1e-4, "perimeter {length}");
}

#[test]
fn test_stock_edges_outline_a_pocket_rim_and_floor() {
    let mut sim = StockSimulator3D::new(10.0, 10.0, 5.0, 1.0, 1.0).expect("valid stock");
    sim.simulate_toolpath(&[plunge(5.0, 5.0, sim.stock_top_z() - 1.0)]);
    let lines = sim.edge_lines();
    let top = sim.stock_top_z();
    let at = |z: f32| lines.iter().filter(|p| (p[2] - z).abs() < 1e-5).count();
    assert!(at(top) > 8, "the pocket rim adds top edges");
    assert!(at(top - 1.0) >= 8, "the pocket floor is outlined");
    assert_eq!(at(top) + at(top - 1.0), lines.len());
}

#[test]
fn test_stock_edges_over_budget_trace_a_coarser_map_and_cancel() {
    let mut sim = StockSimulator3D::new(20.0, 20.0, 5.0, 0.5, 0.4).expect("valid stock");
    // A grid of small holes: many short edges at full resolution.
    let top = sim.stock_top_z();
    let holes: Vec<ToolpathSegment> = (0..10)
        .flat_map(|i| (0..10).map(move |j| (1.25 + 2.0 * i as f32, 1.25 + 2.0 * j as f32)))
        .map(|(x, y)| plunge(x, y, top - 1.0))
        .collect();
    sim.simulate_toolpath(&holes);
    let full = sim.edge_lines();
    assert!(full.len() > 800, "every hole is outlined: {}", full.len());
    let budget = full.len() / 3;
    let coarse = sim
        .edge_lines_cancellable(budget, &|| false)
        .expect("fits once coarsened");
    assert!(
        !coarse.is_empty() && coarse.len() <= budget,
        "{} of {budget}",
        coarse.len()
    );
    assert!(
        sim.edge_lines_cancellable(usize::MAX, &|| true).is_none(),
        "cancelled"
    );
}
