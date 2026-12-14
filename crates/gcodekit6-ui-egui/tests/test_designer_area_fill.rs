//! Canvas filled areas: a masked image's picture is drawn only where its mask and its own
//! box overlap, as it is engraved.

use egui::{Rect, TextureId, pos2, vec2};
use gcodekit6_ui_egui::panes::designer::canvas::CanvasView;
use gcodekit6_ui_egui::panes::designer::canvas::area_fill::textured_mesh;
use lyon::math::point;
use lyon::path::Path;

/// A square path from `(x0, y0)` to `(x1, y1)`.
fn square(x0: f32, y0: f32, x1: f32, y1: f32) -> Path {
    let mut b = Path::builder();
    b.begin(point(x0, y0));
    b.line_to(point(x1, y0));
    b.line_to(point(x1, y1));
    b.line_to(point(x0, y1));
    b.end(true);
    b.build()
}

fn view() -> CanvasView {
    CanvasView::from_parts(
        Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0)),
        1.0,
        glam::Vec2::ZERO,
    )
}

#[test]
fn test_area_fill_masked_picture_stays_inside_the_image_box() {
    let view = view();
    let image = (10.0, 10.0, 20.0, 20.0);
    // A mask much larger than the image: only the image box is painted.
    let mesh = textured_mesh(
        &view,
        &square(0.0, 0.0, 30.0, 30.0),
        image,
        TextureId::default(),
    )
    .expect("the mask overlaps the image");
    for v in &mesh.vertices {
        let world = view.screen_to_world(v.pos);
        assert!(
            (9.99..=20.01).contains(&world.x) && (9.99..=20.01).contains(&world.y),
            "{world:?}"
        );
        assert!((-1e-3..=1.001).contains(&v.uv.x) && (-1e-3..=1.001).contains(&v.uv.y));
    }
    // A mask beside the image paints nothing.
    assert!(
        textured_mesh(
            &view,
            &square(40.0, 40.0, 50.0, 50.0),
            image,
            TextureId::default()
        )
        .is_none()
    );
}
