//! Raster image masks: a raster image grouped with one closed boundary (circle, ellipse,
//! rectangle, triangle, polygon or straight-edged path) engraves only inside the boundary,
//! the boundary itself is not cut, and the mask survives save, load, grouping and ungroup.
//! Ported from gcodekit5-design `test_mask_engraving.rs`, adapted to the gcodekit6 raster
//! output (camtools scan lines with overscan; image origin at least 2.5 mm from 0).

use std::io::Cursor;

use gcodekit6_designer::DesignerState;
use gcodekit6_designer::designer_state::CreateMaskGroupError;
use gcodekit6_designer::engraving::{
    EngravingParams, HalftoneMethod, ImageEngraver, ScanDirection,
};
use gcodekit6_designer::model::{
    DesignCircle, DesignEllipse, DesignPath, DesignPolygon, DesignRectangle, DesignTriangle,
    DesignerShape, Point, RasterImage, Shape,
};
use image::{DynamicImage, GrayImage, ImageFormat, Luma};
use lyon::math::point;
use lyon::path::Path;

fn image(width: u32, height: u32, value: u8) -> DynamicImage {
    DynamicImage::ImageLuma8(GrayImage::from_pixel(width, height, Luma([value])))
}

fn png(width: u32, height: u32, value: u8) -> Vec<u8> {
    let mut png = Cursor::new(Vec::new());
    image(width, height, value)
        .write_to(&mut png, ImageFormat::Png)
        .expect("png encodes");
    png.into_inner()
}

/// A 10 x 10 mm image at (3, 3), one pixel per mm.
fn params(direction: ScanDirection) -> EngravingParams {
    EngravingParams {
        width_mm: 10.0,
        height_mm: Some(10.0),
        ppi: 25.4,
        offset_x: 3.0,
        offset_y: 3.0,
        min_power: 20.0,
        max_power: 80.0,
        scan_direction: direction,
        ..EngravingParams::default()
    }
}

fn masked_gcode(img: DynamicImage, settings: EngravingParams, mask: &Shape) -> String {
    ImageEngraver::from_image(img, settings)
        .expect("engraver")
        .with_mask(mask)
        .expect("valid mask")
        .generate_gcode()
        .expect("gcode")
}

/// The powered moves of `gcode`: start, end and S value.
fn burned_segments(gcode: &str) -> Vec<(Point, Point, u32)> {
    let mut position = Point::new(0.0, 0.0);
    let mut power = 0;
    let mut laser_on = false;
    let mut linear = false;
    let mut segments = Vec::new();
    for line in gcode
        .lines()
        .map(|line| line.split(';').next().unwrap_or(""))
    {
        let mut next = position;
        let mut moves = false;
        for word in line.split_whitespace() {
            if let Some(value) = word.strip_prefix('X') {
                next.x = value.parse().expect("X value");
                moves = true;
            } else if let Some(value) = word.strip_prefix('Y') {
                next.y = value.parse().expect("Y value");
                moves = true;
            } else if let Some(value) = word.strip_prefix('S') {
                power = value.parse().expect("S value");
            } else {
                match word {
                    "M3" | "M4" => laser_on = true,
                    "M5" => laser_on = false,
                    "G0" | "G00" => linear = false,
                    "G1" | "G01" => linear = true,
                    _ => {}
                }
            }
        }
        if moves && laser_on && power > 0 {
            assert!(linear, "rapid move with laser on: {line}");
            segments.push((position, next, power));
        }
        if moves {
            position = next;
        }
    }
    segments
}

fn inside_convex_boundary(boundary: &Shape, point: Point) -> bool {
    let vertices: Vec<_> = boundary
        .render()
        .iter()
        .filter_map(|event| match event {
            lyon::path::Event::Begin { at } => Some(at),
            lyon::path::Event::Line { to, .. } => Some(to),
            _ => None,
        })
        .collect();
    let mut positive = false;
    let mut negative = false;
    for (index, from) in vertices.iter().enumerate() {
        let to = vertices[(index + 1) % vertices.len()];
        let dx = f64::from(to.x - from.x);
        let dy = f64::from(to.y - from.y);
        let cross = dx * (point.y - f64::from(from.y)) - dy * (point.x - f64::from(from.x));
        positive |= cross > 1e-6;
        negative |= cross < -1e-6;
    }
    !positive || !negative
}

/// A design with a 10 x 10 mm white raster image centred at `center` and `boundary`, both
/// selected; returns the state and the image and boundary ids.
fn image_and_boundary(
    center: Point,
    boundary: Shape,
    direction: &str,
) -> (DesignerState, u64, u64) {
    let mut state = DesignerState::new();
    let mut raster = RasterImage::new(0, center, 10.0, 10.0, png(10, 10, 255), None);
    raster.ppi = 25.4;
    raster.invert = false;
    raster.scan_direction = direction.to_string();
    let image_id = state.add_shape_with_undo(Shape::RasterImage(raster));
    let boundary_id = state.add_shape_with_undo(boundary);
    state.canvas.deselect_all();
    state.canvas.select_shape(image_id, false);
    state.canvas.select_shape(boundary_id, true);
    (state, image_id, boundary_id)
}

#[test]
fn test_mask_engraving_rectangle_and_triangle_stay_inside_rotated_boundaries() {
    let mut rectangle = DesignRectangle::new(5.0, 5.0, 6.0, 5.0);
    rectangle.rotation = 32.0;
    for corner in 0..4 {
        let mut triangle = DesignTriangle::new_with_corner(Point::new(8.0, 8.0), 6.0, 5.0, corner);
        triangle.rotation = 27.0;
        for boundary in [
            Shape::Rectangle(rectangle.clone()),
            Shape::Triangle(triangle),
        ] {
            for direction in [ScanDirection::Horizontal, ScanDirection::Vertical] {
                for bidirectional in [false, true] {
                    let mut settings = params(direction);
                    settings.ppi = 101.6;
                    settings.bidirectional = bidirectional;
                    let gcode = masked_gcode(image(10, 10, 255), settings, &boundary);
                    let segments = burned_segments(&gcode);
                    assert!(!segments.is_empty());
                    for (from, to, _) in segments {
                        assert!(inside_convex_boundary(&boundary, from), "{from:?}\n{gcode}");
                        assert!(inside_convex_boundary(&boundary, to), "{to:?}\n{gcode}");
                    }
                }
            }
        }
    }
    rectangle.corner_radius = 1.0;
    assert!(ImageEngraver::validate_mask(&Shape::Rectangle(rectangle)).is_err());
}

#[test]
fn test_mask_engraving_rotated_ellipse_stays_inside_boundary() {
    for (rx, ry, angle) in [
        (4.1, 2.3, 0.0_f64),
        (4.1, 2.3, 37.0),
        (1.2, 4.6, -29.0),
        (3.0, 0.2, 82.0),
    ] {
        let mut ellipse = DesignEllipse::new(Point::new(8.123, 7.789), rx, ry);
        ellipse.rotation = angle;
        for direction in [ScanDirection::Horizontal, ScanDirection::Vertical] {
            for bidirectional in [false, true] {
                let mut settings = params(direction);
                settings.ppi = 254.0;
                settings.bidirectional = bidirectional;
                let gcode = masked_gcode(
                    image(10, 10, 255),
                    settings,
                    &Shape::Ellipse(ellipse.clone()),
                );
                let segments = burned_segments(&gcode);
                assert!(!segments.is_empty(), "{rx} {ry} {angle}");
                let (sin, cos) = angle.to_radians().sin_cos();
                for (from, to, _) in segments {
                    for point in [from, to] {
                        let dx = point.x - ellipse.center.x;
                        let dy = point.y - ellipse.center.y;
                        let local_x = dx * cos + dy * sin;
                        let local_y = -dx * sin + dy * cos;
                        let distance = (local_x / rx).powi(2) + (local_y / ry).powi(2);
                        assert!(distance <= 1.0 + 1e-10, "{point:?} {distance}\n{gcode}");
                    }
                }
            }
        }
    }
    let invalid = Shape::Ellipse(DesignEllipse::new(Point::new(0.0, 0.0), 0.0, 2.0));
    assert!(ImageEngraver::validate_mask(&invalid).is_err());
}

#[test]
fn test_mask_engraving_circle_keeps_powered_moves_inside_for_all_scans() {
    let circle = DesignCircle::new(Point::new(8.5, 8.5), 3.5);
    for direction in [ScanDirection::Horizontal, ScanDirection::Vertical] {
        for bidirectional in [false, true] {
            let mut settings = params(direction);
            settings.bidirectional = bidirectional;
            let gcode = masked_gcode(image(10, 10, 255), settings, &Shape::Circle(circle.clone()));
            let segments = burned_segments(&gcode);
            assert!(!segments.is_empty());
            for (from, to, power) in segments {
                assert!(power > 0);
                for point in [from, to] {
                    assert!(
                        circle.contains_point(point, 1e-6),
                        "burn outside circle at {point:?}: {gcode}"
                    );
                }
            }
        }
    }
}

#[test]
fn test_mask_engraving_rotated_polygon_with_halftone() {
    let mut polygon = DesignPolygon::new(Point::new(5.0, 5.0), 1.8, 4);
    polygon.rotation = 45.0;
    for direction in [ScanDirection::Horizontal, ScanDirection::Vertical] {
        let mut settings = params(direction);
        settings.width_mm = 4.0;
        settings.height_mm = Some(4.0);
        settings.halftone = HalftoneMethod::Threshold;
        let gcode = masked_gcode(image(4, 4, 255), settings, &Shape::Polygon(polygon.clone()));
        let segments = burned_segments(&gcode);
        assert!(!segments.is_empty(), "{gcode}");
        let delta = 2.0_f64.sqrt() * 0.9 + 1e-6;
        for (from, to, _) in segments {
            for point in [from, to] {
                assert!(
                    (point.x - 5.0).abs() <= delta && (point.y - 5.0).abs() <= delta,
                    "burn outside rotated polygon at {point:?}"
                );
            }
        }
    }
}

#[test]
fn test_mask_engraving_disjoint_mask_has_no_burns() {
    let boundary = Shape::Circle(DesignCircle::new(Point::new(100.0, 100.0), 1.0));
    let gcode = masked_gcode(
        image(10, 10, 255),
        params(ScanDirection::Horizontal),
        &boundary,
    );
    assert!(burned_segments(&gcode).is_empty(), "{gcode}");
}

#[test]
fn test_mask_engraving_covering_mask_changes_nothing() {
    let mut pixels = GrayImage::new(8, 8);
    for (x, y, pixel) in pixels.enumerate_pixels_mut() {
        *pixel = Luma([[0, 64, 255, 0, 180, 0, 255, 64][((x + y) % 8) as usize]]);
    }
    let boundary = Shape::Circle(DesignCircle::new(Point::new(7.0, 7.0), 30.0));
    for direction in [ScanDirection::Horizontal, ScanDirection::Vertical] {
        let mut settings = params(direction);
        settings.width_mm = 8.0;
        settings.height_mm = Some(8.0);
        settings.min_power = 0.0;
        let img = DynamicImage::ImageLuma8(pixels.clone());
        let plain = ImageEngraver::from_image(img.clone(), settings.clone())
            .expect("engraver")
            .generate_gcode()
            .expect("gcode");
        let masked = masked_gcode(img, settings, &boundary);
        assert_eq!(
            burned_segments(&masked),
            burned_segments(&plain),
            "{masked}"
        );
    }
}

#[test]
fn test_mask_engraving_varied_circles_and_resolutions() {
    for (x, y, radius, ppi) in [(6.123, 7.789, 0.81, 254.0), (8.12, 5.65, 3.53, 101.6)] {
        let circle = DesignCircle::new(Point::new(x, y), radius);
        for direction in [ScanDirection::Horizontal, ScanDirection::Vertical] {
            let mut settings = params(direction);
            settings.ppi = ppi;
            let gcode = masked_gcode(image(10, 10, 180), settings, &Shape::Circle(circle.clone()));
            let segments = burned_segments(&gcode);
            assert!(!segments.is_empty());
            for (from, to, _) in segments {
                assert!(circle.contains_point(from, 1e-8), "{from:?}");
                assert!(circle.contains_point(to, 1e-8), "{to:?}");
            }
        }
    }
}

/// Whether the burn from `from` to `to` crosses the open square `(lo, hi)`.
fn crosses_square(from: Point, to: Point, lo: f64, hi: f64) -> bool {
    (from.y > lo && from.y < hi && from.x.min(to.x) < hi && from.x.max(to.x) > lo)
        || (from.x > lo && from.x < hi && from.y.min(to.y) < hi && from.y.max(to.y) > lo)
}

#[test]
fn test_mask_engraving_path_holes_and_curves() {
    let mut builder = Path::builder();
    for (lo, hi) in [(3.0, 13.0), (6.0, 10.0)] {
        builder.begin(point(lo, lo));
        builder.line_to(point(hi, lo));
        builder.line_to(point(hi, hi));
        builder.line_to(point(lo, hi));
        builder.end(true);
    }
    let boundary = Shape::Path(DesignPath::from_lyon_path(&builder.build()));
    for direction in [ScanDirection::Horizontal, ScanDirection::Vertical] {
        let gcode = masked_gcode(image(10, 10, 255), params(direction), &boundary);
        let segments = burned_segments(&gcode);
        assert!(!segments.is_empty());
        for (from, to, _) in segments {
            assert!(
                !crosses_square(from, to, 6.0, 10.0),
                "burn across hole from {from:?} to {to:?}"
            );
        }
    }

    let mut builder = Path::builder();
    builder.begin(point(3.0, 3.0));
    builder.quadratic_bezier_to(point(8.0, 13.0), point(13.0, 3.0));
    builder.end(true);
    let curved = Shape::Path(DesignPath::from_lyon_path(&builder.build()));
    assert!(ImageEngraver::validate_mask(&curved).is_err());
    let (state, _, _) = image_and_boundary(Point::new(8.0, 8.0), curved, "horizontal");
    assert!(!state.can_create_mask_group());
}

#[test]
fn test_mask_group_selection_rules() {
    let circle = || Shape::Circle(DesignCircle::new(Point::new(8.0, 8.0), 3.0));
    let (mut state, _, _) = image_and_boundary(Point::new(8.0, 8.0), circle(), "horizontal");
    assert!(state.can_create_mask_group());
    state.group_selected();
    assert_eq!(
        state.create_mask_group(),
        Err(CreateMaskGroupError::AlreadyGrouped)
    );

    let mut state = DesignerState::new();
    let a = state.add_shape_with_undo(circle());
    let b = state.add_shape_with_undo(circle());
    state.canvas.deselect_all();
    state.canvas.select_shape(a, false);
    state.canvas.select_shape(b, true);
    assert_eq!(
        state.create_mask_group(),
        Err(CreateMaskGroupError::InvalidSelection)
    );
}

#[test]
fn test_mask_group_gcode_skips_boundary_and_rejects_missing_boundary() {
    let (mut state, image_id, circle_id) = image_and_boundary(
        Point::new(8.0, 8.0),
        Shape::Circle(DesignCircle::new(Point::new(8.0, 8.0), 3.0)),
        "horizontal",
    );
    state.create_mask_group().expect("mask group");
    let rectangle_id =
        state.add_shape_with_undo(Shape::Rectangle(DesignRectangle::new(20.0, 20.0, 2.0, 2.0)));

    // Selecting only the boundary still engraves its image.
    state.canvas.deselect_all();
    state.canvas.select_shape(circle_id, false);
    let selected_gcode = state.generate_gcode(None);
    assert!(
        !burned_segments(&selected_gcode).is_empty(),
        "{selected_gcode}"
    );

    state.canvas.deselect_all();
    let gcode = state.generate_gcode(None);
    assert!(
        gcode.contains(&format!("Raster Image ID={image_id}")),
        "{gcode}"
    );
    assert!(
        !gcode.contains(&format!("Shape ID={circle_id},")),
        "{gcode}"
    );
    assert!(
        gcode.contains(&format!("Shape ID={rectangle_id},")),
        "{gcode}"
    );

    state.canvas.remove_shape_return(circle_id);
    let gcode = state.generate_gcode(None);
    assert!(gcode.contains("; ERROR: Invalid raster mask; image not engraved"));
    assert!(!gcode.contains(&format!("Raster Image ID={image_id}")));
}

#[test]
fn test_mask_group_boundary_is_a_clipping_mask() {
    let (mut state, image_id, circle_id) = image_and_boundary(
        Point::new(8.0, 8.0),
        Shape::Circle(DesignCircle::new(Point::new(8.0, 8.0), 3.0)),
        "horizontal",
    );
    let circle = state.canvas.get_shape(circle_id).expect("circle").clone();
    assert!(!state.is_clipping_mask(&circle), "not grouped yet");
    state.create_mask_group().expect("mask group");
    let circle = state.canvas.get_shape(circle_id).expect("circle").clone();
    assert!(state.is_clipping_mask(&circle));
    let image = state.canvas.get_shape(image_id).expect("image").clone();
    assert!(!state.is_clipping_mask(&image));
}

#[test]
fn test_mask_group_new_boundaries_engrave_image_without_outline() {
    for boundary in [
        Shape::Rectangle(DesignRectangle::new(5.0, 5.0, 6.0, 5.0)),
        Shape::Triangle(DesignTriangle::new(Point::new(8.0, 8.0), 6.0, 5.0)),
        Shape::Ellipse(DesignEllipse::new(Point::new(8.0, 8.0), 3.0, 2.0)),
    ] {
        let (mut state, image_id, boundary_id) =
            image_and_boundary(Point::new(8.0, 8.0), boundary, "horizontal");
        state.create_mask_group().expect("mask group");
        state.canvas.deselect_all();
        let gcode = state.generate_gcode(None);
        assert!(
            gcode.contains(&format!("Raster Image ID={image_id}")),
            "{gcode}"
        );
        assert!(
            !gcode.contains(&format!("Shape ID={boundary_id},")),
            "{gcode}"
        );
        assert!(!burned_segments(&gcode).is_empty(), "{gcode}");
    }
}

fn scratch_dir() -> tempfile::TempDir {
    let scratch = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/temp");
    std::fs::create_dir_all(&scratch).expect("scratch dir");
    tempfile::tempdir_in(scratch).expect("temp dir")
}

#[test]
fn test_mask_closed_polyline_round_trip_and_invalid_open_boundary() {
    let dir = scratch_dir();
    let design_path = dir.path().join("design.gckd");
    let image_path = dir.path().join("image.png");
    image(10, 10, 255).save(&image_path).expect("image saved");
    for angle in [0.0, 27.0] {
        for direction in ["horizontal", "vertical"] {
            let mut path = DesignPath::from_points(
                &[
                    Point::new(4.0, 4.0),
                    Point::new(12.0, 4.0),
                    Point::new(12.0, 12.0),
                    Point::new(9.0, 12.0),
                    Point::new(9.0, 7.0),
                    Point::new(7.0, 7.0),
                    Point::new(7.0, 12.0),
                    Point::new(4.0, 12.0),
                ],
                true,
            );
            path.rotation = angle;
            let (mut state, image_id, boundary_id) =
                image_and_boundary(Point::new(8.0, 8.0), Shape::Path(path), direction);
            if let Some(obj) = state.canvas.get_shape_mut(image_id)
                && let Shape::RasterImage(raster) = &mut obj.shape
            {
                raster.ppi = 101.6;
                raster.original_path = Some(image_path.clone());
            }
            state.create_mask_group().expect("mask group");
            state.canvas.deselect_all();
            let expected = state.generate_gcode(None);
            assert!(!burned_segments(&expected).is_empty());
            assert!(!expected.contains(&format!("Shape ID={boundary_id},")));
            if angle == 0.0 {
                for (from, to, _) in burned_segments(&expected) {
                    let notch = (from.y > 7.0
                        && from.y < 12.0
                        && from.x.min(to.x) < 9.0
                        && from.x.max(to.x) > 7.0)
                        || (from.x > 7.0
                            && from.x < 9.0
                            && from.y.min(to.y) < 12.0
                            && from.y.max(to.y) > 7.0);
                    assert!(!notch, "burn across notch from {from:?} to {to:?}");
                }
            }
            state.save_to_file(&design_path).expect("save");
            let mut restored = DesignerState::new();
            restored.load_from_file(&design_path).expect("load");
            let boundary = restored
                .mask_boundary(image_id)
                .expect("valid mask")
                .expect("masked");
            assert_eq!(boundary.id, boundary_id);
            assert_eq!(restored.generate_gcode(None), expected);

            let Some(obj) = restored.canvas.get_shape_mut(boundary_id) else {
                panic!("boundary");
            };
            let Shape::Path(path) = &mut obj.shape else {
                panic!("expected path");
            };
            path.set_closed(false);
            let invalid = restored.generate_gcode(None);
            assert!(
                invalid.contains("; ERROR: Masked raster image not engraved"),
                "{invalid}"
            );
            assert!(!invalid.contains(&format!("Shape ID={boundary_id},")));
            assert!(burned_segments(&invalid).is_empty());
        }
    }
}

#[test]
fn test_mask_group_survives_project_save_load_and_ungroup() {
    let dir = scratch_dir();
    let design_path = dir.path().join("design.gckd");
    let image_path = dir.path().join("image.png");
    image(10, 10, 255).save(&image_path).expect("image saved");
    let (mut state, image_id, boundary_id) = image_and_boundary(
        Point::new(8.0, 8.0),
        Shape::Circle(DesignCircle::new(Point::new(8.0, 8.0), 3.0)),
        "horizontal",
    );
    if let Some(obj) = state.canvas.get_shape_mut(image_id)
        && let Shape::RasterImage(raster) = &mut obj.shape
    {
        raster.original_path = Some(image_path.clone());
        raster.feed_rate = 10000.0;
        raster.max_power = 20.0;
    }
    let rect1 = state.canvas.add_rectangle(30.0, 30.0, 2.0, 2.0);
    let rect2 = state.canvas.add_rectangle(35.0, 30.0, 2.0, 2.0);
    state.canvas.deselect_all();
    state.canvas.select_shape(image_id, false);
    state.canvas.select_shape(boundary_id, true);
    let group = state.create_mask_group().expect("mask group");
    state.canvas.deselect_all();
    let gcode_before = state.generate_gcode(None);
    assert!(!burned_segments(&gcode_before).is_empty());
    state.save_to_file(&design_path).expect("save");

    let mut restored = DesignerState::new();
    restored.load_from_file(&design_path).expect("load");
    let mask_id = |state: &DesignerState| {
        state
            .mask_boundary(image_id)
            .expect("valid mask")
            .map(|boundary| boundary.id)
    };
    assert_eq!(mask_id(&restored), Some(boundary_id));
    let Some(Shape::RasterImage(raster)) = restored.canvas.get_shape(image_id).map(|o| &o.shape)
    else {
        panic!("expected raster image");
    };
    assert_eq!(raster.feed_rate, 10000.0);
    assert_eq!(raster.max_power, 20.0);
    assert!(!raster.image_data.is_empty());
    restored.canvas.deselect_all();
    assert_eq!(restored.generate_gcode(None), gcode_before);

    // A new group after loading gets its own id.
    restored.canvas.select_shape(rect1, false);
    restored.canvas.select_shape(rect2, true);
    restored.group_selected();
    let rect_group = restored.canvas.get_shape(rect1).and_then(|o| o.group_id);
    assert!(rect_group.is_some());
    assert_ne!(rect_group, Some(group));
    assert_eq!(mask_id(&restored), Some(boundary_id));

    // A mask group cannot be grouped further.
    restored.canvas.deselect_all();
    restored.canvas.select_shape(image_id, false);
    restored.canvas.select_shape(rect1, true);
    assert!(!restored.can_group());

    restored.canvas.deselect_all();
    restored.canvas.select_shape(image_id, false);
    restored.ungroup_selected();
    assert_eq!(mask_id(&restored), None);
    assert!(
        restored
            .canvas
            .get_shape(boundary_id)
            .is_some_and(|o| o.group_id.is_none())
    );
    restored.undo();
    assert_eq!(mask_id(&restored), Some(boundary_id));
}

#[test]
fn test_legacy_grouped_image_without_mask_marker_remains_unmasked() {
    use gcodekit6_designer::canvas::DrawingObject;
    use gcodekit6_designer::serialization::{DesignFile, ShapeData};

    let mut object = DrawingObject::new(1, Shape::RasterImage(RasterImage::default()));
    object.group_id = Some(3);
    let mut json = serde_json::to_value(DesignFile::from_drawing_object(&object)).expect("json");
    if let Some(map) = json.as_object_mut() {
        map.remove("mask_group");
    }
    let legacy: ShapeData = serde_json::from_value(json).expect("legacy data");
    let restored = DesignFile::to_drawing_object(&legacy, 1).expect("restores");
    let Shape::RasterImage(raster) = restored.shape else {
        panic!("expected raster image");
    };
    assert!(!raster.mask_group);
    assert_eq!(restored.group_id, Some(3));
}
