//! Selecting, moving and resizing charts, pictures and shapes with the pointer and the keys.
//! The object itself is changed when the button is let go; until then an outline shows where.

use agg_gui::grid::{Area, LineSizes};
use agg_gui::{CursorIcon, DrawCtx, Key, Modifiers, Point};
use gridcraft_engine::model::{ObjKind, ObjRef};
use serde_json::json;

use super::{Origin, all, place_at};
use crate::commands::Invoke;
use crate::geometry::View;
use crate::grid::{ACCENT, Grid};

/// Half a handle's side, and how near counts as on it.
const HANDLE: f64 = 4.0;
const REACH: f64 = 7.0;
/// The least an object can be made.
const LEAST: f64 = 8.0;

/// The part of an object being held: which of its sides move, -1 for left or top, 1 for right or
/// bottom. Neither is the whole object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Side {
    x: i8,
    y: i8,
}

const WHOLE: Side = Side { x: 0, y: 0 };
const SIDES: [Side; 8] = [
    Side { x: -1, y: -1 },
    Side { x: 0, y: -1 },
    Side { x: 1, y: -1 },
    Side { x: 1, y: 0 },
    Side { x: 1, y: 1 },
    Side { x: 0, y: 1 },
    Side { x: -1, y: 1 },
    Side { x: -1, y: 0 },
];

impl Side {
    fn at(self, a: Area) -> Point {
        let along = |side: i8, from: f64, to: f64| match side {
            -1 => from,
            0 => (from + to) / 2.0,
            _ => to,
        };
        Point::new(
            along(self.x, a.left, a.right),
            along(self.y, a.top, a.bottom),
        )
    }

    fn cursor(self) -> CursorIcon {
        match (self.x, self.y) {
            (0, 0) => CursorIcon::Move,
            (0, _) => CursorIcon::ResizeVertical,
            (_, 0) => CursorIcon::ResizeHorizontal,
            (x, y) if x == y => CursorIcon::ResizeNwSe,
            _ => CursorIcon::ResizeNeSw,
        }
    }
}

/// An object being dragged.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Held {
    pub object: ObjRef,
    side: Side,
    /// Where it was, on screen.
    area: Area,
    origin: Origin,
    from: Point,
    pub to: Point,
    /// Keeps its proportions.
    locked: bool,
}

impl Held {
    pub fn area(&self) -> Area {
        self.area
    }

    pub fn zoom(&self) -> f64 {
        self.origin.zoom
    }

    /// Whether it is held by a handle.
    pub fn is_side(&self) -> bool {
        self.side != WHOLE
    }

    pub fn cursor(&self) -> CursorIcon {
        self.side.cursor()
    }

    /// The commands for it.
    pub fn menu(&self) -> &'static [&'static str] {
        match self.object.kind {
            ObjKind::Chart => crate::context::CHART,
            ObjKind::Image => crate::context::PICTURE,
            ObjKind::Slicer => crate::context::SLICER,
            ObjKind::Control => crate::context::CONTROL,
            ObjKind::Equation => crate::context::EQUATION,
            _ => crate::context::SHAPE,
        }
    }

    /// Where it would go, once the pointer has gone far enough to mean it.
    fn target(&self) -> Option<Area> {
        let (mut dx, mut dy) = (self.to.x - self.from.x, self.to.y - self.from.y);
        if dx.hypot(dy) < 3.0 {
            return None;
        }
        // Shift keeps a move straight and a size in proportion.
        let shift = agg_gui::current_modifiers().shift;
        let mut a = self.area;
        if self.side == WHOLE {
            if shift && dx.abs() >= dy.abs() {
                dy = 0.0;
            } else if shift {
                dx = 0.0;
            }
            return Some(Area::new(
                a.left + dx,
                a.top + dy,
                a.right + dx,
                a.bottom + dy,
            ));
        }
        let (w, h) = (a.width().max(1.0), a.height().max(1.0));
        let mut wide = (w + f64::from(self.side.x) * dx).max(LEAST);
        let mut tall = (h + f64::from(self.side.y) * dy).max(LEAST);
        if (self.locked || shift) && self.side.x != 0 && self.side.y != 0 {
            let by = (wide / w).max(tall / h);
            (wide, tall) = (w * by, h * by);
        }
        if self.side.x != 0 {
            if self.side.x < 0 {
                a.left = a.right - wide;
            } else {
                a.right = a.left + wide;
            }
        }
        if self.side.y != 0 {
            if self.side.y < 0 {
                a.top = a.bottom - tall;
            } else {
                a.bottom = a.top + tall;
            }
        }
        Some(a)
    }
}

/// The part of the grid under a position, and where the sheet lies in it.
fn origin_at(view: &View<'_>, pos: Point) -> Option<Origin> {
    let panes = view.panes();
    let pane = panes.iter().find(|p| p.clip.contains(pos))?;
    Some(Origin::of(view, pane))
}

fn close(p: Point, to: Point) -> bool {
    (p.x - to.x).abs() <= REACH && (p.y - to.y).abs() <= REACH
}

impl Grid {
    /// The object under a position, and which part of it. Handles count only when it is selected.
    pub(crate) fn object_at(&mut self, pos: Point) -> Option<Held> {
        self.sync();
        let view = self.view()?;
        let book = self.book.borrow();
        let sheet = book.sheet()?;
        let origin = origin_at(&view, pos)?;
        let objects = all(book.workbook()?, sheet);
        let held = |object: ObjRef, side: Side, area: Area| Held {
            object,
            side,
            area,
            origin,
            from: pos,
            to: pos,
            locked: object.kind == ObjKind::Image,
        };
        if let Some(chosen) = book.object()
            && let Some((_, anchor)) = objects.iter().find(|(o, _)| *o == chosen)
        {
            let a = origin.area(&view, anchor);
            if let Some(side) = SIDES.into_iter().find(|s| close(pos, s.at(a))) {
                return Some(held(chosen, side, a));
            }
        }
        objects.iter().rev().find_map(|(object, anchor)| {
            let a = origin.area(&view, anchor);
            // A flat line is still something to press.
            let slack = |size: f64| ((8.0 - size) / 2.0).max(0.0);
            let (sx, sy) = (slack(a.width()), slack(a.height()));
            let near = Area::new(a.left - sx, a.top - sy, a.right + sx, a.bottom + sy);
            near.contains(pos).then(|| held(*object, WHOLE, a))
        })
    }

    /// Takes hold of what was pressed, selecting it.
    pub(crate) fn take_object(&mut self, held: Held) -> Option<Held> {
        let twice = agg_gui::event::current_click_count() == 2;
        {
            // One of several takes the rest along; which is meant shows when it is let go.
            let mut book = self.book.borrow_mut();
            let all = book.objects();
            if !twice && held.side == WHOLE && all.len() > 1 && all.contains(&held.object) {
                book.object = Some(held.object);
                book.others = all.into_iter().filter(|o| *o != held.object).collect();
            } else {
                book.select_object(Some(held.object));
            }
        }
        if twice {
            self.open_object();
            return None;
        }
        Some(held)
    }

    /// Opens the dialog for what is in the selected object.
    pub(crate) fn open_object(&mut self) {
        let book = self.book.borrow();
        let id = if book.object_text().is_some() {
            "shape.setText"
        } else {
            match book.object().map(|o| o.kind) {
                Some(ObjKind::Chart) => "chart.set",
                Some(ObjKind::Equation) => "equation.edit",
                Some(ObjKind::Control) => "control.format",
                _ => return,
            }
        };
        drop(book);
        self.book.borrow_mut().queue(Invoke::plain(id));
        self.run_pending();
    }

    /// Lets go of an object, putting it where the outline is.
    pub(crate) fn drop_object(&mut self, held: Held) {
        let (Some(to), Some(view)) = (held.target(), self.view()) else {
            // Pressed and not moved: that one alone is meant.
            self.book.borrow_mut().select_object(Some(held.object));
            return;
        };
        let others: Vec<ObjRef> = self.book.borrow().objects().into_iter().skip(1).collect();
        if held.side == WHOLE && !others.is_empty() {
            let (dx, dy) = (to.left - held.area.left, to.top - held.area.top);
            let dx = self.along(dx);
            return self.nudge_all(dx / view.zoom, dy / view.zoom);
        }
        let mut params = held.origin.place(&view, to);
        if held.side == WHOLE
            && let Some(params) = params.as_object_mut()
        {
            params.remove("width");
            params.remove("height");
        }
        params["kind"] = json!(held.object.kind.name());
        params["id"] = json!(held.object.id);
        self.book.borrow_mut().run("object.move", params);
    }

    /// The keys that act on the selected object. `false` for any other.
    pub(crate) fn object_key(&mut self, key: &Key, mods: Modifiers) -> bool {
        let Some(object) = self.book.borrow().object() else {
            return false;
        };
        let step = if mods.shift { 10.0 } else { 1.0 };
        let (dx, dy) = match key {
            Key::ArrowLeft => (-step, 0.0),
            Key::ArrowRight => (step, 0.0),
            Key::ArrowUp => (0.0, -step),
            Key::ArrowDown => (0.0, step),
            Key::Escape => {
                self.book.borrow_mut().select_object(None);
                return true;
            }
            Key::Delete | Key::Backspace => {
                let one = |o: &ObjRef| json!({"kind": o.kind.name(), "id": o.id});
                let mut book = self.book.borrow_mut();
                let all = book.objects();
                let steps: Vec<_> = all.iter().map(|o| ("object.delete", one(o))).collect();
                if let Err(why) = book.ask_together("Delete Objects", &steps) {
                    book.message = Some(why);
                }
                return true;
            }
            Key::Enter => {
                self.open_object();
                return true;
            }
            Key::Tab => {
                self.next_object(object, mods.shift);
                return true;
            }
            _ => return false,
        };
        if mods.ctrl || mods.meta || mods.alt {
            return false;
        }
        self.nudge_all(self.along(dx), dy);
        true
    }

    /// Moves the selected objects by a distance in the sheet's own units, as one step.
    fn nudge_all(&mut self, dx: f64, dy: f64) {
        self.sync();
        let Some(view) = self.view() else { return };
        let mut book = self.book.borrow_mut();
        let mut steps = Vec::new();
        for object in book.objects() {
            let Some(anchor) = book.sheet().and_then(|s| s.object_anchor(object)) else {
                continue;
            };
            // Counted in the sheet's units, so that nothing is lost to the screen's pixels.
            let left = view.cols.start(anchor.cell.col as usize) + f64::from(anchor.dx) + dx;
            let top = view.rows.start(anchor.cell.row as usize) + f64::from(anchor.dy) + dy;
            let mut params = place_at(&view, left, top);
            params["kind"] = json!(object.kind.name());
            params["id"] = json!(object.id);
            steps.push(("object.move", params));
        }
        if let Err(why) = book.ask_together("Move Objects", &steps) {
            book.message = Some(why);
        }
        agg_gui::animation::request_draw();
    }

    /// Selects the object after this one, or before it.
    fn next_object(&mut self, object: ObjRef, back: bool) {
        let mut book = self.book.borrow_mut();
        let Some(objects) = book.workbook().zip(book.sheet()).map(|(wb, s)| all(wb, s)) else {
            return;
        };
        if objects.is_empty() {
            return;
        }
        let at = objects.iter().position(|(o, _)| *o == object).unwrap_or(0);
        let step = if back { objects.len() - 1 } else { 1 };
        let next = objects[(at + step) % objects.len()].0;
        book.select_object(Some(next));
    }

    /// The selected object's handles, and the outline of where it is being taken.
    pub(crate) fn paint_held(&self, ctx: &mut dyn DrawCtx, held: Option<Held>) {
        let (Some(view), book) = (self.view(), self.book.borrow()) else {
            return;
        };
        let (Some(object), Some(sheet)) = (book.object(), book.sheet()) else {
            return;
        };
        let Some(anchor) = sheet.object_anchor(object) else {
            return;
        };
        let up = |a: Area| (a.left, view.height - a.bottom, a.width(), a.height());
        for pane in view.panes() {
            // Those taken along have an outline, and no handles.
            for other in book.objects().into_iter().skip(1) {
                let Some(anchor) = sheet.object_anchor(other) else {
                    continue;
                };
                ctx.save();
                let (x, y, w, h) = up(pane.clip);
                ctx.clip_rect(x, y, w, h);
                ctx.set_stroke_color(ACCENT);
                ctx.set_line_width(1.5);
                ctx.begin_path();
                let (x, y, w, h) = up(Origin::of(&view, &pane).area(&view, &anchor));
                ctx.rect(x, y, w, h);
                ctx.stroke();
                ctx.restore();
            }
            let a = Origin::of(&view, &pane).area(&view, &anchor);
            ctx.save();
            let (x, y, w, h) = up(pane.clip);
            ctx.clip_rect(x, y, w, h);
            ctx.set_stroke_color(ACCENT);
            ctx.set_line_width(1.5);
            ctx.begin_path();
            let (x, y, w, h) = up(a);
            ctx.rect(x, y, w, h);
            ctx.stroke();
            for side in SIDES {
                let p = side.at(a);
                ctx.begin_path();
                ctx.circle(p.x, view.height - p.y, HANDLE);
                ctx.set_fill_color(agg_gui::Color::white());
                ctx.fill();
                ctx.stroke();
            }
            if let Some(to) = held.and_then(|h| h.target()) {
                ctx.set_line_dash(&[5.0, 3.0], 0.0);
                ctx.begin_path();
                let (x, y, w, h) = up(to);
                ctx.rect(x, y, w, h);
                ctx.stroke();
                ctx.set_line_dash(&[], 0.0);
            }
            ctx.restore();
        }
    }
}
