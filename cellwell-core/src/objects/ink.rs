//! Drawing on the sheet with a pen, and rubbing strokes out. The engine keeps which tool is in
//! use; Escape puts it down.

use agg_gui::{Color, DrawCtx, Point};
use gridcraft_engine::cmd::draw::ink_points;
use gridcraft_engine::model::{ObjKind, ObjRef, ShapeKind};
use serde_json::{Value as Json, json};

use super::{Origin, all};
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
        match self.book.borrow().session.draw_tool.as_str() {
            "pen" => Some(Tool::Pen),
            "eraser" => Some(Tool::Eraser),
            _ => None,
        }
    }

    /// Puts the tool down; `false` when none is in use.
    pub(crate) fn put_down(&mut self) -> bool {
        let held = self.tool().is_some();
        if held {
            self.ink.clear();
            let mut book = self.book.borrow_mut();
            book.run("draw.lasso", json!({}));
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
            Tool::Eraser => {
                if let Some(object) = self.stroke_at(pos) {
                    let params = json!({"kind": object.kind.name(), "id": object.id});
                    self.book.borrow_mut().run("object.delete", params);
                }
            }
        }
        agg_gui::animation::request_draw();
    }

    /// Keeps the stroke that was drawn.
    pub(crate) fn finish_stroke(&mut self) {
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
        let points: Vec<Json> = points
            .iter()
            .map(|p| {
                json!([
                    (p.x - origin.x) / origin.zoom,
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
