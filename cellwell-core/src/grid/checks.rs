//! Checkboxes in cells: TRUE and FALSE drawn as a box that a press or Space ticks.

use agg_gui::grid::Area;
use agg_gui::{Color, Key, Modifiers, Point};
use gridcraft_engine::core::{CellRef, RangeRef, Value};
use gridcraft_engine::model::{HAlign, Sheet, Style, VAlign};
use serde_json::json;

use super::paint::Painter;
use super::{ACCENT, Grid};
use crate::geometry::{View, block, cell_ref};

/// The number format that marks these cells.
const FORMAT: &str = "checkbox";

/// A checkbox: whether it is ticked, and where it is in its cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Check {
    pub on: bool,
    h: HAlign,
    v: VAlign,
}

impl Check {
    pub(crate) fn of(sheet: &Sheet, cell: CellRef, style: &Style) -> Option<Self> {
        if style.num_fmt.as_str() != FORMAT || sheet.show_formulas {
            return None;
        }
        let on = match sheet.value(cell) {
            Value::Bool(on) => on,
            Value::Empty => false,
            _ => return None,
        };
        Some(Self {
            on,
            h: style.align.h,
            v: style.align.v,
        })
    }

    fn place(self, a: Area, zoom: f64) -> Area {
        let side = (13.0 * zoom).min(a.width() - 3.0).min(a.height() - 3.0);
        let side = side.max(0.0).round();
        let edge = 3.0 * zoom;
        let left = match self.h {
            HAlign::Left => a.left + edge,
            HAlign::Right => a.right - edge - side,
            _ => (a.left + a.right - side) / 2.0,
        };
        let top = match self.v {
            VAlign::Top => a.top + edge,
            VAlign::Bottom => a.bottom - edge - side - 1.0,
            _ => (a.top + a.bottom - side) / 2.0,
        };
        let (left, top) = (left.round(), top.max(a.top).round());
        Area::new(left, top, left + side, top + side)
    }

    pub(super) fn paint(self, p: &mut Painter<'_>, cell: Area, zoom: f64) {
        let a = self.place(cell, zoom);
        if a.width() < 3.0 {
            return;
        }
        if !self.on {
            p.fill(a, Color::white());
            p.frame(a, 1.0, Color::from_rgb8(0x6a, 0x72, 0x7d));
            return;
        }
        p.fill(a, ACCENT);
        let at = |x: f64, y: f64| (a.left + a.width() * x, p.height - (a.top + a.height() * y));
        let points = [at(0.22, 0.52), at(0.42, 0.72), at(0.78, 0.29)];
        p.ctx.set_stroke_color(Color::white());
        p.ctx.set_line_width((1.7 * zoom).max(1.0));
        p.ctx.begin_path();
        p.ctx.move_to(points[0].0, points[0].1);
        p.ctx.line_to(points[1].0, points[1].1);
        p.ctx.line_to(points[2].0, points[2].1);
        p.ctx.stroke();
    }
}

impl Grid {
    /// The checkbox at a place on the screen.
    pub(super) fn check_at(&self, view: &View<'_>, pos: Point) -> Option<CellRef> {
        let agg_gui::grid::GridHit::Cell(cell) = view.hit(pos)? else {
            return None;
        };
        let cell = cell_ref(cell);
        let book = self.book.borrow();
        let (wb, sheet) = book.workbook().zip(book.sheet())?;
        let range = sheet.merge_at(cell).unwrap_or(RangeRef::cell(cell));
        let style = wb.styles.get(sheet.style_id(range.start));
        let check = Check::of(sheet, range.start, style)?;
        let place = check.place(view.range(block(range)), view.zoom);
        place.contains(pos).then_some(range.start)
    }

    /// Ticks the box that was pressed, or takes its tick away.
    pub(super) fn press_check(&mut self, cell: CellRef) {
        let mut book = self.book.borrow_mut();
        book.select(gridcraft_engine::Selection::at(cell));
        book.run("cell.toggleCheckbox", json!({"cell": cell.a1()}));
        agg_gui::animation::request_draw();
    }

    /// Space does the same for the selected ones, when the active cell is one.
    pub(super) fn check_key(&mut self, key: &Key, mods: Modifiers) -> bool {
        if *key != Key::Char(' ') || mods.shift || mods.ctrl || mods.alt || mods.meta {
            return false;
        }
        let mut book = self.book.borrow_mut();
        let cell = book.selection().active;
        let found = book
            .workbook()
            .zip(book.sheet())
            .and_then(|(wb, sheet)| Check::of(sheet, cell, wb.styles.get(sheet.style_id(cell))));
        if found.is_some() {
            book.run("cell.toggleCheckbox", json!({}));
        }
        found.is_some()
    }
}
