//! Laser Image Engraving Tool
//!
//! Converts bitmap images to G-code for laser engraving using raster scanning.
//! Supports halftoning via pepecore, mirroring, rotation, grayscale power modulation,
//! bidirectional scanning, and various image formats.
//! Images are rendered from bottom to top to match device coordinate space where Y increases upward.
//! Move coordinates are written to hundredths of a mm: a laser does not resolve finer, and
//! the shorter lines lighten the stream of a large raster (vector G-code keeps thousandths).
//!
//! A clip ([`BitmapImageEngraver::with_clip`]) limits the burns to spans of each scan line,
//! cutting pixels where a span ends; the image is then engraved only inside a mask shape.
//!
//! Power polarity: dark pixels get more power (black = `max_power`, white = `min_power`), so
//! a photo engraves as a positive. [`ImageTransformations::invert`] engraves the light areas
//! instead (a negative).

use anyhow::{Context, Result};
use image::{DynamicImage, GrayImage};
use std::path::Path;

/// Image rotation angles
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RotationAngle {
    /// No rotation
    Degrees0,
    /// 90 degrees clockwise
    Degrees90,
    /// 180 degrees
    Degrees180,
    /// 270 degrees clockwise
    Degrees270,
}

/// Halftoning algorithm options
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HalftoneMethod {
    /// No halftoning (direct intensity mapping)
    None,
    /// Simple thresholding
    Threshold,
    /// Ordered dithering (Bayer 4x4)
    Bayer4x4,
    /// Error diffusion (Floyd-Steinberg)
    FloydSteinberg,
    /// Error diffusion (Atkinson)
    Atkinson,
}

impl HalftoneMethod {
    /// The method for a designer raster image's `dithering` name (`"none"`, `"threshold"`,
    /// `"floyd"`, `"atkinson"`, `"bayer"`); unknown names are treated as `None`.
    pub fn from_name(name: &str) -> Self {
        match name {
            "threshold" => Self::Threshold,
            "bayer" => Self::Bayer4x4,
            "floyd" => Self::FloydSteinberg,
            "atkinson" => Self::Atkinson,
            _ => Self::None,
        }
    }
}

/// Scan direction for laser engraving
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScanDirection {
    /// Horizontal scanning (left to right)
    Horizontal,
    /// Vertical scanning (top to bottom)
    Vertical,
}

/// Image transformation parameters
#[derive(Debug, Clone)]
pub struct ImageTransformations {
    /// Mirror image horizontally (flip around Y axis)
    pub mirror_x: bool,
    /// Mirror image vertically (flip around X axis)
    pub mirror_y: bool,
    /// Rotation angle
    pub rotation: RotationAngle,
    /// Halftoning method
    pub halftone: HalftoneMethod,
    /// Halftone dot size (cell size in pixels, typically 2-10)
    pub halftone_dot_size: usize,
    /// Halftone threshold (0-255, deprecated - kept for compatibility)
    pub halftone_threshold: u8,
    /// Engrave the light areas instead of the dark ones (photographic negative).
    ///
    /// When `false` (the default) dark pixels receive more laser power.
    pub invert: bool,
}

impl Default for ImageTransformations {
    fn default() -> Self {
        Self {
            mirror_x: false,
            mirror_y: false,
            rotation: RotationAngle::Degrees0,
            halftone: HalftoneMethod::None,
            halftone_dot_size: 4,
            halftone_threshold: 127,
            invert: false,
        }
    }
}

/// Laser engraving parameters
#[derive(Debug, Clone)]
pub struct EngravingParameters {
    /// Output width in millimeters
    pub width_mm: f64,
    /// Output height in millimeters (auto-calculated if None based on aspect ratio)
    pub height_mm: Option<f64>,
    /// Feed rate for engraving moves (mm/min)
    pub feed_rate: f64,
    /// Travel feed rate for rapid moves (mm/min)
    pub travel_rate: f64,
    /// Minimum laser power (0-100%)
    pub min_power: f32,
    /// Maximum laser power (0-100%)
    pub max_power: f32,
    /// Resolution in pixels per millimeter
    pub pixels_per_mm: f64,
    /// Scan direction
    pub scan_direction: ScanDirection,
    /// Use bidirectional scanning (faster but may reduce quality)
    pub bidirectional: bool,
    /// Line spacing multiplier (1.0 = normal, >1.0 = faster with lines)
    pub line_spacing: f64,
    /// Laser power scale (0-1000 for GRBL S parameter)
    pub power_scale: f32,
    /// Image transformations (halftoning, mirroring, rotation)
    pub transformations: ImageTransformations,
    /// X position of the image's lower-left corner in work coordinates (mm)
    pub offset_x: f64,
    /// Y position of the image's lower-left corner in work coordinates (mm)
    pub offset_y: f64,
    /// Number of axes on the target device (default 3).
    pub num_axes: u8,
    /// Home (`$H`) before engraving, keeping the G54 work offsets (default `false`).
    ///
    /// See [`crate::job_preamble`]. The engraver never moves Z, so the focus height set by
    /// the user is kept either way.
    pub home_before_job: bool,
    /// Laser-off run-up and run-out (mm) around every burn, in the scan direction (default 0).
    ///
    /// With a positive value each burn starts `overscan_mm` before its first pixel, so the
    /// machine is at feed rate when the laser fires, and runs out `overscan_mm` past its last
    /// pixel, both at S0. The run-up is not clamped: at an image origin of 0 it reaches
    /// X/Y `-overscan_mm` with the laser off. `0.0` emits no run-up or run-out.
    pub overscan_mm: f64,
}

impl Default for EngravingParameters {
    fn default() -> Self {
        Self {
            width_mm: 100.0,
            height_mm: None,
            feed_rate: 1000.0,
            travel_rate: 3000.0,
            min_power: 0.0,
            max_power: 100.0,
            pixels_per_mm: 10.0,
            scan_direction: ScanDirection::Horizontal,
            bidirectional: true,
            line_spacing: 1.0,
            power_scale: 1000.0,
            transformations: ImageTransformations::default(),
            offset_x: 10.0,
            offset_y: 10.0,
            num_axes: 3,
            home_before_job: false,
            overscan_mm: 0.0,
        }
    }
}

/// Axis layout of a raster line: which axis is scanned and the fixed coordinate of the other.
#[derive(Debug, Clone, Copy)]
enum ScanAxes {
    /// Scan along X at a fixed Y position (mm)
    X { y: f64 },
    /// Scan along Y at a fixed X position (mm)
    Y { x: f64 },
}

/// Where a scan line may burn: given the line's fixed work coordinate (Y of a horizontal
/// line, X of a vertical one, to hundredths of a mm), the `(start, end)` spans along the scan
/// axis in work coordinates (mm). Spans may come in any order; none means a dark line.
pub type ScanClip = Box<dyn Fn(f64) -> Vec<(f64, f64)>>;

/// One stretch of a scan line at constant power: entry and exit edge in the direction of
/// travel (image-relative mm) and the S value (0 = dark).
type Piece = (f64, f64, u32);

/// Laser engraving tool for bitmap images
pub struct BitmapImageEngraver {
    image: GrayImage,
    params: EngravingParameters,
    output_width: u32,
    output_height: u32,
    clip: Option<ScanClip>,
}

impl BitmapImageEngraver {
    /// Create a new laser engraver from an image file
    pub fn from_file<P: AsRef<Path>>(path: P, params: EngravingParameters) -> Result<Self> {
        let img = image::open(path.as_ref()).context("Failed to load image file")?;
        Self::from_image(img, params)
    }

    /// Create a new laser engraver from a DynamicImage
    pub fn from_image(img: DynamicImage, params: EngravingParameters) -> Result<Self> {
        let positive = |v: f64| v.is_finite() && v > 0.0;
        if !positive(params.width_mm) || params.height_mm.is_some_and(|h| !positive(h)) {
            anyhow::bail!("Output width and height must be positive");
        }
        if !positive(params.pixels_per_mm) {
            anyhow::bail!("Resolution (pixels per mm) must be positive");
        }
        if !positive(params.line_spacing) {
            anyhow::bail!("Line spacing must be positive");
        }
        if !params.overscan_mm.is_finite() || params.overscan_mm < 0.0 {
            anyhow::bail!("Overscan must be zero or positive");
        }
        if !positive(params.feed_rate) || !positive(params.travel_rate) {
            anyhow::bail!("Feed and travel rates must be positive");
        }
        if img.width() == 0 || img.height() == 0 {
            anyhow::bail!("Image is empty");
        }

        let mut gray = img.to_luma8();

        // Apply transformations: mirroring -> rotation -> inversion -> halftoning
        if params.transformations.mirror_x {
            image::imageops::flip_horizontal_in_place(&mut gray);
        }
        if params.transformations.mirror_y {
            image::imageops::flip_vertical_in_place(&mut gray);
        }

        if params.transformations.rotation != RotationAngle::Degrees0 {
            gray = Self::apply_rotation_image(gray, params.transformations.rotation);
        }

        // Calculate output dimensions
        let width = gray.width();
        let height = gray.height();
        let output_width = (params.width_mm * params.pixels_per_mm) as u32;
        // The aspect ratio is pixel maths and stays `f32`, as the page's size check computes it.
        let aspect_ratio = height as f32 / width as f32;
        let output_height = if let Some(h) = params.height_mm {
            (h * params.pixels_per_mm) as u32
        } else {
            (output_width as f32 * aspect_ratio) as u32
        };
        if output_width == 0 || output_height == 0 {
            anyhow::bail!(
                "Output resolution is too small ({}x{} pixels)",
                output_width,
                output_height
            );
        }

        // Resize image to output dimensions BEFORE halftoning
        // Use Lanczos3 for high quality downscaling/upscaling of continuous tone images
        gray = image::imageops::resize(
            &gray,
            output_width,
            output_height,
            image::imageops::FilterType::Lanczos3,
        );

        if params.transformations.invert {
            image::imageops::invert(&mut gray);
        }

        if params.transformations.halftone != HalftoneMethod::None {
            Self::apply_halftoning_image(
                &mut gray,
                params.transformations.halftone,
                params.transformations.halftone_threshold,
                params.transformations.halftone_dot_size,
            )?;
        }

        Ok(Self {
            image: gray,
            params,
            output_width,
            output_height,
            clip: None,
        })
    }

    /// Limits the burns to the spans `clip` gives for each scan line (see [`ScanClip`]).
    /// Span ends are rounded inward to hundredths of a mm, so a written coordinate never lies
    /// outside its span; run-ups and run-outs (laser off) may.
    ///
    /// # Arguments
    /// * `clip` - The burnable spans of each line.
    ///
    /// # Returns
    /// The engraver, clipped.
    pub fn with_clip(mut self, clip: ScanClip) -> Self {
        self.clip = Some(clip);
        self
    }

    /// Apply rotation to image
    pub fn apply_rotation_image(image: GrayImage, rotation: RotationAngle) -> GrayImage {
        match rotation {
            RotationAngle::Degrees0 => image,
            RotationAngle::Degrees90 => image::imageops::rotate90(&image),
            RotationAngle::Degrees180 => image::imageops::rotate180(&image),
            RotationAngle::Degrees270 => image::imageops::rotate270(&image),
        }
    }

    /// Apply halftoning
    fn apply_halftoning_image(
        image: &mut GrayImage,
        method: HalftoneMethod,
        threshold: u8,
        dot_size: usize,
    ) -> Result<()> {
        if dot_size > 1 {
            let width = image.width();
            let height = image.height();
            let new_width = std::cmp::max(1, width / dot_size as u32);
            let new_height = std::cmp::max(1, height / dot_size as u32);

            // Downscale
            let mut small = image::imageops::resize(
                image,
                new_width,
                new_height,
                image::imageops::FilterType::Lanczos3,
            );

            // Apply halftone to small image
            match method {
                HalftoneMethod::Threshold => Self::apply_threshold_image(&mut small, threshold)?,
                HalftoneMethod::Bayer4x4 => Self::apply_bayer_image(&mut small)?,
                HalftoneMethod::FloydSteinberg => Self::apply_floyd_steinberg_image(&mut small)?,
                HalftoneMethod::Atkinson => Self::apply_atkinson_image(&mut small)?,
                HalftoneMethod::None => {}
            }

            // Upscale back
            *image = image::imageops::resize(
                &small,
                width,
                height,
                image::imageops::FilterType::Nearest,
            );
            return Ok(());
        }

        match method {
            HalftoneMethod::Threshold => Self::apply_threshold_image(image, threshold),
            HalftoneMethod::Bayer4x4 => Self::apply_bayer_image(image),
            HalftoneMethod::FloydSteinberg => Self::apply_floyd_steinberg_image(image),
            HalftoneMethod::Atkinson => Self::apply_atkinson_image(image),
            HalftoneMethod::None => Ok(()),
        }
    }

    /// Apply simple thresholding
    fn apply_threshold_image(image: &mut GrayImage, threshold: u8) -> Result<()> {
        for pixel in image.pixels_mut() {
            *pixel = if pixel.0[0] >= threshold {
                image::Luma([255])
            } else {
                image::Luma([0])
            };
        }
        Ok(())
    }

    /// Apply Bayer 4x4 ordered dithering
    fn apply_bayer_image(image: &mut GrayImage) -> Result<()> {
        let width = image.width();
        let height = image.height();

        // Bayer 4x4 matrix
        let bayer_matrix = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

        for y in 0..height {
            for x in 0..width {
                let pixel = image.get_pixel_mut(x, y);
                let val = pixel.0[0];

                // Scale matrix value to 0-255 range
                let matrix_val = bayer_matrix[(y % 4) as usize][(x % 4) as usize];
                let threshold = (matrix_val as f32 * 16.0 + 8.0) as u8;

                *pixel = if val >= threshold {
                    image::Luma([255])
                } else {
                    image::Luma([0])
                };
            }
        }
        Ok(())
    }

    /// Apply Floyd-Steinberg error diffusion in floating-point arithmetic
    fn apply_floyd_steinberg_image(image: &mut GrayImage) -> Result<()> {
        let width = image.width();
        let height = image.height();

        // Work in f32 so the diffused error keeps its full precision
        let mut buffer: Vec<f32> = image.as_raw().iter().map(|&p| p as f32).collect();

        for y in 0..height {
            for x in 0..width {
                let idx = (y * width + x) as usize;
                let old_pixel = buffer[idx];

                // Choose pure black or white from the threshold
                let new_pixel = if old_pixel > 127.0 { 255.0 } else { 0.0 };

                buffer[idx] = new_pixel;
                let error = old_pixel - new_pixel;

                // Diffuse the error with the standard Floyd-Steinberg weights (f32)
                if x + 1 < width {
                    let n_idx = (y * width + (x + 1)) as usize;
                    buffer[n_idx] += error * (7.0 / 16.0);
                }
                if x > 0 && y + 1 < height {
                    let n_idx = ((y + 1) * width + (x - 1)) as usize;
                    buffer[n_idx] += error * (3.0 / 16.0);
                }
                if y + 1 < height {
                    let n_idx = ((y + 1) * width + x) as usize;
                    buffer[n_idx] += error * (5.0 / 16.0);
                }
                if x + 1 < width && y + 1 < height {
                    let n_idx = ((y + 1) * width + (x + 1)) as usize;
                    buffer[n_idx] += error * (1.0 / 16.0);
                }
            }
        }

        // Copy back into the image's u8 format, clamping the values
        for (i, &val) in buffer.iter().enumerate() {
            let x = (i as u32) % width;
            let y = (i as u32) / width;
            image.put_pixel(x, y, image::Luma([val.clamp(0.0, 255.0) as u8]));
        }
        Ok(())
    }

    /// Apply Atkinson error diffusion in floating-point arithmetic
    fn apply_atkinson_image(image: &mut GrayImage) -> Result<()> {
        let width = image.width();
        let height = image.height();

        let mut buffer: Vec<f32> = image.as_raw().iter().map(|&p| p as f32).collect();

        for y in 0..height {
            for x in 0..width {
                let idx = (y * width + x) as usize;
                let old_pixel = buffer[idx];
                let new_pixel = if old_pixel > 127.0 { 255.0 } else { 0.0 };

                buffer[idx] = new_pixel;
                let error = old_pixel - new_pixel;

                // Atkinson gives exactly 1/8 of the error to each of 6 fixed neighbours
                let neighbors = [(1, 0), (2, 0), (-1, 1), (0, 1), (1, 1), (0, 2)];

                for (dx, dy) in neighbors {
                    let nx = x as isize + dx;
                    let ny = y as isize + dy;

                    if nx >= 0 && nx < width as isize && ny >= 0 && ny < height as isize {
                        let n_idx = ny as usize * width as usize + nx as usize;
                        buffer[n_idx] += error * (1.0 / 8.0);
                    }
                }
            }
        }

        for (i, &val) in buffer.iter().enumerate() {
            let x = (i as u32) % width;
            let y = (i as u32) / width;
            image.put_pixel(x, y, image::Luma([val.clamp(0.0, 255.0) as u8]));
        }
        Ok(())
    }

    /// Get the output dimensions in millimeters
    pub fn output_size_mm(&self) -> (f64, f64) {
        (
            self.output_width as f64 / self.params.pixels_per_mm,
            self.output_height as f64 / self.params.pixels_per_mm,
        )
    }

    /// Estimate engraving time in seconds
    pub fn estimate_time(&self) -> f64 {
        let (width_mm, height_mm) = self.output_size_mm();
        let line_spacing = 1.0 / self.params.pixels_per_mm * self.params.line_spacing;
        let num_lines = (height_mm / line_spacing) as u32;

        let engrave_time = (width_mm * num_lines as f64) / self.params.feed_rate * 60.0;
        let travel_time = if self.params.bidirectional {
            (height_mm / self.params.travel_rate) * 60.0
        } else {
            (width_mm * num_lines as f64) / self.params.travel_rate * 60.0
        };

        engrave_time + travel_time
    }

    /// Generate G-code for laser engraving
    pub fn generate_gcode(&self) -> Result<String> {
        self.generate_gcode_with_progress(|_| {})
    }

    /// Generate G-code for laser engraving with progress callback
    pub fn generate_gcode_with_progress<F>(&self, mut progress_callback: F) -> Result<String>
    where
        F: FnMut(f32),
    {
        let mut gcode = String::new();
        gcode.push_str("; Laser Image Engraving G-code\n");
        gcode.push_str(&format!(
            "; Generated: {}\n",
            chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC")
        ));
        let (width_mm, height_mm) = self.output_size_mm();
        gcode.push_str(&format!(
            "; Image size: {:.2}mm x {:.2}mm\n",
            width_mm, height_mm
        ));
        gcode.push_str(&format!(
            "; Resolution: {:.1} pixels/mm\n",
            self.params.pixels_per_mm
        ));
        gcode.push_str(&format!(
            "; Feed rate: {:.0} mm/min\n",
            self.params.feed_rate
        ));
        gcode.push_str(&format!(
            "; Power range: {:.0}%-{:.0}%\n",
            self.params.min_power, self.params.max_power
        ));
        gcode.push_str(&format!(
            "; Estimated time: {:.1} minutes\n",
            self.estimate_time() / 60.0
        ));
        gcode.push_str(";\n");

        crate::job_preamble::push_modal_header(&mut gcode, true);
        gcode.push('\n');

        // The engraver never moves Z: the user's focus height is kept, so homing cannot lead
        // to a Z move above the homed position.
        crate::job_preamble::push_work_setup(&mut gcode, self.params.home_before_job);
        gcode.push_str(&format!(
            "; Image origin (lower-left) at X{:.2} Y{:.2}\n",
            self.params.offset_x, self.params.offset_y
        ));
        gcode.push('\n');

        // Image is already resized in from_image
        progress_callback(0.1);

        let line_spacing = 1.0 / self.params.pixels_per_mm * self.params.line_spacing;
        let pixel_width = 1.0 / self.params.pixels_per_mm;

        self.generate_scan_with_progress(
            &mut gcode,
            &self.image,
            pixel_width,
            line_spacing,
            &mut progress_callback,
        )?;

        progress_callback(0.9);

        gcode.push_str("\n; End of engraving\n");
        gcode.push_str("M5 ; Laser off\n");
        gcode.push('\n');

        gcode.push_str(&format!(
            "G0 X{:.2} Y{:.2} ; Return to work origin offset\n",
            self.params.offset_x, self.params.offset_y
        ));

        progress_callback(1.0);

        Ok(gcode)
    }

    /// Number of scan lines and the pixel step between them for `pixel_count` pixels.
    ///
    /// `line_spacing` is a multiplier of the pixel pitch, so lines are sampled every
    /// `line_spacing` pixels rather than stretching the image.
    fn scan_line_layout(&self, pixel_count: u32) -> (u32, f64) {
        let step_px = self.params.line_spacing.max(f64::EPSILON);
        let lines = ((pixel_count as f64 / step_px).ceil() as u32).clamp(1, pixel_count.max(1));
        (lines, step_px)
    }

    /// Emit every raster line of `image` along the configured scan direction.
    ///
    /// Horizontal lines run along X from the bottom row up; vertical lines run along Y from
    /// the left column. A line moves only to its own burns: a blank line emits nothing, and
    /// the head never runs out to the image edge before its first burn. The laser stays in
    /// `M4` between burns (rapids and `S0` moves leave it dark), because a GRBL spindle-state
    /// change (`M4`/`M5`) empties the planner and stops the motion.
    fn generate_scan_with_progress<F>(
        &self,
        gcode: &mut String,
        image: &GrayImage,
        pixel_width: f64,
        line_spacing: f64,
        progress_callback: &mut F,
    ) -> Result<()>
    where
        F: FnMut(f32),
    {
        let height = image.height();
        let width = image.width();
        let direction = self.params.scan_direction;
        // Pixels across the lines: one line per sampled row/column.
        let across_px = match direction {
            ScanDirection::Horizontal => height,
            ScanDirection::Vertical => width,
        };
        let (num_lines, step_px) = self.scan_line_layout(across_px);
        let mut forward = true;

        for line in 0..num_lines {
            if line % 10 == 0 || line == num_lines - 1 {
                let progress = 0.1 + (line as f32 / num_lines as f32) * 0.8;
                progress_callback(progress);
            }

            let sampled_px = ((line as f64 * step_px) as u32).min(across_px - 1);
            let across_pos = line as f64 * line_spacing;
            let (powers, axes): (Vec<u32>, ScanAxes) = match direction {
                ScanDirection::Horizontal => {
                    // Rows are rendered from bottom to top.
                    let y = height - 1 - sampled_px;
                    let powers = (0..width)
                        .map(|x| self.pixel_power(image.get_pixel(x, y).0[0]))
                        .collect();
                    let axes = ScanAxes::X {
                        y: across_pos + self.params.offset_y,
                    };
                    (powers, axes)
                }
                ScanDirection::Vertical => {
                    // Pixel k along the line counts from the bottom of the image (device Y up).
                    let x = sampled_px;
                    let powers = (0..height)
                        .map(|k| self.pixel_power(image.get_pixel(x, height - 1 - k).0[0]))
                        .collect();
                    let axes = ScanAxes::Y {
                        x: across_pos + self.params.offset_x,
                    };
                    (powers, axes)
                }
            };
            let pieces = self.line_pieces(&powers, axes, pixel_width, forward);
            self.scan_line(gcode, &pieces, axes, forward);

            // Alternate direction if it is bidirectional
            if self.params.bidirectional {
                forward = !forward;
            }
        }

        Ok(())
    }

    /// The stretches of one raster line in the direction of travel.
    ///
    /// `powers[k]` is the S value of pixel `k` along the scan axis (pixel `k` spans
    /// `[k, k + 1) * pixel_width`). When `forward` is false the line runs from the last pixel
    /// back to the first. Without a clip each pixel is one stretch, so burns end on pixel
    /// edges: single-pixel runs still burn a full pixel and reverse passes cover the same
    /// area as forward passes. With a clip a pixel is cut where a span ends, the part
    /// outside every span dark.
    fn line_pieces(
        &self,
        powers: &[u32],
        axes: ScanAxes,
        pixel_width: f64,
        forward: bool,
    ) -> Vec<Piece> {
        let pixel = |k: usize| (k as f64 * pixel_width, (k + 1) as f64 * pixel_width);
        let mut pieces: Vec<Piece> = match &self.clip {
            None => powers
                .iter()
                .enumerate()
                .map(|(k, &power)| {
                    let (lo, hi) = pixel(k);
                    (lo, hi, power)
                })
                .collect(),
            Some(clip) => {
                let (across, offset) = match axes {
                    ScanAxes::X { y } => (y, self.params.offset_x),
                    ScanAxes::Y { x } => (x, self.params.offset_y),
                };
                let mut spans: Vec<(f64, f64)> = clip((across * 100.0).round() / 100.0)
                    .into_iter()
                    .map(|(a, b)| {
                        let (a, b) = (a.min(b), a.max(b));
                        let start = (a * 100.0).ceil() / 100.0 - offset;
                        let end = (b * 100.0).floor() / 100.0 - offset;
                        (start, end)
                    })
                    .filter(|(start, end)| end > start)
                    .collect();
                spans.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut pieces = Vec::new();
                for (k, &power) in powers.iter().enumerate() {
                    let (lo, hi) = pixel(k);
                    let mut cursor = lo;
                    for &(start, end) in &spans {
                        let (from, to) = (start.max(lo), end.min(hi));
                        if to <= from {
                            continue;
                        }
                        if from > cursor {
                            pieces.push((cursor, from, 0));
                        }
                        pieces.push((from, to, power));
                        cursor = to;
                    }
                    if cursor < hi {
                        pieces.push((cursor, hi, 0));
                    }
                }
                pieces
            }
        };
        if !forward {
            pieces.reverse();
            for piece in &mut pieces {
                *piece = (piece.1, piece.0, piece.2);
            }
        }
        pieces
    }

    /// Emit the burn segments for one raster line from its stretches in the direction of
    /// travel ([`Self::line_pieces`]); neighbouring stretches of one power join.
    ///
    /// With overscan, a blank gap no longer than the run-out plus the next run-up (twice
    /// [`EngravingParameters::overscan_mm`]) is crossed at feed with the laser dark (`S0`):
    /// running out past the burn and then rapiding to the next run-up would move the head
    /// back against the direction of travel.
    fn scan_line(&self, gcode: &mut String, pieces: &[Piece], axes: ScanAxes, forward: bool) {
        let mut in_burn = false;
        let mut first_segment_of_burst = true;
        let mut current_power = 0u32;
        let mut segment_start = 0.0f64;
        let mut segment_end = 0.0f64;
        // The end of the last burn while the line is in a blank gap after it.
        let mut gap_from: Option<f64> = None;
        let bridge = 2.0 * self.params.overscan_mm;

        for &(entry, exit, power_value) in pieces {
            if power_value > 0 {
                if !in_burn {
                    in_burn = true;
                    first_segment_of_burst = true;
                    current_power = power_value;
                    segment_start = entry;
                    if let Some(end) = gap_from.take() {
                        if self.params.overscan_mm > 0.0 && (entry - end).abs() <= bridge {
                            // Cross the gap dark at feed and keep going.
                            self.emit_dark_feed(gcode, entry, axes);
                            first_segment_of_burst = false;
                        } else {
                            self.emit_runout(gcode, end, axes, forward);
                        }
                    }
                } else if power_value != current_power {
                    self.emit_segment(
                        gcode,
                        segment_start,
                        segment_end,
                        axes,
                        current_power,
                        first_segment_of_burst,
                    );
                    first_segment_of_burst = false;
                    current_power = power_value;
                    segment_start = entry;
                }
                segment_end = exit;
            } else if in_burn {
                self.emit_segment(
                    gcode,
                    segment_start,
                    segment_end,
                    axes,
                    current_power,
                    first_segment_of_burst,
                );
                gap_from = Some(segment_end);
                in_burn = false;
            }
        }

        if in_burn {
            self.emit_segment(
                gcode,
                segment_start,
                segment_end,
                axes,
                current_power,
                first_segment_of_burst,
            );
            gap_from = Some(segment_end);
        }
        if let Some(end) = gap_from {
            self.emit_runout(gcode, end, axes, forward);
        }
    }

    /// Emit a laser-off feed move to `to` (image-relative) along the scan axis.
    fn emit_dark_feed(&self, gcode: &mut String, to: f64, axes: ScanAxes) {
        let (scan_axis, scan_offset) = match axes {
            ScanAxes::X { .. } => ('X', self.params.offset_x),
            ScanAxes::Y { .. } => ('Y', self.params.offset_y),
        };
        gcode.push_str(&format!("G1 {}{:.2} S0\n", scan_axis, to + scan_offset));
    }

    /// Emit the laser-off run-out of [`EngravingParameters::overscan_mm`] past `end`
    /// (image-relative) in the direction of travel; nothing when the overscan is 0.
    fn emit_runout(&self, gcode: &mut String, end: f64, axes: ScanAxes, forward: bool) {
        let overscan = self.params.overscan_mm;
        if overscan <= 0.0 {
            return;
        }
        let (scan_axis, scan_offset) = match axes {
            ScanAxes::X { .. } => ('X', self.params.offset_x),
            ScanAxes::Y { .. } => ('Y', self.params.offset_y),
        };
        let sign = if forward { 1.0 } else { -1.0 };
        gcode.push_str(&format!(
            "G1 {}{:.2} S0\n",
            scan_axis,
            end + scan_offset + sign * overscan
        ));
    }

    /// Emit one constant-power burn segment from `start` to `end` along the scan axis.
    fn emit_segment(
        &self,
        gcode: &mut String,
        start: f64,
        end: f64,
        axes: ScanAxes,
        power: u32,
        is_new_segment: bool,
    ) {
        // `start`/`end` are image-relative; shift them into work coordinates.
        let (scan_axis, scan_offset) = match axes {
            ScanAxes::X { .. } => ('X', self.params.offset_x),
            ScanAxes::Y { .. } => ('Y', self.params.offset_y),
        };
        let start = start + scan_offset;
        let end = end + scan_offset;

        if is_new_segment {
            // Rapid positioning with the laser at zero power, `overscan_mm` before the burn.
            let overscan = self.params.overscan_mm;
            let sign = if end >= start { 1.0 } else { -1.0 };
            let entry = start - sign * overscan;
            match axes {
                ScanAxes::X { y } => {
                    gcode.push_str(&format!("G0 X{:.2} Y{:.2} S0\n", entry, y));
                }
                ScanAxes::Y { x } => {
                    gcode.push_str(&format!("G0 X{:.2} Y{:.2} S0\n", x, entry));
                }
            }
            if overscan > 0.0 {
                // Laser-off run-up at feed rate, then the burn.
                gcode.push_str(&format!(
                    "G1 {}{:.2} S0 F{:.0} M4\n",
                    scan_axis, start, self.params.feed_rate
                ));
                gcode.push_str(&format!("G1 {}{:.2} S{}\n", scan_axis, end, power));
            } else {
                gcode.push_str(&format!(
                    "G1 {}{:.2} S{} F{:.0} M4\n",
                    scan_axis, end, power, self.params.feed_rate
                ));
            }
        } else {
            // Continuation of the burst at a new power level
            gcode.push_str(&format!("G1 {}{:.2} S{}\n", scan_axis, end, power));
        }
    }

    /// Convert a pixel intensity to a quantized S value (0 = laser off).
    fn pixel_power(&self, intensity: u8) -> u32 {
        let power = self.intensity_to_power(intensity);
        let mut power_value = (power * self.params.power_scale / 100.0).round().max(0.0) as u32;

        // Threshold filter
        if power_value < 5 {
            power_value = 0;
        }

        // Power rounding to "flatten" similar colors and reduce command churn
        if power_value > 0 {
            let step = 5;
            power_value = (power_value / step) * step;
        }

        power_value.min(self.params.power_scale.max(0.0).round() as u32)
    }

    /// Convert pixel intensity to laser power.
    ///
    /// Dark pixels burn: intensity 0 (black) maps to `max_power` and 255 (white) to
    /// `min_power`. Inversion, when requested, has already been applied to the image.
    fn intensity_to_power(&self, intensity: u8) -> f32 {
        let darkness = 1.0 - intensity as f32 / 255.0;

        let gamma = 0.7;
        let corrected = darkness.powf(gamma);

        self.params.min_power + (corrected * (self.params.max_power - self.params.min_power))
    }
}
