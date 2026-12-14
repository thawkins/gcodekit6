//! Shape operations (add, delete, group, copy, paste, booleans) for designer state.

use super::DesignerState;
use crate::canvas::DrawingObject;
use crate::commands::*;
use crate::model::{DesignerShape, Shape};
use crate::ops::{BooleanOp, perform_boolean};
use crate::shapes::OperationType;

impl DesignerState {
    fn apply_mode_defaults_to_new_object(&self, obj: &mut DrawingObject) {
        // Factory defaults from DrawingObject::new(), used below to detect
        // fields the caller hasn't customized yet (they are non-zero so the
        // usual "still at 0.0" check never applies to them).
        const FACTORY_STEP_DOWN: f32 = 1.0;
        const FACTORY_STEP_IN: f32 = 0.5;
        // The tolerance the ramp angle was compared with while it was `f32`.
        const TOLERANCE: f64 = f32::EPSILON as f64;
        const FACTORY_RASTER_FILL_RATIO: f64 = 0.5;

        let default_props = &self.default_properties_shape;

        if obj.start_depth.abs() < f64::EPSILON && default_props.start_depth.abs() > f64::EPSILON {
            obj.start_depth = default_props.start_depth;
        }

        if obj.pocket_depth.abs() < f64::EPSILON && default_props.pocket_depth.abs() > f64::EPSILON
        {
            obj.pocket_depth = default_props.pocket_depth;
        }

        if (obj.step_down - FACTORY_STEP_DOWN).abs() < f32::EPSILON
            && (default_props.step_down - FACTORY_STEP_DOWN).abs() > f32::EPSILON
        {
            obj.step_down = default_props.step_down;
        }

        if (obj.step_in - FACTORY_STEP_IN).abs() < f32::EPSILON
            && (default_props.step_in - FACTORY_STEP_IN).abs() > f32::EPSILON
        {
            obj.step_in = default_props.step_in;
        }

        if obj.ramp_angle.abs() < TOLERANCE && default_props.ramp_angle.abs() > TOLERANCE {
            obj.ramp_angle = default_props.ramp_angle;
        }

        if obj.pocket_strategy != default_props.pocket_strategy {
            obj.pocket_strategy = default_props.pocket_strategy;
        }

        if (obj.raster_fill_ratio - FACTORY_RASTER_FILL_RATIO).abs() < f64::EPSILON
            && (default_props.raster_fill_ratio - FACTORY_RASTER_FILL_RATIO).abs() > f64::EPSILON
        {
            obj.raster_fill_ratio = default_props.raster_fill_ratio;
        }

        if obj.offset.abs() < f64::EPSILON && default_props.offset.abs() > f64::EPSILON {
            obj.offset = default_props.offset;
        }

        if obj.fillet.abs() < f64::EPSILON && default_props.fillet.abs() > f64::EPSILON {
            obj.fillet = default_props.fillet;
        }

        if obj.chamfer.abs() < f64::EPSILON && default_props.chamfer.abs() > f64::EPSILON {
            obj.chamfer = default_props.chamfer;
        }

        if !obj.use_custom_values && default_props.use_custom_values {
            obj.use_custom_values = true;
        }

        if obj.operation_type == OperationType::Profile
            && default_props.operation_type != OperationType::Profile
        {
            obj.operation_type = default_props.operation_type;
        }
    }

    fn new_object_with_mode_defaults(&self, id: u64, shape: Shape) -> DrawingObject {
        let mut obj = DrawingObject::new(id, shape);
        self.apply_mode_defaults_to_new_object(&mut obj);
        obj
    }

    /// Check if grouping is possible (at least 2 items selected, at least one not already in
    /// a group, and no mask group involved).
    pub fn can_group(&self) -> bool {
        let selected: Vec<_> = self.canvas.shapes().filter(|s| s.selected).collect();
        if selected.len() < 2 || self.selection_has_mask_group() {
            return false;
        }
        selected.iter().any(|s| s.group_id.is_none())
    }

    /// Check if boolean operations are possible (at least 2 items selected).
    pub fn can_perform_boolean_op(&self) -> bool {
        let selected_count = self.canvas.shapes().filter(|s| s.selected).count();
        selected_count >= 2
    }

    /// Check if ungrouping is possible (any selected item has a group_id).
    pub fn can_ungroup(&self) -> bool {
        self.canvas
            .shapes()
            .filter(|s| s.selected)
            .any(|s| s.group_id.is_some())
    }

    /// Deletes the selected shape(s).
    pub fn delete_selected(&mut self) {
        let ids: Vec<u64> = self
            .canvas
            .shapes()
            .filter(|s| s.selected)
            .map(|s| s.id)
            .collect();
        if ids.is_empty() {
            return;
        }

        let mut commands = Vec::new();
        for id in ids {
            commands.push(DesignerCommand::RemoveShape(RemoveShape {
                id,
                object: None,
            }));
        }

        let cmd = DesignerCommand::CompositeCommand(CompositeCommand {
            commands,
            name: "Delete Shapes".to_string(),
        });
        self.push_command(cmd);
    }

    /// Copies selected shapes to clipboard.
    pub fn copy_selected(&mut self) {
        self.clipboard = self
            .canvas
            .shapes()
            .filter(|s| s.selected)
            .cloned()
            .collect();
    }

    /// Pastes shapes from clipboard at specified location.
    pub fn paste_at_location(&mut self, x: f64, y: f64) {
        if self.clipboard.is_empty() {
            return;
        }

        // Calculate bounding box of clipboard items
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;

        for obj in &self.clipboard {
            let (x1, y1, x2, y2) = obj.shape.bounds();
            min_x = min_x.min(x1);
            min_y = min_y.min(y1);
            max_x = max_x.max(x2);
            max_y = max_y.max(y2);
        }

        let center_x = (min_x + max_x) / 2.0;
        let center_y = (min_y + max_y) / 2.0;

        // Calculate offset to move center to (x, y)
        let dx = x - center_x;
        let dy = y - center_y;

        self.canvas.deselect_all();

        let mut new_ids = Vec::new();
        let mut pasted_objects = Vec::new();
        let mut group_map = std::collections::HashMap::new();

        for obj in &self.clipboard {
            let mut new_obj = obj.clone();
            let id = self.canvas.generate_id();
            new_obj.id = id;

            // Handle group ID mapping
            if let Some(gid) = obj.group_id {
                let new_gid = *group_map
                    .entry(gid)
                    .or_insert_with(|| self.canvas.generate_id());
                new_obj.group_id = Some(new_gid);
            }

            // Apply offset
            new_obj.shape.translate(dx, dy);
            new_obj.selected = true;

            new_ids.push(id);
            pasted_objects.push(Some(new_obj));
        }

        // Update selected_id to the last pasted object
        if let Some(last_id) = new_ids.last() {
            self.canvas.set_selected_id(Some(*last_id));
        }

        let cmd = DesignerCommand::PasteShapes(PasteShapes {
            ids: new_ids,
            objects: pasted_objects,
        });
        self.push_command(cmd);
    }

    /// Duplicates the selected shapes `offset` mm right and up (Ctrl+D uses 10 mm) as one
    /// undo step: the copies get new ids and their own group ids, and become the selection.
    /// The originals are left as they are. Does nothing without a selection.
    ///
    /// # Arguments
    /// * `offset` - How far the copies are moved on X and Y, in mm.
    pub fn duplicate_selected(&mut self, offset: f64) {
        let selected: Vec<DrawingObject> = self
            .canvas
            .shapes()
            .filter(|s| s.selected)
            .cloned()
            .collect();
        if selected.is_empty() {
            return;
        }
        self.canvas.deselect_all();
        let mut group_map = std::collections::HashMap::new();
        let mut ids = Vec::with_capacity(selected.len());
        let mut objects = Vec::with_capacity(selected.len());
        for mut obj in selected {
            obj.id = self.canvas.generate_id();
            if let Some(gid) = obj.group_id {
                let new_gid = *group_map
                    .entry(gid)
                    .or_insert_with(|| self.canvas.generate_id());
                obj.group_id = Some(new_gid);
            }
            obj.shape.translate(offset, offset);
            obj.selected = true;
            ids.push(obj.id);
            objects.push(Some(obj));
        }
        if let Some(last_id) = ids.last() {
            self.canvas.set_selected_id(Some(*last_id));
        }
        self.push_command(DesignerCommand::PasteShapes(PasteShapes { ids, objects }));
    }

    /// Groups the selected shapes (not when the selection touches a mask group).
    pub fn group_selected(&mut self) {
        // A mask group cannot be grouped further.
        if self.selection_has_mask_group() {
            return;
        }
        let ids: Vec<u64> = self
            .canvas
            .shapes()
            .filter(|s| s.selected)
            .map(|s| s.id)
            .collect();
        if ids.len() < 2 {
            return;
        }

        let group_id = self.canvas.generate_id();
        let cmd = DesignerCommand::GroupShapes(GroupShapes { ids, group_id });
        self.push_command(cmd);
    }

    /// Ungroups the selected shapes; a mask group's image is unmasked.
    pub fn ungroup_selected(&mut self) {
        let mut group_map: std::collections::HashMap<u64, Vec<u64>> =
            std::collections::HashMap::new();
        for obj in self.canvas.shapes() {
            if obj.selected
                && let Some(gid) = obj.group_id
            {
                group_map.entry(gid).or_default().push(obj.id);
            }
        }

        if group_map.is_empty() {
            return;
        }

        let mut commands = Vec::new();
        for (gid, mut ids) in group_map {
            // Ungrouping a mask group unmasks its image and frees every member.
            let unmask = self.unmask_commands(gid);
            if !unmask.is_empty() {
                ids = self
                    .canvas
                    .shapes()
                    .filter(|o| o.group_id == Some(gid))
                    .map(|o| o.id)
                    .collect();
            }
            commands.extend(unmask);
            commands.push(DesignerCommand::UngroupShapes(UngroupShapes {
                ids,
                group_id: gid,
            }));
        }

        let cmd = DesignerCommand::CompositeCommand(CompositeCommand {
            commands,
            name: "Ungroup Shapes".to_string(),
        });
        self.push_command(cmd);
    }

    /// Adds a shape to the canvas with undo/redo support.
    pub fn add_shape_with_undo(&mut self, shape: Shape) -> u64 {
        let id = self.canvas.generate_id();
        let obj = self.new_object_with_mode_defaults(id, shape);
        let cmd = DesignerCommand::AddShape(AddShape {
            id,
            object: Some(obj),
        });
        self.push_command(cmd);
        id
    }

    /// Adds a shape with an explicit start depth / pocket depth override (e.g. from
    /// DXF elevation/thickness metadata), applied before the undo snapshot is taken.
    pub fn add_shape_with_undo_and_depth(
        &mut self,
        shape: Shape,
        start_depth: f64,
        pocket_depth: f64,
    ) -> u64 {
        let id = self.canvas.generate_id();
        let mut obj = self.new_object_with_mode_defaults(id, shape);
        obj.use_custom_values = true;
        obj.start_depth = start_depth;
        obj.pocket_depth = pocket_depth;
        let cmd = DesignerCommand::AddShape(AddShape {
            id,
            object: Some(obj),
        });
        self.push_command(cmd);
        id
    }

    /// Performs a boolean union on selected shapes.
    pub fn perform_boolean_union(&mut self) {
        self.perform_boolean_op(BooleanOp::Union, "Union");
    }

    /// Performs a boolean difference on selected shapes.
    pub fn perform_boolean_difference(&mut self) {
        self.perform_boolean_op(BooleanOp::Difference, "Difference");
    }

    /// Performs a boolean intersection on selected shapes.
    pub fn perform_boolean_intersection(&mut self) {
        self.perform_boolean_op(BooleanOp::Intersection, "Intersection");
    }

    fn perform_boolean_op(&mut self, op: BooleanOp, name: &str) {
        let selected: Vec<_> = self
            .canvas
            .shapes()
            .filter(|s| s.selected)
            .cloned()
            .collect();

        if selected.len() < 2 {
            return;
        }

        let mut result_shape = selected[0].shape.clone();

        for item in &selected[1..] {
            result_shape = perform_boolean(
                &result_shape,
                &item.shape,
                match op {
                    BooleanOp::Union => BooleanOp::Union,
                    BooleanOp::Difference => BooleanOp::Difference,
                    BooleanOp::Intersection => BooleanOp::Intersection,
                },
            );
        }

        let new_id = self.canvas.generate_id();
        let mut new_obj = self.new_object_with_mode_defaults(new_id, result_shape);
        new_obj.selected = true;

        let mut commands = Vec::new();
        for obj in selected {
            commands.push(DesignerCommand::RemoveShape(RemoveShape {
                id: obj.id,
                object: Some(obj),
            }));
        }
        commands.push(DesignerCommand::AddShape(AddShape {
            id: new_id,
            object: Some(new_obj),
        }));

        let cmd = DesignerCommand::CompositeCommand(CompositeCommand {
            commands,
            name: name.to_string(),
        });
        self.push_command(cmd);
    }
}
