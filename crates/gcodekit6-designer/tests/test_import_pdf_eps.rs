//! PDF, EPS and SVGZ import through craft-file-import: a 40 x 20 mm rectangle written by
//! craft's own PDF writer comes back as one 40 x 20 mm path shape; a hand-written EPS and
//! a compressed SVG do too.

use craft_file_import::write::{
    OutputLayer, OutputPath, OutputScene, PdfPage, PdfPath, write_pdf_pages, write_vector,
};
use gcodekit6_designer::import::{FileFormat, ImportedDesign, VectorImporter};
use gcodekit6_designer::model::DesignerShape;
use kurbo::Shape as _;

/// Asserts one shape `width` x `height` mm (within `tolerance`).
fn assert_one_rect(design: &ImportedDesign, width: f64, height: f64, tolerance: f64) {
    assert_eq!(design.shapes.len(), 1, "{:?}", design.shapes);
    let (x0, y0, x1, y1) = design.shapes[0].bounds();
    assert!(
        (x1 - x0 - width).abs() < tolerance && (y1 - y0 - height).abs() < tolerance,
        "{x0}..{x1} x {y0}..{y1}"
    );
}

#[test]
fn test_pdf_rectangle_imports_in_millimetres() {
    let page = PdfPage {
        width_mm: 100.0,
        height_mm: 50.0,
        view_box: [0.0, 0.0, 100.0, 50.0],
        paths: vec![PdfPath {
            path: kurbo::Rect::new(10.0, 10.0, 50.0, 30.0).to_path(0.1),
            color_rgb: [0, 0, 0],
            stroke_width_mm: Some(0.1),
        }],
    };
    let pdf = write_pdf_pages(&[page]).expect("write pdf");
    let design = VectorImporter::new(1.0, 0.0, 0.0)
        .import_bytes("rect.pdf", &pdf)
        .expect("import pdf");
    assert_eq!(design.format, FileFormat::Pdf);
    assert_one_rect(&design, 40.0, 20.0, 0.05);
}

#[test]
fn test_eps_rectangle_imports_in_millimetres() {
    // 72 pt = 25.4 mm: a 144 x 72 pt box is 50.8 x 25.4 mm.
    let eps = "%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 200 100\n\
               newpath 10 10 moveto 154 10 lineto 154 82 lineto 10 82 lineto closepath stroke\n\
               showpage\n%%EOF\n";
    let design = VectorImporter::new(1.0, 0.0, 0.0)
        .import_bytes("rect.eps", eps.as_bytes())
        .expect("import eps");
    assert_eq!(design.format, FileFormat::Eps);
    assert_one_rect(&design, 50.8, 25.4, 0.05);
}

#[test]
fn test_svgz_imports_like_svg() {
    let scene = OutputScene {
        width_mm: 100.0,
        height_mm: 100.0,
        view_box: [0.0, 0.0, 100.0, 100.0],
        layers: vec![OutputLayer {
            name: "cut".to_string(),
            dxf_name: "cut".to_string(),
            visible: true,
            dxf_color_index: 7,
            class: None,
            data_kind: None,
        }],
        paths: vec![OutputPath {
            path: kurbo::Rect::new(5.0, 5.0, 35.0, 15.0).to_path(0.1),
            layer: 0,
            color_rgb: [0, 0, 0],
            stroke_width_mm: 0.1,
            class: None,
            data_kind: None,
            close_open_contours: false,
        }],
    };
    let svgz = write_vector("svgz", &scene).expect("write svgz");
    assert_eq!(&svgz[..2], &[0x1f, 0x8b], "not gzip");
    let design = VectorImporter::new(1.0, 0.0, 0.0)
        .import_bytes("rect.svgz", &svgz)
        .expect("import svgz");
    assert_eq!(design.format, FileFormat::Svg);
    assert_one_rect(&design, 30.0, 10.0, 0.01);
}
