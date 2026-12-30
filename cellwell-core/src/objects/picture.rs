//! A picture of an object on the system's clipboard, for any program to paste.

use agg_gui::grid::Area;
use agg_gui::{Framebuffer, GfxCtx, framebuffer::unpremultiply_rgba_inplace};
use gridcraft_engine::model::ObjKind;

use super::paint::{Drawn, Scene, object};
use crate::geometry::View;

/// Pixels for one of the sheet's units: enough for a sharp print.
const SHARP: f64 = 2.0;
/// The most pixels along a side.
const LONGEST: f64 = 8192.0;

/// Copies what was asked for as it looks on the sheet of `scene`, without what is around it.
pub(crate) fn copy(scene: &Scene<'_>) {
    let book_asks = scene.picturing.take();
    let Some((wanted, anchor)) = super::all(scene.wb, scene.sheet)
        .into_iter()
        .find(|(o, _)| Some(*o) == book_asks)
    else {
        return;
    };
    let (w, h) = (f64::from(anchor.width), f64::from(anchor.height));
    // A line can be flat, and a turned shape reaches out of its box.
    let shape = scene.sheet.shapes.iter().find(|s| s.id == wanted.id);
    let edge = match shape.filter(|_| wanted.kind == ObjKind::Shape) {
        Some(shape) if shape.rotation != 0.0 => (w.hypot(h) - w.min(h)) / 2.0 + 4.0,
        Some(_) => 4.0,
        None => 0.0,
    };
    let (wide, tall) = (w + 2.0 * edge, h + 2.0 * edge);
    let zoom = SHARP.min(LONGEST / wide.max(tall).max(1.0));
    let (wide, tall) = ((wide * zoom).ceil().max(1.0), (tall * zoom).ceil().max(1.0));
    let mut view = View::new(scene.view.rows, scene.view.cols, wide, tall);
    view.zoom = zoom;
    let mut pixels = Framebuffer::new(wide as u32, tall as u32);
    let from = edge * zoom;
    let area = Area::new(from, from, from + w * zoom, from + h * zoom);
    let scene = Scene {
        view: &view,
        ..*scene
    };
    let mut drawn = Drawn::default();
    object(
        &mut GfxCtx::new(&mut pixels),
        &scene,
        &mut drawn,
        wanted,
        area,
    );
    let mut rgba = pixels.pixels_flipped();
    unpremultiply_rgba_inplace(&mut rgba);
    agg_gui::clipboard::set_image_rgba(&rgba, pixels.width(), pixels.height());
}
