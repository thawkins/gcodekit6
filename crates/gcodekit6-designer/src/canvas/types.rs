//! Canvas type definitions: CanvasSnapshot, CanvasPoint, DrawingMode, DrawingObject, Alignment.

use crate::model::{DesignerShape, LaserParams, Point, Shape, ShapeType};
use crate::pocket_operations::PocketStrategy;
use crate::shape_store::ShapeStore;
use crate::shapes::OperationType;
use crate::spatial_manager::SpatialManager;

/// Snapshot of canvas state for undo/redo
#[derive(Clone)]
// Fields used internally via pub(crate) for undo/redo snapshot restoration.
#[allow(dead_code)]
pub struct CanvasSnapshot {
    pub(crate) shape_store: ShapeStore,
    pub(crate) spatial_manager: SpatialManager,
}

/// Canvas coordinates for drawing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasPoint {
    pub x: f64,
    pub y: f64,
}

impl CanvasPoint {
    /// Creates a new canvas point.
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Converts to a design point.
    pub fn to_point(&self) -> Point {
        Point::new(self.x, self.y)
    }
}

impl From<Point> for CanvasPoint {
    fn from(p: Point) -> Self {
        Self::new(p.x, p.y)
    }
}

/// Drawing modes for the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawingMode {
    Select,
    Rectangle,
    Circle,
    Line,
    Ellipse,
    Polyline,
    Text,
    Triangle,
    Polygon,
    Gear,
    Sprocket,
    Pan,
}

/// Drawing object on the canvas that can be selected and manipulated.
#[derive(Debug, Clone)]
pub struct DrawingObject {
    pub id: u64,
    pub group_id: Option<u64>,
    pub name: String,
    pub shape: Shape,
    pub selected: bool,
    pub operation_type: OperationType,
    pub use_custom_values: bool,
    pub pocket_depth: f64,
    pub start_depth: f64,
    pub step_down: f32,
    pub step_in: f32,
    pub ramp_angle: f64,
    pub pocket_strategy: PocketStrategy,
    pub raster_fill_ratio: f64,
    pub offset: f64,
    /// Keep the shape without its offset (drawn and cut) next to the offset result.
    pub keep_original: bool,
    pub fillet: f64,
    pub chamfer: f64,
    pub lock_aspect_ratio: bool,
    pub use_global_laser: bool,
    pub laser_params: LaserParams,
}

impl DrawingObject {
    /// Returns the depth (mm, positive, below the pass start) a pocket on this
    /// object is cut to.
    ///
    /// Every shape type uses the same rule so saved designs cut identically
    /// regardless of shape: `pocket_depth` when it is greater than zero,
    /// otherwise the magnitude of `start_depth`. A minimum of 0.1 mm is applied
    /// to the fallback so an unset depth never yields an empty pocket.
    pub fn effective_pocket_depth(&self) -> f64 {
        if self.pocket_depth > 0.0 {
            self.pocket_depth
        } else {
            self.start_depth.abs().max(0.1)
        }
    }

    /// The shape as drawn and cut: the fillet and chamfer first, then the offset of that
    /// outline, so the corner treatment is kept and grows or shrinks with the offset.
    pub fn get_effective_shape(&self) -> Shape {
        let mut shape = self.shape.clone();
        if self.fillet != 0.0 {
            shape = crate::ops::perform_fillet(&shape, self.fillet);
        }
        if self.chamfer != 0.0 {
            shape = crate::ops::perform_chamfer(&shape, self.chamfer);
        }
        if self.offset != 0.0 {
            shape = crate::ops::perform_offset(&shape, self.offset);
        }
        shape
    }

    /// The object without its offset (fillet and chamfer kept), drawn and cut next to the
    /// offset result.
    ///
    /// # Returns
    /// The copy, or `None` unless `keep_original` is set and the offset is not zero.
    pub fn original_copy(&self) -> Option<DrawingObject> {
        if !self.keep_original || self.offset.abs() < 1e-6 {
            return None;
        }
        let mut original = self.clone();
        original.offset = 0.0;
        original.keep_original = false;
        Some(original)
    }

    /// The area of [`Self::get_total_bounds`], mm squared: how a click ranks the shapes
    /// under the pointer (the smallest is picked, so nested shapes can be clicked).
    pub fn bounds_area(&self) -> f64 {
        let (x1, y1, x2, y2) = self.get_total_bounds();
        (x2 - x1).abs() * (y2 - y1).abs()
    }

    pub fn get_total_bounds(&self) -> (f64, f64, f64, f64) {
        let (x1, y1, x2, y2) = self.shape.bounds();
        if self.offset.abs() < 1e-6 && self.fillet.abs() < 1e-6 && self.chamfer.abs() < 1e-6 {
            return (x1, y1, x2, y2);
        }
        let (ex1, ey1, ex2, ey2) = self.get_effective_shape().bounds();
        (x1.min(ex1), y1.min(ey1), x2.max(ex2), y2.max(ey2))
    }

    pub fn contains_point(&self, point: &Point, tolerance: f64) -> bool {
        match &self.shape {
            Shape::Line(line) => line.distance_to_point(point) <= tolerance,
            Shape::Path(path) => {
                let modified = self.offset.abs() > 1e-6
                    || self.fillet.abs() > 1e-6
                    || self.chamfer.abs() > 1e-6;
                if !modified {
                    return path.distance_to_point(point) <= tolerance;
                }
                // The outlines as drawn: the effective path, and the original beside it
                // when "Keep original" draws one.
                std::iter::once(self.get_effective_shape())
                    .chain(self.original_copy().map(|o| o.get_effective_shape()))
                    .any(|shape| match &shape {
                        Shape::Path(drawn) => drawn.distance_to_point(point) <= tolerance,
                        other => other.contains_point(*point, tolerance),
                    })
            }
            Shape::Shade(shade) => shade.contains_point(*point, tolerance),
            //For shapes with an area, you can keep the current method
            _ => {
                let (x1, y1, x2, y2) = self.shape.bounds();
                point.x >= x1 - tolerance
                    && point.x <= x2 + tolerance
                    && point.y >= y1 - tolerance
                    && point.y <= y2 + tolerance
            }
        }
    }

    /// Creates a new drawing object.
    pub fn new(id: u64, shape: Shape) -> Self {
        let name = match shape.shape_type() {
            ShapeType::Rectangle => "Rectangle",
            ShapeType::Circle => "Circle",
            ShapeType::Line => "Line",
            ShapeType::Ellipse => "Ellipse",
            ShapeType::Path => "Path",
            ShapeType::Text => "Text",
            ShapeType::Triangle => "Triangle",
            ShapeType::Polygon => "Polygon",
            ShapeType::Gear => "Gear",
            ShapeType::Sprocket => "Sprocket",
            ShapeType::RasterImage => "Raster Image",
            ShapeType::Shade => "Shade",
        }
        .to_string();

        Self {
            id,
            group_id: None,
            name,
            shape,
            selected: false,
            operation_type: OperationType::default(),
            use_custom_values: false,
            pocket_depth: 0.0,
            start_depth: 0.0,
            step_down: 1.0,
            step_in: 0.5,
            ramp_angle: 0.0,
            pocket_strategy: PocketStrategy::ContourParallel,
            raster_fill_ratio: 0.5,
            offset: 0.0,
            keep_original: false,
            fillet: 0.0,
            chamfer: 0.0,
            lock_aspect_ratio: true, // lock default aspect ratio
            use_global_laser: true,
            laser_params: LaserParams::default(),
        }
    }
}

pub enum Alignment {
    Left,
    CenterHorizontal,
    Right,
    Top,
    CenterVertical,
    Bottom,
}
