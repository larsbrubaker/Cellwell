//! The green corner of a cell that may hold a mistake, and the button beside it with what can be
//! done: a number kept as text, or a formula that gives an error.

use agg_gui::grid::Area;
use agg_gui::widgets::menu::MenuEntry;
use agg_gui::{Color, Point};
use gridcraft_engine::cmd::formulas::number_stored_as_text;
use gridcraft_engine::core::{CellRef, RangeRef};
use gridcraft_engine::model::{Cell, Sheet};
use serde_json::json;

use super::Grid;
use super::paint::Painter;
use crate::Book;
use crate::geometry::{View, block, cell_ref};
use crate::offer::row;

const GREEN: Color = Color::from_rgb8(0x1b, 0x87, 0x4b);
const AMBER: Color = Color::from_rgb8(0xf2, 0xb1, 0x3c);
/// Takes the marks off cells that are as they should be.
pub(crate) const IGNORE: &str = "app.ignoreError";

#[derive(Clone, Copy, PartialEq)]
enum Doubt {
    TextNumber,
    Error,
}

fn doubt(cell: &Cell) -> Option<Doubt> {
    if cell.formula.is_some() && cell.value.as_error().is_some() {
        return Some(Doubt::Error);
    }
    number_stored_as_text(cell).map(|_| Doubt::TextNumber)
}

impl Book {
    fn is_ignored(&self, cell: CellRef) -> bool {
        let key = self.key();
        self.ignored
            .iter()
            .any(|(doc, sheet, r)| (*doc, *sheet) == (key.doc, key.sheet) && r.contains(cell))
    }

    /// Leaves the marks off the selected cells while the workbook is open.
    pub(crate) fn ignore_doubts(&mut self) {
        let key = self.key();
        let ranges = self.selection().ranges;
        let marks = ranges.into_iter().map(|r| (key.doc, key.sheet, r));
        self.ignored.extend(marks);
        agg_gui::animation::request_draw();
    }

    /// What is wrong with the active cell.
    fn doubt(&self) -> Option<Doubt> {
        let active = self.selection().active;
        let found = doubt(self.sheet()?.cell(active)?)?;
        (!self.is_ignored(active)).then_some(found)
    }

    /// What the button beside a marked cell offers.
    pub(crate) fn doubt_menu(&self) -> Vec<MenuEntry> {
        let Some(found) = self.doubt() else {
            return Vec::new();
        };
        let mut rows = match found {
            Doubt::TextNumber => {
                vec![row(
                    "Convert to Number",
                    false,
                    "formulas.convertToNumber",
                    json!({}),
                )]
            }
            Doubt::Error => vec![
                row(
                    "Show Where It Starts",
                    false,
                    "formulas.traceError",
                    json!({}),
                ),
                row(
                    "Evaluate Formula",
                    false,
                    "formulas.evaluateFormula",
                    json!({}),
                ),
            ],
        };
        rows.push(row("Ignore", false, IGNORE, json!({})));
        rows
    }
}

impl Grid {
    pub(super) fn paint_doubts(&self, p: &mut Painter<'_>, view: &View<'_>, sheet: &Sheet) {
        let book = self.book.borrow();
        for pane in view.panes() {
            p.clipped(pane.clip, |p| {
                let from = CellRef::new(pane.rows.start as u32, pane.cols.start as u32);
                let to = agg_gui::grid::CellPos::new(
                    pane.rows.end.saturating_sub(1),
                    pane.cols.end.saturating_sub(1),
                );
                let seen = RangeRef::new(from, cell_ref(to));
                for (cell, held) in sheet.cells.iter_range(seen) {
                    if doubt(held).is_none() || book.is_ignored(cell) {
                        continue;
                    }
                    let a = view.range(block(RangeRef::cell(cell)));
                    let side = (5.5 * view.zoom).clamp(3.5, 10.0).min(a.width());
                    let top = p.height - a.top;
                    let (corner, along) = if view.mirrored {
                        (a.right - 1.0, a.right - 1.0 - side)
                    } else {
                        (a.left, a.left + side)
                    };
                    p.ctx.set_fill_color(GREEN);
                    p.ctx.begin_path();
                    p.ctx.move_to(corner, top);
                    p.ctx.line_to(along, top);
                    p.ctx.line_to(corner, top - side);
                    p.ctx.close_path();
                    p.ctx.fill();
                }
            });
        }
    }

    /// The button beside the active cell when it is marked: on its left, or on its right where
    /// there is no room.
    pub(super) fn doubt_button(&self, view: &View<'_>) -> Option<Area> {
        let book = self.book.borrow();
        if self.edit.is_some() || self.drag.is_some() || book.object().is_some() {
            return None;
        }
        book.doubt()?;
        let a = view.range(block(RangeRef::cell(book.selection().active)));
        let side = (18.0 * view.zoom).clamp(14.0, 24.0);
        let room = view.cells();
        let left = if a.left - side - 5.0 >= room.left {
            a.left - side - 5.0
        } else {
            a.right + 5.0
        };
        let button = Area::new(left, a.top, left + side, a.top + side);
        let seen =
            button.right < room.right && button.top >= room.top && button.bottom < room.bottom;
        seen.then_some(button)
    }

    pub(super) fn paint_doubt_button(&self, p: &mut Painter<'_>, view: &View<'_>) {
        let Some(a) = self.doubt_button(view) else {
            return;
        };
        p.fill(a, Color::white());
        p.frame(a, 1.0, Color::from_rgb8(0xa8, 0xae, 0xb8));
        // A warning sign.
        let (x, y) = (
            (a.left + a.right) / 2.0,
            p.height - (a.top + a.bottom) / 2.0,
        );
        let r = a.width() * 0.34;
        p.ctx.set_fill_color(AMBER);
        p.ctx.begin_path();
        p.ctx.move_to(x, y + r);
        p.ctx.line_to(x + r * 1.1, y - r * 0.85);
        p.ctx.line_to(x - r * 1.1, y - r * 0.85);
        p.ctx.close_path();
        p.ctx.fill();
        let ink = Color::from_rgb8(0x3a, 0x2a, 0x00);
        p.ctx.set_fill_color(ink);
        for (from, to) in [(0.5, -0.25), (-0.4, -0.65)] {
            p.ctx.begin_path();
            p.ctx.rect(x - 0.75, y + to * r, 1.5, (from - to) * r);
            p.ctx.fill();
        }
    }

    pub(super) fn open_doubts(&mut self, a: Area) {
        let rows = self.book.borrow().doubt_menu();
        let at = Point::new(a.left, self.bounds.height - a.bottom);
        self.menu.open_with(rows, at);
        agg_gui::animation::request_draw();
    }
}
