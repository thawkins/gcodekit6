//! G-code generation from toolpaths.

use super::toolpath::{Toolpath, ToolpathSegment, ToolpathSegmentType};
use crate::geometry::point_segment_distance;
use crate::model::Point;

/// Machine limits for verification
#[derive(Debug, Clone)]
pub struct MachineLimits {
    pub x_min: f64,
    pub x_max: f64,
    pub y_min: f64,
    pub y_max: f64,
}

/// G-code generator for converting toolpaths to G-code commands.
pub struct ToolpathToGcode {
    /// Safe Z height for rapid moves between shapes
    pub safe_z: f64,
    line_numbers_enabled: bool,
    /// Number of axes on the target device (default 3).
    pub num_axes: u8,
    /// Laser Mode 2D (without Z axis)
    pub is_laser_2d: bool,
    /// Minimum distance between points for laser mode (mm)
    pub min_point_distance: f64,
    /// Maximum distance (mm) a merged laser segment may deviate from the
    /// source points it replaces (see [`Self::optimize_toolpath_for_laser`])
    pub curve_simplification_tolerance: f64,
    /// Machine Limits
    pub machine_limits: Option<MachineLimits>,
    /// Keep Z continuous between passes when possible (same XY rapid).
    pub continuous_z_between_passes: bool,
    /// Lowest Z (mm) the tool may reach, e.g. the bottom of the configured stock.
    /// `None` disables the Z check in [`Self::has_boundary_violation`].
    pub z_min_limit: Option<f64>,
}

/// Modal state carried across the segments of one
/// [`ToolpathToGcode::generate_body_continuing`] call.
struct BodyState {
    gcode: String,
    line_number: u32,
    current_z: f64,
    laser_on: bool,
    /// Laser power (S) currently in effect; re-emitted whenever a segment's power differs.
    laser_power: Option<u32>,
    last_feed_rate: Option<f64>,
    /// Reference point of the laser point filter.
    last_point: Option<(f64, f64)>,
    /// Whether the next linear move must restate `G01`.
    line_g01: bool,
    initial_safe_z_emitted: bool,
    current_xy: Option<(f64, f64)>,
    has_z: bool,
    cnc_speed: Option<u32>,
}

impl ToolpathToGcode {
    /// Creates a new G-code generator emitting millimetres (`G21`) with the
    /// given safe Z height.
    pub fn new(safe_z: f64) -> Self {
        Self {
            safe_z,
            line_numbers_enabled: false,
            num_axes: 3,
            is_laser_2d: false,
            min_point_distance: 0.1,
            curve_simplification_tolerance: 0.05,
            machine_limits: None,
            continuous_z_between_passes: false,
            z_min_limit: None,
        }
    }

    /// Creates a new G-code generator with line numbers enabled.
    pub fn with_line_numbers(safe_z: f64, enabled: bool) -> Self {
        let mut generator = Self::new(safe_z);
        generator.line_numbers_enabled = enabled;
        generator
    }

    /// Activate 2D laser mode
    pub fn with_laser_2d(mut self) -> Self {
        self.is_laser_2d = true;
        self
    }

    /// Set minimum distance between points for laser filtering
    pub fn with_min_point_distance(mut self, distance: f64) -> Self {
        self.min_point_distance = distance;
        self
    }

    /// Set tolerance for curve simplification (higher = more simplification)
    /// Recommended values: 0.05 (minimal), 0.10 (light), 0.15 (medium), 0.25 (aggressive)
    pub fn with_curve_tolerance(mut self, tolerance: f64) -> Self {
        self.curve_simplification_tolerance = tolerance;
        self
    }

    /// Enable/disable continuous Z between passes in CNC mode.
    pub fn with_continuous_z_between_passes(mut self, enabled: bool) -> Self {
        self.continuous_z_between_passes = enabled;
        self
    }

    /// Generates G-code from a toolpath (standard version)
    pub fn generate(&self, toolpath: &Toolpath) -> String {
        let mut gcode = String::new();

        let spindle_speed = toolpath
            .segments
            .first()
            .map(|s| s.spindle_speed)
            .unwrap_or(1000);
        let feed_rate = toolpath
            .segments
            .first()
            .map(|s| s.feed_rate)
            .unwrap_or(100.0);

        gcode.push_str(&self.generate_header(
            spindle_speed,
            feed_rate,
            toolpath.tool_diameter,
            toolpath.depth,
            toolpath.total_length(),
        ));
        gcode.push_str(&self.generate_body(toolpath, 10));
        gcode.push_str(&self.generate_footer());

        gcode
    }

    /// Optimizes a whole toolpath for the laser (merges collinear moves and simplifies curves)
    pub fn optimize_toolpath_for_laser(&self, toolpath: &Toolpath) -> Toolpath {
        if toolpath.segments.is_empty() {
            return toolpath.clone();
        }

        let mut optimized = Toolpath::new(toolpath.tool_diameter, toolpath.depth);

        let mut last_point: Option<Point> = None;
        let mut pending_segment: Option<ToolpathSegment> = None;
        // Source points merged into the pending segment (its interior vertices),
        // checked against the chord of every further merge.
        let mut merged_points: Vec<Point> = Vec::new();

        for (index, segment) in toolpath.segments.iter().enumerate() {
            match segment.segment_type {
                ToolpathSegmentType::RapidMove => {
                    // Flush any pending segment
                    if let Some(pending) = pending_segment.take() {
                        optimized.segments.push(pending);
                    }
                    // Preserve RapidMove
                    optimized.segments.push(segment.clone());
                    last_point = Some(segment.end);
                }

                ToolpathSegmentType::LinearMove => {
                    // Filter: skip points that are too close, but never the last point
                    // of a run of linear moves (it closes the contour or meets an arc).
                    let ends_run = toolpath
                        .segments
                        .get(index + 1)
                        .is_none_or(|next| next.segment_type != ToolpathSegmentType::LinearMove);
                    if let Some(last) = last_point
                        && !ends_run
                        && last.distance_to(&segment.end) < self.min_point_distance
                    {
                        continue;
                    }

                    // Try to merge with previous collinear segment
                    if let Some(prev) = &mut pending_segment {
                        if prev.segment_type == ToolpathSegmentType::LinearMove
                            && prev.spindle_speed == segment.spindle_speed
                            && (prev.feed_rate - segment.feed_rate).abs() <= 1e-9
                        {
                            let dir1 = (prev.end.x - prev.start.x, prev.end.y - prev.start.y);
                            let dir2 = (segment.end.x - prev.end.x, segment.end.y - prev.end.y);
                            let len1 = (dir1.0 * dir1.0 + dir1.1 * dir1.1).sqrt();
                            let len2 = (dir2.0 * dir2.0 + dir2.1 * dir2.1).sqrt();

                            if len1 > 0.01 && len2 > 0.01 {
                                let dot = (dir1.0 * dir2.0 + dir1.1 * dir2.1) / (len1 * len2);
                                // The merged chord must stay within the curve tolerance of
                                // every source point it replaces.
                                let within_tolerance =
                                    merged_points.iter().chain([&prev.end]).all(|p| {
                                        point_segment_distance(p, &prev.start, &segment.end, 0.0)
                                            <= self.curve_simplification_tolerance
                                    });
                                if dot > 0.996 && within_tolerance {
                                    merged_points.push(prev.end);
                                    prev.end = segment.end;
                                    last_point = Some(segment.end);
                                    continue;
                                }
                            }
                            optimized.segments.push(prev.clone());
                        } else {
                            optimized.segments.push(prev.clone());
                        }
                    }
                    // Start from the last kept point so skipped points leave no gap.
                    let mut next = segment.clone();
                    if let Some(last) = last_point {
                        next.start = last;
                    }
                    pending_segment = Some(next);
                    merged_points.clear();
                    last_point = Some(segment.end);
                }

                ToolpathSegmentType::ArcCW | ToolpathSegmentType::ArcCCW => {
                    if let Some(pending) = pending_segment.take() {
                        optimized.segments.push(pending);
                    }
                    optimized.segments.push(segment.clone());
                    last_point = Some(segment.end);
                }
            }
        }

        if let Some(pending) = pending_segment {
            optimized.segments.push(pending);
        }

        optimized
    }

    /// Generates the G-code header.
    ///
    /// `depth` is the deepest Z the program cuts to; it is printed as
    /// `; Final Z` (per-shape headers give each cut depth).
    ///
    /// In CNC mode the header ends by starting the spindle clockwise at
    /// `spindle_speed` (`M3 S<rpm>`); laser output leaves the laser off and
    /// switches it on per cut instead.
    pub fn generate_header(
        &self,
        spindle_speed: u32,
        _feed_rate: f64,
        tool_diameter: f64,
        depth: f64,
        _total_length: f64,
    ) -> String {
        let mut gcode = String::new();

        // NOTE: These lines are removed as they do not provide meaningful information;
        //they fail to account for the varying speeds of objects
        //or the rapid movements occurring between them.

        if self.is_laser_2d {
            gcode.push_str("; Generated Laser G-code from Designer tool\n");
        //            gcode.push_str(&format!("; Feed rate: {:.0} mm/min\n", feed_rate));
        //            gcode.push_str(&format!("; Laser power (S): {}\n", spindle_speed));
        } else {
            gcode.push_str("; Generated G-code from Designer tool\n");
            // The designer's CNC workflow zeroes Z on the stock bottom (cuts start at the
            // stock thickness). Record it so viewers/simulators use the right origin.
            gcode.push_str("; Stock Z0: bottom\n");
            gcode.push_str(&format!("; Tool diameter: {:.2}mm\n", tool_diameter));
            gcode.push_str(&format!("; Final Z: {:.3}mm\n", depth));
            //            gcode.push_str(&format!("; Feed rate: {:.0} mm/min\n", feed_rate));
            //            gcode.push_str(&format!("; Spindle speed: {} RPM / Power\n", spindle_speed));
        }
        //        gcode.push_str(&format!("; Total path length: {:.2}mm\n", total_length));

        gcode.push('\n');

        // Setup
        gcode.push_str("G90         ; Absolute positioning\n");
        gcode.push_str("G21         ; Millimeter units\n");
        gcode.push_str("G17         ; XY plane\n");
        if self.is_laser_2d {
            gcode.push_str("M5          ; Laser OFF ->\n");
        } else {
            gcode.push_str(&format!("M3 S{}     ; Spindle ON (CW)\n", spindle_speed));
        }

        gcode
    }

    /// Formats a coordinate to 3 decimals (micrometres). Two decimals are not
    /// enough for arcs: GRBL rejects an arc whose start and end radii differ
    /// by more than 0.005 mm (error:33), and 0.01 mm rounding of X, Y, I and J
    /// together can exceed that on small radii.
    fn fmt_coord(&self, value: f64) -> String {
        format!("{:.3}", value)
    }

    /// Rounds a value the way [`Self::fmt_coord`] prints it, so arc centre
    /// offsets can be taken from the position the controller actually has.
    fn round_coord(value: f64) -> f64 {
        (value * 1000.0).round() / 1000.0
    }

    /// Helper that returns the line prefix
    fn get_line_prefix(&self, line_number: u32) -> String {
        if self.line_numbers_enabled {
            format!("N{} ", line_number)
        } else {
            String::new()
        }
    }

    /// Generates the G-code body (moves) for a toolpath.
    pub fn generate_body(&self, toolpath: &Toolpath, start_line_number: u32) -> String {
        self.generate_body_continuing(toolpath, start_line_number, self.safe_z)
            .0
    }

    /// Generates the G-code body continuing from a given Z position.
    /// Returns (gcode_string, final_z_position) to allow chaining toolpaths without unnecessary retracts.
    pub fn generate_body_continuing(
        &self,
        toolpath: &Toolpath,
        start_line_number: u32,
        initial_z: f64,
    ) -> (String, f64) {
        let mut st = BodyState {
            gcode: String::new(),
            line_number: start_line_number,
            current_z: initial_z,
            laser_on: false,
            laser_power: None,
            last_feed_rate: None,
            last_point: None,
            line_g01: true,
            initial_safe_z_emitted: false,
            current_xy: None,
            has_z: self.num_axes >= 3 && !self.is_laser_2d,
            // CNC spindle speed in effect: the header (or the caller) started the
            // spindle at the first segment's speed; a later change gets an `S`.
            cnc_speed: toolpath.segments.first().map(|s| s.spindle_speed),
        };

        for (index, segment) in toolpath.segments.iter().enumerate() {
            if !self.is_laser_2d
                && segment.segment_type != ToolpathSegmentType::RapidMove
                && st.cnc_speed != Some(segment.spindle_speed)
            {
                st.gcode.push_str(&format!(
                    "S{}        ; Spindle speed\n",
                    segment.spindle_speed
                ));
                st.cnc_speed = Some(segment.spindle_speed);
            }
            match segment.segment_type {
                ToolpathSegmentType::RapidMove => self.emit_rapid(&mut st, segment),
                ToolpathSegmentType::LinearMove => {
                    self.emit_linear(&mut st, toolpath, index, segment)
                }
                ToolpathSegmentType::ArcCW | ToolpathSegmentType::ArcCCW => {
                    self.emit_arc(&mut st, toolpath, segment)
                }
            }
        }

        // Turn off laser at the end of the toolpath if it was on
        if self.is_laser_2d && st.laser_on {
            let line_prefix = self.get_line_prefix(st.line_number);
            st.gcode
                .push_str(&format!("{}M5          ; Laser OFF\n", line_prefix));
        }

        (st.gcode, st.current_z)
    }

    /// Body phase for a rapid move: laser off, safe-Z retract when needed,
    /// then the `G00` XY move.
    fn emit_rapid(&self, st: &mut BodyState, segment: &ToolpathSegment) {
        // Always turn off the laser before rapid movement
        if self.is_laser_2d && st.laser_on {
            let line_prefix = self.get_line_prefix(st.line_number);
            st.gcode
                .push_str(&format!("{}M5          ; Laser OFF\n", line_prefix));
            st.laser_on = false;
            st.line_number += 10;
        }

        let same_xy = st.current_xy.is_some_and(|(x, y)| {
            (x - segment.end.x).abs() <= 0.001 && (y - segment.end.y).abs() <= 0.001
        });

        // In CNC mode emit safe-Z before first XY rapid. For next rapids,
        // keep Z continuous only when explicitly enabled and XY does not change.
        let should_retract = st.has_z
            && (!st.initial_safe_z_emitted
                || (!self.continuous_z_between_passes || !same_xy)
                    && (st.current_z - self.safe_z).abs() > 0.01);

        if should_retract {
            let line_prefix = self.get_line_prefix(st.line_number);
            st.gcode.push_str(&format!(
                "{}G00 Z{}   ; Retract to safe Z\n",
                line_prefix,
                self.fmt_coord(self.safe_z)
            ));
            st.current_z = self.safe_z;
            st.initial_safe_z_emitted = true;
            st.line_number += 10;
        }

        let line_prefix = self.get_line_prefix(st.line_number);
        st.gcode.push_str(&format!(
            "{}G00 X{} Y{}   ; Rapid move\n",
            line_prefix,
            self.fmt_coord(segment.end.x),
            self.fmt_coord(segment.end.y)
        ));

        st.line_g01 = true;
        st.last_point = None;
        st.current_xy = Some((segment.end.x, segment.end.y));
        st.line_number += 10;
    }

    /// Body phase shared by linear and arc moves: plunges to the segment's
    /// start Z (or the toolpath depth) when the tool is not already there,
    /// and returns the Z the move itself should end at.
    fn emit_start_plunge(
        &self,
        st: &mut BodyState,
        toolpath: &Toolpath,
        segment: &ToolpathSegment,
    ) -> f64 {
        if st.has_z {
            let plunge_to = match segment.start_z {
                Some(sz) => Some(sz).filter(|sz| (st.current_z - sz).abs() > 0.01),
                None => Some(toolpath.depth).filter(|depth| {
                    segment.z_depth.is_none() && (st.current_z - depth).abs() > 0.01
                }),
            };
            if let Some(z) = plunge_to {
                let line_prefix = self.get_line_prefix(st.line_number);
                st.gcode.push_str(&format!(
                    "{}G01 Z{} F{:.0}\n",
                    line_prefix,
                    self.fmt_coord(z),
                    segment.feed_rate
                ));
                st.line_number += 10;
                st.current_z = z;
            }
        }
        segment.z_depth.unwrap_or(if segment.start_z.is_some() {
            st.current_z
        } else {
            toolpath.depth
        })
    }

    /// The ` F..` word for `feed_rate`, or nothing when that feed is already
    /// in effect.
    fn feed_rate_word(st: &mut BodyState, feed_rate: f64) -> String {
        if st
            .last_feed_rate
            .is_none_or(|fr| (fr - feed_rate).abs() > 0.1)
        {
            st.last_feed_rate = Some(feed_rate);
            format!(" F{:.0}", feed_rate)
        } else {
            String::new()
        }
    }

    /// Body phase for a linear move: Z plunge, the laser point filter and
    /// power, then the (modal) `G01` line.
    fn emit_linear(
        &self,
        st: &mut BodyState,
        toolpath: &Toolpath,
        index: usize,
        segment: &ToolpathSegment,
    ) {
        let target_z = self.emit_start_plunge(st, toolpath, segment);

        // Laser filtering: skip points that are too close, but never the
        // last point of a run of linear moves.
        if self.is_laser_2d {
            let ends_run = toolpath
                .segments
                .get(index + 1)
                .is_none_or(|next| next.segment_type != ToolpathSegmentType::LinearMove);
            if let Some((last_x, last_y)) = st.last_point
                && !ends_run
            {
                let dx = segment.end.x - last_x;
                let dy = segment.end.y - last_y;
                let dist_sq = dx * dx + dy * dy;

                if dist_sq < self.min_point_distance * self.min_point_distance {
                    return;
                }
            }
            st.last_point = Some((segment.end.x, segment.end.y));
        }

        if self.is_laser_2d {
            let was_on = st.laser_on;
            self.emit_laser_power(
                &mut st.gcode,
                &mut st.line_number,
                &mut st.laser_on,
                &mut st.laser_power,
                segment.spindle_speed,
            );
            if !was_on {
                st.line_g01 = true;
            }
        }

        // Determine whether to write "G01" or nothing.
        let cmd = if st.line_g01 {
            st.line_g01 = false; // Marked it as used
            "G01 "
        } else {
            ""
        };

        // Only send feed rate if it changed
        let feed_rate_cmd = Self::feed_rate_word(st, segment.feed_rate);

        let coords = if st.has_z && (target_z - st.current_z).abs() > 0.001 {
            st.current_z = target_z;
            format!(
                "X{} Y{} Z{}",
                self.fmt_coord(segment.end.x),
                self.fmt_coord(segment.end.y),
                self.fmt_coord(target_z)
            )
        } else {
            format!(
                "X{} Y{}",
                self.fmt_coord(segment.end.x),
                self.fmt_coord(segment.end.y)
            )
        };

        st.gcode.push_str(&format!(
            "{}{}{}{}\n",
            self.get_line_prefix(st.line_number),
            cmd,
            coords,
            feed_rate_cmd
        ));

        st.current_xy = Some((segment.end.x, segment.end.y));

        st.line_number += 10;
    }

    /// Body phase for an arc: Z plunge and laser power, then `G02`/`G03`, or
    /// a `G01` to the end point when the arc is tiny or has no centre.
    fn emit_arc(&self, st: &mut BodyState, toolpath: &Toolpath, segment: &ToolpathSegment) {
        let target_z = self.emit_start_plunge(st, toolpath, segment);

        if self.is_laser_2d {
            self.emit_laser_power(
                &mut st.gcode,
                &mut st.line_number,
                &mut st.laser_on,
                &mut st.laser_power,
                segment.spindle_speed,
            );
        }

        let line_prefix = self.get_line_prefix(st.line_number);

        let min_radius_mm = 0.25; // smallest arc radius emitted as an arc

        // A tiny arc, or one without a centre, is cut as a straight line.
        let is_small_arc = segment.center.is_none_or(|center| {
            let i = center.x - segment.start.x;
            let j = center.y - segment.start.y;
            let radius = (i * i + j * j).sqrt();
            radius < min_radius_mm
        });
        let arc_center = segment.center.filter(|_| !is_small_arc);

        let feed_rate_cmd = Self::feed_rate_word(st, segment.feed_rate);
        let z_word = if st.has_z && (target_z - st.current_z).abs() > 0.001 {
            st.current_z = target_z;
            format!(" Z{}", self.fmt_coord(target_z))
        } else {
            String::new()
        };

        if let Some(center) = arc_center {
            // I/J are relative to the arc start as the controller
            // knows it: the previous endpoint as printed (rounded).
            let i = center.x - Self::round_coord(segment.start.x);
            let j = center.y - Self::round_coord(segment.start.y);
            let cmd = if segment.segment_type == ToolpathSegmentType::ArcCW {
                "G02"
            } else {
                "G03"
            };
            // G02/G03 are modal: the next linear move must restate G01,
            // otherwise it would be interpreted as another arc.
            st.line_g01 = true;

            st.gcode.push_str(&format!(
                "{}{} X{} Y{}{} I{} J{}{}\n",
                line_prefix,
                cmd,
                self.fmt_coord(segment.end.x),
                self.fmt_coord(segment.end.y),
                z_word,
                self.fmt_coord(i),
                self.fmt_coord(j),
                feed_rate_cmd
            ));
        } else {
            st.gcode.push_str(&format!(
                "{}G01 X{} Y{}{}{}\n",
                line_prefix,
                self.fmt_coord(segment.end.x),
                self.fmt_coord(segment.end.y),
                z_word,
                feed_rate_cmd
            ));
        }

        st.line_number += 10;
        st.current_xy = Some((segment.end.x, segment.end.y));
        // The laser point filter measures from where the arc ended.
        if self.is_laser_2d {
            st.last_point = Some((segment.end.x, segment.end.y));
        }
    }

    /// Turns the laser on (`M4 S..`) or updates its power (`S..`) so that `power`
    /// is in effect before the next cutting move. Emits nothing when the laser is
    /// already on at that power.
    fn emit_laser_power(
        &self,
        gcode: &mut String,
        line_number: &mut u32,
        laser_on: &mut bool,
        current_power: &mut Option<u32>,
        power: u32,
    ) {
        let line_prefix = self.get_line_prefix(*line_number);
        if !*laser_on {
            gcode.push_str(&format!("{}M4 S{}       ; Laser ON\n", line_prefix, power));
            *laser_on = true;
        } else if *current_power != Some(power) {
            gcode.push_str(&format!(
                "{}S{}          ; Laser power\n",
                line_prefix, power
            ));
        } else {
            return;
        }
        *current_power = Some(power);
        *line_number += 10;
    }

    /// Generates the G-code footer.
    pub fn generate_footer(&self) -> String {
        let mut gcode = String::new();
        gcode.push('\n');

        // Turn off laser if not already off (safety)
        if self.is_laser_2d {
            gcode.push_str("M5          ; Laser OFF (safety)\n");
        }

        if !self.is_laser_2d {
            gcode.push_str(&format!(
                "G00 Z{:.2}   ; Raise tool to safe height\n",
                self.safe_z
            ));
            gcode.push_str("M5          ; Spindle OFF\n");
        }

        gcode.push_str("G00 X0 Y0   ; Return to origin\n");
        gcode.push_str("M30         ; End program\n");
        gcode
    }

    /// Reports whether a toolpath leaves the allowed working volume.
    ///
    /// XY coordinates (segment endpoints and the outermost points an arc sweeps through,
    /// never its centre) are checked against
    /// [`Self::machine_limits`] when set. Z is checked only against
    /// [`Self::z_min_limit`] when set: a negative Z on its own is a normal cut
    /// below a Z0-at-stock-top origin and is not a violation.
    ///
    /// # Arguments
    /// * `toolpath` - Toolpath to check.
    ///
    /// # Returns
    /// `true` when any coordinate is outside the configured limits.
    pub fn has_boundary_violation(&self, toolpath: &Toolpath) -> bool {
        const EPS: f64 = 1e-6;

        if let Some(z_min) = self.z_min_limit {
            let below = |z: f64| z < z_min - EPS;
            if !toolpath.segments.is_empty() && below(toolpath.depth) {
                return true;
            }
            for segment in &toolpath.segments {
                if segment.segment_type == ToolpathSegmentType::RapidMove {
                    continue;
                }
                if segment.start_z.is_some_and(below) || segment.z_depth.is_some_and(below) {
                    return true;
                }
            }
        }

        let Some(limits) = &self.machine_limits else {
            return false;
        };
        let outside = |p: &Point| {
            p.x < limits.x_min - EPS
                || p.x > limits.x_max + EPS
                || p.y < limits.y_min - EPS
                || p.y > limits.y_max + EPS
        };

        toolpath.segments.iter().any(|segment| {
            outside(&segment.start)
                || outside(&segment.end)
                || arc_extremes(segment).iter().any(outside)
        })
    }

    /// Sets the machine XY limits used by [`Self::has_boundary_violation`].
    pub fn with_machine_limits(mut self, limits: MachineLimits) -> Self {
        self.machine_limits = Some(limits);
        self
    }

    /// Sets the lowest allowed Z (mm) used by [`Self::has_boundary_violation`].
    pub fn with_z_min_limit(mut self, z_min: f64) -> Self {
        self.z_min_limit = Some(z_min);
        self
    }
}

impl Default for ToolpathToGcode {
    fn default() -> Self {
        Self::new(10.0)
    }
}

/// The points where an arc segment reaches its extreme X or Y: those of the 0, 90, 180 and
/// 270 degree directions around its centre that the arc sweeps through. Empty for a line,
/// a rapid, or an arc without a centre. An arc ending where it starts is a full circle.
///
/// # Arguments
/// * `segment` - The segment to inspect.
///
/// # Returns
/// The arc's extreme points, at most four.
fn arc_extremes(segment: &ToolpathSegment) -> Vec<Point> {
    use std::f64::consts::{FRAC_PI_2, TAU};
    let ccw = match segment.segment_type {
        ToolpathSegmentType::ArcCCW => true,
        ToolpathSegmentType::ArcCW => false,
        ToolpathSegmentType::RapidMove | ToolpathSegmentType::LinearMove => return Vec::new(),
    };
    let Some(c) = segment.center else {
        return Vec::new();
    };
    let (s, e) = (&segment.start, &segment.end);
    let radius = (s.x - c.x).hypot(s.y - c.y);
    let a0 = (s.y - c.y).atan2(s.x - c.x);
    let a1 = (e.y - c.y).atan2(e.x - c.x);
    // Angle travelled from the start to `a`, in the arc's direction.
    let travel = |a: f64| if ccw { a - a0 } else { a0 - a }.rem_euclid(TAU);
    let sweep = match travel(a1) {
        t if t < 1e-9 => TAU,
        t => t,
    };
    (0..4)
        .map(|k| f64::from(k) * FRAC_PI_2)
        .filter(|&a| travel(a) <= sweep)
        .map(|a| Point::new(c.x + radius * a.cos(), c.y + radius * a.sin()))
        .collect()
}
