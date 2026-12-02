//! SVG elements that draw no cuttable geometry (`<script>`, mesh gradients, text, editor
//! metadata) are skipped with a warning instead of stopping the import.

use gcodekit6_designer::VectorImporter;

const INKSCAPE_SVG: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg"
     xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd"
     xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape"
     width="100mm" height="100mm" viewBox="0 0 100 100">
  <sodipodi:namedview id="nv"><inkscape:page x="0" y="0" width="100" height="100"/></sodipodi:namedview>
  <defs>
    <meshgradient id="m" x="0" y="0">
      <meshrow><meshpatch><stop path="c 10,0 10,0 10,0" style="stop-color:#fff"/></meshpatch></meshrow>
    </meshgradient>
  </defs>
  <script>var x = 1;</script>
  <script>var y = 2;</script>
  <rect x="10" y="10" width="20" height="20" style="fill:url(#m)"/>
  <ellipse cx="60" cy="60" rx="10" ry="5"/>
  <text x="5" y="90">Hi<tspan>there</tspan></text>
</svg>"##;

#[test]
fn test_import_svg_non_drawing_elements_skipped_with_warnings() {
    let design = VectorImporter::new(1.0, 0.0, 0.0)
        .import_bytes("rabbit.svg", INKSCAPE_SVG.as_bytes())
        .expect("svg with script and meshgradient should import");
    assert_eq!(design.shapes.len(), 2, "the rect and the ellipse");
    for kind in ["script", "meshgradient", "text"] {
        let hits = design
            .warnings
            .iter()
            .filter(|w| w.contains(&format!("<{kind}>")))
            .count();
        assert_eq!(hits, 1, "one warning for <{kind}>: {:?}", design.warnings);
    }
    assert!(
        !design.warnings.iter().any(|w| w.contains("namedview")),
        "editor metadata is dropped silently: {:?}",
        design.warnings
    );
}

#[test]
fn test_import_svg_non_drawing_plain_svg_has_no_warnings() {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10"><circle cx="5" cy="5" r="2"/></svg>"#;
    let design = VectorImporter::new(1.0, 0.0, 0.0)
        .import_bytes("plain.svg", svg.as_bytes())
        .expect("plain svg should import");
    assert_eq!(design.shapes.len(), 1);
    assert!(design.warnings.is_empty(), "{:?}", design.warnings);
}
