//! The editor's caret, selection and undo history, and the edits they make to an
//! [`EditorBuffer`]: typing, deleting, caret moves and undo/redo.
//!
//! Positions are byte offsets into the buffer's text, always on char boundaries. Every edit
//! goes through [`EditorBuffer::splice`], so it costs about the size of the edit plus one
//! move of the bytes after it, never a pass over the whole text; that keeps typing instant
//! in a file of a million lines. Consecutive typed characters merge into one undo step, as
//! in a text field; a newline, a delete or a caret move starts the next one.
//!
//! Dependencies: the sibling `buffer` module.

use std::ops::Range;

use super::EditorBuffer;

/// Most undo steps kept; older ones are dropped.
const UNDO_LIMIT: usize = 500;

/// One undoable change: `removed` at `start` became `inserted`.
#[derive(Debug, Clone)]
struct Change {
    start: usize,
    removed: String,
    inserted: String,
    /// Caret and anchor before the change, restored by undo.
    before: (usize, usize),
    /// Typing that a next typed character may extend.
    typing: bool,
}

/// How far a caret move goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    /// One character left.
    Left,
    /// One character right.
    Right,
    /// To the start of the word left of the caret.
    WordLeft,
    /// To the end of the word right of the caret.
    WordRight,
    /// One line up, keeping the column.
    Up,
    /// One line down, keeping the column.
    Down,
    /// `n` lines up, keeping the column.
    PageUp(usize),
    /// `n` lines down, keeping the column.
    PageDown(usize),
    /// To the start of the line.
    LineStart,
    /// To the end of the line.
    LineEnd,
    /// To the start of the text.
    TextStart,
    /// To the end of the text.
    TextEnd,
}

/// The caret, the selection anchor and the undo history of the editor.
#[derive(Debug, Clone, Default)]
pub struct EditState {
    caret: usize,
    anchor: usize,
    /// Column (in chars) that vertical moves keep, set by the first of them.
    goal_column: Option<usize>,
    undo: Vec<Change>,
    redo: Vec<Change>,
}

impl EditState {
    /// The caret's byte offset.
    pub fn caret(&self) -> usize {
        self.caret
    }

    /// The selected bytes, start before end; empty when nothing is selected.
    pub fn selection(&self) -> Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    /// The selected text.
    ///
    /// # Arguments
    /// * `buffer` - The text the state belongs to.
    pub fn selected_text<'a>(&self, buffer: &'a EditorBuffer) -> &'a str {
        buffer.text().get(self.selection()).unwrap_or("")
    }

    /// Forgets the history and puts the caret at the start (the text was replaced whole).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Selects `range` with the caret at its end (a find match).
    ///
    /// # Arguments
    /// * `buffer` - The text the state belongs to.
    /// * `range` - Byte range to select.
    pub fn select(&mut self, buffer: &EditorBuffer, range: Range<usize>) {
        self.anchor = clamp(buffer, range.start);
        self.caret = clamp(buffer, range.end);
        self.goal_column = None;
        self.seal();
    }

    /// Puts the caret at `pos`, extending the selection when `extend` is set.
    ///
    /// # Arguments
    /// * `buffer` - The text the state belongs to.
    /// * `pos` - Byte offset; moved back to a char boundary within the text.
    /// * `extend` - Keep the anchor (Shift held, or a drag).
    pub fn set_caret(&mut self, buffer: &EditorBuffer, pos: usize, extend: bool) {
        self.caret = clamp(buffer, pos);
        if !extend {
            self.anchor = self.caret;
        }
        self.goal_column = None;
        self.seal();
    }

    /// Selects the whole text.
    ///
    /// # Arguments
    /// * `buffer` - The text the state belongs to.
    pub fn select_all(&mut self, buffer: &EditorBuffer) {
        self.anchor = 0;
        self.caret = buffer.text().len();
        self.seal();
    }

    /// Selects the word (or run of other non-space characters) at `pos` (a double click).
    ///
    /// # Arguments
    /// * `buffer` - The text the state belongs to.
    /// * `pos` - Byte offset in the word.
    pub fn select_word(&mut self, buffer: &EditorBuffer, pos: usize) {
        let pos = clamp(buffer, pos);
        let line = buffer.line_of_byte(pos);
        let start = buffer.line_start(line);
        let text = buffer.line(line);
        let at = pos - start;
        let word = |c: char| !c.is_whitespace();
        let from = text[..at]
            .char_indices()
            .rev()
            .take_while(|&(_, c)| word(c))
            .last()
            .map_or(at, |(i, _)| i);
        let to = text[at..]
            .char_indices()
            .find(|&(_, c)| !word(c))
            .map_or(text.len(), |(i, _)| at + i);
        self.anchor = start + from;
        self.caret = start + to;
        self.goal_column = None;
        self.seal();
    }

    /// Moves the caret by `motion`; with `extend` the selection grows, otherwise a selection
    /// collapses (Left/Right to its own edge, as text fields do).
    ///
    /// # Arguments
    /// * `buffer` - The text the state belongs to.
    /// * `motion` - Where to.
    /// * `extend` - Keep the anchor (Shift held).
    pub fn move_caret(&mut self, buffer: &EditorBuffer, motion: Motion, extend: bool) {
        let selection = self.selection();
        let to = match motion {
            Motion::Left if !extend && !selection.is_empty() => selection.start,
            Motion::Right if !extend && !selection.is_empty() => selection.end,
            Motion::Up => self.vertical(buffer, -1),
            Motion::Down => self.vertical(buffer, 1),
            Motion::PageUp(n) => self.vertical(buffer, -signed(n)),
            Motion::PageDown(n) => self.vertical(buffer, signed(n)),
            Motion::Left
            | Motion::Right
            | Motion::WordLeft
            | Motion::WordRight
            | Motion::LineStart
            | Motion::LineEnd
            | Motion::TextStart
            | Motion::TextEnd => {
                self.goal_column = None;
                target(buffer, self.caret, motion)
            }
        };
        self.caret = to;
        if !extend {
            self.anchor = to;
        }
        self.seal();
    }

    /// Types `text` in place of the selection.
    ///
    /// # Arguments
    /// * `buffer` - The text to edit.
    /// * `text` - What was typed or pasted.
    pub fn insert(&mut self, buffer: &mut EditorBuffer, text: &str) {
        let selection = self.selection();
        if text.is_empty() && selection.is_empty() {
            return;
        }
        let typing = selection.is_empty() && !text.contains('\n');
        // Extend the last step when this is more of the same typing, right after it.
        if typing
            && self.redo.is_empty()
            && let Some(last) = self.undo.last_mut()
            && last.typing
            && last.start + last.inserted.len() == self.caret
        {
            buffer.splice(self.caret..self.caret, text);
            last.inserted.push_str(text);
            self.caret += text.len();
            self.anchor = self.caret;
            self.goal_column = None;
            return;
        }
        self.apply(buffer, selection, text, typing);
    }

    /// Backspace: deletes the selection, else the character before the caret.
    ///
    /// # Arguments
    /// * `buffer` - The text to edit.
    pub fn backspace(&mut self, buffer: &mut EditorBuffer) {
        let mut range = self.selection();
        if range.is_empty() {
            range.start = target(buffer, self.caret, Motion::Left);
        }
        if !range.is_empty() {
            self.apply(buffer, range, "", false);
        }
    }

    /// Delete: deletes the selection, else the character after the caret.
    ///
    /// # Arguments
    /// * `buffer` - The text to edit.
    pub fn delete(&mut self, buffer: &mut EditorBuffer) {
        let mut range = self.selection();
        if range.is_empty() {
            range.end = target(buffer, self.caret, Motion::Right);
        }
        if !range.is_empty() {
            self.apply(buffer, range, "", false);
        }
    }

    /// Records a change made to the whole text elsewhere (Replace, Replace All) as one undo
    /// step: `old` is the text before it.
    ///
    /// # Arguments
    /// * `buffer` - The text after the change.
    /// * `old` - The text before the change.
    pub fn record_replace(&mut self, buffer: &EditorBuffer, old: String) {
        let change = Change {
            start: 0,
            removed: old,
            inserted: buffer.text().to_string(),
            before: (self.caret, self.anchor),
            typing: false,
        };
        self.push(change);
        self.caret = clamp(buffer, self.caret);
        self.anchor = clamp(buffer, self.anchor);
    }

    /// Undoes the last step; returns whether there was one.
    ///
    /// # Arguments
    /// * `buffer` - The text to edit.
    pub fn undo(&mut self, buffer: &mut EditorBuffer) -> bool {
        let Some(change) = self.undo.pop() else {
            return false;
        };
        let end = change.start + change.inserted.len();
        buffer.splice(change.start..end, &change.removed);
        (self.caret, self.anchor) = change.before;
        self.caret = clamp(buffer, self.caret);
        self.anchor = clamp(buffer, self.anchor);
        self.goal_column = None;
        self.redo.push(change);
        true
    }

    /// Redoes the last undone step; returns whether there was one.
    ///
    /// # Arguments
    /// * `buffer` - The text to edit.
    pub fn redo(&mut self, buffer: &mut EditorBuffer) -> bool {
        let Some(mut change) = self.redo.pop() else {
            return false;
        };
        let end = change.start + change.removed.len();
        buffer.splice(change.start..end, &change.inserted);
        self.caret = change.start + change.inserted.len();
        self.anchor = self.caret;
        self.goal_column = None;
        change.typing = false;
        self.undo.push(change);
        true
    }

    /// Replaces `range` with `text` as a new undo step; the caret goes after `text`.
    fn apply(&mut self, buffer: &mut EditorBuffer, range: Range<usize>, text: &str, typing: bool) {
        let removed = buffer.text()[range.clone()].to_string();
        let change = Change {
            start: range.start,
            removed,
            inserted: text.to_string(),
            before: (self.caret, self.anchor),
            typing,
        };
        buffer.splice(range.clone(), text);
        self.push(change);
        self.caret = range.start + text.len();
        self.anchor = self.caret;
        self.goal_column = None;
    }

    /// Adds `change` to the history; a new change clears the redo steps.
    fn push(&mut self, change: Change) {
        self.redo.clear();
        self.undo.push(change);
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
    }

    /// Ends the typing step, so the next typed character starts a new one.
    fn seal(&mut self) {
        if let Some(last) = self.undo.last_mut() {
            last.typing = false;
        }
    }

    /// The caret `lines` lines down (up when negative), at the goal column.
    fn vertical(&mut self, buffer: &EditorBuffer, lines: isize) -> usize {
        let line = buffer.line_of_byte(self.caret);
        let start = buffer.line_start(line);
        let goal = *self
            .goal_column
            .get_or_insert_with(|| buffer.text()[start..self.caret].chars().count());
        let target_line = line
            .saturating_add_signed(lines)
            .min(buffer.line_count() - 1);
        if lines < 0 && line == 0 {
            return 0;
        }
        if lines > 0 && line == buffer.line_count() - 1 {
            return buffer.text().len();
        }
        let text = buffer.line(target_line);
        let column = text.char_indices().nth(goal).map_or(text.len(), |(i, _)| i);
        buffer.line_start(target_line) + column
    }
}

/// `n` as a signed line count, saturating.
fn signed(n: usize) -> isize {
    isize::try_from(n).unwrap_or(isize::MAX)
}

/// `pos` moved back to a char boundary within `buffer`'s text.
fn clamp(buffer: &EditorBuffer, pos: usize) -> usize {
    let text = buffer.text();
    let mut pos = pos.min(text.len());
    while !text.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}

/// Where a horizontal `motion` from `pos` lands.
fn target(buffer: &EditorBuffer, pos: usize, motion: Motion) -> usize {
    let text = buffer.text();
    let line = buffer.line_of_byte(pos);
    match motion {
        // A CRLF line ending is one step, so Backspace and Delete remove both bytes.
        Motion::Left if text[..pos].ends_with("\r\n") => pos - 2,
        Motion::Right if text[pos..].starts_with("\r\n") => pos + 2,
        Motion::Left => text[..pos].char_indices().next_back().map_or(0, |(i, _)| i),
        Motion::Right => text[pos..]
            .chars()
            .next()
            .map_or(pos, |c| pos + c.len_utf8()),
        Motion::WordLeft => {
            let before = &text[..pos];
            let trimmed = before.trim_end();
            trimmed
                .char_indices()
                .rev()
                .find(|&(_, c)| c.is_whitespace())
                .map_or(0, |(i, c)| i + c.len_utf8())
        }
        Motion::WordRight => {
            let after = &text[pos..];
            let skipped = after.len() - after.trim_start().len();
            let rest = &after[skipped..];
            let word = rest.find(char::is_whitespace).unwrap_or(rest.len());
            pos + skipped + word
        }
        Motion::LineStart => buffer.line_start(line),
        Motion::LineEnd => buffer.line_end(line),
        Motion::TextStart => 0,
        Motion::TextEnd => text.len(),
        Motion::Up | Motion::Down | Motion::PageUp(_) | Motion::PageDown(_) => pos,
    }
}
