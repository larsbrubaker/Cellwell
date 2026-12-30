//! The lines that end the frozen rows and columns, moved with the pointer. Dropped at the sheet's
//! start, nothing stays frozen on that side.

use agg_gui::grid::Area;
use agg_gui::{CursorIcon, DrawCtx, Point};
use gridcraft_engine::Selection;
use gridcraft_engine::core::CellRef;
use serde_json::json;

use super::Grid;
use super::input::Drag;
use crate::geometry::col_ends;

/// How near a line the pointer has to come.
const NEAR: f64 = 3.0;

/// One of the two lines, while it is held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Freeze {
    /// Whether it lies between rows.
    rows: bool,
    pos: Point,
    moved: bool,
}

impl Freeze {
    pub fn cursor(self) -> CursorIcon {
        if self.rows {
            CursorIcon::ResizeRow
        } else {
            CursorIcon::ResizeColumn
        }
    }

    pub fn moved(self, pos: Point) -> Self {
        let far = |a: f64, b: f64| (a - b).abs() > NEAR;
        let moved = self.moved || far(pos.x, self.pos.x) || far(pos.y, self.pos.y);
        // Where it was taken counts until it is dragged.
        let pos = if moved { pos } else { self.pos };
        Self { pos, moved, ..self }
    }
}

impl Grid {
    /// The end of the frozen rows or columns under the pointer.
    pub(super) fn freeze_at(&self, pos: Point) -> Option<Freeze> {
        let view = self.view()?;
        if self.edit.is_some() || !view.cells().contains(pos) {
            return None;
        }
        let a = view.scrolled();
        let on = |frozen: usize, line: f64, at: f64| frozen > 0 && (line - at).abs() <= NEAR;
        let rows = on(view.frozen_rows, a.top, pos.y);
        let side = if view.mirrored { a.right } else { a.left };
        (rows || on(view.frozen_cols, side, pos.x)).then_some(Freeze {
            rows,
            pos,
            moved: false,
        })
    }

    /// The row or column a held line would come before: the nearest edge between two.
    fn freeze_target(&self, held: Freeze) -> Option<usize> {
        let view = self.view()?;
        let cells = view.cells();
        let (at, line, span) = if held.rows {
            let at = held.pos.y.clamp(cells.top, cells.bottom - 1.0);
            let row = view.nearest_row(at)?;
            (at, row, view.row_span(row))
        } else {
            let at = held.pos.x.clamp(cells.left, cells.right - 1.0);
            let col = view.nearest_col(at)?;
            (at, col, view.col_span(col))
        };
        let past = (at > (span.0 + span.1) / 2.0) != (view.mirrored && !held.rows);
        Some(line + usize::from(past))
    }

    /// Freezes up to where the line was dropped.
    pub(super) fn drop_freeze(&mut self, held: Freeze) {
        agg_gui::animation::request_draw();
        if !held.moved {
            // A plain click, on the cell there.
            if let Some(cell) = self.nearest(held.pos) {
                self.book.borrow_mut().select(Selection::at(cell));
            }
            return;
        }
        let (Some(to), Some(view)) = (self.freeze_target(held), self.view()) else {
            return;
        };
        let was = (view.frozen_rows, view.frozen_cols);
        let (rows, cols) = if held.rows { (to, was.1) } else { (was.0, to) };
        if (rows, cols) == was {
            return;
        }
        let done = if (rows, cols) == (0, 0) {
            let mut book = self.book.borrow_mut();
            book.run("view.unfreezePanes", json!({})).is_some()
        } else {
            let cell = CellRef::new(rows as u32, cols as u32).a1();
            let mut book = self.book.borrow_mut();
            book.run("view.freezePanes", json!({"cell": cell}))
                .is_some()
        };
        if done {
            // What follows the line is what comes after the frozen ones.
            let (x, y) = self.scroll;
            self.set_scroll(if held.rows { (x, 0.0) } else { (0.0, y) });
        }
    }

    /// The held line, where it would go.
    pub(super) fn paint_freeze(&self, ctx: &mut dyn DrawCtx) {
        let Some(Drag::Freeze(held)) = self
            .drag
            .filter(|d| matches!(d, Drag::Freeze(h) if h.moved))
        else {
            return;
        };
        let (Some(to), Some(view)) = (self.freeze_target(held), self.view()) else {
            return;
        };
        // The far edge of the line before it, as the next one can be scrolled out of view.
        let cells = view.cells();
        let a = if held.rows {
            let y = to
                .checked_sub(1)
                .map_or(cells.top, |row| view.row_span(row).1);
            let y = y.max(cells.top);
            Area::new(0.0, y - 1.5, view.width, y + 1.5)
        } else {
            let start = if view.mirrored {
                cells.right
            } else {
                cells.left
            };
            let x = to
                .checked_sub(1)
                .map_or(start, |col| col_ends(&view, col).1);
            let x = x.clamp(cells.left, cells.right);
            Area::new(x - 1.5, 0.0, x + 1.5, view.height)
        };
        ctx.set_fill_color(agg_gui::current_visuals().accent);
        ctx.begin_path();
        ctx.rect(a.left, view.height - a.bottom, a.width(), a.height());
        ctx.fill();
    }
}
