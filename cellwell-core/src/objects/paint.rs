//! Draws charts, pictures and shapes over the cells, and sparklines in them.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;

use agg_gui::grid::{Area, Pane};
use agg_gui::text::measure_advance;
use agg_gui::{Color, DrawCtx, LineJoin};
use gridcraft_chart::Prim;
use gridcraft_engine::core::{CellRef, Value};
use gridcraft_engine::model::{
    CellPicture, Chart, Image, ObjKind, Shape, ShapeKind, ShapeTextAlign, ShapeTextAnchor, Sheet,
    Workbook,
};

use gridcraft_engine::model::ObjRef;

use super::prims::{self, ChartText};
use super::widgets::{self, Working};
use super::{Origin, all, equation, icons};
use crate::book::SheetKey;
use crate::fonts::{FontBook, PX_PER_POINT};
use crate::geometry::{View, pos};
use crate::look::{color, wrap};

/// The most values of a sparkline that are drawn.
const MOST_VALUES: usize = 10_000;

/// Decoded pixels, and how many across and down.
type Pixels = (Arc<Vec<u8>>, u32, u32);

/// A picture ready to draw, and the encoded bytes it came from, which are how it is found.
struct Picture {
    source: Arc<Vec<u8>>,
    pixels: Option<Pixels>,
}

/// What the engine made of the charts and sparklines, kept until the sheet changes.
#[derive(Default)]
pub(crate) struct Drawn {
    key: Option<(SheetKey, u64)>,
    charts: HashMap<u32, Vec<Prim>>,
    sparks: HashMap<CellRef, ((f64, f64), Vec<Prim>)>,
    pictures: Vec<Picture>,
    /// Those that are the content of a cell.
    in_cells: Vec<(Arc<CellPicture>, Option<Pixels>)>,
    /// The background repeated into a larger tile, and the encoded bytes it came from.
    tiled: Option<(Arc<Vec<u8>>, Pixels)>,
}

impl Drawn {
    fn sync(&mut self, key: SheetKey, zoom: f64) {
        let key = (key, zoom.to_bits());
        if self.key != Some(key) {
            self.key = Some(key);
            self.charts.clear();
            self.sparks.clear();
        }
    }

    fn chart(
        &mut self,
        wb: &Workbook,
        sheet: usize,
        chart: &Chart,
        fonts: &FontBook,
        zoom: f64,
    ) -> &[Prim] {
        self.charts.entry(chart.id).or_insert_with(|| {
            let data = gridcraft_chart::resolve(wb, sheet, chart);
            let pixels = zoom * agg_gui::device_scale::device_scale();
            let text = ChartText { fonts, pixels };
            let (w, h) = (chart.anchor.width, chart.anchor.height);
            gridcraft_chart::render(chart, &data, w, h, &text)
        })
    }

    fn picture(&mut self, image: &Image) -> Option<Pixels> {
        let found = self
            .pictures
            .iter()
            .position(|p| Arc::ptr_eq(&p.source, &image.data));
        let index = found.unwrap_or_else(|| {
            let decoded = agg_gui::decode_image_bytes(&image.data);
            self.pictures.push(Picture {
                source: Arc::clone(&image.data),
                pixels: decoded.map(|d| (Arc::new(d.rgba), d.width, d.height)),
            });
            self.pictures.len() - 1
        });
        self.pictures[index].pixels.clone()
    }

    fn in_cell(&mut self, picture: &Arc<CellPicture>) -> Option<Pixels> {
        let found = self
            .in_cells
            .iter()
            .position(|(p, _)| Arc::ptr_eq(p, picture));
        let index = found.unwrap_or_else(|| {
            let decoded = agg_gui::decode_image_bytes(&picture.data);
            let pixels = decoded.map(|d| (Arc::new(d.rgba), d.width, d.height));
            self.in_cells.push((Arc::clone(picture), pixels));
            self.in_cells.len() - 1
        });
        self.in_cells[index].1.clone()
    }

    /// A picture to be laid side by side. One of a few pixels is first repeated into a larger
    /// one, as it would take thousands of copies to cover the sheet.
    fn tile(&mut self, image: &Image) -> Option<Pixels> {
        const ENOUGH: u32 = 256;
        let (pixels, w, h) = self.picture(image)?;
        if w >= ENOUGH && h >= ENOUGH {
            return Some((pixels, w, h));
        }
        if let Some((source, tile)) = &self.tiled
            && Arc::ptr_eq(source, &image.data)
        {
            return Some(tile.clone());
        }
        let (across, down) = (ENOUGH.div_ceil(w.max(1)), ENOUGH.div_ceil(h.max(1)));
        let mut wide = Vec::with_capacity(pixels.len() * across as usize);
        for row in pixels.chunks_exact(w.max(1) as usize * 4) {
            for _ in 0..across {
                wide.extend_from_slice(row);
            }
        }
        let tile = (Arc::new(wide.repeat(down as usize)), w * across, h * down);
        self.tiled = Some((Arc::clone(&image.data), tile.clone()));
        Some(tile)
    }

    /// Lets go of pictures no longer in the workbook.
    fn forget(&mut self, wb: &Workbook) {
        self.pictures.retain(|p| {
            let mut images = wb.sheets.iter().flat_map(|s| &s.images);
            images.any(|i| Arc::ptr_eq(&i.data, &p.source))
        });
        self.in_cells.retain(|(picture, _)| {
            let mut cells = wb.sheets.iter().flat_map(|s| s.cell_pictures.values());
            cells.any(|p| Arc::ptr_eq(p, picture))
        });
    }
}

/// What the painting of a frame goes by.
pub(crate) struct Scene<'a> {
    pub view: &'a View<'a>,
    pub wb: &'a Workbook,
    pub sheet: &'a Sheet,
    pub key: SheetKey,
    pub fonts: &'a FontBook,
    /// The control being pressed.
    pub working: Option<Working>,
    /// The rows of tiles scrolled past in each slicer.
    pub slicers: &'a HashMap<u32, usize>,
    /// The object that a picture is to be copied of.
    pub picturing: &'a Cell<Option<ObjRef>>,
}

/// Draws the pictures that are the content of cells, as large as fits with their own shape.
pub(crate) fn cell_pictures(
    ctx: &mut dyn DrawCtx,
    scene: &Scene<'_>,
    drawn: &mut Drawn,
    pane: &Pane,
) {
    let view = scene.view;
    let rows = pane.rows.start as u32..pane.rows.end as u32;
    let rows = CellRef::new(rows.start, 0)..CellRef::new(rows.end, 0);
    for (cell, picture) in scene.sheet.cell_pictures.range(rows) {
        if !pane.cols.contains(&(cell.col as usize)) {
            continue;
        }
        let whole = scene.sheet.merge_at(*cell);
        let a = whole.map_or_else(
            || view.cell(pos(*cell)),
            |m| view.range(crate::geometry::block(m)),
        );
        let room = (a.width() - 3.0, a.height() - 3.0);
        let Some((pixels, w, h)) = drawn.in_cell(picture) else {
            continue;
        };
        if room.0 < 1.0 || room.1 < 1.0 || w == 0 || h == 0 {
            continue;
        }
        let fit = (room.0 / f64::from(w)).min(room.1 / f64::from(h));
        let (wide, tall) = (f64::from(w) * fit, f64::from(h) * fit);
        let x = (a.left + a.right - 1.0 - wide) / 2.0;
        let y = view.height - (a.top + a.bottom - 1.0 + tall) / 2.0;
        ctx.draw_image_rgba_arc(&pixels, w, h, x, y, wide, tall);
    }
}

/// Draws the sparklines of the cells in a pane, under the grid's other marks.
pub(crate) fn sparklines(ctx: &mut dyn DrawCtx, scene: &Scene<'_>, drawn: &mut Drawn, pane: &Pane) {
    let view = scene.view;
    drawn.sync(scene.key, view.zoom);
    for spark in &scene.sheet.sparklines {
        let cell = spark.cell;
        if !pane.rows.contains(&(cell.row as usize)) || !pane.cols.contains(&(cell.col as usize)) {
            continue;
        }
        let whole = scene.sheet.merge_at(cell);
        let a = whole.map_or_else(
            || view.cell(pos(cell)),
            |m| view.range(crate::geometry::block(m)),
        );
        let size = (a.width() / view.zoom, a.height() / view.zoom);
        let kept = drawn.sparks.get(&cell).filter(|(s, _)| *s == size);
        if kept.is_none() {
            let found =
                gridcraft_engine::calc::evaluate(scene.wb, scene.key.sheet, cell, &spark.source);
            let values: Vec<Option<f64>> = match found {
                Value::Array(a) => a.iter().take(MOST_VALUES).map(Value::as_f64).collect(),
                one => vec![one.as_f64()],
            };
            let ink = color(spark.color, scene.wb).unwrap_or(Color::from_rgb8(0x15, 0x60, 0x82));
            let part = |v: f32| (v * 255.0).round() as u8;
            let ink = [part(ink.r), part(ink.g), part(ink.b), 255];
            let (w, h) = (size.0 as f32, size.1 as f32);
            let shapes =
                gridcraft_chart::render_sparkline(spark.kind, &values, ink, spark.markers, w, h);
            drawn.sparks.insert(cell, (size, shapes));
        }
        if let Some((_, shapes)) = drawn.sparks.get(&cell) {
            prims::paint(
                ctx,
                scene.fonts,
                shapes,
                (a.left, view.height - a.top),
                view.zoom,
            );
        }
    }
}

/// The sheet's background picture, side by side at its own size, under the cells.
pub(crate) fn background(ctx: &mut dyn DrawCtx, scene: &Scene<'_>, drawn: &mut Drawn, pane: &Pane) {
    let (view, clip) = (scene.view, pane.clip);
    let mut images = scene.sheet.images.iter();
    let Some(image) = images.find(|i| super::is_background(i)) else {
        return;
    };
    let Some((pixels, w, h)) = drawn.tile(image) else {
        return;
    };
    let origin = Origin::of(view, pane);
    let (wide, tall) = (f64::from(w) * view.zoom, f64::from(h) * view.zoom);
    let first = |from: f64, start: f64, size: f64| start + ((from - start) / size).floor() * size;
    let mut top = first(clip.top, origin.y, tall);
    while top < clip.bottom {
        let mut left = first(clip.left, origin.x, wide);
        while left < clip.right {
            let bottom = view.height - top - tall;
            ctx.draw_image_rgba_arc(&pixels, w, h, left, bottom, wide, tall);
            left += wide;
        }
        top += tall;
    }
}

/// Draws the objects that reach into a pane.
pub(crate) fn objects(ctx: &mut dyn DrawCtx, scene: &Scene<'_>, drawn: &mut Drawn, pane: &Pane) {
    let (view, sheet) = (scene.view, scene.sheet);
    if sheet.object_anchors().next().is_none() {
        return;
    }
    drawn.sync(scene.key, view.zoom);
    drawn.forget(scene.wb);
    let origin = Origin::of(view, pane);
    for (object, anchor) in all(scene.wb, sheet) {
        let a = origin.area(view, &anchor);
        let clip = pane.clip;
        // A line can be flat, and a turned shape reaches out of its box.
        let reach = if object.kind == ObjKind::Shape {
            a.width().max(a.height()) + 4.0
        } else {
            0.0
        };
        let outside = a.right + reach < clip.left
            || a.left - reach > clip.right
            || a.bottom + reach < clip.top
            || a.top - reach > clip.bottom;
        if !outside {
            self::object(ctx, scene, drawn, object, a);
        }
    }
}

/// Draws one object where it is to be.
pub(super) fn object(
    ctx: &mut dyn DrawCtx,
    scene: &Scene<'_>,
    drawn: &mut Drawn,
    object: ObjRef,
    a: Area,
) {
    let (view, sheet) = (scene.view, scene.sheet);
    match object.kind {
        ObjKind::Chart => {
            let Some(chart) = sheet.charts.iter().find(|c| c.id == object.id) else {
                return;
            };
            let shapes = drawn.chart(scene.wb, scene.key.sheet, chart, scene.fonts, view.zoom);
            prims::paint(
                ctx,
                scene.fonts,
                shapes,
                (a.left, view.height - a.top),
                view.zoom,
            );
        }
        ObjKind::Image => {
            let Some(image) = sheet.images.iter().find(|i| i.id == object.id) else {
                return;
            };
            let (x, y) = (a.left, view.height - a.bottom);
            match drawn.picture(image) {
                Some((pixels, w, h)) => {
                    ctx.draw_image_rgba_arc(&pixels, w, h, x, y, a.width(), a.height());
                }
                // One that cannot be read still shows where it is.
                None => {
                    ctx.set_stroke_color(Color::from_rgb8(0x9a, 0xa2, 0xae));
                    ctx.set_line_width(1.0);
                    ctx.begin_path();
                    ctx.rect(x + 0.5, y + 0.5, a.width() - 1.0, a.height() - 1.0);
                    ctx.move_to(x, y);
                    ctx.line_to(a.right, view.height - a.top);
                    ctx.stroke();
                }
            }
        }
        ObjKind::Slicer => {
            if let Some(slicer) = sheet.slicers.iter().find(|s| s.id == object.id) {
                widgets::paint_slicer(ctx, scene, slicer, a);
            }
        }
        ObjKind::Control => {
            if let Some(control) = sheet.controls.iter().find(|c| c.id == object.id) {
                widgets::paint_control(ctx, scene, control, a);
            }
        }
        ObjKind::Equation => {
            if let Some(shape) = sheet.shapes.iter().find(|s| s.id == object.id) {
                equation::paint(ctx, scene, shape, a);
            }
        }
        ObjKind::Shape => {
            if let Some(shape) = sheet.shapes.iter().find(|s| s.id == object.id) {
                paint_shape(ctx, scene, shape, a);
            }
        }
    }
}

fn paint_shape(ctx: &mut dyn DrawCtx, scene: &Scene<'_>, shape: &Shape, a: Area) {
    let (view, wb) = (scene.view, scene.wb);
    let format = &shape.format;
    let (w, h) = (a.width(), a.height());
    ctx.save();
    // From here on, the middle of the shape is the origin, and turning is about it.
    ctx.translate(
        (a.left + a.right) / 2.0,
        view.height - (a.top + a.bottom) / 2.0,
    );
    if shape.rotation.is_finite() && shape.rotation != 0.0 {
        ctx.rotate(-f64::from(shape.rotation).to_radians());
    }
    let words = matches!(
        shape.kind,
        ShapeKind::WordArt | ShapeKind::Equation | ShapeKind::Icon
    );
    let fill = color(shape.fill, wb).filter(|_| !words);
    let wide = format
        .stroke_width_pt()
        .map(|pt| pt * PX_PER_POINT * view.zoom);
    let line = color(shape.line, wb)
        .filter(|_| !format.no_line && !words)
        .map(|c| (c, wide.unwrap_or(view.zoom).max(0.5)));
    let (left, bottom) = (-w / 2.0, -h / 2.0);
    let finish = |ctx: &mut dyn DrawCtx, fill: Option<Color>| {
        if let Some(fill) = fill {
            ctx.set_fill_color(fill);
            ctx.fill();
        }
        if let Some((color, width)) = line {
            ctx.set_stroke_color(color);
            ctx.set_line_width(width);
            ctx.stroke();
        }
    };
    ctx.begin_path();
    match shape.kind {
        ShapeKind::Line | ShapeKind::Arrow => {
            ctx.move_to(left, -bottom);
            ctx.line_to(-left, bottom);
            finish(ctx, None);
            if shape.kind == ShapeKind::Arrow
                && let Some((color, width)) = line
            {
                let long = w.hypot(h).max(1.0);
                let (dx, dy) = (w / long, -h / long);
                let size = (width * 4.0).max(8.0 * view.zoom);
                let side = size * 0.42;
                ctx.set_fill_color(color);
                ctx.begin_path();
                ctx.move_to(-left, bottom);
                ctx.line_to(
                    -left - size * dx - side * dy,
                    bottom - size * dy + side * dx,
                );
                ctx.line_to(
                    -left - size * dx + side * dy,
                    bottom - size * dy - side * dx,
                );
                ctx.close_path();
                ctx.fill();
            }
        }
        ShapeKind::Ellipse => {
            // Four curves, close enough to an ellipse that no eye can tell.
            let (rx, ry) = (w / 2.0, h / 2.0);
            let k = 0.552_284_75;
            ctx.move_to(rx, 0.0);
            ctx.cubic_to(rx, k * ry, k * rx, ry, 0.0, ry);
            ctx.cubic_to(-k * rx, ry, -rx, k * ry, -rx, 0.0);
            ctx.cubic_to(-rx, -k * ry, -k * rx, -ry, 0.0, -ry);
            ctx.cubic_to(k * rx, -ry, rx, -k * ry, rx, 0.0);
            ctx.close_path();
            finish(ctx, fill);
        }
        ShapeKind::Triangle => {
            ctx.move_to(0.0, -bottom);
            ctx.line_to(-left, bottom);
            ctx.line_to(left, bottom);
            ctx.close_path();
            finish(ctx, fill);
        }
        ShapeKind::RoundedRectangle => {
            ctx.rounded_rect(left, bottom, w, h, w.min(h) / 6.0);
            finish(ctx, fill);
        }
        ShapeKind::Ink => {
            let mut points = shape.text.split(';').filter_map(|p| {
                let (x, y) = p.split_once(',')?;
                let (x, y) = (x.parse::<f64>().ok()?, y.parse::<f64>().ok()?);
                Some((left + x * view.zoom, -bottom - y * view.zoom))
            });
            if let Some((x, y)) = points.next() {
                ctx.move_to(x, y);
                points.for_each(|(x, y)| ctx.line_to(x, y));
            }
            finish(ctx, None);
        }
        ShapeKind::Rectangle | ShapeKind::TextBox => {
            ctx.rect(left, bottom, w, h);
            finish(ctx, fill);
        }
        ShapeKind::WordArt | ShapeKind::Equation | ShapeKind::Icon => {}
    }
    let icon = shape.kind == ShapeKind::Icon && {
        let size = w.min(h);
        let color = color(shape.fill, wb).unwrap_or(Color::black());
        icons::paint(ctx, &shape.text, (-size / 2.0, -size / 2.0), size, color)
    };
    // An icon of a name that is not known here says it.
    if !icon && !shape.text.is_empty() && !matches!(shape.kind, ShapeKind::Ink) {
        shape_text(ctx, scene, shape, (w, h));
    }
    ctx.restore();
}

/// The text of a shape, in its own coordinates.
fn shape_text(ctx: &mut dyn DrawCtx, scene: &Scene<'_>, shape: &Shape, (w, h): (f64, f64)) {
    let (zoom, format) = (scene.view.zoom, &shape.format);
    let boxed = shape.kind == ShapeKind::TextBox;
    let name = format.font.as_deref().unwrap_or("");
    let font = scene.fonts.face(name, format.bold, format.italic);
    let size = f64::from(format.font_size.unwrap_or(11.0)) * PX_PER_POINT * zoom;
    let pad = 4.0 * zoom;
    let room = (w - 2.0 * pad).max(size);
    let mut all = wrap(&shape.text, room, |t| measure_advance(font, t, size));
    for line in &mut all {
        line.take_apart(scene.fonts, font, (format.bold, format.italic), size, None);
    }
    let step = size * 1.2;
    let align = format.align.unwrap_or(if boxed {
        ShapeTextAlign::Left
    } else {
        ShapeTextAlign::Center
    });
    let tall = step * all.len() as f64;
    // Down from the top of the shape.
    let from = match format.anchor.unwrap_or(if boxed {
        ShapeTextAnchor::Top
    } else {
        ShapeTextAnchor::Middle
    }) {
        ShapeTextAnchor::Top => pad,
        ShapeTextAnchor::Middle => (h - tall) / 2.0,
        ShapeTextAnchor::Bottom => h - pad - tall,
    };
    let ink = format.text_color.and_then(|c| color(c, scene.wb));
    ctx.save();
    if !matches!(shape.kind, ShapeKind::WordArt) {
        ctx.clip_rect(-w / 2.0, -h / 2.0, w, h);
    }
    ctx.set_font(Arc::clone(font));
    ctx.set_font_size(size);
    for (i, line) in all.iter().enumerate() {
        let wide = line.width;
        let x = match align {
            ShapeTextAlign::Left => -w / 2.0 + pad,
            ShapeTextAlign::Center => -wide / 2.0,
            ShapeTextAlign::Right => w / 2.0 - pad - wide,
        };
        let y = h / 2.0 - from - step * i as f64 - size * 0.92;
        if let Some(shadow) = format.text_shadow.and_then(|c| color(c, scene.wb)) {
            ctx.set_fill_color(shadow);
            line.draw(ctx, font, x + 2.0 * zoom, y - 2.0 * zoom);
        }
        // Half of it lies outside the letters, and the other half under them.
        if let Some((edge, width)) = format.text_outline
            && let Some(edge) = color(edge, scene.wb)
        {
            ctx.set_stroke_color(edge);
            ctx.set_line_width(f64::from(width).clamp(0.5, 40.0) * PX_PER_POINT * zoom);
            ctx.set_line_join(LineJoin::Round);
            line.outline(ctx, font, size, x, y);
        }
        ctx.set_fill_color(ink.unwrap_or(Color::black()));
        line.draw(ctx, font, x, y);
    }
    ctx.restore();
}
