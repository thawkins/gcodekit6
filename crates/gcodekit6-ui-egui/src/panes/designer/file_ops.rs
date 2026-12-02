//! Designer document operations: New, Open and Save of design files, and Import of SVG, DXF
//! and raster images. The app asks for the files ([`crate::dialogs`]) and the unsaved-changes
//! question; these run once it has the answer.
//!
//! What each operation does:
//!
//! - New clears the design and its undo history in the chosen mode (2D laser, 3D CNC).
//! - Open loads a `.gckd` / `.gck5` file through the model's serialization into a copy of
//!   the design, so a file that cannot be read leaves the design as it was. A
//!   non-positive step down becomes 0.1 mm and the ids continue after the loaded shapes;
//!   a stored zoom that is not usable fits the view instead. The notice names the shapes the
//!   file could not restore (an unknown shape type) and the images whose file is missing.
//! - Save writes through the model's serialization to a temporary file beside the target,
//!   then renames it (`crate::files`): a read-only target is refused and a failed save
//!   leaves the design modified.
//! - Import adds the shapes of an SVG or DXF file, or the shadow of an STL model when
//!   Settings' "STL File Import" is on (refused otherwise), as one undo step,
//!   applies a DXF entity's elevation and thickness, switches to CNC mode when any shape has
//!   depth, fits the view and reports discarded solids and replaced numbers. An image becomes a
//!   raster shape, in laser mode only. Files over [`MAX_IMPORT_BYTES`] are refused before
//!   they are read. The app's Import reads the file on a worker thread
//!   ([`DesignerPane::start_import`]) and shows the wait cursor until it is added.
//!
//! New and Open also forget the layers panel's hidden and locked shapes: they are view state
//! keyed by shape id, and ids repeat between documents. The outcome is shown as the pane's
//! notice ([`DesignerPane::notice`]).
//!
//! Not ported: remembering the last folder in the settings, the window title's file name.
//!
//! Dependencies: `gcodekit6-designer` (serialization, importers), `gcodekit6-app`
//! (translations), `anyhow`.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use gcodekit6_app::i18n::Translator;
use gcodekit6_designer::DesignerState;
use gcodekit6_designer::commands::{DesignerCommand, PasteShapes};
use gcodekit6_designer::designer_state::{MachineMode, ShapeLoadIssue};
use gcodekit6_designer::image_importer::ImageImporter;
use gcodekit6_designer::import::{ImportedDesign, StlImporter, VectorImporter};

use super::DesignerPane;
use super::canvas::editing;

/// The largest file Import reads (64 MiB): imports run on the UI thread, and a larger
/// drawing or image would stall the window.
pub const MAX_IMPORT_BYTES: u64 = 64 * 1024 * 1024;

/// The msgids the document operations show, for the translation check.
pub fn msgids() -> Vec<&'static str> {
    vec![
        n_!("New 2D design created"),
        n_!("New 3D design created"),
        n_!("Loaded:"),
        n_!("Shapes not loaded (a save removes them):"),
        n_!("Images whose file is missing:"),
        n_!("Open Failed"),
        n_!("Saved:"),
        n_!("Save Failed"),
        n_!("Imported:"),
        n_!("Error importing file:"),
        n_!("Some content was not imported:"),
        n_!("Raster image import is only available in 2D mode"),
        n_!("Image imported successfully"),
        n_!("Import error"),
        n_!("The file is too large to import."),
        n_!("The file has no shapes to import."),
        n_!("Close"),
    ]
}

impl DesignerPane {
    /// The file the design was last opened from or saved to.
    pub fn design_path(&self) -> Option<&Path> {
        self.state.current_file_path.as_deref()
    }

    /// The pane's notice: the outcome of the last file operation, or why it was refused.
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// Shows `message` as the pane's notice until it is closed or replaced.
    ///
    /// # Arguments
    /// * `message` - The translated message.
    pub fn set_notice(&mut self, message: String) {
        self.notice = Some(message);
    }

    /// Starts a new, empty design in `mode`; the caller has dealt with unsaved changes.
    ///
    /// # Arguments
    /// * `mode` - Laser 2D (File > New 2D) or CNC 3D (File > New 3D).
    /// * `tr` - Translator for the notice.
    pub fn new_design(&mut self, mode: MachineMode, tr: &Translator) {
        self.touch();
        self.state.new_design();
        self.state.set_machine_mode(mode);
        self.state.is_modified = false;
        self.forget_view_state();
        let msgid = match mode {
            MachineMode::Laser2D => n_!("New 2D design created"),
            MachineMode::Cnc3D => n_!("New 3D design created"),
        };
        self.notice = Some(tr.tr(msgid).into_owned());
    }

    /// Opens the design file `path`, replacing the design; the caller has dealt with unsaved
    /// changes. A file that cannot be read leaves the design as it was.
    ///
    /// # Arguments
    /// * `path` - The design file.
    /// * `tr` - Translator for the notice.
    ///
    /// # Returns
    /// Whether the file was opened.
    pub fn open_design(&mut self, path: &Path, tr: &Translator) -> bool {
        let mut next = self.state.clone();
        let report = match next.load_from_file_report(path) {
            Ok(report) => report,
            Err(error) => {
                tracing::warn!(%error, path = %path.display(), "cannot open design");
                self.notice = Some(format!(
                    "{}: {}: {error:#}",
                    tr.tr("Open Failed"),
                    path.display()
                ));
                return false;
            }
        };
        let mut max_id = 0;
        for obj in next.canvas.shapes_mut() {
            max_id = max_id.max(obj.id);
            if obj.step_down <= 0.0 {
                obj.step_down = 0.1;
            }
        }
        next.canvas.set_next_id(max_id + 1);
        next.is_modified = false;
        self.state = next;
        self.touch();
        self.forget_view_state();
        let zoom = self.state.canvas.zoom();
        if !(zoom.is_finite() && zoom > 0.0001) && self.state.canvas.shape_count() > 0 {
            let area = self.work_area();
            editing::zoom_fit(&mut self.state, area);
        }
        let mut notice = format!("{} {}", tr.tr("Loaded:"), path.display());
        let list = |issues: &[ShapeLoadIssue]| {
            issues
                .iter()
                .map(ShapeLoadIssue::label)
                .collect::<Vec<_>>()
                .join(", ")
        };
        if !report.skipped.is_empty() {
            notice.push_str(&format!(
                "\n{} {}",
                tr.tr("Shapes not loaded (a save removes them):"),
                list(&report.skipped)
            ));
        }
        if !report.missing_images.is_empty() {
            notice.push_str(&format!(
                "\n{} {}",
                tr.tr("Images whose file is missing:"),
                list(&report.missing_images)
            ));
        }
        self.notice = Some(notice);
        true
    }

    /// Saves the design to `path` (temporary file, then rename) and makes it the design's
    /// file. A failed save leaves the design modified and its file unchanged.
    ///
    /// # Arguments
    /// * `path` - Where to save.
    /// * `tr` - Translator for the notice.
    ///
    /// # Returns
    /// Whether the file was written.
    pub fn save_design(&mut self, path: &Path, tr: &Translator) -> bool {
        let (file, modified, name) = (
            self.state.current_file_path.clone(),
            self.state.is_modified,
            self.state.design_name.clone(),
        );
        if let Some(stem) = path.file_stem() {
            self.state.design_name = stem.to_string_lossy().into_owned();
        }
        let state = &mut self.state;
        let written = crate::files::write_atomic_with(path, |temp| {
            state.save_to_file(temp).map_err(std::io::Error::other)
        });
        match written {
            Ok(()) => {
                self.state.current_file_path = Some(path.to_path_buf());
                self.state.is_modified = false;
                self.notice = Some(format!("{} {}", tr.tr("Saved:"), path.display()));
                true
            }
            Err(error) => {
                tracing::warn!(%error, path = %path.display(), "cannot save design");
                // The model's save names the temporary file as the design's file.
                self.state.current_file_path = file;
                self.state.is_modified = modified;
                self.state.design_name = name;
                self.notice = Some(format!(
                    "{}: {}: {error}",
                    tr.tr("Save Failed"),
                    path.display()
                ));
                false
            }
        }
    }

    /// Imports the shapes of the vector file `path` (SVG, SVGZ, DXF, PDF, EPS, PostScript or
    /// Illustrator; STL when allowed) into the design, on this thread.
    ///
    /// # Arguments
    /// * `path` - The file; its extension picks the importer.
    /// * `tr` - Translator for the notice.
    ///
    /// # Returns
    /// Whether anything was imported.
    pub fn import_file(&mut self, path: &Path, tr: &Translator) -> bool {
        if self.refuse_large_import(path, tr) {
            return false;
        }
        let result = read_import(path, self.stl_import);
        self.finish_import(path, result, tr)
    }

    /// Starts importing `path` as [`DesignerPane::import_file`] does, reading the file on a
    /// worker thread so the window keeps drawing; [`DesignerPane::poll_import`] adds the
    /// shapes once it is read. A newer import replaces one still being read.
    ///
    /// # Arguments
    /// * `path` - The file; its extension picks the importer.
    /// * `wake` - Repainted when the file is read, so the result is taken without input.
    /// * `tr` - Translator for the notice.
    pub fn start_import(&mut self, path: PathBuf, wake: Option<egui::Context>, tr: &Translator) {
        if self.refuse_large_import(&path, tr) {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        let stl_import = self.stl_import;
        let read_path = path.clone();
        std::thread::spawn(move || {
            // The receiver is gone when a newer import replaced this one.
            let _ = sender.send(read_import(&read_path, stl_import));
            if let Some(ctx) = wake {
                ctx.request_repaint();
            }
        });
        self.importing = Some((path, receiver));
    }

    /// Finishes an import started by [`DesignerPane::start_import`] once its file is read.
    ///
    /// # Arguments
    /// * `tr` - Translator for the notice.
    ///
    /// # Returns
    /// Whether an import is still being read (the app shows the wait cursor meanwhile).
    pub fn poll_import(&mut self, tr: &Translator) -> bool {
        let Some((path, receiver)) = &self.importing else {
            return false;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return true,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err(anyhow::anyhow!("the import stopped unexpectedly"))
            }
        };
        let path = path.clone();
        self.importing = None;
        self.finish_import(&path, result, tr);
        false
    }

    /// Adds the shapes `result` read from `path`, or shows why it failed, as the notice.
    ///
    /// # Returns
    /// Whether anything was imported.
    fn finish_import(
        &mut self,
        path: &Path,
        result: anyhow::Result<ImportedDesign>,
        tr: &Translator,
    ) -> bool {
        match result {
            Ok(design) if design.shapes.is_empty() => {
                // A reader that skips what it cannot parse may find nothing at all.
                self.notice = Some(format!(
                    "{} {}",
                    tr.tr("Error importing file:"),
                    tr.tr("The file has no shapes to import.")
                ));
                false
            }
            Ok(design) => {
                self.touch();
                let messages = self.add_imported(design, tr);
                let mut notice = format!("{} {}", tr.tr("Imported:"), path.display());
                for message in messages {
                    notice.push('\n');
                    notice.push_str(&message);
                }
                self.notice = Some(notice);
                true
            }
            Err(error) => {
                tracing::warn!(%error, path = %path.display(), "cannot import");
                self.notice = Some(format!("{} {error:#}", tr.tr("Error importing file:")));
                false
            }
        }
    }

    /// Adds the imported shapes as one undo step, then fits the view.
    ///
    /// # Returns
    /// The reader's warnings to show (what it left out), under one heading.
    fn add_imported(&mut self, design: ImportedDesign, tr: &Translator) -> Vec<String> {
        // The model gives a new shape its mode defaults only through `add_shape_with_undo`,
        // so each shape is made in a scratch design with the same defaults, then every
        // shape is added here with one `PasteShapes` command: one import is one undo step.
        let mut scratch = DesignerState::new();
        scratch.default_properties_shape = self.state.default_properties_shape.clone();
        let mut objects = Vec::new();
        for shape in design.shapes {
            let id = scratch.add_shape_with_undo(shape);
            if let Some(mut obj) = scratch.canvas.get_shape(id).cloned() {
                obj.id = self.state.canvas.generate_id();
                objects.push(obj);
            }
        }
        if !objects.is_empty() {
            self.state
                .push_command(DesignerCommand::PasteShapes(PasteShapes {
                    ids: objects.iter().map(|o| o.id).collect(),
                    objects: objects.into_iter().map(Some).collect(),
                }));
        }
        let mut messages = Vec::new();
        if !design.warnings.is_empty() {
            messages.push(tr.tr(n_!("Some content was not imported:")).into_owned());
            messages.extend(design.warnings);
        }
        let area = self.work_area();
        editing::zoom_fit(&mut self.state, area);
        messages
    }

    /// Imports the image `path` as a raster shape (laser mode only), as one undo step.
    ///
    /// # Arguments
    /// * `path` - A JPEG, PNG, BMP, TIFF or WebP image.
    /// * `tr` - Translator for the notice.
    ///
    /// # Returns
    /// Whether the image was added.
    pub fn import_image(&mut self, path: &Path, tr: &Translator) -> bool {
        if self.state.machine_mode() == MachineMode::Cnc3D {
            self.notice = Some(
                tr.tr("Raster image import is only available in 2D mode")
                    .into_owned(),
            );
            return false;
        }
        if self.refuse_large_import(path, tr) {
            return false;
        }
        match ImageImporter::import(path) {
            Ok(shape) => {
                self.touch();
                self.state.add_shape_with_undo(shape);
                self.notice = Some(tr.tr("Image imported successfully").into_owned());
                true
            }
            Err(error) => {
                tracing::warn!(%error, path = %path.display(), "image import failed");
                self.notice = Some(format!("{}: {error:#}", tr.tr("Import error")));
                false
            }
        }
    }

    /// Refuses a file over [`MAX_IMPORT_BYTES`] with a notice; an unreadable size is left to
    /// the importer's own error.
    ///
    /// # Returns
    /// Whether the file was refused.
    fn refuse_large_import(&mut self, path: &Path, tr: &Translator) -> bool {
        let too_large = std::fs::metadata(path).is_ok_and(|m| m.len() > MAX_IMPORT_BYTES);
        if too_large {
            self.notice = Some(format!(
                "{} {}",
                tr.tr("Error importing file:"),
                tr.tr("The file is too large to import.")
            ));
        }
        too_large
    }

    /// Forgets the view state of the previous document: hidden and locked shapes, a drag or
    /// polyline, the effect preview, an armed gallery shape and an import still being read
    /// (its shapes belong to the previous document).
    fn forget_view_state(&mut self) {
        self.importing = None;
        self.flags.clear();
        self.input.reset();
        self.preview.clear();
        self.gallery.cancel();
    }

    /// The notice strip above the canvas, with a Close button.
    pub(super) fn show_notice(&mut self, ui: &mut egui::Ui, tr: &Translator) {
        let Some(message) = &self.notice else {
            return;
        };
        let mut close = false;
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal(|ui| {
                close = ui.button(tr.tr("Close")).clicked();
                ui.add(egui::Label::new(message.as_str()).wrap());
            });
        });
        if close {
            self.notice = None;
        }
    }
}

/// Reads the shapes of the vector file `path` (STL only when `stl_import`); runs on the
/// import's worker thread.
///
/// # Errors
/// The extension is unknown or not supported, or the importer fails.
fn read_import(path: &Path, stl_import: bool) -> anyhow::Result<ImportedDesign> {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_lowercase);
    match extension.as_deref() {
        Some(ext) if gcodekit6_designer::import::vector_extensions().contains(&ext) => {
            VectorImporter::new(1.0, 0.0, 0.0).import_file(path)
        }
        // The model's shadow, unscaled and where the model is, only when the
        // settings allow STL import.
        Some("stl") if stl_import => StlImporter::new()
            .with_scale(1.0)
            .with_centering(false)
            .import_file(&path.to_string_lossy()),
        Some("stl") => Err(anyhow::anyhow!(
            "STL import requires the STL import feature to be enabled in settings"
        )),
        Some(_) => Err(anyhow::anyhow!("Unsupported file format")),
        None => Err(anyhow::anyhow!("Unknown file extension")),
    }
}
