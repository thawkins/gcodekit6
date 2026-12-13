//! The fill of a Shade on the canvas: its boundary tessellated with the even-odd rule (holes
//! stay empty, as they are engraved) into one translucent mesh.
//!
//! Dependencies: `egui` (mesh), `lyon` (fill tessellation), `gcodekit6-designer` (model).

use egui::{Color32, Mesh, Pos2};
use gcodekit6_designer::model::DesignShade;
use lyon::tessellation::{
    BuffersBuilder, FillOptions, FillRule, FillTessellator, FillVertex, VertexBuffers,
};

use super::CanvasView;

/// The fill colour: orange at about 35 % opacity, so the outline and grid show through.
pub const SHADE_FILL: Color32 = Color32::from_rgba_premultiplied(90, 50, 0, 90);

/// The tessellation tolerance, in screen points.
const TOLERANCE_PT: f32 = 0.25;

/// The shade's filled area as a mesh in screen points, or `None` when it has no area.
///
/// # Arguments
/// * `view` - The canvas view (world to screen).
/// * `shade` - The shade to fill (its rotation applied).
/// * `color` - The fill colour.
pub fn fill_mesh(view: &CanvasView, shade: &DesignShade, color: Color32) -> Option<Mesh> {
    let path = shade.boundary.rotated_render();
    let tolerance = TOLERANCE_PT / view.zoom().max(1e-6);
    let mut buffers: VertexBuffers<Pos2, u32> = VertexBuffers::new();
    FillTessellator::new()
        .tessellate_path(
            &path,
            &FillOptions::tolerance(tolerance).with_fill_rule(FillRule::EvenOdd),
            &mut BuffersBuilder::new(&mut buffers, |v: FillVertex| {
                let p = v.position();
                view.to_screen(f64::from(p.x), f64::from(p.y))
            }),
        )
        .ok()?;
    if buffers.indices.is_empty() {
        return None;
    }
    let mut mesh = Mesh::default();
    for pos in buffers.vertices {
        mesh.colored_vertex(pos, color);
    }
    mesh.indices = buffers.indices;
    Some(mesh)
}
