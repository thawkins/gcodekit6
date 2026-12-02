//! # File Import Module
//!
//! Converts design files into Designer shapes.
//!
//! - [`VectorImporter`]: SVG, SVGZ, DXF, PDF (first page), EPS, PostScript and Illustrator,
//!   read by `craft-file-import` (format detection, bounded parsing, units to millimetres)
//!   into Bezier paths; each path becomes one path shape, mirrored to the designer's Y-up axis.
//! - [`StlImporter`]: STL meshes, projected to a 2D shadow.
//!
//! Dependencies: `craft-file-import` and `kurbo` (vector input), `lyon` (path shapes),
//! [`crate::model3d`] (STL).

use std::path::Path as FsPath;

use crate::model::{DesignPath as PathShape, Shape};
use crate::model3d::{Mesh3D, Model3DImporter};
use anyhow::{Result, anyhow};
use craft_file_import::{ImportFormat, Imported, Limits, VectorScene};
use kurbo::PathEl;
use lyon::math::point;
use lyon::path::Path;

/// Represents an imported design from a file
#[derive(Debug)]
pub struct ImportedDesign {
    /// Imported shapes as trait objects
    pub shapes: Vec<Shape>,
    /// Original file dimensions (width, height)
    pub dimensions: (f64, f64),
    /// Source file format
    pub format: FileFormat,
    /// Number of layers imported
    pub layer_count: usize,
    /// Optional 3D mesh for 3D models
    pub mesh_3d: Option<Mesh3D>,
    /// What the reader left out or could not read (unsupported elements or entities, for
    /// example), to show after the import
    pub warnings: Vec<String>,
}

/// Supported import file formats
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileFormat {
    /// SVG or SVGZ (Scalable Vector Graphics)
    Svg,
    /// DXF (Drawing Exchange Format)
    Dxf,
    /// PDF, the first page
    Pdf,
    /// EPS, PostScript or Illustrator
    Eps,
    /// STL (STereoLithography) - 3D model format
    Stl,
}

/// The file extensions [`VectorImporter`] reads, lower case, without the dot.
pub fn vector_extensions() -> Vec<&'static str> {
    craft_file_import::CAPABILITIES
        .iter()
        .filter(|capability| capability.vector)
        .flat_map(|capability| capability.extensions.iter().copied())
        .collect()
}

/// Imports vector files (see [`vector_extensions`]) as path shapes, scaled and offset.
pub struct VectorImporter {
    /// Scale applied to the millimetre coordinates.
    pub scale: f64,
    /// Added to every X after scaling, in mm.
    pub offset_x: f64,
    /// Added to every Y after scaling and mirroring, in mm.
    pub offset_y: f64,
}

impl VectorImporter {
    /// An importer scaling by `scale`, then moving by (`offset_x`, `offset_y`) mm.
    pub fn new(scale: f64, offset_x: f64, offset_y: f64) -> Self {
        Self {
            scale,
            offset_x,
            offset_y,
        }
    }

    /// Reads and imports the file at `path`.
    ///
    /// # Errors
    /// The file cannot be read, or [`VectorImporter::import_bytes`] fails.
    pub fn import_file(&self, path: &FsPath) -> Result<ImportedDesign> {
        let bytes =
            std::fs::read(path).map_err(|e| anyhow!("Failed to read {}: {e}", path.display()))?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy())
            .unwrap_or_default();
        self.import_bytes(&name, &bytes)
    }

    /// Imports `bytes`, the contents of a file named `name` (its extension helps detect the
    /// format). Each path becomes one path shape, mirrored about the drawing's vertical
    /// centre (the files are Y-down, the designer Y-up).
    ///
    /// # Errors
    /// The format is not a supported vector format (a raster image, for example), the file
    /// cannot be parsed, or it exceeds the reader's limits.
    pub fn import_bytes(&self, name: &str, bytes: &[u8]) -> Result<ImportedDesign> {
        let limits = Limits::default();
        let mut skipped = Vec::new();
        let cleaned;
        let (name, bytes) = match craft_file_import::format_for(name, bytes) {
            Some(format @ (ImportFormat::Svg | ImportFormat::Svgz)) => {
                let text = craft_svg::svgz::text(bytes, limits.max_input_bytes)
                    .map_err(|e| anyhow!("{e}"))?;
                let (text, kinds) = strip_non_drawing(&text);
                skipped = kinds;
                cleaned = text;
                // The text is plain SVG now; an SVGZ name would read it as compressed.
                let name = if format == ImportFormat::Svgz {
                    format!("{name}.svg")
                } else {
                    name.to_string()
                };
                (name, cleaned.as_bytes())
            }
            Some(
                ImportFormat::Dxf | ImportFormat::Pdf | ImportFormat::Eps | ImportFormat::Raster,
            )
            | None => (name.to_string(), bytes),
        };
        let scene =
            match craft_file_import::import(&name, bytes, limits).map_err(|e| anyhow!("{e}"))? {
                Imported::Vector(scene) => scene,
                Imported::Raster(_) => anyhow::bail!("{name} is a raster image, not a vector file"),
            };
        let mut design = self.design(scene);
        design.warnings.splice(
            0..0,
            skipped
                .iter()
                .map(|kind| format!("Skipped <{kind}> elements: they draw no cuttable geometry")),
        );
        Ok(design)
    }

    /// Converts a decoded scene into path shapes.
    fn design(&self, scene: VectorScene) -> ImportedDesign {
        let (min_y, max_y) = scene
            .shapes
            .iter()
            .map(|shape| kurbo::Shape::bounding_box(&shape.path))
            .fold((f64::MAX, f64::MIN), |(lo, hi), b| {
                (lo.min(b.y0), hi.max(b.y1))
            });
        let center_y = if min_y <= max_y {
            (min_y + max_y) / 2.0
        } else {
            0.0
        };
        let map = |p: kurbo::Point| {
            point(
                (p.x * self.scale + self.offset_x) as f32,
                ((2.0 * center_y - p.y) * self.scale + self.offset_y) as f32,
            )
        };
        let shapes = scene
            .shapes
            .iter()
            .filter_map(|shape| {
                let path = lyon_path(&shape.path, &map)?;
                Some(Shape::Path(PathShape::from_lyon_path(&path)))
            })
            .collect();
        let mut layers: Vec<&str> = scene
            .shapes
            .iter()
            .filter_map(|shape| shape.layer.as_deref())
            .collect();
        layers.sort_unstable();
        layers.dedup();
        let mut warnings = scene.warnings;
        if scene.dropped_warnings > 0 {
            warnings.push(format!("{} more warnings", scene.dropped_warnings));
        }
        ImportedDesign {
            shapes,
            dimensions: (scene.width_mm * self.scale, scene.height_mm * self.scale),
            format: match scene.format {
                ImportFormat::Svg | ImportFormat::Svgz => FileFormat::Svg,
                ImportFormat::Dxf => FileFormat::Dxf,
                ImportFormat::Pdf => FileFormat::Pdf,
                ImportFormat::Eps | ImportFormat::Raster => FileFormat::Eps,
            },
            layer_count: layers.len(),
            mesh_3d: None,
            warnings,
        }
    }
}

/// SVG elements in the SVG namespace that draw nothing the designer can cut, or that the
/// reader cannot convert (text, images); removed before reading, with a warning, instead
/// of stopping the import.
const SKIPPED_SVG_ELEMENTS: &[&str] = &[
    "script",
    "meshgradient",
    "meshrow",
    "meshpatch",
    "hatch",
    "hatchpath",
    "solidcolor",
    "text",
    "image",
    "foreignObject",
];

/// The SVG namespace URI.
const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// `text` without the elements in [`SKIPPED_SVG_ELEMENTS`] and without elements of other
/// namespaces (editor data such as `sodipodi:` and `inkscape:` elements), with the names of
/// the skipped SVG kinds, each once, in document order. Foreign-namespace elements are
/// editor metadata no SVG viewer draws, so they are removed without a warning. Text that
/// does not parse is returned unchanged for the reader to report.
fn strip_non_drawing(text: &str) -> (String, Vec<String>) {
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..roxmltree::ParsingOptions::default()
    };
    let Ok(document) = roxmltree::Document::parse_with_options(text, options) else {
        return (text.to_string(), Vec::new());
    };
    let mut ranges = Vec::new();
    let mut kinds: Vec<String> = Vec::new();
    collect_non_drawing(document.root_element(), &mut ranges, &mut kinds);
    if ranges.is_empty() {
        return (text.to_string(), kinds);
    }
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for range in ranges {
        out.push_str(text.get(from..range.start).unwrap_or_default());
        from = range.end;
    }
    out.push_str(text.get(from..).unwrap_or_default());
    (out, kinds)
}

/// Adds the byte range of each element under `node` to remove to `ranges` (outermost only,
/// in document order) and each skipped SVG kind, once, to `kinds`.
fn collect_non_drawing(
    node: roxmltree::Node<'_, '_>,
    ranges: &mut Vec<std::ops::Range<usize>>,
    kinds: &mut Vec<String>,
) {
    for child in node.children().filter(roxmltree::Node::is_element) {
        let tag = child.tag_name();
        let foreign = tag.namespace().is_some_and(|ns| ns != SVG_NAMESPACE);
        if foreign {
            ranges.push(child.range());
        } else if SKIPPED_SVG_ELEMENTS.contains(&tag.name()) {
            ranges.push(child.range());
            if !kinds.iter().any(|kind| kind == tag.name()) {
                kinds.push(tag.name().to_string());
            }
        } else {
            collect_non_drawing(child, ranges, kinds);
        }
    }
}

/// `path` as a lyon path through `map`; `None` when it has no segment.
fn lyon_path(
    path: &kurbo::BezPath,
    map: &impl Fn(kurbo::Point) -> lyon::math::Point,
) -> Option<Path> {
    let mut builder = Path::builder();
    let mut open = false;
    let mut segments = 0usize;
    for element in path.elements() {
        match *element {
            PathEl::MoveTo(p) => {
                if open {
                    builder.end(false);
                }
                builder.begin(map(p));
                open = true;
            }
            PathEl::LineTo(p) if open => {
                builder.line_to(map(p));
                segments += 1;
            }
            PathEl::QuadTo(c, p) if open => {
                builder.quadratic_bezier_to(map(c), map(p));
                segments += 1;
            }
            PathEl::CurveTo(c1, c2, p) if open => {
                builder.cubic_bezier_to(map(c1), map(c2), map(p));
                segments += 1;
            }
            PathEl::ClosePath if open => {
                builder.end(true);
                open = false;
            }
            PathEl::LineTo(_) | PathEl::QuadTo(..) | PathEl::CurveTo(..) | PathEl::ClosePath => {}
        }
    }
    if open {
        builder.end(false);
    }
    (segments > 0).then(|| builder.build())
}

/// STL importer for converting 3D STL files to Designer shapes via shadow projection
pub struct StlImporter {
    pub scale: f32,
    pub center_model: bool,
    pub projection_direction: nalgebra::Vector3<f32>,
}

impl StlImporter {
    pub fn new() -> Self {
        Self {
            scale: 1.0,
            center_model: true,
            projection_direction: nalgebra::Vector3::new(0.0, 0.0, -1.0), // Project along Z-axis
        }
    }

    pub fn with_scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    pub fn with_centering(mut self, center: bool) -> Self {
        self.center_model = center;
        self
    }

    /// Import STL file and return both 3D mesh and 2D shadow projection
    pub fn import_file(&self, path: &str) -> Result<ImportedDesign> {
        let importer = Model3DImporter::new()
            .with_scale(self.scale)
            .with_centering(self.center_model);

        let mesh = importer.import_file(path)?;
        self.create_imported_design(mesh)
    }

    /// Project 3D mesh to 2D shadow and create ImportedDesign
    fn create_imported_design(&self, mesh: Mesh3D) -> Result<ImportedDesign> {
        // Generate 2D shadow projection
        let shapes = mesh.project_shadow_z()?;

        // Calculate 2D dimensions from mesh bounds
        let width = (mesh.bounds_max.x - mesh.bounds_min.x) as f64;
        let height = (mesh.bounds_max.y - mesh.bounds_min.y) as f64;
        let dimensions = (width, height);

        Ok(ImportedDesign {
            shapes,
            dimensions,
            format: FileFormat::Stl,
            layer_count: 1, // STL shadow projection creates a single layer
            mesh_3d: Some(mesh),
            warnings: Vec::new(),
        })
    }
}

impl Default for StlImporter {
    fn default() -> Self {
        Self::new()
    }
}
