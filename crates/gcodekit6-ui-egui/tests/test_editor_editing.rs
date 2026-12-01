//! The editor's caret, selection and undo history ([`EditState`]) and the incremental line
//! index they keep up to date: typing, deleting, caret moves, undo and redo.

use gcodekit6_ui_egui::panes::editor::EditorBuffer;
use gcodekit6_ui_egui::panes::editor::editing::{EditState, Motion};

/// A buffer holding `text`.
fn buffer(text: &str) -> EditorBuffer {
    let mut buffer = EditorBuffer::default();
    buffer.set_text(text.to_string());
    buffer
}

/// Every line of `buffer`, read through its line index.
fn lines(buffer: &EditorBuffer) -> Vec<&str> {
    (0..buffer.line_count()).map(|i| buffer.line(i)).collect()
}

#[test]
fn test_editing_typing_keeps_the_line_index() {
    let mut buf = buffer("G0 X0\nG1 X1\n");
    let mut edit = EditState::default();
    edit.set_caret(&buf, 6, false);
    edit.insert(&mut buf, "M3\n");
    assert_eq!(buf.text(), "G0 X0\nM3\nG1 X1\n");
    assert_eq!(lines(&buf), ["G0 X0", "M3", "G1 X1", ""]);
    assert_eq!(edit.caret(), 9);
    assert!(buf.is_dirty());
}

#[test]
fn test_editing_backspace_joins_lines() {
    let mut buf = buffer("G0\nG1\nG2");
    let mut edit = EditState::default();
    edit.set_caret(&buf, 3, false);
    edit.backspace(&mut buf);
    assert_eq!(lines(&buf), ["G0G1", "G2"]);
    assert_eq!(edit.caret(), 2);
    edit.delete(&mut buf);
    assert_eq!(lines(&buf), ["G01", "G2"]);
}

#[test]
fn test_editing_typing_replaces_the_selection() {
    let mut buf = buffer("G1 X10 Y5\n");
    let mut edit = EditState::default();
    edit.select(&buf, 3..6);
    assert_eq!(edit.selected_text(&buf), "X10");
    edit.insert(&mut buf, "X20");
    assert_eq!(buf.text(), "G1 X20 Y5\n");
    assert!(edit.selection().is_empty());
}

#[test]
fn test_editing_typed_run_is_one_undo_step() {
    let mut buf = buffer("G1\n");
    let mut edit = EditState::default();
    edit.set_caret(&buf, 2, false);
    for c in [" ", "X", "5"] {
        edit.insert(&mut buf, c);
    }
    assert_eq!(buf.text(), "G1 X5\n");
    assert!(edit.undo(&mut buf));
    assert_eq!(buf.text(), "G1\n");
    assert_eq!(edit.caret(), 2);
    assert!(edit.redo(&mut buf));
    assert_eq!(buf.text(), "G1 X5\n");
    assert!(!edit.redo(&mut buf));
}

#[test]
fn test_editing_caret_move_starts_a_new_undo_step() {
    let mut buf = buffer("G1\n");
    let mut edit = EditState::default();
    edit.set_caret(&buf, 2, false);
    edit.insert(&mut buf, "A");
    edit.move_caret(&buf, Motion::Left, false);
    edit.insert(&mut buf, "B");
    assert_eq!(buf.text(), "G1BA\n");
    assert!(edit.undo(&mut buf));
    assert_eq!(buf.text(), "G1A\n");
}

#[test]
fn test_editing_vertical_moves_keep_the_column() {
    let buf = buffer("G1 X100\nG2\nG3 Y200\n");
    let mut edit = EditState::default();
    edit.set_caret(&buf, 5, false);
    edit.move_caret(&buf, Motion::Down, false);
    assert_eq!(edit.caret(), buf.line_end(1), "clamped to the short line");
    edit.move_caret(&buf, Motion::Down, false);
    assert_eq!(edit.caret(), buf.line_start(2) + 5, "column restored");
    edit.move_caret(&buf, Motion::PageUp(10), false);
    assert_eq!(edit.caret(), 5);
}

#[test]
fn test_editing_line_and_word_motions() {
    let buf = buffer("G1 X10 Y20\r\nG0\n");
    let mut edit = EditState::default();
    edit.set_caret(&buf, 4, false);
    edit.move_caret(&buf, Motion::LineEnd, false);
    assert_eq!(edit.caret(), 10, "before the CR");
    edit.move_caret(&buf, Motion::WordLeft, false);
    assert_eq!(edit.caret(), 7);
    edit.move_caret(&buf, Motion::LineStart, true);
    assert_eq!(edit.selection(), 0..7);
    edit.move_caret(&buf, Motion::Right, false);
    assert_eq!(edit.caret(), 7, "Right collapses the selection to its end");
    edit.move_caret(&buf, Motion::WordRight, false);
    assert_eq!(edit.caret(), 10);
    edit.move_caret(&buf, Motion::TextEnd, false);
    assert_eq!(edit.caret(), buf.text().len());
}

#[test]
fn test_editing_select_word_and_all() {
    let buf = buffer("G1 X10.5 Y2\n");
    let mut edit = EditState::default();
    edit.select_word(&buf, 5);
    assert_eq!(edit.selected_text(&buf), "X10.5");
    edit.select_all(&buf);
    assert_eq!(edit.selected_text(&buf), buf.text());
}

#[test]
fn test_editing_multibyte_text_stays_on_char_boundaries() {
    let mut buf = buffer("; über\n");
    let mut edit = EditState::default();
    // Byte 3 is inside the two-byte u-umlaut at 2..4.
    edit.set_caret(&buf, 3, false);
    assert_eq!(edit.caret(), 2, "moved back to the start of the char");
    edit.move_caret(&buf, Motion::Right, false);
    assert_eq!(edit.caret(), 4);
    edit.backspace(&mut buf);
    assert_eq!(buf.text(), "; ber\n");
}

#[test]
fn test_editing_recorded_replace_undoes_whole() {
    let mut buf = buffer("G1 X1\n");
    let mut edit = EditState::default();
    let old = buf.text().to_string();
    buf.set_text("G1 X2\nG1 X3\n".to_string());
    edit.record_replace(&buf, old);
    assert!(edit.undo(&mut buf));
    assert_eq!(buf.text(), "G1 X1\n");
    assert_eq!(lines(&buf), ["G1 X1", ""]);
}

#[test]
fn test_editing_read_only_moves_do_not_edit() {
    let buf = buffer("G1\nG2\n");
    let mut edit = EditState::default();
    let generation = buf.generation();
    edit.move_caret(&buf, Motion::Down, true);
    assert_eq!(edit.selected_text(&buf), "G1\n");
    assert_eq!(buf.generation(), generation);
}

#[test]
fn test_editing_crlf_is_one_step_for_backspace_and_delete() {
    let mut buf = buffer("G0\r\nG1\r\n");
    let mut edit = EditState::default();
    edit.set_caret(&buf, buf.line_start(1), false);
    edit.backspace(&mut buf);
    assert_eq!(buf.text(), "G0G1\r\n", "no CR left inside the line");
    assert_eq!(edit.caret(), 2);
    edit.move_caret(&buf, Motion::LineEnd, false);
    edit.delete(&mut buf);
    assert_eq!(buf.text(), "G0G1");
}
