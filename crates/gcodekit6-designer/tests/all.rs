//! Single integration-test binary for `gcodekit6-designer`.
//!
//! Each test file is included as a child module, so the crate links one test
//! binary instead of one per file. Run one file with
//! `cargo nextest run -p gcodekit6-designer -E 'test({module}::)'`.

/// Binary-wide lock for tests that touch process-global state.
pub fn global_env_mutex() -> &'static std::sync::Mutex<()> {
    static LOCK: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    LOCK.get_or_init(|| std::sync::Mutex::new(()))
}

/// Takes [`global_env_mutex`], recovering it if a previous holder panicked.
pub fn global_env_lock() -> std::sync::MutexGuard<'static, ()> {
    global_env_mutex()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[path = "test_audit_regressions.rs"]
mod test_audit_regressions;
#[path = "test_cam_depth_and_gcode.rs"]
mod test_cam_depth_and_gcode;
#[path = "test_cam_dispatch.rs"]
mod test_cam_dispatch;
#[path = "test_chamfer_dimensions.rs"]
mod test_chamfer_dimensions;
#[path = "test_default_properties_inheritance.rs"]
mod test_default_properties_inheritance;
#[path = "test_design_file_round_trip.rs"]
mod test_design_file_round_trip;
#[path = "test_designer_export_rules.rs"]
mod test_designer_export_rules;
#[path = "test_designer_hygiene.rs"]
mod test_designer_hygiene;
#[path = "test_dxf_import_fidelity.rs"]
mod test_dxf_import_fidelity;
#[path = "test_dxf_polyline_splinefit.rs"]
mod test_dxf_polyline_splinefit;
#[path = "test_dxf_spline_import.rs"]
mod test_dxf_spline_import;
#[path = "test_gcode_converter.rs"]
mod test_gcode_converter;
#[path = "test_geometry_helpers.rs"]
mod test_geometry_helpers;
#[path = "test_image_engraver_camtools.rs"]
mod test_image_engraver_camtools;
#[path = "test_import_pdf_eps.rs"]
mod test_import_pdf_eps;
#[path = "test_import_svg_non_drawing.rs"]
mod test_import_svg_non_drawing;
#[path = "test_import_svg_rect_radius_units.rs"]
mod test_import_svg_rect_radius_units;
#[path = "test_import_transforms_units.rs"]
mod test_import_transforms_units;
#[path = "test_laser_merge_and_arc_ramp.rs"]
mod test_laser_merge_and_arc_ramp;
#[path = "test_mask_engraving.rs"]
mod test_mask_engraving;
#[path = "test_model_shape_transforms.rs"]
mod test_model_shape_transforms;
#[path = "test_offset_keep_original.rs"]
mod test_offset_keep_original;
#[path = "test_offset_open_path.rs"]
mod test_offset_open_path;
#[path = "test_path_rotation.rs"]
mod test_path_rotation;
#[path = "test_path_split.rs"]
mod test_path_split;
#[path = "test_pocket_bounds.rs"]
mod test_pocket_bounds;
#[path = "test_pocket_holes.rs"]
mod test_pocket_holes;
#[path = "test_select_smallest_first.rs"]
mod test_select_smallest_first;
#[path = "test_shade_object.rs"]
mod test_shade_object;
#[path = "test_shape_model_mirror_bounds.rs"]
mod test_shape_model_mirror_bounds;
#[path = "test_standards.rs"]
mod test_standards;
#[path = "test_text_convert_to_path.rs"]
mod test_text_convert_to_path;
#[path = "test_text_layout.rs"]
mod test_text_layout;
#[path = "test_undo_order_and_groups.rs"]
mod test_undo_order_and_groups;
