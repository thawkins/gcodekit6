//! Regression tests for SPLINE entity import.
//!
//! AutoCAD 2000+ DXF exports (AC1015 and later, covering the common
//! "2010"/"2018" DXF versions) frequently store curved geometry as SPLINE
//! entities instead of flattening it to POLYLINE segments the way older R12
//! (AC1009) exports do. Before SPLINE support was added, all such geometry
//! was silently dropped on import.

use gcodekit6_designer::import::{ImportedDesign, VectorImporter};
use gcodekit6_designer::model::DesignerShape;

/// Imports DXF text.
fn import(content: &str) -> ImportedDesign {
    VectorImporter::new(1.0, 0.0, 0.0)
        .import_bytes("test.dxf", content.as_bytes())
        .expect("import should succeed")
}

/// Imports a file under `assets/dxf`.
fn import_asset(name: &str) -> ImportedDesign {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/dxf")
        .join(name);
    VectorImporter::new(1.0, 0.0, 0.0)
        .import_file(&path)
        .expect("import should succeed")
}

/// A degree-1 (linear) clamped B-spline should evaluate to a straight line
/// between its two control points, regardless of the NURBS machinery used.
#[test]
fn test_dxf_spline_linear_degree1() {
    let design = import(
        "0\nSECTION\n2\nENTITIES\n\
0\nSPLINE\n8\n0\n70\n0\n71\n1\n\
40\n0.0\n40\n0.0\n40\n1.0\n40\n1.0\n\
10\n0.0\n20\n0.0\n\
10\n10.0\n20\n0.0\n\
0\nENDSEC\n0\nEOF\n",
    );
    assert_eq!(design.shapes.len(), 1);
    let (x0, y0, x1, y1) = design.shapes[0].bounds();
    assert!((x1 - x0 - 10.0).abs() < 1e-3, "x {x0}..{x1}");
    assert!(
        (y1 - y0).abs() < 1e-3,
        "linear spline should stay flat: y {y0}..{y1}"
    );
}

/// A degree-3 clamped B-spline (the common AutoCAD case) is imported as its curve,
/// not dropped: control points (0,0) (0,10) (10,10) (10,0) peak at y = 7.5.
#[test]
fn test_dxf_spline_cubic_is_sampled() {
    let design = import(
        "0\nSECTION\n2\nENTITIES\n\
0\nSPLINE\n8\n0\n70\n0\n71\n3\n\
40\n0.0\n40\n0.0\n40\n0.0\n40\n0.0\n40\n1.0\n40\n1.0\n40\n1.0\n40\n1.0\n\
10\n0.0\n20\n0.0\n\
10\n0.0\n20\n10.0\n\
10\n10.0\n20\n10.0\n\
10\n10.0\n20\n0.0\n\
0\nENDSEC\n0\nEOF\n",
    );
    assert_eq!(design.shapes.len(), 1);
    let (x0, y0, x1, y1) = design.shapes[0].bounds();
    assert!((x1 - x0 - 10.0).abs() < 0.05, "x {x0}..{x1}");
    assert!((y1 - y0 - 7.5).abs() < 0.05, "y {y0}..{y1}");
}

/// Real-world AutoCAD 2010 (AC1024) export that previously imported with all
/// SPLINE geometry silently missing.
#[test]
fn test_dxf_ac2010_splines_are_imported() {
    let count = import_asset("7997964_889-Ac2010.dxf").shapes.len();
    assert!(
        count > 500,
        "expected hundreds of spline curves, got {count}"
    );
}

/// Real-world AutoCAD 2018 (AC1032) export, same check as the 2010 case.
#[test]
fn test_dxf_ac2018_splines_are_imported() {
    let count = import_asset("7997964_889-Ac2018.dxf").shapes.len();
    assert!(
        count > 500,
        "expected hundreds of spline curves, got {count}"
    );
}
