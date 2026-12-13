//! Path editing: divide a path at one of its vertices, and join two paths at their matching
//! open endpoints. Both keep line, quadratic and cubic segments and every other sub-path, and
//! bake the path's rotation into the result (the new paths have rotation 0).
//!
//! Dependencies: `lyon` (path events), the path model.

use lyon::path::Path;

use super::{DesignPath, Point};

/// The largest gap, mm, between two endpoints that Join treats as the same point.
const JOIN_TOLERANCE_MM: f64 = 0.1;

/// Why two paths cannot be joined.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathJoinError {
    /// No open endpoint of one path meets an open endpoint of the other.
    NoCommonEndpoint,
    /// An endpoint meets more than one endpoint of the other path.
    AmbiguousEndpoint,
}

/// One segment of a contour, by its end point.
#[derive(Clone)]
enum PathSegment {
    Line(lyon::math::Point),
    Quadratic {
        control: lyon::math::Point,
        end: lyon::math::Point,
    },
    Cubic {
        control1: lyon::math::Point,
        control2: lyon::math::Point,
        end: lyon::math::Point,
    },
}

impl PathSegment {
    fn end(&self) -> lyon::math::Point {
        match self {
            Self::Line(end) | Self::Quadratic { end, .. } | Self::Cubic { end, .. } => *end,
        }
    }
}

/// One sub-path: its start, its segments and whether it is closed.
#[derive(Clone)]
struct PathContour {
    start: lyon::math::Point,
    segments: Vec<PathSegment>,
    closed: bool,
}

impl PathContour {
    /// Vertex `index`: the start for 0, else the end of segment `index - 1`.
    fn vertex(&self, index: usize) -> Option<lyon::math::Point> {
        if index == 0 {
            Some(self.start)
        } else {
            self.segments.get(index - 1).map(PathSegment::end)
        }
    }

    /// The end of the last segment, for an open contour with segments.
    fn open_end(&self) -> Option<lyon::math::Point> {
        self.segments
            .last()
            .filter(|_| !self.closed)
            .map(PathSegment::end)
    }

    /// Reverses the direction of travel, keeping every curve's shape.
    fn reverse(&mut self) {
        let mut start = self.start;
        let mut reversed = Vec::with_capacity(self.segments.len());
        for segment in &self.segments {
            reversed.push(match segment {
                PathSegment::Line(_) => PathSegment::Line(start),
                PathSegment::Quadratic { control, .. } => PathSegment::Quadratic {
                    control: *control,
                    end: start,
                },
                PathSegment::Cubic {
                    control1, control2, ..
                } => PathSegment::Cubic {
                    control1: *control2,
                    control2: *control1,
                    end: start,
                },
            });
            start = segment.end();
        }
        reversed.reverse();
        self.start = start;
        self.segments = reversed;
    }
}

/// The contours of `path`, in order.
fn path_contours(path: &Path) -> Vec<PathContour> {
    let mut contours = Vec::new();
    let mut current: Option<PathContour> = None;
    for event in path.iter() {
        match event {
            lyon::path::Event::Begin { at } => {
                current = Some(PathContour {
                    start: at,
                    segments: Vec::new(),
                    closed: false,
                });
            }
            lyon::path::Event::Line { to, .. } => {
                if let Some(contour) = &mut current {
                    contour.segments.push(PathSegment::Line(to));
                }
            }
            lyon::path::Event::Quadratic { ctrl, to, .. } => {
                if let Some(contour) = &mut current {
                    contour.segments.push(PathSegment::Quadratic {
                        control: ctrl,
                        end: to,
                    });
                }
            }
            lyon::path::Event::Cubic {
                ctrl1, ctrl2, to, ..
            } => {
                if let Some(contour) = &mut current {
                    contour.segments.push(PathSegment::Cubic {
                        control1: ctrl1,
                        control2: ctrl2,
                        end: to,
                    });
                }
            }
            lyon::path::Event::End { close, .. } => {
                if let Some(mut contour) = current.take() {
                    contour.closed = close;
                    contours.push(contour);
                }
            }
        }
    }
    contours
}

/// A path of `contours` (empty contours skipped), or `None` when none has a segment.
fn build_path(contours: &[PathContour]) -> Option<Path> {
    let mut builder = Path::builder();
    let mut has_segments = false;
    for contour in contours.iter().filter(|c| !c.segments.is_empty()) {
        builder.begin(contour.start);
        for segment in &contour.segments {
            match segment {
                PathSegment::Line(end) => {
                    builder.line_to(*end);
                }
                PathSegment::Quadratic { control, end } => {
                    builder.quadratic_bezier_to(*control, *end);
                }
                PathSegment::Cubic {
                    control1,
                    control2,
                    end,
                } => {
                    builder.cubic_bezier_to(*control1, *control2, *end);
                }
            }
        }
        builder.end(contour.closed);
        has_segments = true;
    }
    has_segments.then(|| builder.build())
}

/// Whether `a` and `b` are within [`JOIN_TOLERANCE_MM`].
fn meet(a: lyon::math::Point, b: lyon::math::Point) -> bool {
    let dx = f64::from(a.x) - f64::from(b.x);
    let dy = f64::from(a.y) - f64::from(b.y);
    dx.hypot(dy) <= JOIN_TOLERANCE_MM
}

impl DesignPath {
    /// A path of `path`'s geometry with this path's aspect lock and laser parameters.
    fn edited(&self, path: &Path) -> Self {
        let mut result = Self::from_lyon_path(path);
        result.lock_aspect_ratio = self.lock_aspect_ratio;
        result.laser_params = self.laser_params;
        result
    }

    /// Joins every pair of open endpoints, one from each path, that lie within 0.1 mm.
    /// Joined pieces become one contour (closed when the chain returns to its start);
    /// closed contours and unmatched sub-paths are kept as they are.
    ///
    /// # Arguments
    /// * `other` - The second path.
    ///
    /// # Returns
    /// The joined path (rotation baked in, this path's settings).
    ///
    /// # Errors
    /// [`PathJoinError::NoCommonEndpoint`] when no endpoints meet,
    /// [`PathJoinError::AmbiguousEndpoint`] when an endpoint meets more than one.
    pub fn join_common_endpoints(&self, other: &Self) -> Result<Self, PathJoinError> {
        let mut contours = path_contours(&self.rotated_render());
        let first_count = contours.len();
        contours.extend(path_contours(&other.rotated_render()));
        // links[2i] is contour i's start, links[2i + 1] its end: the endpoint each meets.
        let mut links = vec![None; contours.len() * 2];
        let mut any_match = false;
        for (i, a) in contours[..first_count].iter().enumerate() {
            let Some(a_end) = a.open_end() else {
                continue;
            };
            for (offset, b) in contours[first_count..].iter().enumerate() {
                let Some(b_end) = b.open_end() else {
                    continue;
                };
                let j = first_count + offset;
                for (ai, pa) in [(i * 2, a.start), (i * 2 + 1, a_end)] {
                    for (bi, pb) in [(j * 2, b.start), (j * 2 + 1, b_end)] {
                        if meet(pa, pb) {
                            if links[ai].is_some() || links[bi].is_some() {
                                return Err(PathJoinError::AmbiguousEndpoint);
                            }
                            links[ai] = Some(bi);
                            links[bi] = Some(ai);
                            any_match = true;
                        }
                    }
                }
            }
        }
        if !any_match {
            return Err(PathJoinError::NoCommonEndpoint);
        }

        // Walk the chains from their free ends first, then the remaining closed cycles.
        let mut remaining: Vec<Option<PathContour>> = contours.into_iter().map(Some).collect();
        let mut joined = Vec::new();
        for cycles in [false, true] {
            for index in 0..remaining.len() {
                let Some(contour) = remaining[index].as_ref() else {
                    continue;
                };
                let start = if links[index * 2].is_none() {
                    index * 2
                } else if links[index * 2 + 1].is_none() {
                    index * 2 + 1
                } else if cycles {
                    index * 2
                } else {
                    continue;
                };
                if contour.closed || contour.segments.is_empty() {
                    joined.extend(remaining[index].take());
                    continue;
                }
                let mut next = start;
                let mut chain: Option<PathContour> = None;
                while let Some(mut part) = remaining[next / 2].take() {
                    // Entering a contour at its end: walk it backwards.
                    if next % 2 == 1 {
                        part.reverse();
                    }
                    match &mut chain {
                        Some(chain) => chain.segments.extend(part.segments),
                        None => chain = Some(part),
                    }
                    match links[next ^ 1] {
                        Some(endpoint) if endpoint == start => {
                            if let Some(chain) = &mut chain {
                                chain.closed = true;
                            }
                            break;
                        }
                        Some(endpoint) => next = endpoint,
                        None => break,
                    }
                }
                joined.extend(chain);
            }
        }
        let path = build_path(&joined).ok_or(PathJoinError::NoCommonEndpoint)?;
        Ok(self.edited(&path))
    }

    /// Divides this path at its vertex nearest `point`, if one lies within `tolerance`.
    /// An open contour splits into the part before and after the vertex; a closed one is
    /// also cut at its start, so both pieces are open. Other sub-paths before the cut stay
    /// with the first piece, those after with the second.
    ///
    /// # Arguments
    /// * `point` - The clicked point, world mm.
    /// * `tolerance` - The largest distance from `point` to the vertex, mm.
    ///
    /// # Returns
    /// The two pieces (rotation baked in, this path's settings), sharing the vertex; `None`
    /// when no inner vertex is near enough (an open contour's ends do not divide it).
    pub fn split_at_nearest_vertex(&self, point: &Point, tolerance: f64) -> Option<(Self, Self)> {
        if !point.x.is_finite() || !point.y.is_finite() || !tolerance.is_finite() || tolerance < 0.0
        {
            return None;
        }
        let contours = path_contours(&self.rotated_render());
        // (squared distance, contour, vertex) of the nearest vertex that can divide.
        let mut nearest: Option<(f64, usize, usize)> = None;
        for (contour_index, contour) in contours.iter().enumerate() {
            let last = contour.segments.len();
            for vertex_index in 1..=last {
                if !contour.closed && vertex_index == last {
                    continue;
                }
                let Some(vertex) = contour.vertex(vertex_index) else {
                    continue;
                };
                let dx = f64::from(vertex.x) - point.x;
                let dy = f64::from(vertex.y) - point.y;
                let distance_squared = dx * dx + dy * dy;
                if nearest.is_none_or(|(best, _, _)| distance_squared < best) {
                    nearest = Some((distance_squared, contour_index, vertex_index));
                }
            }
        }
        let (distance_squared, contour_index, vertex_index) = nearest?;
        if distance_squared > tolerance * tolerance {
            return None;
        }

        let target = &contours[contour_index];
        let split_vertex = target.vertex(vertex_index)?;
        let mut first_contours = contours[..contour_index].to_vec();
        let mut second_contours = contours[contour_index + 1..].to_vec();
        first_contours.push(PathContour {
            start: target.start,
            segments: target.segments[..vertex_index].to_vec(),
            closed: false,
        });
        let mut rest = target.segments[vertex_index..].to_vec();
        if target.closed {
            // The closing vertex is the start itself: nothing to divide there.
            let at_start = (split_vertex.x - target.start.x).abs() < 1e-6
                && (split_vertex.y - target.start.y).abs() < 1e-6;
            if at_start {
                return None;
            }
            // Close the second piece back to the start explicitly.
            let last_point = rest.last().map_or(split_vertex, PathSegment::end);
            if (last_point.x - target.start.x).abs() >= 1e-6
                || (last_point.y - target.start.y).abs() >= 1e-6
            {
                rest.push(PathSegment::Line(target.start));
            }
        }
        second_contours.insert(
            0,
            PathContour {
                start: split_vertex,
                segments: rest,
                closed: false,
            },
        );

        let first = self.edited(&build_path(&first_contours)?);
        let second = self.edited(&build_path(&second_contours)?);
        Some((first, second))
    }
}
