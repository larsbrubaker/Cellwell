//! Drawing on the sheet with a pen, and rubbing strokes out. The engine keeps which tool is in
//! use; Escape puts it down.

use agg_gui::{Color, DrawCtx, Point};
use gridcraft_engine::cmd::draw::ink_points;
use gridcraft_engine::core::RangeRef;
use gridcraft_engine::model::{ObjKind, ObjRef, ShapeKind};
use serde_json::{Value as Json, json};

use super::{Origin, all};
use crate::geometry::{block, cell_ref};
use crate::grid::Grid;

/// How near a stroke the eraser has to come.
const NEAR: f64 = 7.0;
/// Points closer than this add nothing to a stroke.
const STEP: f64 = 1.5;

/// What the pointer does on the sheet instead of selecting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tool {
    Pen,
    Eraser,
    /// Borders of the cells dragged over.
    Border(Edge),
}

/// Which borders a drag over cells changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edge {
    Outline,
    Grid,
    /// Takes them away.
    None,
}

impl Edge {
    pub fn of(name: &str) -> Option<Edge> {
        Some(match name {
            "outline" => Edge::Outline,
            "grid" => Edge::Grid,
            "none" => Edge::None,
            _ => return None,
        })
    }
}

fn distance(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let long = dx * dx + dy * dy;
    let t = if long > 0.0 {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / long).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.x - a.x - t * dx).hypot(p.y - a.y - t * dy)
}

impl Grid {
    pub(crate) fn tool(&self) -> Option<Tool> {
        let book = self.book.borrow();
        match book.session.draw_tool.as_str() {
            "pen" => Some(Tool::Pen),
            "eraser" => Some(Tool::Eraser),
            _ => book.border_tool.map(Tool::Border),
        }
    }

    /// Puts the tool down; `false` when none is in use.
    pub(crate) fn put_down(&mut self) -> bool {
        let held = self.tool().is_some();
        if held {
            self.ink.clear();
            let mut book = self.book.borrow_mut();
            book.run("draw.lasso", json!({}));
            book.border_tool = None;
            agg_gui::animation::request_draw();
        }
        held
    }

    /// Goes on with the stroke, or rubs out what is under the eraser.
    pub(crate) fn draw_to(&mut self, tool: Tool, pos: Point) {
        match tool {
            Tool::Pen => {
                let far = |last: &Point| (last.x - pos.x).hypot(last.y - pos.y) >= STEP;
                if self.ink.last().is_none_or(far) {
                    self.ink.push(pos);
                }
            }
            // Only where it began and where it is matter.
            Tool::Border(_) => {
                self.ink.truncate(1);
                self.ink.push(pos);
            }
            Tool::Eraser => {
                if let Some(object) = self.stroke_at(pos) {
                    let params = json!({"kind": object.kind.name(), "id": object.id});
                    self.book.borrow_mut().run("object.delete", params);
                }
            }
        }
        agg_gui::animation::request_draw();
    }

    /// The cells a border tool was dragged over.
    fn bordered(&self) -> Option<RangeRef> {
        let view = self.view()?;
        let area = view.cells();
        let at = |p: &Point| {
            let x = p.x.clamp(area.left, (area.right - 1.0).max(area.left));
            let y = p.y.clamp(area.top, (area.bottom - 1.0).max(area.top));
            view.nearest_cell(Point::new(x, y)).map(cell_ref)
        };
        Some(RangeRef::new(at(self.ink.first()?)?, at(self.ink.last()?)?))
    }

    /// Changes the borders of the cells dragged over.
    fn finish_borders(&mut self, edge: Edge) {
        let range = self.bordered().map(|r| r.a1());
        self.ink.clear();
        let (id, params) = match edge {
            Edge::Outline => (
                "home.drawBorder",
                json!({"range": range, "edge": "outline"}),
            ),
            Edge::Grid => ("home.drawBorder", json!({"range": range, "edge": "grid"})),
            Edge::None => ("home.borders", json!({"range": range, "preset": "none"})),
        };
        if range.is_some() {
            self.book.borrow_mut().run(id, params);
        }
        agg_gui::animation::request_draw();
    }

    /// Keeps the stroke that was drawn.
    pub(crate) fn finish_stroke(&mut self) {
        if let Some(Tool::Border(edge)) = self.tool() {
            return self.finish_borders(edge);
        }
        let mut points = std::mem::take(&mut self.ink);
        // A dot is a stroke too.
        if let [only] = points[..] {
            points.push(Point::new(only.x + 1.0, only.y));
        }
        let (Some(view), Some(first)) = (self.view(), points.first()) else {
            return;
        };
        let panes = view.panes();
        let Some(pane) = panes.iter().find(|p| p.clip.contains(*first)) else {
            return;
        };
        let origin = Origin::of(&view, pane);
        // The stroke keeps its shape, and lies as far along the columns as it was drawn.
        let xs = || points.iter().map(|p| p.x);
        let left = xs().fold(f64::INFINITY, f64::min);
        let right = xs().fold(f64::NEG_INFINITY, f64::max);
        let start = origin.begins_at(left, right);
        let points: Vec<Json> = points
            .iter()
            .map(|p| {
                json!([
                    start + (p.x - left) / origin.zoom,
                    (p.y - origin.y) / origin.zoom
                ])
            })
            .collect();
        let mut book = self.book.borrow_mut();
        book.run("draw.stroke", json!({"points": points}));
    }

    fn stroke_at(&self, pos: Point) -> Option<ObjRef> {
        let view = self.view()?;
        let book = self.book.borrow();
        let sheet = book.sheet()?;
        let panes = view.panes();
        let pane = panes.iter().find(|p| p.clip.contains(pos))?;
        let origin = Origin::of(&view, pane);
        let objects = all(book.workbook()?, sheet);
        let mut shapes = objects
            .iter()
            .rev()
            .filter(|(o, _)| o.kind == ObjKind::Shape);
        shapes.find_map(|(object, anchor)| {
            let shape = sheet.shapes.iter().find(|s| s.id == object.id)?;
            if shape.kind != ShapeKind::Ink {
                return None;
            }
            let a = origin.area(&view, anchor);
            let points: Vec<Point> = ink_points(shape)
                .iter()
                .map(|[x, y]| {
                    let (x, y) = (f64::from(*x), f64::from(*y));
                    Point::new(a.left + x * view.zoom, a.top + y * view.zoom)
                })
                .collect();
            let mut lines = points.windows(2);
            lines
                .any(|l| distance(pos, l[0], l[1]) <= NEAR)
                .then_some(*object)
        })
    }

    /// The stroke being drawn.
    pub(crate) fn paint_ink(&self, ctx: &mut dyn DrawCtx) {
        if let Some(Tool::Border(_)) = self.tool() {
            let (Some(range), Some(view)) = (self.bordered(), self.view()) else {
                return;
            };
            let a = view.range(block(range));
            ctx.set_stroke_color(Color::from_rgb8(0x1a, 0x73, 0xe8));
            ctx.set_line_width(2.0);
            ctx.begin_path();
            ctx.rect(a.left, view.height - a.bottom, a.width(), a.height());
            ctx.stroke();
            return;
        }
        let Some((first, rest)) = self.ink.split_first() else {
            return;
        };
        let (color, width) = {
            let session = &self.book.borrow().session;
            let color = gridcraft_engine::model::Color::from_hex(&session.draw_color);
            let color = match color {
                Some(gridcraft_engine::model::Color::Rgb(v)) => {
                    Color::from_rgb8((v >> 16) as u8, (v >> 8) as u8, v as u8)
                }
                _ => Color::from_rgb8(0x1f, 0x5f, 0xc9),
            };
            let width = f64::from(session.draw_width);
            (color, if width > 0.0 { width } else { 2.0 })
        };
        let Some(view) = self.view() else { return };
        ctx.set_stroke_color(color);
        ctx.set_line_width(width * view.zoom);
        ctx.begin_path();
        ctx.move_to(first.x, view.height - first.y);
        for p in rest {
            ctx.line_to(p.x, view.height - p.y);
        }
        ctx.stroke();
    }
}
