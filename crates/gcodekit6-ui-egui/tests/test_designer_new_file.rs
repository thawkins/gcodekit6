//! File > New 2D File and New 3D File with shapes on the canvas: the unsaved-changes prompt is
//! shown in the window, and Discard leaves an empty canvas in the asked mode; Cancel keeps
//! the shapes. No dialog override is installed, so the prompt is the one a user sees.

#![cfg(not(any(target_os = "macos", target_os = "windows")))]

use egui_kittest::kittest::Queryable;
use gcodekit6_designer::designer_state::MachineMode;
use gcodekit6_ui_egui::GcodeKitApp;
use gcodekit6_ui_egui::commands::Command;

use crate::test_quit_prompt_in_window::{app_with_a_shape, frames};

fn shapes(h: &egui_kittest::Harness<'_, GcodeKitApp>) -> usize {
    h.state().designer().borrow().state().canvas.shape_count()
}

fn mode(h: &egui_kittest::Harness<'_, GcodeKitApp>) -> MachineMode {
    h.state().designer().borrow().state().machine_mode()
}

/// Discard clears the canvas and sets the mode of the command, for both commands.
#[test]
fn test_designer_new_file_discard_clears_the_canvas_and_sets_the_mode() {
    for (command, expected) in [
        (Command::FileNew3d, MachineMode::Cnc3D),
        (Command::FileNew, MachineMode::Laser2D),
    ] {
        let mut h = app_with_a_shape();
        h.state_mut().dispatch(command);
        frames(&mut h, 3);
        h.get_by_label("Discard").click();
        frames(&mut h, 3);
        assert_eq!(shapes(&h), 0, "{command:?}");
        assert_eq!(mode(&h), expected, "{command:?}");
        assert!(!h.state().state().dirty.designer, "{command:?}");
    }
}

/// Cancel keeps the design as it was.
#[test]
fn test_designer_new_file_cancel_keeps_the_shapes() {
    let mut h = app_with_a_shape();
    h.state_mut().dispatch(Command::FileNew3d);
    frames(&mut h, 3);
    h.get_by_label("Cancel").click();
    frames(&mut h, 3);
    assert_eq!(shapes(&h), 1);
    assert_eq!(mode(&h), MachineMode::Laser2D);
}
