//! The unsaved-changes prompt on Linux and the BSDs is drawn in the window, not by an outside
//! program: with a shape on the Designer canvas, the close button and File > Exit both show
//! Save / Discard / Cancel in the window; Discard closes the app and Cancel keeps it open.
//! No dialog override is installed here, so these tests see what a user sees (the other quit
//! tests answer through the override).

#![cfg(not(any(target_os = "macos", target_os = "windows")))]

use egui::{ViewportCommand, ViewportEvent, ViewportId};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use gcodekit6_designer::model::{DesignRectangle, Shape};
use gcodekit6_ui_egui::GcodeKitApp;
use gcodekit6_ui_egui::commands::Command;
use gcodekit6_ui_egui::workspace::PaneId;

use crate::test_designer_files_app::default_state;

/// How the user asks to quit.
#[derive(Clone, Copy, Debug)]
enum Via {
    CloseButton,
    FileExit,
}

/// The app on the Designer page with one rectangle placed, no dialog override.
pub fn app_with_a_shape() -> Harness<'static, GcodeKitApp> {
    let app = GcodeKitApp::from_state(default_state());
    let mut h = crate::machine_support::app_harness(app);
    h.state_mut().workspace_mut().show_pane(PaneId::Designer);
    h.state()
        .designer()
        .borrow_mut()
        .state_mut()
        .add_shape_with_undo(Shape::Rectangle(DesignRectangle::new(
            20.0, 20.0, 40.0, 30.0,
        )));
    frame(&mut h);
    assert!(h.state().state().dirty.designer, "the shape is unsaved");
    h
}

/// One frame as eframe runs it (logic, ui, then the native dialogs); returns the root
/// viewport's commands.
pub fn frame(h: &mut Harness<'_, GcodeKitApp>) -> Vec<ViewportCommand> {
    h.step();
    let commands = h
        .output()
        .viewport_output
        .get(&ViewportId::ROOT)
        .map(|o| o.commands.clone())
        .unwrap_or_default();
    h.state_mut()
        .dialogs_mut()
        .end_frame(None::<&eframe::Frame>);
    commands
}

pub fn frames(h: &mut Harness<'_, GcodeKitApp>, n: usize) -> Vec<ViewportCommand> {
    (0..n).flat_map(|_| frame(h)).collect()
}

fn ask_to_quit(h: &mut Harness<'_, GcodeKitApp>, via: Via) -> Vec<ViewportCommand> {
    match via {
        Via::CloseButton => {
            h.input_mut()
                .viewports
                .entry(ViewportId::ROOT)
                .or_default()
                .events
                .push(ViewportEvent::Close);
        }
        Via::FileExit => h.state_mut().dispatch(Command::Quit),
    }
    frames(h, 3)
}

/// Both ways to quit show the prompt in the window and hold the window open; Discard
/// then closes the app.
#[test]
fn test_quit_prompt_in_window_discard_closes_the_app() {
    for via in [Via::CloseButton, Via::FileExit] {
        let mut h = app_with_a_shape();
        let commands = ask_to_quit(&mut h, via);
        assert!(!commands.contains(&ViewportCommand::Close), "{via:?}");
        assert!(
            h.query_by_label(
                "The current design has unsaved changes. Save them before continuing?"
            )
            .is_some(),
            "{via:?}: the prompt is in the window"
        );
        h.get_by_label("Discard").click();
        let commands = frames(&mut h, 3);
        assert!(
            commands.contains(&ViewportCommand::Close),
            "{via:?}: {commands:?}"
        );
        assert!(h.state().quit_confirmed(), "{via:?}");
    }
}

/// Cancel keeps the app open and the design unsaved; the next quit asks again.
#[test]
fn test_quit_prompt_in_window_cancel_keeps_the_app_open() {
    let mut h = app_with_a_shape();
    ask_to_quit(&mut h, Via::CloseButton);
    h.get_by_label("Cancel").click();
    let commands = frames(&mut h, 3);
    assert!(!commands.contains(&ViewportCommand::Close), "{commands:?}");
    assert!(!h.state().quit_confirmed());
    assert!(h.query_by_label("Discard").is_none(), "the prompt is gone");
    ask_to_quit(&mut h, Via::FileExit);
    assert!(h.query_by_label("Discard").is_some(), "asked again");
}
