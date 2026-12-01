//! The editor's view: a virtualised text area that highlights, lays out and paints only the
//! rows in view, with the line-number gutter, the selection and the caret, sharing one
//! scroll area. Keys, typing, the clipboard and the pointer become [`EditState`] edits, so a
//! frame costs the same for a million lines as for a hundred, while typing or not.
//!
//! egui treats a focused widget as a text field (no keyboard jog while it has the keys) when
//! a `TextEditState` is stored under its id, so the view stores an empty one.
//!
//! Dependencies: `egui`, the sibling `buffer`, `editing`, `gutter` and `highlight` modules.

use std::sync::Arc;
use std::time::Instant;

use egui::text::CCursor;
use egui::{Event, EventFilter, Galley, Key, Modifiers};

use super::editing::{EditState, Motion};
use super::highlight::{self, HighlightStyle};
use super::{EditorBuffer, EditorPane, PROGRAM_SETTLE, gutter};

/// Caret moves by key: the key, its move, and its move with Ctrl (Alt on macOS).
const MOTION_KEYS: [(Key, Motion, Motion); 6] = [
    (Key::ArrowLeft, Motion::Left, Motion::WordLeft),
    (Key::ArrowRight, Motion::Right, Motion::WordRight),
    (Key::ArrowUp, Motion::Up, Motion::Up),
    (Key::ArrowDown, Motion::Down, Motion::Down),
    (Key::Home, Motion::LineStart, Motion::TextStart),
    (Key::End, Motion::LineEnd, Motion::TextEnd),
];

/// What the input of one frame did.
#[derive(Debug, Default, Clone, Copy)]
struct Outcome {
    /// The text changed.
    changed: bool,
    /// The caret moved (or the text changed): scroll it into view.
    moved: bool,
}

impl Outcome {
    fn merge(&mut self, other: Self) {
        self.changed |= other.changed;
        self.moved |= other.moved;
    }
}

impl EditorPane {
    /// The scroll area of the view, scrolled to a requested line.
    fn scroll_area(&mut self, ui: &egui::Ui, row_height: f32) -> egui::ScrollArea {
        let mut area = egui::ScrollArea::both()
            .id_salt("gcodekit6-editor-text")
            .auto_shrink([false, false]);
        if let Some((line, tries)) = self.scroll_to {
            self.scroll_to = tries.checked_sub(1).map(|left| (line, left));
            let centre = line as f32 * row_height - ui.available_height() / 2.0;
            area = area.vertical_scroll_offset(centre.max(0.0));
        }
        area
    }

    /// The text view. Only the rows in view are highlighted and painted.
    ///
    /// # Arguments
    /// * `label` - The text area's accessible name.
    pub(super) fn show_view(
        &mut self,
        ui: &mut egui::Ui,
        style: &HighlightStyle,
        row_height: f32,
        label: &str,
    ) {
        let id = ui.make_persistent_id("gcodekit6-editor-text-edit");
        if self.buffer.take_new_content() {
            self.edit.reset();
        }
        self.apply_find_selection();
        let focused = ui.memory(|m| m.has_focus(id));
        let editable = self.editable();
        let mut outcome = Outcome::default();
        if focused {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    id,
                    EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        ..EventFilter::default()
                    },
                );
            });
            if egui::TextEdit::load_state(ui.ctx(), id).is_none() {
                egui::text_edit::TextEditState::default().store(ui.ctx(), id);
            }
            let page = self.visible.len().max(1);
            outcome = self.handle_events(ui.ctx(), editable, page);
        }

        let lines = self.buffer.line_count();
        let gutter_width = gutter::width(ui, &style.font, lines);
        let glyph = ui.fonts_mut(|f| f.glyph_width(&style.font, '0'));
        let longest = self.longest_line();
        let area = self.scroll_area(ui, row_height);
        let Self { buffer, edit, .. } = self;
        let output = area.show_viewport(ui, |ui, viewport| {
            let content = ui.max_rect();
            let size = gutter::size(
                gutter_width + glyph * (longest + 2) as f32,
                row_height,
                lines,
            )
            .max(viewport.size());
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            let text_left = content.left() + gutter_width;
            let column = egui::Rect::from_min_size(
                content.min,
                gutter::size(gutter_width, row_height, lines),
            );
            // The text area spans the rows; the room under the last row is its own target.
            let text_rect = egui::Rect::from_min_max(
                egui::pos2(text_left, content.top()),
                egui::pos2(rect.right(), column.bottom()),
            );
            let areas = Areas {
                text: ui.interact(text_rect, id, egui::Sense::click_and_drag()),
                gutter: ui.interact(column, id.with("gutter"), egui::Sense::click()),
                below: ui.interact(
                    egui::Rect::from_min_max(
                        egui::pos2(content.left(), column.bottom()),
                        rect.right_bottom(),
                    ),
                    id.with("below"),
                    egui::Sense::click(),
                ),
            };
            let geometry = Geometry {
                top: content.top(),
                text_left,
                row_height,
                style,
            };
            let pointer = pointer_input(ui, &areas, buffer, edit, &geometry, lines);
            let response = areas.text;
            let rows = gutter::Rows {
                column,
                row_height,
                band_right: content.left() + size.x.max(ui.clip_rect().width()),
            };
            let shown = viewport.translate(content.min.to_vec2());
            let range = gutter::visible_lines(shown, content.top(), row_height, lines);
            gutter::paint(
                ui.painter(),
                &rows,
                range.clone(),
                buffer.current_line(),
                &style.font,
                &style.syntax,
            );
            let has_focus = response.has_focus();
            paint_rows(ui, buffer, edit, &geometry, range.clone(), has_focus);
            if outcome.moved || pointer.moved {
                let caret = geometry.caret_rect(ui, buffer, edit.caret());
                ui.scroll_to_rect(caret.expand(row_height), None);
            }
            // Named after the pane, value left empty: copying the whole program into the
            // accessibility tree every frame would cost as much as the text.
            response.widget_info(|| {
                let mut info = egui::WidgetInfo::text_edit(editable, "", "", "");
                info.label = Some(label.to_string());
                info
            });
            (range, pointer)
        });
        let (range, pointer) = output.inner;
        self.visible = range;
        outcome.merge(Outcome {
            changed: false,
            moved: pointer.moved,
        });
        if let Some(line) = pointer.gutter_line {
            self.select_line(ui.ctx(), id, line);
        } else if outcome.moved {
            let line = self.buffer.line_of_byte(self.edit.caret());
            self.buffer.set_current_line(line);
        }
        if outcome.changed {
            self.last_edit = Some(Instant::now());
            ui.ctx().request_repaint_after(PROGRAM_SETTLE);
        }
    }

    /// Applies this frame's keys, typing and clipboard events to the text.
    ///
    /// # Arguments
    /// * `editable` - Whether the text may change; caret moves and Copy work regardless.
    /// * `page` - Lines that Page Up and Page Down move.
    fn handle_events(&mut self, ctx: &egui::Context, editable: bool, page: usize) -> Outcome {
        let events = ctx.input(|i| i.events.clone());
        let mut outcome = Outcome::default();
        for event in &events {
            let typed = if let Event::Text(text) | Event::Paste(text) = event {
                Some(text.as_str())
            } else if let Event::Ime(egui::ImeEvent::Commit(text)) = event {
                Some(text.as_str())
            } else {
                None
            };
            if let Some(text) = typed {
                if editable {
                    self.edit.insert(&mut self.buffer, text);
                    outcome.merge(changed());
                }
            } else if matches!(event, Event::Copy | Event::Cut) {
                let selected = self.edit.selected_text(&self.buffer);
                if !selected.is_empty() {
                    ctx.copy_text(selected.to_string());
                    if editable && matches!(event, Event::Cut) {
                        self.edit.backspace(&mut self.buffer);
                        outcome.merge(changed());
                    }
                }
            } else if let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            {
                outcome.merge(self.key(*key, *modifiers, editable, page));
            }
        }
        outcome
    }

    /// Applies one pressed key: a caret move, an edit key or a Ctrl shortcut.
    fn key(&mut self, key: Key, modifiers: Modifiers, editable: bool, page: usize) -> Outcome {
        let buffer = &mut self.buffer;
        let edit = &mut self.edit;
        let word = modifiers.command || modifiers.alt;
        let motion = MOTION_KEYS
            .iter()
            .find(|(k, ..)| *k == key)
            .map(|&(_, plain, with_word)| if word { with_word } else { plain })
            .or_else(|| (key == Key::PageUp).then_some(Motion::PageUp(page)))
            .or_else(|| (key == Key::PageDown).then_some(Motion::PageDown(page)));
        if let Some(motion) = motion {
            edit.move_caret(buffer, motion, modifiers.shift);
            return moved();
        }
        if modifiers.command && key == Key::A {
            edit.select_all(buffer);
            return moved();
        }
        if !editable {
            return Outcome::default();
        }
        let done = if modifiers.command && key == Key::Z && !modifiers.shift {
            edit.undo(buffer)
        } else if modifiers.command && (key == Key::Y || (key == Key::Z && modifiers.shift)) {
            edit.redo(buffer)
        } else if key == Key::Enter {
            edit.insert(buffer, "\n");
            true
        } else if key == Key::Backspace {
            edit.backspace(buffer);
            true
        } else if key == Key::Delete {
            edit.delete(buffer);
            true
        } else {
            false
        };
        if done { changed() } else { Outcome::default() }
    }

    /// Makes `line` current and puts the caret at its start (a gutter click).
    fn select_line(&mut self, ctx: &egui::Context, id: egui::Id, line: usize) {
        self.buffer.set_current_line(line);
        let line = self.buffer.current_line();
        let start = self.buffer.line_start(line);
        self.edit.set_caret(&self.buffer, start, false);
        ctx.memory_mut(|m| m.request_focus(id));
        ctx.request_repaint();
    }

    /// The longest line, in characters (bytes, for ASCII G-code); counted once per edit.
    fn longest_line(&mut self) -> usize {
        let generation = self.buffer.generation();
        match self.longest {
            Some((g, longest)) if g == generation => longest,
            _ => {
                let longest = (0..self.buffer.line_count())
                    .map(|i| self.buffer.line(i).len())
                    .max()
                    .unwrap_or(0);
                self.longest = Some((generation, longest));
                longest
            }
        }
    }

    /// Drops a scroll request once its line is in view.
    pub(super) fn settle_scroll(&mut self) {
        if self
            .scroll_to
            .is_some_and(|(line, _)| self.visible.contains(&line))
        {
            self.scroll_to = None;
        }
    }

    /// Selects the find match, once, when one was just found.
    fn apply_find_selection(&mut self) {
        let Some(range) = self.find_match.clone().filter(|_| self.select_match) else {
            return;
        };
        self.select_match = false;
        self.edit.select(&self.buffer, range);
    }
}

/// An edit happened (the caret moved with it).
fn changed() -> Outcome {
    Outcome {
        changed: true,
        moved: true,
    }
}

/// The caret moved.
fn moved() -> Outcome {
    Outcome {
        changed: false,
        moved: true,
    }
}

/// Where the rows are on screen this frame.
struct Geometry<'a> {
    /// Top of the first row.
    top: f32,
    /// Left edge of the text, right of the gutter.
    text_left: f32,
    row_height: f32,
    style: &'a HighlightStyle,
}

impl Geometry<'_> {
    /// Line `line` of `buffer`, highlighted and laid out (egui caches the layout).
    fn galley(&self, ui: &egui::Ui, buffer: &EditorBuffer, line: usize) -> Arc<Galley> {
        let job = highlight::highlight(buffer.line(line), self.style);
        ui.fonts_mut(|f| f.layout_job(job))
    }

    /// Screen x of byte `byte` on `line`, laid out as `galley`.
    fn x_of(&self, galley: &Galley, buffer: &EditorBuffer, line: usize, byte: usize) -> f32 {
        let start = buffer.line_start(line);
        let chars = buffer.text()[start..byte].chars().count();
        self.text_left + galley.pos_from_cursor(CCursor::new(chars)).min.x
    }

    /// Top of row `line`.
    fn row_top(&self, line: usize) -> f32 {
        self.top + line as f32 * self.row_height
    }

    /// The caret's rectangle at byte `caret`.
    fn caret_rect(&self, ui: &egui::Ui, buffer: &EditorBuffer, caret: usize) -> egui::Rect {
        let line = buffer.line_of_byte(caret);
        let galley = self.galley(ui, buffer, line);
        let x = self.x_of(&galley, buffer, line, caret);
        let top = self.row_top(line);
        egui::Rect::from_min_max(
            egui::pos2(x, top),
            egui::pos2(x + 1.0, top + self.row_height),
        )
    }

    /// The byte under screen position `pos`.
    fn byte_at(&self, ui: &egui::Ui, buffer: &EditorBuffer, pos: egui::Pos2) -> usize {
        let lines = buffer.line_count();
        let line = line_at(pos.y, self.top, self.row_height, lines);
        let galley = self.galley(ui, buffer, line);
        let cursor = galley.cursor_from_pos(egui::vec2(pos.x - self.text_left, 0.0));
        let start = buffer.line_start(line);
        let text = buffer.line(line);
        start
            + text
                .char_indices()
                .nth(cursor.index.0)
                .map_or(text.len(), |(i, _)| i)
    }
}

/// The view's pointer targets: the text rows, the gutter beside them and the room under the
/// last row.
struct Areas {
    text: egui::Response,
    gutter: egui::Response,
    below: egui::Response,
}

/// What the pointer did this frame.
#[derive(Debug, Default, Clone, Copy)]
struct Pointer {
    /// A gutter line was clicked.
    gutter_line: Option<usize>,
    /// The caret or selection moved.
    moved: bool,
}

/// Turns presses, drags and double clicks on the text into caret moves and selections.
fn pointer_input(
    ui: &egui::Ui,
    areas: &Areas,
    buffer: &EditorBuffer,
    edit: &mut EditState,
    geometry: &Geometry<'_>,
    lines: usize,
) -> Pointer {
    let mut pointer = Pointer::default();
    if let Some(pos) = areas.gutter.interact_pointer_pos()
        && areas.gutter.clicked()
    {
        pointer.gutter_line = Some(line_at(pos.y, geometry.top, geometry.row_height, lines));
        return pointer;
    }
    if areas.below.clicked() {
        // Under the last row: the caret goes to the end of the text.
        areas.text.request_focus();
        let shift = ui.input(|i| i.modifiers.shift);
        edit.set_caret(buffer, buffer.text().len(), shift);
        pointer.moved = true;
        return pointer;
    }
    let response = &areas.text;
    let Some(pos) = response.interact_pointer_pos() else {
        return pointer;
    };
    let (pressed, shift) = ui.input(|i| (i.pointer.primary_pressed(), i.modifiers.shift));
    if response.double_clicked() {
        edit.select_word(buffer, geometry.byte_at(ui, buffer, pos));
        pointer.moved = true;
    } else if response.is_pointer_button_down_on() {
        if pressed {
            response.request_focus();
        }
        let byte = geometry.byte_at(ui, buffer, pos);
        edit.set_caret(buffer, byte, shift || !pressed);
        pointer.moved = true;
    }
    pointer
}

/// Paints the rows `range`: the selection band, the highlighted text and, when the view has
/// the keyboard, the caret.
fn paint_rows(
    ui: &egui::Ui,
    buffer: &EditorBuffer,
    edit: &EditState,
    geometry: &Geometry<'_>,
    range: std::ops::Range<usize>,
    has_focus: bool,
) {
    let painter = ui.painter();
    let selection = edit.selection();
    let caret_line = buffer.line_of_byte(edit.caret());
    let visuals = ui.visuals();
    let newline = ui.fonts_mut(|f| f.glyph_width(&geometry.style.font, ' '));
    for line in range {
        let galley = geometry.galley(ui, buffer, line);
        let top = geometry.row_top(line);
        let (start, end) = (buffer.line_start(line), buffer.line_end(line));
        if !selection.is_empty() && selection.start <= end && selection.end > start {
            let from = geometry.x_of(&galley, buffer, line, selection.start.max(start));
            let mut to = geometry.x_of(&galley, buffer, line, selection.end.min(end));
            if selection.end > end {
                // The line ending is selected too.
                to += newline;
            }
            let band = egui::Rect::from_min_max(
                egui::pos2(from, top),
                egui::pos2(to, top + geometry.row_height),
            );
            painter.rect_filled(band, 0.0, visuals.selection.bg_fill);
        }
        let pos = egui::pos2(geometry.text_left, top);
        painter.galley(pos, Arc::clone(&galley), geometry.style.syntax.plain);
        if has_focus && line == caret_line {
            let x = geometry.x_of(&galley, buffer, line, edit.caret());
            painter.line_segment(
                [egui::pos2(x, top), egui::pos2(x, top + geometry.row_height)],
                visuals.text_cursor.stroke,
            );
        }
    }
}

/// The line whose row holds screen height `y`, for rows of `row_height` from `top`.
fn line_at(y: f32, top: f32, row_height: f32, lines: usize) -> usize {
    let row = ((y - top) / row_height).max(0.0) as usize;
    row.min(lines.saturating_sub(1))
}
