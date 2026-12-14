//! Divide and Join for the selected paths, each recorded as one undo step.
//!
//! Dependencies: the path model's `split_at_nearest_vertex` and `join_common_endpoints`.

use super::DesignerState;
use crate::canvas::DrawingObject;
use crate::commands::*;
use crate::model::{LaserParams, PathJoinError, Point, Shape};

/// Why the selected paths cannot be joined.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinPathError {
    /// Exactly two paths must be selected.
    InvalidSelection,
    /// The paths differ in machining settings or group.
    IncompatibleSettings,
    /// No open endpoint of one path meets an open endpoint of the other.
    NoCommonEndpoint,
    /// An endpoint meets more than one endpoint of the other path.
    AmbiguousEndpoint,
}

/// Whether two sets of laser parameters are the same.
fn same_laser_params(a: &LaserParams, b: &LaserParams) -> bool {
    a.feed_rate == b.feed_rate
        && a.power_percent == b.power_percent
        && a.passes == b.passes
        && a.use_global == b.use_global
}

/// Whether `a` and `b` are paths that cut the same way and share a group, so the joined
/// path can take `a`'s settings without changing what either cuts.
fn compatible_for_join(a: &DrawingObject, b: &DrawingObject) -> bool {
    let (Shape::Path(a_path), Shape::Path(b_path)) = (&a.shape, &b.shape) else {
        return false;
    };
    a.group_id == b.group_id
        && a.operation_type == b.operation_type
        && a.use_custom_values == b.use_custom_values
        && a.pocket_depth == b.pocket_depth
        && a.start_depth == b.start_depth
        && a.step_down == b.step_down
        && a.step_in == b.step_in
        && a.ramp_angle == b.ramp_angle
        && a.pocket_strategy == b.pocket_strategy
        && a.raster_fill_ratio == b.raster_fill_ratio
        && a.offset == b.offset
        && a.keep_original == b.keep_original
        && a.fillet == b.fillet
        && a.chamfer == b.chamfer
        && a.use_global_laser == b.use_global_laser
        && same_laser_params(&a.laser_params, &b.laser_params)
        && same_laser_params(&a_path.laser_params, &b_path.laser_params)
}

impl DesignerState {
    /// Divides the selected path `id` at its vertex nearest `point`, replacing it with the
    /// two pieces (both selected, same settings) as one undo step.
    ///
    /// # Arguments
    /// * `id` - The path to divide; it must be selected.
    /// * `point` - The clicked point, world mm.
    /// * `tolerance` - The largest distance from `point` to the vertex, mm.
    ///
    /// # Returns
    /// `true` when the path was divided.
    pub fn split_path_at_vertex(&mut self, id: u64, point: Point, tolerance: f64) -> bool {
        let Some(original) = self
            .canvas
            .get_shape(id)
            .filter(|obj| obj.selected)
            .cloned()
        else {
            return false;
        };
        let Shape::Path(path) = &original.shape else {
            return false;
        };
        let Some((first_path, second_path)) = path.split_at_nearest_vertex(&point, tolerance)
        else {
            return false;
        };

        let first_id = self.canvas.generate_id();
        let second_id = self.canvas.generate_id();
        let mut first = original.clone();
        first.id = first_id;
        first.shape = Shape::Path(first_path);
        first.selected = true;
        let mut second = original;
        second.id = second_id;
        second.shape = Shape::Path(second_path);
        second.selected = true;

        self.push_command(DesignerCommand::CompositeCommand(CompositeCommand {
            commands: vec![
                DesignerCommand::RemoveShape(RemoveShape { id, object: None }),
                DesignerCommand::AddShape(AddShape {
                    id: first_id,
                    object: Some(first),
                }),
                DesignerCommand::AddShape(AddShape {
                    id: second_id,
                    object: Some(second),
                }),
            ],
            name: "Divide Path".to_string(),
        }));
        self.canvas.select_shape(first_id, false);
        self.canvas.select_shape(second_id, true);
        true
    }

    /// Joins the two selected paths `ids` at every pair of matching open endpoints,
    /// replacing them with one selected path (the first path's settings) as one undo step.
    ///
    /// # Arguments
    /// * `ids` - The two selected paths.
    ///
    /// # Errors
    /// The [`JoinPathError`] that prevents the join; nothing changes then.
    pub fn join_paths(&mut self, ids: (u64, u64)) -> Result<(), JoinPathError> {
        if ids.0 == ids.1 || self.canvas.shapes().filter(|o| o.selected).count() != 2 {
            return Err(JoinPathError::InvalidSelection);
        }
        let a = self.canvas.get_shape(ids.0).filter(|obj| obj.selected);
        let b = self.canvas.get_shape(ids.1).filter(|obj| obj.selected);
        let (Some(a), Some(b)) = (a, b) else {
            return Err(JoinPathError::InvalidSelection);
        };
        let (Shape::Path(first), Shape::Path(second)) = (&a.shape, &b.shape) else {
            return Err(JoinPathError::InvalidSelection);
        };
        if !compatible_for_join(a, b) {
            return Err(JoinPathError::IncompatibleSettings);
        }
        let joined = first
            .join_common_endpoints(second)
            .map_err(|error| match error {
                PathJoinError::NoCommonEndpoint => JoinPathError::NoCommonEndpoint,
                PathJoinError::AmbiguousEndpoint => JoinPathError::AmbiguousEndpoint,
            })?;
        let mut object = a.clone();
        let id = self.canvas.generate_id();
        object.id = id;
        object.shape = Shape::Path(joined);
        object.selected = true;
        self.push_command(DesignerCommand::CompositeCommand(CompositeCommand {
            commands: vec![
                DesignerCommand::RemoveShape(RemoveShape {
                    id: ids.0,
                    object: None,
                }),
                DesignerCommand::RemoveShape(RemoveShape {
                    id: ids.1,
                    object: None,
                }),
                DesignerCommand::AddShape(AddShape {
                    id,
                    object: Some(object),
                }),
            ],
            name: "Join Paths".to_string(),
        }));
        self.canvas.select_shape(id, false);
        Ok(())
    }
}
