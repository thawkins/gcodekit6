//! Filled areas on the canvas: a closed path tessellated with the even-odd rule (holes stay
//! empty, as they are engraved) into one mesh, either a flat translucent colour (a shade) or
//! a raster image's picture clipped to the path (a masked image).
//!
//! Dependencies: `egui` (mesh), `lyon` (fill tessellation), `gcodekit6-designer` (model).

use egui::{Color32, Mesh, Pos2, TextureId};
use gcodekit6_designer::model::DesignShade;
use lyon::math::Point;
use lyon::path::Path;
use lyon::tessellation::{
    BuffersBuilder, FillOptions, FillRule, FillTessellator, FillVertex, VertexBuffers,
};

use super::CanvasView;

/// The shade fill colour: orange at about 35 % opacity, so the outline and grid show through.
pub const SHADE_FILL: Color32 = Color32::from_rgba_premultiplied(90, 50, 0, 90);

/// The tessellation tolerance, in screen points.
const TOLERANCE_PT: f32 = 0.25;

/// `path`'s even-odd fill as world-space triangles, or `None` when it has no area.
fn tessellate(view: &CanvasView, path: &Path) -> Option<VertexBuffers<Point, u32>> {
    let tolerance = TOLERANCE_PT / view.zoom().max(1e-6);
    let mut buffers: VertexBuffers<Point, u32> = VertexBuffers::new();
    FillTessellator::new()
        .tessellate_path(
            path,
            &FillOptions::tolerance(tolerance).with_fill_rule(FillRule::EvenOdd),
            &mut BuffersBuilder::new(&mut buffers, |v: FillVertex| v.position()),
        )
        .ok()?;
    (!buffers.indices.is_empty()).then_some(buffers)
}

/// `path`'s area as a mesh in screen points: each world vertex placed by the view and
/// given its colour and texture coordinate by `vertex`.
fn mesh(
    view: &CanvasView,
    path: &Path,
    texture: TextureId,
    vertex: impl Fn(Point) -> (Pos2, Color32),
) -> Option<Mesh> {
    let buffers = tessellate(view, path)?;
    let mut mesh = Mesh::with_texture(texture);
    for p in buffers.vertices {
        let (uv, color) = vertex(p);
        mesh.vertices.push(egui::epaint::Vertex {
            pos: view.to_screen(f64::from(p.x), f64::from(p.y)),
            uv,
            color,
        });
    }
    mesh.indices = buffers.indices;
    Some(mesh)
}

/// The shade's filled area as a mesh in screen points, or `None` when it has no area.
///
/// # Arguments
/// * `view` - The canvas view (world to screen).
/// * `shade` - The shade to fill (its rotation applied).
/// * `color` - The fill colour.
pub fn fill_mesh(view: &CanvasView, shade: &DesignShade, color: Color32) -> Option<Mesh> {
    let path = shade.boundary.rotated_render();
    mesh(view, &path, TextureId::default(), |_| {
        (egui::epaint::WHITE_UV, color)
    })
}

/// A picture stretched over the world box `bounds` and shown only inside `mask`, as a mesh
/// in screen points, or `None` when the mask has no area.
///
/// # Arguments
/// * `view` - The canvas view (world to screen).
/// * `mask` - The clipping path, world coordinates.
/// * `bounds` - The picture's box `(x0, y0, x1, y1)`, world coordinates (Y up).
/// * `texture` - The picture.
pub fn textured_mesh(
    view: &CanvasView,
    mask: &Path,
    bounds: (f64, f64, f64, f64),
    texture: TextureId,
) -> Option<Mesh> {
    let (x0, y0, x1, y1) = bounds;
    let (w, h) = ((x1 - x0).max(1e-9), (y1 - y0).max(1e-9));
    mesh(view, mask, texture, |p| {
        // The texture's top row is the image's top edge (world y1).
        let u = (f64::from(p.x) - x0) / w;
        let v = (y1 - f64::from(p.y)) / h;
        (egui::pos2(u as f32, v as f32), Color32::WHITE)
    })
}
