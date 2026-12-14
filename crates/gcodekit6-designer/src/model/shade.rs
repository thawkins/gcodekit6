//! Shade: a filled area for Laser 2D, a copy of a closed path's boundary with its own
//! engraving settings (feed, travel, power, PPI, scan direction). The engraver fills it with
//! scan lines (`engraving::generate_shade_gcode`); CNC modes skip it.
//!
//! Dependencies: the path model (boundary), the raster image model (default settings).

use csgrs::sketch::Sketch;
use lyon::math::Transform;
use lyon::path::Path;
use serde::{Deserialize, Serialize};

use super::{DesignPath, DesignerShape, Point, Property, RasterImage};

/// A closed boundary filled by scan lines, with its own laser settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesignShade {
    /// The area's outline (closed contours; holes by the even-odd rule).
    pub boundary: DesignPath,
    /// Burn feed rate, mm/min.
    pub feed_rate: f64,
    /// Rapid feed rate between spans, mm/min.
    pub travel_rate: f64,
    /// Laser power, 0-100 %.
    pub power_percent: f64,
    /// Scan lines per inch; lines are `25.4 / ppi` mm apart.
    pub ppi: f64,
    /// `"horizontal"` or `"vertical"`.
    pub scan_direction: String,
}

impl DesignShade {
    /// A shade of `boundary` with the raster image engraving defaults.
    ///
    /// # Arguments
    /// * `boundary` - The closed path to fill.
    pub fn new(boundary: DesignPath) -> Self {
        let defaults = RasterImage::default();
        Self {
            boundary,
            feed_rate: defaults.feed_rate,
            travel_rate: defaults.travel_rate,
            power_percent: defaults.max_power,
            ppi: defaults.ppi,
            scan_direction: defaults.scan_direction,
        }
    }
}

impl DesignerShape for DesignShade {
    fn render(&self) -> Path {
        self.boundary.render()
    }

    fn as_csg(&self) -> Sketch<()> {
        self.boundary.as_csg()
    }

    fn bounds(&self) -> (f64, f64, f64, f64) {
        self.boundary.bounds()
    }

    fn transform(&mut self, transform: &Transform) {
        self.boundary.transform(transform);
    }

    fn properties(&self) -> Vec<Property> {
        self.boundary.properties()
    }

    /// Inside the filled area as drawn (rotated, holes by the even-odd rule) or within
    /// `tolerance` of its outline.
    fn contains_point(&self, point: Point, tolerance: f64) -> bool {
        use lyon::path::iterator::PathIterator;
        let (px, py) = (point.x as f32, point.y as f32);
        let mut inside = false;
        let mut start = lyon::math::point(0.0, 0.0);
        let mut previous = start;
        let mut cross = |a: lyon::math::Point, b: lyon::math::Point| {
            if (a.y <= py) != (b.y <= py) && px < a.x + (py - a.y) / (b.y - a.y) * (b.x - a.x) {
                inside = !inside;
            }
        };
        for event in self.boundary.rotated_render().iter().flattened(0.01) {
            match event {
                lyon::path::Event::Begin { at } => {
                    start = at;
                    previous = at;
                }
                lyon::path::Event::Line { to, .. } => {
                    cross(previous, to);
                    previous = to;
                }
                lyon::path::Event::End { .. } => {
                    cross(previous, start);
                    previous = start;
                }
                lyon::path::Event::Quadratic { .. } | lyon::path::Event::Cubic { .. } => {}
            }
        }
        inside || self.boundary.distance_to_point(&point) <= tolerance
    }

    fn resize(&mut self, handle: usize, dx: f64, dy: f64) {
        self.boundary.resize(handle, dx, dy);
    }
}
