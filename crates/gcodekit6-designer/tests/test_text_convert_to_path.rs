//! Convert to Path on a text shape gives the glyph outlines, placed where the text is
//! drawn and cut, not the text's bounding rectangle.

use gcodekit6_designer::model::{DesignText, DesignerShape};
use gcodekit6_designer::{DesignerState, Shape};

/// A text in the bundled fallback font, the same on every machine.
fn text(s: &str, rotation: f64) -> DesignText {
    let mut t = DesignText::new(s.to_string(), 12.0, 7.0, 10.0);
    t.font_family = "GCodeKit6 Bundled Fallback".to_string();
    t.rotation = rotation;
    t
}

/// The number of sub-paths of `shape`'s rendered path.
fn contours(shape: &Shape) -> usize {
    shape
        .render()
        .iter()
        .filter(|e| matches!(e, lyon::path::Event::Begin { .. }))
        .count()
}

#[test]
fn test_text_convert_to_path_gives_glyph_outlines() {
    for rotation in [0.0, 30.0] {
        let source = text("O", rotation);
        let mut state = DesignerState::new();
        let id = state.canvas.add_shape(Shape::Text(source.clone()));
        state.canvas.select_shape(id, false);

        state.convert_selected_to_path();

        let shapes: Vec<_> = state.canvas.shapes().collect();
        assert_eq!(shapes.len(), 1, "rotation {rotation}");
        let converted = &shapes[0].shape;
        assert!(matches!(converted, Shape::Path(_)), "rotation {rotation}");
        // "O" has an outer and an inner contour; a bounding rectangle has one.
        assert_eq!(contours(converted), 2, "rotation {rotation}");
        // The text's bounds are its unrotated ink box centred on its point, so the outline
        // is centred on that point at any rotation, and fills the box when unrotated.
        let (a, b) = (converted.bounds(), source.bounds());
        let centre = |r: (f64, f64, f64, f64)| ((r.0 + r.2) / 2.0, (r.1 + r.3) / 2.0);
        let (ca, cb) = (centre(a), centre(b));
        assert!(
            (ca.0 - cb.0).abs() < 0.1 && (ca.1 - cb.1).abs() < 0.1,
            "rotation {rotation}: {a:?} vs {b:?}"
        );
        if rotation == 0.0 {
            for (got, want) in [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)] {
                assert!((got - want).abs() < 0.1, "{a:?} vs {b:?}");
            }
        }
    }
}

#[test]
fn test_text_outline_path_blank_text_is_none() {
    assert!(text("  ", 0.0).outline_path().is_none());
    assert!(text("O", 0.0).outline_path().is_some());
}
