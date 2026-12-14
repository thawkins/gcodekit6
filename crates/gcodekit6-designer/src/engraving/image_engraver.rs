//! Designer raster engraving: maps a raster image's laser settings onto the camtools engraver.
//!
//! The engraving itself (scaling, halftoning, scan lines, G-code) is done by
//! [`gcodekit6_camtools::laser_engraver::BitmapImageEngraver`], the one image engraver in the
//! workspace. This module only translates the designer's user-visible parameters:
//!
//! - `ppi` becomes pixels per millimetre;
//! - `invert` keeps the designer meaning (`true`, the raster default, burns the dark areas),
//!   which is the opposite of the camtools flag;
//! - a halftoned off dot is laser off, so `min_power` is not applied to halftoned images;
//! - halftoning works per pixel (cell size 1);
//! - every burn gets an [`OVERSCAN_MM`] laser-off run-up and run-out, and the image origin is
//!   kept at least [`OVERSCAN_MM`] from 0 so the run-up stays at or above X/Y 0;
//! - transparent pixels are composited onto white before engraving;
//! - a mask ([`ImageEngraver::with_mask`]) clips every scan line to a closed shape: a circle
//!   or ellipse exactly, a rectangle, triangle, polygon or path by its straight edges (holes
//!   by the even-odd rule). Curved edges (a rounded rectangle, a path with curves) are
//!   refused.

use anyhow::{Context, Result, bail};
use gcodekit6_camtools::laser_engraver::{
    BitmapImageEngraver, EngravingParameters, ImageTransformations, ScanClip,
};
use image::DynamicImage;
use std::path::Path;

pub use gcodekit6_camtools::laser_engraver::{HalftoneMethod, RotationAngle, ScanDirection};

/// A raster image's engraving settings, as the designer presents them.
#[derive(Debug, Clone)]
pub struct EngravingParams {
    /// Output width (mm).
    pub width_mm: f64,
    /// Output height (mm); from the image's aspect ratio when `None`.
    pub height_mm: Option<f64>,
    /// Engraving feed rate (mm/min).
    pub feed_rate: f64,
    /// Travel feed rate (mm/min).
    pub travel_rate: f64,
    /// Minimum laser power (%), used for grey levels only.
    pub min_power: f32,
    /// Maximum laser power (%).
    pub max_power: f32,
    /// Resolution (pixels per inch).
    pub ppi: f64,
    /// Scan direction.
    pub scan_direction: ScanDirection,
    /// Alternate the scan direction line by line.
    pub bidirectional: bool,
    /// `true` burns the dark areas (the raster default); `false` burns the light ones.
    pub invert: bool,
    /// Mirror horizontally.
    pub mirror_x: bool,
    /// Mirror vertically.
    pub mirror_y: bool,
    /// Rotation.
    pub rotation: RotationAngle,
    /// Halftoning applied after scaling (and inversion).
    pub halftone: HalftoneMethod,
    /// Cut-off for [`HalftoneMethod::Threshold`] (0-255).
    pub halftone_threshold: u8,
    /// X of the image's lower-left corner (mm).
    pub offset_x: f64,
    /// Y of the image's lower-left corner (mm).
    pub offset_y: f64,
    /// S value of 100 % power.
    pub power_scale: f32,
    /// Line spacing as a multiple of the pixel pitch.
    pub line_spacing: f64,
}

impl Default for EngravingParams {
    fn default() -> Self {
        Self {
            width_mm: 100.0,
            height_mm: None,
            feed_rate: 1000.0,
            travel_rate: 3000.0,
            min_power: 0.0,
            max_power: 100.0,
            ppi: 254.0,
            scan_direction: ScanDirection::Horizontal,
            bidirectional: true,
            invert: false,
            mirror_x: false,
            mirror_y: false,
            rotation: RotationAngle::Degrees0,
            halftone: HalftoneMethod::None,
            halftone_threshold: 127,
            offset_x: 10.0,
            offset_y: 10.0,
            power_scale: 1000.0,
            line_spacing: 1.0,
        }
    }
}

/// Laser-off run-up and run-out (mm) around every burn of a designer raster image.
///
/// The image origin is kept at least this far from 0 on both axes, so a run-up never goes
/// below X/Y 0.
pub const OVERSCAN_MM: f64 = 2.5;

impl EngravingParams {
    /// Convert PPI to pixels per mm
    pub fn pixels_per_mm(&self) -> f64 {
        self.ppi / 25.4
    }

    /// The camtools parameters for these designer settings (see the module docs).
    fn to_camtools(&self) -> EngravingParameters {
        let halftoned = self.halftone != HalftoneMethod::None;
        EngravingParameters {
            width_mm: self.width_mm,
            height_mm: self.height_mm,
            feed_rate: self.feed_rate,
            travel_rate: self.travel_rate,
            min_power: if halftoned { 0.0 } else { self.min_power },
            max_power: self.max_power,
            pixels_per_mm: self.pixels_per_mm(),
            scan_direction: self.scan_direction,
            bidirectional: self.bidirectional,
            line_spacing: self.line_spacing,
            power_scale: self.power_scale,
            transformations: ImageTransformations {
                mirror_x: self.mirror_x,
                mirror_y: self.mirror_y,
                rotation: self.rotation,
                halftone: self.halftone,
                halftone_dot_size: 1,
                halftone_threshold: self.halftone_threshold,
                invert: !self.invert,
            },
            offset_x: self.offset_x.max(OVERSCAN_MM),
            offset_y: self.offset_y.max(OVERSCAN_MM),
            overscan_mm: OVERSCAN_MM,
            ..EngravingParameters::default()
        }
    }
}

use super::shade_engraver::{Ring, scan_spans};
use crate::model::{DesignerShape, Shape};

/// Engraves one designer raster image through [`BitmapImageEngraver`].
pub struct ImageEngraver {
    engraver: BitmapImageEngraver,
    direction: ScanDirection,
}

/// A mask's geometry in work coordinates.
enum ImageMask {
    /// Centre and radius.
    Circle { x: f64, y: f64, radius: f64 },
    /// Centre, radii and rotation (degrees).
    Ellipse {
        x: f64,
        y: f64,
        rx: f64,
        ry: f64,
        rotation: f64,
    },
    /// Closed straight-edged rings, even-odd.
    Rings(Vec<Ring>),
}

impl ImageMask {
    /// The mask geometry of `boundary`, or why it cannot mask an image.
    fn of(boundary: &Shape) -> Result<Self> {
        let finite = |values: &[f64]| values.iter().all(|v| v.is_finite());
        let path = match boundary {
            Shape::Circle(c) => {
                if !finite(&[c.center.x, c.center.y, c.radius]) || c.radius <= 0.0 {
                    bail!("Image mask circle has invalid geometry");
                }
                return Ok(Self::Circle {
                    x: c.center.x,
                    y: c.center.y,
                    radius: c.radius,
                });
            }
            Shape::Ellipse(e) => {
                if !finite(&[e.center.x, e.center.y, e.rx, e.ry, e.rotation])
                    || e.rx <= 0.0
                    || e.ry <= 0.0
                {
                    bail!("Image mask ellipse has invalid geometry");
                }
                return Ok(Self::Ellipse {
                    x: e.center.x,
                    y: e.center.y,
                    rx: e.rx,
                    ry: e.ry,
                    rotation: e.rotation,
                });
            }
            Shape::Path(p) => p.rotated_render(),
            Shape::Rectangle(_) | Shape::Triangle(_) | Shape::Polygon(_) => boundary.render(),
            Shape::Line(_)
            | Shape::Text(_)
            | Shape::Gear(_)
            | Shape::Sprocket(_)
            | Shape::RasterImage(_)
            | Shape::Shade(_) => bail!("Unsupported image mask boundary"),
        };
        let mut rings: Vec<Ring> = Vec::new();
        for event in path.iter() {
            let at = |p: lyon::math::Point| (f64::from(p.x), f64::from(p.y));
            match event {
                lyon::path::Event::Begin { at: p } => rings.push(vec![at(p)]),
                lyon::path::Event::Line { to, .. } => {
                    if let Some(ring) = rings.last_mut() {
                        ring.push(at(to));
                    }
                }
                lyon::path::Event::End { close: true, .. } => {}
                lyon::path::Event::End { close: false, .. } => bail!("Image mask is open"),
                lyon::path::Event::Quadratic { .. } | lyon::path::Event::Cubic { .. } => {
                    bail!("Image masks with curved edges are not supported")
                }
            }
        }
        if rings.is_empty()
            || rings
                .iter()
                .any(|ring| ring.len() < 3 || ring.iter().any(|&(x, y)| !finite(&[x, y])))
        {
            bail!("Image mask has invalid geometry");
        }
        Ok(Self::Rings(rings))
    }

    /// The clip of lines scanned in `direction`: the spans inside the mask along each line.
    fn clip(self, direction: ScanDirection) -> ScanClip {
        let vertical = direction == ScanDirection::Vertical;
        // (along, across) of a work point.
        let swap = move |x: f64, y: f64| if vertical { (y, x) } else { (x, y) };
        match self {
            Self::Circle { x, y, radius } => {
                let (along_c, across_c) = swap(x, y);
                Box::new(move |across| {
                    let d = across - across_c;
                    if d.abs() < radius {
                        let half = (radius * radius - d * d).sqrt();
                        vec![(along_c - half, along_c + half)]
                    } else {
                        Vec::new()
                    }
                })
            }
            Self::Ellipse {
                x,
                y,
                rx,
                ry,
                rotation,
            } => {
                // The ellipse's quadratic form: along-variance, across-variance, covariance.
                let (sin, cos) = rotation.to_radians().sin_cos();
                let (rx2, ry2) = (rx * rx, ry * ry);
                let x_var = rx2 * cos * cos + ry2 * sin * sin;
                let y_var = rx2 * sin * sin + ry2 * cos * cos;
                let cov = (rx2 - ry2) * sin * cos;
                let (along_c, across_c) = swap(x, y);
                let across_var = if vertical { x_var } else { y_var };
                Box::new(move |across| {
                    let t = (across - across_c) / across_var.sqrt();
                    if t.abs() < 1.0 {
                        let center = along_c + cov / across_var * (across - across_c);
                        let half = rx * ry / across_var.sqrt() * (1.0 - t * t).sqrt();
                        vec![(center - half, center + half)]
                    } else {
                        Vec::new()
                    }
                })
            }
            Self::Rings(rings) => {
                let rings: Vec<Ring> = rings
                    .into_iter()
                    .map(|ring| ring.into_iter().map(|(x, y)| swap(x, y)).collect())
                    .collect();
                Box::new(move |across| scan_spans(&rings, across))
            }
        }
    }
}

impl ImageEngraver {
    /// Create a new engraver from a file
    ///
    /// # Errors
    /// The file cannot be read or decoded, or the parameters are invalid.
    pub fn from_file<P: AsRef<Path>>(path: P, params: EngravingParams) -> Result<Self> {
        let img = image::open(path.as_ref()).context("Failed to load image file")?;
        Self::from_image(img, params)
    }

    /// Create a new engraver from a designer RasterImage
    ///
    /// # Errors
    /// The image has no original path, the file cannot be loaded, or the parameters are
    /// invalid.
    pub fn from_raster_image(
        image: &crate::model::RasterImage,
        params: EngravingParams,
    ) -> Result<Self> {
        let path = image
            .original_path
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Image has no original path"))?;
        Self::from_file(path, params)
    }

    /// Create a new engraver from a decoded image.
    ///
    /// # Errors
    /// The parameters are invalid (see [`BitmapImageEngraver::from_image`]).
    pub fn from_image(img: DynamicImage, params: EngravingParams) -> Result<Self> {
        let engraver = BitmapImageEngraver::from_image(on_white(img), params.to_camtools())?;
        Ok(Self {
            engraver,
            direction: params.scan_direction,
        })
    }

    /// Engraves only inside `boundary` (see the module docs for the shapes accepted).
    ///
    /// # Arguments
    /// * `boundary` - The mask shape, in work coordinates, with its effects applied.
    ///
    /// # Errors
    /// The boundary is not a closed, straight-edged (or circular, elliptical) shape with
    /// valid geometry.
    pub fn with_mask(self, boundary: &Shape) -> Result<Self> {
        let clip = ImageMask::of(boundary)?.clip(self.direction);
        Ok(Self {
            engraver: self.engraver.with_clip(clip),
            direction: self.direction,
        })
    }

    /// Checks that `boundary` can mask an image ([`Self::with_mask`]).
    ///
    /// # Errors
    /// Why it cannot.
    pub fn validate_mask(boundary: &Shape) -> Result<()> {
        ImageMask::of(boundary).map(|_| ())
    }

    /// Get the output dimensions in millimeters
    pub fn output_size_mm(&self) -> (f64, f64) {
        self.engraver.output_size_mm()
    }

    /// Generate G-code
    ///
    /// # Errors
    /// The camtools engraver failed to generate the program.
    pub fn generate_gcode(&self) -> Result<String> {
        self.engraver.generate_gcode()
    }
}

/// `img` with any transparency composited onto a white background.
fn on_white(img: DynamicImage) -> DynamicImage {
    if !img.color().has_alpha() {
        return img;
    }
    let mut composed = img.to_rgba8();
    for pixel in composed.pixels_mut() {
        let alpha = f32::from(pixel[3]) / 255.0;
        for channel in 0..3 {
            pixel[channel] = (f32::from(pixel[channel]) * alpha + 255.0 * (1.0 - alpha)) as u8;
        }
        pixel[3] = 255;
    }
    DynamicImage::ImageRgba8(composed)
}
