//! Creating a Shade (a Laser 2D filled area) from the one selected closed path.
//!
//! Dependencies: the shade model, the undo commands.

use super::DesignerState;
use crate::canvas::DrawingObject;
use crate::commands::*;
use crate::model::{DesignShade, DesignerShape, Shape};

/// Why a shade cannot be made from the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateShadeError {
    /// Exactly one path must be selected.
    InvalidSelection,
    /// The path has an open contour, or no contour at all.
    OpenContour,
}

impl DesignerState {
    /// Adds a shade of the one selected closed path as one undo step: a new, selected
    /// object with a copy of the path's boundary and the raster engraving defaults. The
    /// path's offset, fillet and chamfer are baked into the boundary (the outline drawn is
    /// the area engraved) and not carried over, nor is Keep original. The path itself is
    /// kept.
    ///
    /// # Returns
    /// The new shade's id.
    ///
    /// # Errors
    /// [`CreateShadeError::InvalidSelection`] unless exactly one path is selected,
    /// [`CreateShadeError::OpenContour`] when it has an open (or no) contour.
    pub fn create_shade(&mut self) -> Result<u64, CreateShadeError> {
        let selected: Vec<DrawingObject> = self
            .canvas
            .shapes()
            .filter(|obj| obj.selected)
            .cloned()
            .collect();
        let [original] = selected.as_slice() else {
            return Err(CreateShadeError::InvalidSelection);
        };
        let Shape::Path(path) = &original.shape else {
            return Err(CreateShadeError::InvalidSelection);
        };
        let mut contours = 0;
        for event in path.render().iter() {
            match event {
                lyon::path::Event::Begin { .. } => contours += 1,
                lyon::path::Event::End { close: false, .. } => {
                    return Err(CreateShadeError::OpenContour);
                }
                lyon::path::Event::End { close: true, .. }
                | lyon::path::Event::Line { .. }
                | lyon::path::Event::Quadratic { .. }
                | lyon::path::Event::Cubic { .. } => {}
            }
        }
        if contours == 0 {
            return Err(CreateShadeError::OpenContour);
        }

        let id = self.canvas.generate_id();
        let boundary = match original.get_effective_shape() {
            Shape::Path(effective) => effective,
            _ => path.clone(),
        };
        let mut object = original.clone();
        object.id = id;
        object.name = "Shade".to_string();
        object.shape = Shape::Shade(DesignShade::new(boundary));
        object.offset = 0.0;
        object.fillet = 0.0;
        object.chamfer = 0.0;
        object.keep_original = false;
        object.selected = true;
        self.push_command(DesignerCommand::AddShape(AddShape {
            id,
            object: Some(object),
        }));
        self.canvas.select_shape(id, false);
        Ok(id)
    }
}
