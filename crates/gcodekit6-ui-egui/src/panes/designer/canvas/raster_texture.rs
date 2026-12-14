//! Paints a raster image shape's picture inside its box on the design canvas, or, for a
//! masked image, only inside its mask boundary.
//!
//! The image is decoded once (from the shape's in-memory bytes, else its original file) and
//! uploaded as an egui texture, cached in the context's temporary memory by shape id, byte
//! length and path, so a frame does not decode it again. A picture that cannot be decoded
//! is remembered as such and leaves only the box.
//!
//! Dependencies: `egui`, `image`, `gcodekit6-designer` (model).

use std::collections::HashMap;
use std::path::PathBuf;

use egui::{Color32, Painter, Rect, TextureHandle, TextureOptions};
use gcodekit6_designer::model::RasterImage;

use super::CanvasView;

/// Longest side of a canvas picture in pixels; larger images are scaled down to fit the GPU's
/// texture limit (the G-code still uses the full image).
const MAX_SIDE: u32 = 4096;

/// What identifies one decoded picture: drawing object id, byte length, original file.
type Key = (u64, usize, Option<PathBuf>);

/// Decoded pictures by [`Key`]; `None` for one that failed to decode.
type Cache = HashMap<Key, Option<TextureHandle>>;

/// Paints `raster`'s picture stretched over its box.
///
/// # Arguments
/// * `painter` - Painter clipped to the canvas.
/// * `view` - The view to paint with.
/// * `object_id` - The drawing object's id (unique per shape; every imported raster's own
///   `id` is 0).
/// * `raster` - The image shape.
pub fn paint(painter: &Painter, view: &CanvasView, object_id: u64, raster: &RasterImage) {
    let Some(texture) = texture(painter.ctx(), object_id, raster) else {
        return;
    };
    let (x0, y0, x1, y1) = raster.bounds();
    let rect = Rect::from_two_pos(view.to_screen(x0, y0), view.to_screen(x1, y1));
    let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    painter.image(texture.id(), rect, uv, Color32::WHITE);
}

/// Paints `raster`'s picture stretched over its box, shown only inside `mask` (world
/// coordinates, even-odd).
///
/// # Arguments
/// * `painter` - Painter clipped to the canvas.
/// * `view` - The view to paint with.
/// * `object_id` - The drawing object's id.
/// * `raster` - The image shape.
/// * `mask` - The mask boundary's path.
pub fn paint_masked(
    painter: &Painter,
    view: &CanvasView,
    object_id: u64,
    raster: &RasterImage,
    mask: &lyon::path::Path,
) {
    let Some(texture) = texture(painter.ctx(), object_id, raster) else {
        return;
    };
    if let Some(mesh) = super::area_fill::textured_mesh(view, mask, raster.bounds(), texture.id()) {
        painter.add(egui::Shape::mesh(mesh));
    }
}

/// The texture of `raster`'s picture, decoded and uploaded on first use.
fn texture(ctx: &egui::Context, object_id: u64, raster: &RasterImage) -> Option<TextureHandle> {
    let cache_id = egui::Id::unique("gcodekit6-designer-raster-textures");
    let key: Key = (
        object_id,
        raster.image_data.len(),
        raster.original_path.clone(),
    );
    if let Some(cached) = ctx.data(|d| {
        d.get_temp::<Cache>(cache_id)
            .and_then(|cache| cache.get(&key).cloned())
    }) {
        return cached;
    }
    let decoded = decode(object_id, raster).map(|image| {
        let size = [image.width() as usize, image.height() as usize];
        let pixels = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
        ctx.load_texture(
            format!("raster-image-{}", object_id),
            pixels,
            TextureOptions::LINEAR,
        )
    });
    ctx.data_mut(|d| {
        let cache = d.get_temp_mut_or_default::<Cache>(cache_id);
        // One picture per shape: drop the shape's older pictures.
        cache.retain(|(id, ..), _| *id != object_id);
        cache.insert(key, decoded.clone());
    });
    decoded
}

/// `raster`'s picture as RGBA pixels, from its bytes, else its original file.
fn decode(object_id: u64, raster: &RasterImage) -> Option<image::RgbaImage> {
    let image = if raster.image_data.is_empty() {
        image::open(raster.original_path.as_ref()?)
    } else {
        image::load_from_memory(&raster.image_data)
    };
    match image {
        Ok(image) if image.width() > MAX_SIDE || image.height() > MAX_SIDE => {
            Some(image.thumbnail(MAX_SIDE, MAX_SIDE).to_rgba8())
        }
        Ok(image) => Some(image.to_rgba8()),
        Err(error) => {
            tracing::warn!(id = object_id, %error, "raster image not decoded for the canvas");
            None
        }
    }
}
