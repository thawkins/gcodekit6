//! Regression test for spline-fit POLYLINE entities (header flag 70 bit 2).
//!
//! These interleave the original control-frame vertices (vertex flag 16) with
//! the generated curve vertices (vertex flag 8). Rendering the control frame
//! produced a zig-zag/triangle artifact connecting curve endpoints back to the
//! control points; only the flag-8 vertices should be kept.

use gcodekit6_designer::import::VectorImporter;

#[test]
fn test_spline_fit_polyline_uses_only_curve_vertices() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/dxf/object_with_elevation.dxf");
    let design = VectorImporter::new(1.0, 0.0, 0.0)
        .import_file(&path)
        .expect("import should succeed");
    // LWPOLYLINE (closed rectangle) + spline-fit POLYLINE, with no stray control frame.
    assert_eq!(design.shapes.len(), 2, "{:?}", design.shapes);
}
