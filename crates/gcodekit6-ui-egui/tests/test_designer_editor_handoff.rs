//! The designer's Generate G-Code and Frame hand their program to the editor: it replaces
//! the editor's text and forgets the editor's file (Save then asks where), unsaved editor
//! edits are asked about first (Save / Discard / Cancel), and nothing is generated or
//! replaced while a job runs.

use std::time::Duration;

use craft_dialogs::{Answer, MessageResult};
use gcodekit6_designer::model::{DesignRectangle, Shape};
use gcodekit6_ui_egui::commands::Command;
use gcodekit6_ui_egui::panes::designer::ToEditor;
use gcodekit6_ui_egui::workspace::PaneId;

use crate::test_designer_files::scratch;
use crate::test_designer_files_app::{
    add_rect, answer, app, default_state, discard, frames, save, shown,
};

/// The program `Generate G-Code` makes for the design (the rectangle's far corner).
const GENERATED: &str = "X60.000";

/// Asks the designer for Generate G-Code, as its toolbox button does.
fn generate(h: &mut egui_kittest::Harness<'static, gcodekit6_ui_egui::GcodeKitApp>) {
    h.state()
        .designer()
        .borrow_mut()
        .request_to_editor(ToEditor::Generate);
    frames(h, 3);
}

fn editor_text(h: &egui_kittest::Harness<'static, gcodekit6_ui_egui::GcodeKitApp>) -> String {
    h.state().editor().borrow().buffer().text().to_string()
}

/// The generated program has no file: the editor's next Save asks where instead of
/// overwriting the file the editor had open.
#[test]
fn test_generate_replaces_the_editor_program_and_forgets_its_file() -> std::io::Result<()> {
    let old = scratch("handoff_path")?.join("old.gcode");
    std::fs::write(&old, "G0 X0\n")?;
    let (mut h, script) = app(default_state());
    h.state_mut().open_gcode(&old);
    add_rect(&mut h);
    generate(&mut h);
    assert!(editor_text(&h).contains(GENERATED));
    assert!(h.state().editor().borrow().buffer().path().is_none());
    assert!(
        h.state().state().dirty.editor,
        "the generated program is unsaved"
    );
    // Work in the editor, then Save: it asks where (and cancelling writes nothing).
    h.state_mut().workspace_mut().show_pane(PaneId::Editor);
    frames(&mut h, 2);
    answer(&script, [Answer::Cancelled]);
    h.state_mut().dispatch(Command::FileSave);
    frames(&mut h, 3);
    assert_eq!(shown(&script), ["Save G-Code File"]);
    assert_eq!(std::fs::read_to_string(&old)?, "G0 X0\n");
    Ok(())
}

#[test]
fn test_frame_replaces_the_editor_program() {
    let (mut h, _script) = app(default_state());
    add_rect(&mut h);
    h.state()
        .designer()
        .borrow_mut()
        .request_to_editor(ToEditor::Frame);
    frames(&mut h, 3);
    assert!(editor_text(&h).contains("Laser Frame Start"));
}

/// Unsaved editor edits: Cancel keeps them and delivers nothing; Discard delivers.
#[test]
fn test_generate_over_unsaved_edits_asks_cancel_and_discard() {
    let (mut h, script) = app(default_state());
    add_rect(&mut h);
    h.state()
        .editor()
        .borrow_mut()
        .buffer_mut()
        .set_text("G1 X1\n".to_string());
    answer(&script, [Answer::Message(MessageResult::Cancel)]);
    generate(&mut h);
    assert_eq!(shown(&script), ["Unsaved changes"]);
    assert_eq!(editor_text(&h), "G1 X1\n");
    // A later frame does not deliver the cancelled program either.
    frames(&mut h, 2);
    assert_eq!(editor_text(&h), "G1 X1\n");

    answer(&script, [discard()]);
    generate(&mut h);
    assert_eq!(shown(&script).len(), 2);
    assert!(editor_text(&h).contains(GENERATED));
}

/// Save writes the edits to the editor's file, then delivers.
#[test]
fn test_generate_over_unsaved_edits_save_first() -> std::io::Result<()> {
    let file = scratch("handoff_save")?.join("kept.gcode");
    std::fs::write(&file, "G0 X0\n")?;
    let (mut h, script) = app(default_state());
    h.state_mut().open_gcode(&file);
    h.state()
        .editor()
        .borrow_mut()
        .buffer_mut()
        .set_text("G1 X5\n".to_string());
    add_rect(&mut h);
    answer(&script, [save()]);
    generate(&mut h);
    assert_eq!(shown(&script), ["Unsaved changes"]);
    assert_eq!(std::fs::read_to_string(&file)?, "G1 X5\n");
    assert!(editor_text(&h).contains(GENERATED));
    Ok(())
}

/// Save with no file asks where; cancelling that delivers nothing.
#[test]
fn test_generate_over_unsaved_edits_save_cancelled_delivers_nothing() {
    let (mut h, script) = app(default_state());
    h.state()
        .editor()
        .borrow_mut()
        .buffer_mut()
        .set_text("G1 X5\n".to_string());
    add_rect(&mut h);
    answer(&script, [save(), Answer::Cancelled]);
    generate(&mut h);
    assert_eq!(shown(&script), ["Unsaved changes", "Save G-Code File"]);
    assert_eq!(editor_text(&h), "G1 X5\n");
}

/// A prompt that cannot be shown delivers nothing.
#[test]
fn test_generate_with_unavailable_prompt_delivers_nothing() {
    let (mut h, script) = app(default_state());
    h.state()
        .editor()
        .borrow_mut()
        .buffer_mut()
        .set_text("G1 X5\n".to_string());
    add_rect(&mut h);
    answer(&script, [Answer::Unavailable("no display".into())]);
    generate(&mut h);
    frames(&mut h, 2);
    assert_eq!(editor_text(&h), "G1 X5\n");
}

/// Carry: like File > Open, sending G-code to the editor while a job streams is refused
/// (it would replace the program the job is drawing), before anything is generated.
#[test]
fn test_generate_is_refused_while_a_job_runs() {
    let (mut state, shared) = crate::machine_support::loopback_state(Duration::from_millis(1));
    crate::machine_support::start_held_stream(&mut state, &shared, 100);
    let (mut h, _script) = app(state);
    assert!(h.state().state().job_running());
    let before = editor_text(&h);
    add_rect(&mut h);
    generate(&mut h);
    assert_eq!(editor_text(&h), before);
    let mut designer = h.state().designer().borrow_mut();
    assert_eq!(
        designer.notice(),
        Some("Stop the running job before sending G-code to the editor.")
    );
    assert_eq!(designer.take_editor_gcode(), None, "nothing was generated");
}

/// Shows the editor as the active document, so File > Open reaches the editor.
fn activate_editor(h: &mut egui_kittest::Harness<'static, gcodekit6_ui_egui::GcodeKitApp>) {
    h.state_mut().workspace_mut().show_pane(PaneId::Editor);
    frames(h, 2);
}

/// Said on the designer when its handoff waits behind File > Open's question.
const HANDOFF_BEHIND_OPEN: &str =
    "A file is waiting to open in the editor; this program was not sent.";
/// Said on the editor when File > Open waits behind a handoff's question.
const OPEN_BEHIND_HANDOFF: &str =
    "Answer the question about the editor's unsaved changes before opening a file.";

/// One editor prompt at a time: File > Open asks first, so a handoff made while its prompt
/// is up is refused with a notice, and the answer goes to Open, never to the handoff.
#[test]
fn test_handoff_while_open_asks_is_refused_and_the_answer_goes_to_open() {
    let (mut h, script) = app(default_state());
    add_rect(&mut h);
    activate_editor(&mut h);
    h.state()
        .editor()
        .borrow_mut()
        .buffer_mut()
        .set_text("G1 X9\n".to_string());
    // Discard for Open's prompt; its Open dialog is then cancelled.
    answer(&script, [discard(), Answer::Cancelled]);
    h.state_mut().dispatch(Command::FileOpen);
    generate(&mut h);
    assert_eq!(shown(&script), ["Unsaved changes", "Open G-Code File"]);
    assert_eq!(editor_text(&h), "G1 X9\n", "the handoff took Open's answer");
    let mut designer = h.state().designer().borrow_mut();
    assert_eq!(designer.notice(), Some(HANDOFF_BEHIND_OPEN));
    assert_eq!(
        designer.take_editor_gcode(),
        None,
        "the refused program is gone"
    );
}

/// The reverse: a handoff asks first, so File > Open made while its prompt is up is refused
/// with a notice on the editor, and the answer goes to the handoff.
#[test]
fn test_open_while_a_handoff_asks_is_refused_and_the_answer_goes_to_the_handoff() {
    let (mut h, script) = app(default_state());
    add_rect(&mut h);
    activate_editor(&mut h);
    h.state()
        .editor()
        .borrow_mut()
        .buffer_mut()
        .set_text("G1 X9\n".to_string());
    answer(&script, [discard()]);
    h.state()
        .designer()
        .borrow_mut()
        .request_to_editor(ToEditor::Generate);
    // The handoff's prompt is queued this frame, then File > Open arrives.
    h.step();
    h.state_mut().dispatch(Command::FileOpen);
    // Said at once (the delivered program later replaces the notice with the editor's own).
    assert_eq!(
        h.state().editor().borrow().notice(),
        Some(OPEN_BEHIND_HANDOFF)
    );
    h.state_mut()
        .dialogs_mut()
        .end_frame(None::<&eframe::Frame>);
    frames(&mut h, 3);
    assert_eq!(shown(&script), ["Unsaved changes"]);
    assert!(editor_text(&h).contains(GENERATED));
}

/// After a first Generate G-Code, a change to the design followed by Generate G-Code (or
/// Frame) delivers the new program at once: the previous generated program, which nobody
/// edited, is replaced without asking. An edit to it in the editor is asked about again.
#[test]
fn test_regenerate_after_a_design_change_delivers_the_new_program() {
    let (mut h, script) = app(default_state());
    add_rect(&mut h);
    generate(&mut h);
    assert!(editor_text(&h).contains(GENERATED));
    // A second rectangle further right: its far corner is X140.
    h.state()
        .designer()
        .borrow_mut()
        .state_mut()
        .add_shape_with_undo(Shape::Rectangle(DesignRectangle::new(
            100.0, 20.0, 40.0, 30.0,
        )));
    generate(&mut h);
    assert!(shown(&script).is_empty(), "{:?}", shown(&script));
    assert!(editor_text(&h).contains("X140.000"), "{}", editor_text(&h));
    h.state()
        .designer()
        .borrow_mut()
        .request_to_editor(ToEditor::Frame);
    frames(&mut h, 3);
    assert!(shown(&script).is_empty());
    assert!(editor_text(&h).contains("Laser Frame Start"));

    // The user edits the program: the next delivery asks first (Cancel keeps the edit).
    let edited = format!("{}\nG0 X1\n", editor_text(&h));
    h.state()
        .editor()
        .borrow_mut()
        .buffer_mut()
        .set_text(edited.clone());
    generate(&mut h);
    assert_eq!(shown(&script), ["Unsaved changes"]);
    assert_eq!(editor_text(&h), edited);
}

/// A delivered Generate G-Code or Frame brings the visualizer to the front, showing the new
/// program; a refused one (an empty canvas) leaves the designer in front with its notice.
#[test]
fn test_generate_and_frame_show_the_visualizer() {
    for what in [ToEditor::Generate, ToEditor::Frame] {
        let (mut h, _script) = app(default_state());
        add_rect(&mut h);
        h.state().designer().borrow_mut().request_to_editor(what);
        frames(&mut h, 3);
        assert!(
            h.state().workspace().is_drawn(PaneId::Visualizer),
            "{what:?}"
        );
        assert!(
            !h.state().workspace().is_drawn(PaneId::Designer),
            "{what:?}"
        );
    }
    let (mut h, _script) = app(default_state());
    generate(&mut h);
    assert!(h.state().workspace().is_drawn(PaneId::Designer));
    assert_eq!(
        h.state().designer().borrow().notice(),
        Some("Nothing to export")
    );
}
