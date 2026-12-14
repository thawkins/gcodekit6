//! Single integration-test binary for `gcodekit6-ui-egui`.
//!
//! Each `test_*.rs` file is included as a child module. Run one file with
//! `cargo nextest run -p gcodekit6-ui-egui -E 'test(<module>::)'`.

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

#[path = "machine_support.rs"]
mod machine_support;
#[path = "test_app_managers_quit_order.rs"]
mod test_app_managers_quit_order;
#[path = "test_app_text_focus_menu.rs"]
mod test_app_text_focus_menu;
#[path = "test_cam_bitmap_engraving.rs"]
mod test_cam_bitmap_engraving;
#[path = "test_cam_device_state.rs"]
mod test_cam_device_state;
#[path = "test_cam_drill_press.rs"]
mod test_cam_drill_press;
#[path = "test_cam_generate_during_job.rs"]
mod test_cam_generate_during_job;
#[path = "test_cam_gerber.rs"]
mod test_cam_gerber;
#[path = "test_cam_gerber_input_safety.rs"]
mod test_cam_gerber_input_safety;
#[path = "test_cam_input_bounds.rs"]
mod test_cam_input_bounds;
#[path = "test_cam_jigsaw.rs"]
mod test_cam_jigsaw;
#[path = "test_cam_output_staleness.rs"]
mod test_cam_output_staleness;
#[path = "test_cam_presets.rs"]
mod test_cam_presets;
#[path = "test_cam_probe_backstop.rs"]
mod test_cam_probe_backstop;
#[path = "test_cam_probe_mode_restore.rs"]
mod test_cam_probe_mode_restore;
#[path = "test_cam_probe_review.rs"]
mod test_cam_probe_review;
#[path = "test_cam_probe_routines.rs"]
mod test_cam_probe_routines;
#[path = "test_cam_probe_run.rs"]
mod test_cam_probe_run;
#[path = "test_cam_speeds_feeds.rs"]
mod test_cam_speeds_feeds;
#[path = "test_cam_spoilboard_grid.rs"]
mod test_cam_spoilboard_grid;
#[path = "test_cam_spoilboard_surfacing.rs"]
mod test_cam_spoilboard_surfacing;
#[path = "test_cam_tabbed_box.rs"]
mod test_cam_tabbed_box;
#[path = "test_cam_tools.rs"]
mod test_cam_tools;
#[path = "test_cam_validation_gaps.rs"]
mod test_cam_validation_gaps;
#[path = "test_clipboard_feature.rs"]
mod test_clipboard_feature;
#[path = "test_commands.rs"]
mod test_commands;
#[path = "test_communication_layering.rs"]
mod test_communication_layering;
#[path = "test_console_pane.rs"]
mod test_console_pane;
#[path = "test_designer_app.rs"]
mod test_designer_app;
#[path = "test_designer_area_fill.rs"]
mod test_designer_area_fill;
#[path = "test_designer_array.rs"]
mod test_designer_array;
#[path = "test_designer_canvas.rs"]
mod test_designer_canvas;
#[path = "test_designer_editing.rs"]
mod test_designer_editing;
#[path = "test_designer_editor_handoff.rs"]
mod test_designer_editor_handoff;
#[path = "test_designer_export_rules.rs"]
mod test_designer_export_rules;
#[path = "test_designer_files.rs"]
mod test_designer_files;
#[path = "test_designer_files_app.rs"]
mod test_designer_files_app;
#[path = "test_designer_gallery.rs"]
mod test_designer_gallery;
#[path = "test_designer_import.rs"]
mod test_designer_import;
#[path = "test_designer_layers.rs"]
mod test_designer_layers;
#[path = "test_designer_nested_pick.rs"]
mod test_designer_nested_pick;
#[path = "test_designer_new_file.rs"]
mod test_designer_new_file;
#[path = "test_designer_page_layout.rs"]
mod test_designer_page_layout;
#[path = "test_designer_path_edit.rs"]
mod test_designer_path_edit;
#[path = "test_designer_preview_cam_dispatch.rs"]
mod test_designer_preview_cam_dispatch;
#[path = "test_designer_properties.rs"]
mod test_designer_properties;
#[path = "test_designer_properties_cam.rs"]
mod test_designer_properties_cam;
#[path = "test_designer_properties_commit.rs"]
mod test_designer_properties_commit;
#[path = "test_designer_properties_shapes.rs"]
mod test_designer_properties_shapes;
#[path = "test_designer_properties_summary.rs"]
mod test_designer_properties_summary;
#[path = "test_designer_shape_ops.rs"]
mod test_designer_shape_ops;
#[path = "test_designer_snapshots.rs"]
mod test_designer_snapshots;
#[path = "test_designer_stl_import.rs"]
mod test_designer_stl_import;
#[path = "test_designer_svg_export.rs"]
mod test_designer_svg_export;
#[path = "test_designer_text_tool.rs"]
mod test_designer_text_tool;
#[path = "test_designer_toolbox.rs"]
mod test_designer_toolbox;
#[path = "test_designer_toolpath.rs"]
mod test_designer_toolpath;
#[path = "test_designer_work_area.rs"]
mod test_designer_work_area;
#[path = "test_device_info.rs"]
mod test_device_info;
#[path = "test_device_manager.rs"]
mod test_device_manager;
#[path = "test_dialogs.rs"]
mod test_dialogs;
#[path = "test_editor.rs"]
mod test_editor;
#[path = "test_editor_editing.rs"]
mod test_editor_editing;
#[path = "test_firmware_settings.rs"]
mod test_firmware_settings;
#[path = "test_frame.rs"]
mod test_frame;
#[path = "test_help.rs"]
mod test_help;
#[path = "test_hidpi.rs"]
mod test_hidpi;
#[path = "test_icons.rs"]
mod test_icons;
#[path = "test_library_notice.rs"]
mod test_library_notice;
#[path = "test_machine_control_layout.rs"]
mod test_machine_control_layout;
#[path = "test_machine_jog.rs"]
mod test_machine_jog;
#[path = "test_machine_jog_profile.rs"]
mod test_machine_jog_profile;
#[path = "test_machine_keyboard_jog.rs"]
mod test_machine_keyboard_jog;
#[path = "test_machine_legacy_jog.rs"]
mod test_machine_legacy_jog;
#[path = "test_machine_limits_buffer.rs"]
mod test_machine_limits_buffer;
#[path = "test_machine_override_target.rs"]
mod test_machine_override_target;
#[path = "test_machine_pane.rs"]
mod test_machine_pane;
#[path = "test_machine_probe_report.rs"]
mod test_machine_probe_report;
#[path = "test_machine_quick_probe.rs"]
mod test_machine_quick_probe;
#[path = "test_machine_reconnect_ui.rs"]
mod test_machine_reconnect_ui;
#[path = "test_machine_repetier_pane.rs"]
mod test_machine_repetier_pane;
#[path = "test_machine_rotary_jog.rs"]
mod test_machine_rotary_jog;
#[path = "test_machine_sidebar_width.rs"]
mod test_machine_sidebar_width;
#[path = "test_machine_work_zero.rs"]
mod test_machine_work_zero;
#[path = "test_machine_worker_messages.rs"]
mod test_machine_worker_messages;
#[path = "test_manager_pages_layout.rs"]
mod test_manager_pages_layout;
#[path = "test_materials_manager.rs"]
mod test_materials_manager;
#[path = "test_motion_keys_typing.rs"]
mod test_motion_keys_typing;
#[path = "test_panel_visibility.rs"]
mod test_panel_visibility;
#[path = "test_profile_prompt.rs"]
mod test_profile_prompt;
#[path = "test_quit.rs"]
mod test_quit;
#[path = "test_quit_prompt_in_window.rs"]
mod test_quit_prompt_in_window;
#[path = "test_settings_shortcuts.rs"]
mod test_settings_shortcuts;
#[path = "test_settings_window.rs"]
mod test_settings_window;
#[path = "test_shortcut_rules.rs"]
mod test_shortcut_rules;
#[path = "test_smoke.rs"]
mod test_smoke;
#[path = "test_startup_tab.rs"]
mod test_startup_tab;
#[path = "test_status_bar.rs"]
mod test_status_bar;
#[path = "test_text_outline_pin.rs"]
mod test_text_outline_pin;
#[path = "test_theme.rs"]
mod test_theme;
#[path = "test_tools_manager.rs"]
mod test_tools_manager;
#[path = "test_translations.rs"]
mod test_translations;
#[path = "test_visualizer.rs"]
mod test_visualizer;
#[path = "test_visualizer_2d.rs"]
mod test_visualizer_2d;
#[path = "test_visualizer_arc_segments.rs"]
mod test_visualizer_arc_segments;
#[path = "test_visualizer_bounds.rs"]
mod test_visualizer_bounds;
#[path = "test_visualizer_display.rs"]
mod test_visualizer_display;
#[path = "test_visualizer_intensity.rs"]
mod test_visualizer_intensity;
#[path = "test_visualizer_menu.rs"]
mod test_visualizer_menu;
#[path = "test_visualizer_page_layout.rs"]
mod test_visualizer_page_layout;
#[path = "test_visualizer_preview.rs"]
mod test_visualizer_preview;
#[path = "test_visualizer_stock.rs"]
mod test_visualizer_stock;
#[path = "test_wheel_scheme.rs"]
mod test_wheel_scheme;
#[path = "test_workspace.rs"]
mod test_workspace;
