//! What a table does by itself: its columns are wide enough for their headers when it is made, a
//! formula goes all the way down its column, and Tab in its last cell starts another row.

use gridcraft_engine::Session;
use gridcraft_engine::core::{CellRef, RangeRef};
use gridcraft_engine::display::cell_text;
use gridcraft_engine::formula::{Expr, adjust::shift_relative};
use gridcraft_engine::model::{Formula, Sheet, Table};
use gridcraft_engine::tables::table_cell_style;
use serde_json::{Value as Json, json};

use crate::Book;

/// The most rows of a column that are compared with each other.
const MOST: u32 = 100_000;

/// The most rows a filter hides that are filled one by one.
const HIDDEN: usize = 5_000;

/// The widest a header makes its column, in pixels.
const WIDEST: f64 = 300.0;

fn table_at(sheet: &Sheet, cell: CellRef) -> Option<(&Table, RangeRef)> {
    let mut tables = sheet.tables.iter();
    tables.find_map(|t| Some((t, t.data_range().filter(|d| d.contains(cell))?)))
}

fn formula(sheet: &Sheet, cell: CellRef) -> Option<Expr> {
    let cell = sheet.cell(cell)?;
    let formula = cell.formula.as_ref()?;
    // One that fills several cells is not every row's own.
    let own = formula.array.is_none_or(|a| a.is_single());
    if own { formula.expr() } else { None }
}

/// Whether every row of a table's column has the same formula, each about its own row.
fn same_all_down(sheet: &Sheet, data: RangeRef, col: u32) -> bool {
    let (from, to) = (data.start.row, data.end.row);
    if to - from >= MOST {
        return false;
    }
    let Some(first) = formula(sheet, CellRef::new(from, col)) else {
        return false;
    };
    (from + 1..=to).all(|row| {
        let moved = shift_relative(first.clone(), i64::from(row - from), 0);
        formula(sheet, CellRef::new(row, col)) == Some(moved)
    })
}

fn column(data: RangeRef, col: u32) -> RangeRef {
    RangeRef::new(
        CellRef::new(data.start.row, col),
        CellRef::new(data.end.row, col),
    )
}

/// The columns of a sheet's newest table that are too narrow for their header and its button,
/// with the width that shows them, in pixels.
fn narrow(session: &Session) -> Vec<(u32, f64)> {
    let at = session.active().map_or(0, |d| d.sheet_index());
    let on = session
        .active()
        .and_then(|d| Some((&d.wb, d.wb.sheet(at)?)));
    let (Some((wb, sheet)), Some(measure)) = (on, &session.text_width) else {
        return Vec::new();
    };
    let newest = sheet.tables.iter().max_by_key(|t| t.id);
    let Some((table, header)) = newest.and_then(|t| Some((t, t.header_range()?))) else {
        return Vec::new();
    };
    let columns = header.start.col..=header.end.col;
    let needs = columns.filter_map(|col| {
        let cell = CellRef::new(header.start.row, col);
        let style = table_cell_style(wb, at, table, cell);
        let text = cell_text(wb, sheet, cell);
        // Points, with the room the cell leaves at its sides.
        let wide = measure(&text, &style.font, true) + 6.0 + sheet.filter_button_space(cell);
        let set = sheet.cols.get(&col).is_some_and(|c| c.custom || c.hidden);
        (!set && wide > sheet.col_width(col))
            .then(|| (col, f64::from(wide * 96.0 / 72.0).ceil().min(WIDEST)))
    });
    needs.collect()
}

impl Book {
    /// Makes a table, with its columns wide enough for their headers.
    pub(crate) fn make_table(&mut self, params: Json) {
        let made = self.together("Table", "insert.table", |session| {
            session.execute("insert.table", params)?;
            for (col, width) in narrow(session) {
                let cols = RangeRef::cols(col, col).a1();
                // A protected sheet has no new tables anyway.
                let _ = session.execute("home.columnWidth", json!({"cols": cols, "width": width}));
            }
            Ok(())
        });
        self.message = made.err();
    }

    /// Whether what is entered in a cell is for its whole column: it is one of a table's whose
    /// rows all have one formula.
    pub(crate) fn is_calculated(&self, sheet: usize, cell: CellRef) -> bool {
        let sheet = self.workbook().and_then(|wb| wb.sheet(sheet));
        sheet.is_some_and(|sheet| {
            table_at(sheet, cell).is_some_and(|(_, data)| same_all_down(sheet, data, cell.col))
        })
    }

    /// Gives the formula just entered in a table to the rest of its column, when that is empty or
    /// was `calculated` before. It is a step of its own, so undo takes back this and leaves the
    /// formula where it was typed.
    pub(crate) fn fill_column(&mut self, sheet: usize, cell: CellRef, calculated: bool) {
        let Some(on) = self.workbook().and_then(|wb| wb.sheet(sheet)) else {
            return;
        };
        let Some((_, data)) = table_at(on, cell) else {
            return;
        };
        let all = column(data, cell.col);
        let filled = |c: CellRef| {
            c != cell
                && on
                    .cell(c)
                    .is_some_and(|c| c.formula.is_some() || !c.value.is_empty())
        };
        let empty = || !on.cells.iter_range(all).any(|(c, _)| filled(c));
        if data.start.row == data.end.row || formula(on, cell).is_none() || !(calculated || empty())
        {
            return;
        }
        // The rows a filter hides get it too, which filling would pass by.
        let filtered: Vec<u32> = on
            .filter_row_spans()
            .iter()
            .flat_map(|&(from, to)| from.max(all.start.row)..=to.min(all.end.row))
            .filter(|&row| on.is_row_hidden(row))
            .collect();
        if filtered.len() > HIDDEN {
            self.message =
                Some("The rest of the column was not filled: a filter hides much of it.".into());
            return;
        }
        let Some(typed) = formula(on, cell) else {
            return;
        };
        let hidden: Vec<_> = filtered
            .into_iter()
            .map(|row| {
                let moved = shift_relative(typed.clone(), i64::from(row) - i64::from(cell.row), 0);
                let text = format!("={}", Formula::from_expr(moved).text);
                (CellRef::new(row, cell.col).a1(), text)
            })
            .collect();
        let below = RangeRef::new(cell, all.end).a1();
        let above = RangeRef::new(all.start, cell).a1();
        // A sheet that is protected, or cells that refuse it, stay as they are.
        let _ = self.together("Calculated Column", "edit.fillDown", |session| {
            // One cell alone would be filled from the one beside it.
            if cell.row < all.end.row {
                session.execute("edit.fillDown", json!({"range": below, "sheet": sheet}))?;
            }
            if cell.row > all.start.row {
                session.execute("edit.fillUp", json!({"range": above, "sheet": sheet}))?;
            }
            for (cell, input) in hidden {
                let set = json!({"cell": cell, "sheet": sheet, "input": input});
                session.execute("cell.set", set)?;
            }
            Ok(())
        });
    }

    /// Adds a row to the table whose last cell this is, and goes to its start.
    pub(crate) fn next_table_row(&mut self, cell: CellRef) -> bool {
        let Some(sheet) = self.sheet() else {
            return false;
        };
        let Some((table, data)) = table_at(sheet, cell).filter(|(_, data)| data.end == cell) else {
            return false;
        };
        let across = |row: u32| {
            RangeRef::new(
                CellRef::new(row, data.start.col),
                CellRef::new(row, data.end.col),
            )
        };
        let next = across(cell.row + 1);
        let free = sheet.cells.iter_range(next).next().is_none()
            && !sheet.tables.iter().any(|t| t.range.intersects(&next));
        let name = table.name.clone();
        let longer = RangeRef::new(table.range.start, next.end).a1();
        // What is below moves down, a row of totals too.
        let moves = table.totals_row || !free;
        let calculated: Vec<String> = (data.start.col..=data.end.col)
            .filter(|&col| same_all_down(sheet, data, col))
            .map(|col| RangeRef::new(CellRef::new(cell.row, col), CellRef::new(cell.row + 1, col)))
            .map(|r| r.a1())
            .collect();
        let last = across(cell.row);
        let both = RangeRef::new(last.start, next.end).a1();
        let totals = table.totals_row;
        let done = self.together("Table Row", "table.resize", |session| {
            if moves {
                let given = json!({"range": next.a1(), "shift": "down"});
                session.execute("home.insertCells", given)?;
            }
            if !totals {
                session.execute("table.resize", json!({"table": name, "range": longer}))?;
            }
            let look = json!({"source": last.a1(), "target": both, "mode": "formats"});
            session.execute("edit.autoFill", look)?;
            for range in calculated {
                session.execute("edit.fillDown", json!({"range": range}))?;
            }
            let start = RangeRef::cell(next.start);
            session.execute("selection.set", json!({"range": start.a1()}))
        });
        done.is_ok()
    }
}
