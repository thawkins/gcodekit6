//! DXF import fidelity (audit T07): R12 POLYLINE bulges, skipped-entity warnings,
//! code-page (non-UTF-8) files and true circular arcs. The reader moves a drawing so its
//! lower-left corner is at the origin.

use gcodekit6_designer::import::{ImportedDesign, VectorImporter};
use gcodekit6_designer::model::{DesignerShape, Shape};
use lyon::path::iterator::PathIterator;

/// Wraps entity text in a minimal ENTITIES section.
fn dxf(entities: &str) -> String {
    format!("0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n")
}

/// Imports DXF text.
fn import(content: &str) -> ImportedDesign {
    VectorImporter::new(1.0, 0.0, 0.0)
        .import_bytes("test.dxf", content.as_bytes())
        .expect("import")
}

/// Points of the imported path flattened finely, plus the midpoint of every flattened
/// segment (where a chord strays furthest from the curve).
fn sample_path(shape: &Shape) -> Vec<(f64, f64)> {
    let Shape::Path(path) = shape else {
        panic!("expected a path, got {shape:?}");
    };
    let lyon_path = path.original_path.as_ref().expect("imported path geometry");
    let mut points = Vec::new();
    for event in lyon_path.iter().flattened(0.0005) {
        match event {
            lyon::path::Event::Begin { at } => points.push((at.x as f64, at.y as f64)),
            lyon::path::Event::Line { from, to } => {
                points.push((
                    (from.x as f64 + to.x as f64) / 2.0,
                    (from.y as f64 + to.y as f64) / 2.0,
                ));
                points.push((to.x as f64, to.y as f64));
            }
            lyon::path::Event::End {
                last,
                first,
                close: true,
            } => {
                points.push((
                    (last.x as f64 + first.x as f64) / 2.0,
                    (last.y as f64 + first.y as f64) / 2.0,
                ));
            }
            _ => {}
        }
    }
    points
}

/// An AutoCAD R12 POLYLINE keeps the bulge (group 42) of its VERTEX records, so a
/// bulge of 1 between (0,0) and (10,0) is a half circle of radius 5, not a line.
#[test]
fn test_dxf_bulged_r12_polyline_imports_arcs() {
    let content = dxf("0\nPOLYLINE\n8\n0\n66\n1\n70\n0\n\
0\nVERTEX\n8\n0\n10\n0.0\n20\n0.0\n42\n1.0\n\
0\nVERTEX\n8\n0\n10\n10.0\n20\n0.0\n\
0\nSEQEND\n");

    let design = import(&content);
    assert_eq!(design.shapes.len(), 1);
    assert!(design.warnings.is_empty(), "{:?}", design.warnings);
    let (x1, y1, x2, y2) = design.shapes[0].bounds();
    assert!(
        (x1 - 0.0).abs() < 0.01 && (x2 - 10.0).abs() < 0.01,
        "x {x1}..{x2}"
    );
    // A positive bulge turns counter-clockwise, so the arc from (0,0) to (10,0) dips 5 mm
    // below the chord: a 5 mm tall shape, moved up to start at 0.
    assert!(y1.abs() < 0.01 && (y2 - 5.0).abs() < 0.01, "y {y1}..{y2}");
}

/// A pre-2007 DXF is written in the drawing's code page; a Windows-1252 layer name
/// must not make the import fail.
#[test]
fn test_dxf_cp1252_file_loads() {
    let mut bytes = b"0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nM".to_vec();
    bytes.extend_from_slice(&[0xF6, b'b', b'e', b'l', 0x80]); // "Möbel€" in CP1252
    bytes.extend_from_slice(
        b"\n10\n0.0\n20\n0.0\n11\n10.0\n21\n0.0\n0\nENDSEC\n0\nEOF\n".as_slice(),
    );
    assert!(std::str::from_utf8(&bytes).is_err());

    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/temp/test_dxf_cp1252_file_loads");
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let path = dir.join("cp1252.dxf");
    std::fs::write(&path, &bytes).expect("write fixture");

    let design = VectorImporter::new(1.0, 0.0, 0.0)
        .import_file(&path)
        .expect("a CP1252 DXF must load");
    assert_eq!(design.shapes.len(), 1);
}

/// Entities the importer skips (block references, multiline text, ...) give a warning so
/// the UI can say something was left out; group values of "0" are not mistaken for types.
#[test]
fn test_dxf_insert_and_mtext_give_a_warning() {
    let content = dxf(
        "0\nLINE\n8\n0\n62\n0\n10\n0.0\n20\n0.0\n11\n10.0\n21\n0.0\n\
0\nINSERT\n8\n0\n2\nBLOCK1\n10\n0.0\n20\n0.0\n\
0\nMTEXT\n8\n0\n10\n0.0\n20\n0.0\n40\n2.5\n1\nhello\n\
0\nMTEXT\n8\n0\n10\n5.0\n20\n0.0\n40\n2.5\n1\nworld\n",
    );

    let design = import(&content);
    assert_eq!(design.shapes.len(), 1);
    assert!(!design.warnings.is_empty(), "no warning for INSERT/MTEXT");
}

/// A DXF circle is imported as cubic Bezier arcs (craft-dxf), which stray at most
/// 0.03 % of the radius from the circle: 0.14 mm at r = 500 mm (a fixed 64-gon strayed
/// 0.6 mm).
#[test]
fn test_dxf_large_circle_sag_within_tolerance() {
    let content = dxf("0\nCIRCLE\n8\n0\n10\n0.0\n20\n0.0\n40\n500.0\n");
    let design = import(&content);
    assert_eq!(design.shapes.len(), 1);
    let points = sample_path(&design.shapes[0]);
    assert!(points.len() > 64);
    // Moved to the origin: the centre is at (500, 500).
    let worst = points
        .iter()
        .map(|(x, y)| ((x - 500.0).hypot(y - 500.0) - 500.0).abs())
        .fold(0.0, f64::max);
    assert!(worst <= 0.15, "circle strays {worst} mm from r = 500");
}

/// ARC and ELLIPSE entities follow the curve too (within the cubic Bezier error, 0.03 % of
/// the radius), from the same start point.
#[test]
fn test_dxf_arc_and_ellipse_follow_the_curve() {
    let arc = dxf("0\nARC\n8\n0\n10\n0.0\n20\n0.0\n40\n400.0\n50\n30.0\n51\n300.0\n");
    let design = import(&arc);
    // The reader moves the drawing; the arc's end points lie exactly on the circle, so
    // they give the shift: the path starts at 30 degrees (or, reversed, at 300 degrees).
    let raw = sample_path(&design.shapes[0]);
    let on_circle = |deg: f64| {
        let a = deg.to_radians();
        (400.0 * a.cos(), 400.0 * a.sin())
    };
    let (first, last) = (raw[0], raw[raw.len() - 1]);
    let shift = |(px, py): (f64, f64), (cx, cy): (f64, f64)| (px - cx, py - cy);
    let forward = shift(first, on_circle(30.0));
    let (dx, dy) = if (shift(last, on_circle(300.0)).0 - forward.0).abs() < 0.01 {
        forward
    } else {
        shift(first, on_circle(300.0))
    };
    let points: Vec<(f64, f64)> = raw.into_iter().map(|(x, y)| (x - dx, y - dy)).collect();
    let start = on_circle(30.0);
    let starts_there =
        |(x, y): &(f64, f64)| (x - start.0).abs() < 0.01 && (y - start.1).abs() < 0.01;
    assert!(
        points.iter().any(starts_there),
        "no point at the 30 degree start"
    );
    for (x, y) in &points {
        assert!(
            ((x * x + y * y).sqrt() - 400.0).abs() <= 0.15,
            "arc point ({x}, {y})"
        );
    }

    // Full ellipse: major axis (300, 300) (length 424.26, rotated 45 deg), ratio 0.5.
    let ellipse = dxf("0\nELLIPSE\n8\n0\n10\n0.0\n20\n0.0\n11\n300.0\n21\n300.0\n\
40\n0.5\n41\n0.0\n42\n6.283185307179586\n");
    let design = import(&ellipse);
    // A full ellipse is symmetric: the centre moves to the middle of its box.
    let (x0, y0, x1, y1) = design.shapes[0].bounds();
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let a = (2.0f64 * 300.0 * 300.0).sqrt();
    let b = a * 0.5;
    let (c, s) = (
        std::f64::consts::FRAC_PI_4.cos(),
        std::f64::consts::FRAC_PI_4.sin(),
    );
    for (x, y) in sample_path(&design.shapes[0]) {
        let (x, y) = (x - cx, y - cy);
        // Rotate into the ellipse frame and measure the radial error along the ray.
        let (u, v) = (x * c + y * s, -x * s + y * c);
        let r = (u * u + v * v).sqrt();
        let t = v.atan2(u);
        let expected = a * b / ((b * t.cos()).powi(2) + (a * t.sin()).powi(2)).sqrt();
        assert!(
            (r - expected).abs() <= 0.15,
            "ellipse point ({x}, {y}): {r} vs {expected}"
        );
    }
}
