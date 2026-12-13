//! The outline of a text shape's glyphs, in world millimetres, for painting.
//!
//! The model's `DesignText::render` is only the text's bounding box. The glyphs drawn
//! here are the outlines of the font the model cuts with, placed by the
//! model's one text layout (`DesignText::layout`), which the bounds and the G-code
//! generator also use: the glyphs' box is centred on the text's point, then rotated about
//! it (counter-clockwise positive).
//!
//! Dependencies: `lyon` (path), `gcodekit6-designer` (model, `DesignText::outline_path`).

use gcodekit6_designer::model::DesignText;
use lyon::path::Path;

/// The glyph outlines of `text` in world millimetres, or `None` when it has no glyphs (the
/// caller then paints the model's box).
///
/// # Arguments
/// * `text` - The text shape.
pub fn text_path(text: &DesignText) -> Option<Path> {
    text.outline_path()
}
