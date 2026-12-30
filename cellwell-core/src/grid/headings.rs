//! A table's own headings in the column headers, while its header row is scrolled out of sight.

use agg_gui::text::measure_advance;
use agg_gui::{Font, Point};
use gridcraft_engine::core::CellRef;
use gridcraft_engine::display;
use gridcraft_engine::model::Table;

use agg_gui::grid::Area;

use super::Grid;
use super::buttons::{draw, is_filtered};
use super::paint::Painter;
use crate::book::Book;
use crate::geometry::View;

/// The size of the filter button in a header.
const BUTTON: f64 = 15.0;
/// Between the button and the header's edge, which is there to be dragged.
const EDGE: f64 = 5.0;

/// The table the active cell is in, when its header row has been scrolled past.
fn table<'a>(book: &'a Book, view: &View<'_>) -> Option<&'a Table> {
    let active = book.selection().active;
    let mut tables = book.sheet()?.tables.iter();
    let table = tables.find(|t| t.header_row && t.range.contains(active))?;
    let row = table.range.start.row as usize;
    let seen = view.panes().into_iter().any(|p| p.rows.contains(&row));
    let (first, ..) = view.row_bands().last()?;
    let past = row < first.start && table.range.end.row as usize >= first.start;
    (past && !seen).then_some(table)
}

/// Where the filter button is in a column's header.
fn button(left: f64, right: f64, height: f64) -> Option<Area> {
    let top = ((height - BUTTON) / 2.0).round();
    let end = right - EDGE;
    (right - left > BUTTON + 2.0 * EDGE).then(|| Area::new(end - BUTTON, top, end, top + BUTTON))
}

/// What the headers of these columns say in place of their letters.
pub(super) struct Headings {
    from: u32,
    names: Vec<(String, bool)>,
    buttons: bool,
}

impl Headings {
    pub fn of(book: &Book, view: &View<'_>) -> Option<Self> {
        let table = table(book, view)?;
        let (wb, sheet) = book.workbook().zip(book.sheet())?;
        let row = table.range.start.row;
        let names = (table.range.start.col..=table.range.end.col).map(|col| {
            let cell = CellRef::new(row, col);
            let name = display::cell_text(wb, sheet, cell);
            (name, is_filtered(Some(sheet), cell))
        });
        Some(Self {
            from: table.range.start.col,
            names: names.collect(),
            buttons: table.filter_button,
        })
    }

    /// Draws the header of a column of the table. Says whether it is one.
    pub fn paint(
        &self,
        p: &mut Painter<'_>,
        font: &Font,
        size: f64,
        col: u32,
        (left, right, height): (f64, f64, f64),
    ) -> bool {
        let at = col.checked_sub(self.from).map(|i| i as usize);
        let Some((name, on)) = at.and_then(|i| self.names.get(i)) else {
            return false;
        };
        let place = button(left, right, height).filter(|_| self.buttons);
        let end = place.map_or(right - 2.0, |a| a.left - 2.0);
        let wide = measure_advance(font, name, size);
        // In the middle when it fits, from the start when it does not.
        let x = ((left + end - wide) / 2.0).max(left + 4.0);
        p.clipped(Area::new(left, 0.0, end, height), |p| {
            p.text(name, x, height - 7.0);
        });
        if let Some(a) = place {
            draw(p, a, *on);
        }
        true
    }
}

impl Grid {
    /// The header cell whose button is at a place among the column headers, and the header.
    pub(super) fn heading_button(&self, view: &View<'_>, pos: Point) -> Option<(CellRef, Area)> {
        if pos.y >= view.header_h {
            return None;
        }
        let book = self.book.borrow();
        let table = table(&book, view).filter(|t| t.filter_button)?;
        let agg_gui::grid::GridHit::ColHeader(col) = view.hit(pos)? else {
            return None;
        };
        let (left, right) = view.col_span(col);
        let cell = CellRef::new(table.range.start.row, col as u32);
        (table.range.contains(cell) && button(left, right, view.header_h)?.contains(pos))
            .then(|| (cell, Area::new(left, 0.0, right, view.header_h)))
    }
}
