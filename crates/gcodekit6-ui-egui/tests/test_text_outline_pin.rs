//! Pins the text glyph outlines (the canvas path and the G-code) for a sample text in the
//! bundled font, so a change of font library keeps every point. The fixture
//! `fixtures/designer/text_outline_pin.txt` was recorded with the previous library
//! (rusttype 0.9.3); this run's output is written to
//! `target/temp/text_outline_pin/actual.txt` for comparison.

use std::path::Path;

use gcodekit6_designer::model::DesignText;
use gcodekit6_designer::toolpath::ToolpathGenerator;
use gcodekit6_ui_egui::panes::designer::canvas::text_outline::text_path;

/// The canvas path and the G-code segment ends of a rotated two-line text, one record a
/// line: a tag then its numbers.
fn record() -> String {
    let mut text = DesignText::new("AVg Wi\nTo,j".to_string(), 12.0, 7.0, 10.0);
    // A family no system has: the bundled font, the same on every machine.
    text.font_family = "GCodeKit6 Bundled Fallback".to_string();
    text.rotation = 15.0;
    let mut out = Vec::new();
    let layout = text.layout().expect("glyphs");
    out.push(format!("S {} {}", layout.width, layout.height));
    for event in text_path(&text).expect("glyphs").iter() {
        let line = match event {
            lyon::path::Event::Begin { at } => format!("B {} {}", at.x, at.y),
            lyon::path::Event::Line { to, .. } => format!("L {} {}", to.x, to.y),
            lyon::path::Event::Quadratic { ctrl, to, .. } => {
                format!("Q {} {} {} {}", ctrl.x, ctrl.y, to.x, to.y)
            }
            lyon::path::Event::Cubic {
                ctrl1, ctrl2, to, ..
            } => format!(
                "C {} {} {} {} {} {}",
                ctrl1.x, ctrl1.y, ctrl2.x, ctrl2.y, to.x, to.y
            ),
            lyon::path::Event::End { close, .. } => format!("E {}", u8::from(close)),
        };
        out.push(line);
    }
    for pass in ToolpathGenerator::new().generate_text_toolpath(&text, 0.0) {
        for s in pass.segments {
            out.push(format!(
                "G {} {} {} {}",
                s.start.x, s.start.y, s.end.x, s.end.y
            ));
        }
    }
    out.join("\n") + "\n"
}

/// Splits a record into its tag and numbers.
fn parse(line: &str) -> (String, Vec<f64>) {
    let mut parts = line.split_whitespace();
    let tag = parts.next().unwrap_or_default().to_string();
    let numbers = parts.map(|n| n.parse::<f64>().expect("a number")).collect();
    (tag, numbers)
}

#[test]
fn test_text_outline_pin_matches_the_recorded_outlines() {
    let actual = record();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = root.join("../../target/temp/text_outline_pin");
    std::fs::create_dir_all(&out).expect("scratch folder");
    std::fs::write(out.join("actual.txt"), &actual).expect("write actual");
    let expected =
        std::fs::read_to_string(root.join("tests/fixtures/designer/text_outline_pin.txt"))
            .expect("the recorded fixture");
    let (a, e): (Vec<&str>, Vec<&str>) = (actual.lines().collect(), expected.lines().collect());
    assert_eq!(a.len(), e.len(), "record count");
    for (i, (a, e)) in a.iter().zip(&e).enumerate() {
        let ((ta, na), (te, ne)) = (parse(a), parse(e));
        assert_eq!(
            (ta.as_str(), na.len()),
            (te.as_str(), ne.len()),
            "record {i}"
        );
        for (x, y) in na.iter().zip(&ne) {
            assert!((x - y).abs() < 1e-4, "record {i}: {a} vs {e}");
        }
    }
}
