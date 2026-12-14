//! Raster image masks: one raster image grouped with one closed boundary shape. The image
//! engraves only inside the boundary and the boundary is not cut; the group is marked by the
//! image's `mask_group` flag, which ungrouping clears. A mask group cannot be grouped
//! further.
//!
//! Dependencies: the undo commands, the image engraver (mask validation).

use super::DesignerState;
use crate::canvas::DrawingObject;
use crate::commands::*;
use crate::engraving::ImageEngraver;
use crate::model::Shape;

/// Why a mask group cannot be made from the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateMaskGroupError {
    /// Exactly one raster image and one closed, straight-edged (or round) boundary must be
    /// selected.
    InvalidSelection,
    /// Both objects must be ungrouped.
    AlreadyGrouped,
}

/// Why a masked image's boundary cannot be resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaskGroupError {
    /// The object is missing or is not a raster image.
    InvalidImage,
    /// The masked image's group does not hold exactly one boundary shape.
    InvalidBoundary,
}

/// Whether `shape` is of a kind that can be a mask boundary.
pub(super) fn is_mask_boundary(shape: &Shape) -> bool {
    match shape {
        Shape::Circle(_)
        | Shape::Ellipse(_)
        | Shape::Rectangle(_)
        | Shape::Triangle(_)
        | Shape::Polygon(_)
        | Shape::Path(_) => true,
        Shape::Line(_)
        | Shape::Text(_)
        | Shape::Gear(_)
        | Shape::Sprocket(_)
        | Shape::RasterImage(_)
        | Shape::Shade(_) => false,
    }
}

/// Whether `obj` is a raster image marked as masked.
pub(super) fn is_masked_image(obj: &DrawingObject) -> bool {
    matches!(&obj.shape, Shape::RasterImage(raster) if raster.mask_group)
}

impl DesignerState {
    /// The selected image and boundary, if the selection can form a mask group.
    fn mask_group_selection(
        &self,
    ) -> Result<(&DrawingObject, &DrawingObject), CreateMaskGroupError> {
        let selected: Vec<&DrawingObject> = self.canvas.shapes().filter(|o| o.selected).collect();
        let [first, second] = selected[..] else {
            return Err(CreateMaskGroupError::InvalidSelection);
        };
        let valid = |obj: &DrawingObject| {
            is_mask_boundary(&obj.shape)
                && ImageEngraver::validate_mask(&obj.get_effective_shape()).is_ok()
        };
        let pair = match (&first.shape, &second.shape) {
            (Shape::RasterImage(_), _) if valid(second) => (first, second),
            (_, Shape::RasterImage(_)) if valid(first) => (second, first),
            _ => return Err(CreateMaskGroupError::InvalidSelection),
        };
        if first.group_id.is_some() || second.group_id.is_some() {
            return Err(CreateMaskGroupError::AlreadyGrouped);
        }
        Ok(pair)
    }

    /// Whether the selection can form a mask group ([`Self::create_mask_group`]).
    pub fn can_create_mask_group(&self) -> bool {
        self.mask_group_selection().is_ok()
    }

    /// Groups the selected raster image with the selected boundary as a mask, one undo step.
    /// Both objects are kept; the mask is saved with the design.
    ///
    /// # Returns
    /// The new group's id.
    ///
    /// # Errors
    /// [`CreateMaskGroupError`]: the selection is not one raster image and one valid
    /// boundary, or either is already grouped.
    pub fn create_mask_group(&mut self) -> Result<u64, CreateMaskGroupError> {
        let (image, boundary) = self.mask_group_selection()?;
        let image = image.clone();
        let ids = vec![image.id, boundary.id];
        let mut masked = image.clone();
        if let Shape::RasterImage(raster) = &mut masked.shape {
            raster.mask_group = true;
        }
        let group_id = self.canvas.generate_id();
        self.push_command(DesignerCommand::CompositeCommand(CompositeCommand {
            commands: vec![
                DesignerCommand::ChangeProperty(ChangeProperty {
                    id: image.id,
                    old_state: image,
                    new_state: masked,
                }),
                DesignerCommand::GroupShapes(GroupShapes { ids, group_id }),
            ],
            name: "Create Mask Group".to_string(),
        }));
        Ok(group_id)
    }

    /// The boundary of raster image `image_id`'s mask.
    ///
    /// # Returns
    /// The boundary object, or `None` for an image without a mask.
    ///
    /// # Errors
    /// [`MaskGroupError`]: `image_id` is not a raster image, or its mask group does not hold
    /// exactly one boundary.
    pub fn mask_boundary(&self, image_id: u64) -> Result<Option<&DrawingObject>, MaskGroupError> {
        let image = self
            .canvas
            .get_shape(image_id)
            .ok_or(MaskGroupError::InvalidImage)?;
        let Shape::RasterImage(raster) = &image.shape else {
            return Err(MaskGroupError::InvalidImage);
        };
        if !raster.mask_group {
            return Ok(None);
        }
        let group = image.group_id.ok_or(MaskGroupError::InvalidBoundary)?;
        let mut boundaries = self
            .canvas
            .shapes()
            .filter(|obj| obj.group_id == Some(group) && is_mask_boundary(&obj.shape));
        match (boundaries.next(), boundaries.next()) {
            (Some(boundary), None) => Ok(Some(boundary)),
            _ => Err(MaskGroupError::InvalidBoundary),
        }
    }

    /// Whether `obj` is the boundary of a mask group: it only clips its image, so it is
    /// neither cut nor previewed as a toolpath.
    ///
    /// # Arguments
    /// * `obj` - A shape of this design.
    pub fn is_clipping_mask(&self, obj: &DrawingObject) -> bool {
        is_mask_boundary(&obj.shape)
            && obj.group_id.is_some_and(|group| {
                self.canvas
                    .shapes()
                    .any(|other| other.group_id == Some(group) && is_masked_image(other))
            })
    }

    /// Whether the selection touches a mask group: a selected masked image, or a selected
    /// member of its group.
    pub(super) fn selection_has_mask_group(&self) -> bool {
        self.canvas
            .shapes()
            .filter(|o| is_masked_image(o))
            .any(|image| {
                image.selected
                    || image.group_id.is_some_and(|group| {
                        self.canvas
                            .shapes()
                            .any(|o| o.selected && o.group_id == Some(group))
                    })
            })
    }

    /// The commands that clear the mask flag of group `group_id`'s masked image, if any.
    pub(super) fn unmask_commands(&self, group_id: u64) -> Vec<DesignerCommand> {
        self.canvas
            .shapes()
            .filter(|o| o.group_id == Some(group_id) && is_masked_image(o))
            .map(|image| {
                let mut unmasked = image.clone();
                if let Shape::RasterImage(raster) = &mut unmasked.shape {
                    raster.mask_group = false;
                }
                DesignerCommand::ChangeProperty(ChangeProperty {
                    id: image.id,
                    old_state: image.clone(),
                    new_state: unmasked,
                })
            })
            .collect()
    }
}
