//! What an entry next to a list takes from it: the format its last cells share, and a place in the
//! total below or beside it.

use gridcraft_engine::Session;
use gridcraft_engine::core::{CellRef, MAX_COLS, MAX_ROWS, RangeRef};
use gridcraft_engine::model::{Sheet, StyleId};
use serde_json::json;

use crate::Book;

/// Of so many cells above, this many have to look the same for the next one to follow them.
const LOOKED_AT: u32 = 5;
const ALIKE: usize = 3;

/// The cell above when an entry in this one is to look like it.
fn followed(sheet: &Sheet, cell: CellRef) -> Option<CellRef> {
    if cell.row == 0 || sheet.cell(cell).is_some() {
        return None;
    }
    let above = CellRef::new(cell.row - 1, cell.col);
    let style = sheet.style_id(above);
    // A row or column with a look of its own has given it to the cell already.
    if style == StyleId::DEFAULT || sheet.style_id(cell) != StyleId::DEFAULT {
        return None;
    }
    let rows = cell.row.saturating_sub(LOOKED_AT)..cell.row;
    let alike = rows.filter(|&row| {
        let at = CellRef::new(row, cell.col);
        sheet.style_id(at) == style && sheet.cell(at).is_some_and(|c| c.has_content())
    });
    let merged = sheet.merge_at(cell).is_some() || sheet.merge_at(above).is_some();
    (!merged && alike.count() >= ALIKE).then_some(above)
}

/// Gives an empty cell the look of the list above it, before something is entered there.
pub(crate) fn follow_format(session: &mut Session, sheet: usize, cell: CellRef) {
    let above = session
        .active()
        .and_then(|d| followed(d.wb.sheet(sheet)?, cell));
    if let Some(above) = above {
        let both = RangeRef::new(above, cell).a1();
        let given =
            json!({"source": above.a1(), "target": both, "sheet": sheet, "mode": "formats"});
        // A protected sheet keeps its look.
        let _ = session.execute("edit.autoFill", given);
    }
}

/// A total of the cells up to `last`, as one that takes in the next cell too.
fn longer(sheet: &Sheet, total: CellRef, last: CellRef, next: CellRef) -> Option<String> {
    let text = &sheet.cell(total)?.formula.as_ref()?.text;
    let (before, inside) = text.strip_suffix(')')?.split_once('(')?;
    // `SUBTOTAL(9,B2:B5)` says first how to total.
    let (how, range) = inside
        .rsplit_once(',')
        .map_or(("", inside), |(a, b)| (a, b));
    let known = ["SUM", "AVERAGE", "COUNT", "COUNTA", "MAX", "MIN", "PRODUCT"].contains(&before);
    let subtotal =
        before == "SUBTOTAL" && !how.is_empty() && how.bytes().all(|b| b.is_ascii_digit());
    let of = RangeRef::parse(range).filter(|_| known && how.is_empty() || subtotal)?;
    let line = if last.col == next.col {
        of.width() == 1 && of.height() > 1
    } else {
        of.height() == 1 && of.width() > 1
    };
    // One with fixed addresses was meant as it is.
    if !line || of.end != last || range.contains('$') {
        return None;
    }
    let comma = if subtotal { "," } else { "" };
    let range = RangeRef::new(of.start, next).a1();
    Some(format!("={before}({how}{comma}{range})"))
}

impl Book {
    /// Has the total right below or beside a number just entered count it, when it counts all
    /// up to there. It is a step of its own to undo.
    pub(crate) fn extend_totals(&mut self, sheet: usize, cell: CellRef) {
        let Some(on) = self.workbook().and_then(|wb| wb.sheet(sheet)) else {
            return;
        };
        let (row, col) = (cell.row, cell.col);
        let down = (row > 0 && row + 1 < MAX_ROWS).then(|| {
            (
                CellRef::new(row + 1, col),
                CellRef::new(row.max(1) - 1, col),
            )
        });
        let across = (col > 0 && col + 1 < MAX_COLS).then(|| {
            (
                CellRef::new(row, col + 1),
                CellRef::new(row, col.max(1) - 1),
            )
        });
        let totals = [down, across].into_iter().flatten();
        let steps: Vec<_> = totals
            .filter_map(|(total, last)| Some((total, longer(on, total, last, cell)?)))
            .collect();
        if steps.is_empty() {
            return;
        }
        let _ = self.together("Extend Total", "cell.set", |session| {
            for (total, input) in steps {
                let set = json!({"cell": total.a1(), "sheet": sheet, "input": input});
                session.execute("cell.set", set)?;
            }
            Ok(())
        });
    }
}
