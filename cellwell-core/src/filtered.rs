//! Commands on a filtered list are for the rows that can be seen. The engine leaves the others out
//! when it clears, fills and copies; here they are left out of formatting and deleting too, and
//! AutoSum adds up only what is shown.

use std::collections::BTreeMap;

use gridcraft_engine::Session;
use gridcraft_engine::core::{CellRef, MAX_ROWS, RangeRef};
use gridcraft_engine::model::Sheet;
use serde_json::{Value as Json, json};

use crate::Book;
use crate::areas::lines;

/// The most separate runs of rows that are deleted at once.
const PIECES: usize = 1_000;

const TOO_MANY: &str = "The rows shown are in too many separate pieces to delete at once. Sort the \
                        list first, so that they are together, or delete fewer.";

/// Whether a command that goes to several places at once is meant for the rows shown.
fn is_for_shown(id: &str, params: &Json) -> bool {
    // A border around the outside is one border.
    let around = || {
        let preset = params["preset"].as_str().unwrap_or_default();
        preset.to_lowercase().contains("outside")
    };
    match id {
        "home.borders" => !around(),
        "home.bold"
        | "home.italic"
        | "home.underline"
        | "home.doubleUnderline"
        | "home.strikethrough"
        | "home.superscript"
        | "home.subscript"
        | "home.fontName"
        | "home.fontSize"
        | "home.increaseFontSize"
        | "home.decreaseFontSize"
        | "home.fontColor"
        | "home.fillColor"
        | "home.alignLeft"
        | "home.alignCenter"
        | "home.alignRight"
        | "home.justify"
        | "home.alignTop"
        | "home.alignMiddle"
        | "home.alignBottom"
        | "home.wrapText"
        | "home.shrinkToFit"
        | "home.increaseIndent"
        | "home.decreaseIndent"
        | "home.orientation"
        | "home.accounting"
        | "home.percent"
        | "home.comma"
        | "home.increaseDecimal"
        | "home.decreaseDecimal"
        | "home.numberFormat"
        | "home.cellStyle"
        | "home.formatCells"
        | "home.lockCell"
        | "home.deleteRows" => true,
        _ => false,
    }
}

/// The parts of a range that a filter shows, or none when it hides nothing of it. Rows hidden by
/// hand are not left out.
fn shown(sheet: &Sheet, range: RangeRef) -> Option<Vec<RangeRef>> {
    // The formats of a whole column are the column's own.
    if range.end.row - range.start.row >= MAX_ROWS - 1 {
        return None;
    }
    let spans = sheet.filter_row_spans();
    if spans.is_empty() {
        return None;
    }
    let inside = |row: u32| spans.iter().any(|&(from, to)| (from..=to).contains(&row));
    let rows = sheet.rows.range(range.start.row..=range.end.row);
    let hidden = rows.filter(|(row, line)| line.hidden && inside(**row));
    let part = |from: u32, to: u32| {
        let start = CellRef::new(from, range.start.col);
        RangeRef::new(start, CellRef::new(to, range.end.col))
    };
    let mut parts = Vec::new();
    let mut from = range.start.row;
    let mut any = false;
    for (&row, _) in hidden {
        any = true;
        if row > from {
            parts.push(part(from, row - 1));
        }
        from = row + 1;
    }
    if from <= range.end.row {
        parts.push(part(from, range.end.row));
    }
    any.then_some(parts)
}

/// Whether a filter hides some rows of a range.
pub(crate) fn hides(sheet: Option<&Sheet>, range: RangeRef) -> bool {
    sheet.is_some_and(|s| shown(s, range).is_some())
}

/// `=SUM(C2:C9)` as `=SUBTOTAL(9,C2:C9)`, when a filter hides some of those rows.
fn subtotal(sheet: &Sheet, formula: &str) -> Option<String> {
    let (name, rest) = formula.strip_prefix('=')?.split_once('(')?;
    let number = match name {
        "AVERAGE" => 1,
        "COUNT" => 2,
        "COUNTA" => 3,
        "MAX" => 4,
        "MIN" => 5,
        "SUM" => 9,
        _ => return None,
    };
    let range = RangeRef::parse(rest.strip_suffix(')')?)?;
    shown(sheet, range)?;
    Some(format!("=SUBTOTAL({number},{})", range.a1()))
}

impl Book {
    /// What a command is given, with the rows a filter hides left out of where it goes.
    pub(crate) fn for_shown(&self, id: &str, mut params: Json) -> Result<Json, String> {
        if !is_for_shown(id, &params) || !params["sheet"].is_null() || !params["count"].is_null() {
            return Ok(params);
        }
        let Some(sheet) = self.sheet() else {
            return Ok(params);
        };
        let rows = id == "home.deleteRows";
        let given = |key: &str| params[key].as_str().filter(|t| !t.contains('!'));
        let ranges: Option<Vec<RangeRef>> =
            match (params["rows"].is_null(), params["range"].is_null()) {
                (true, true) => Some(self.selection().ranges.clone()),
                (false, _) => {
                    given("rows").and_then(|t| t.split(',').map(RangeRef::parse).collect())
                }
                _ => given("range").and_then(|t| t.split(',').map(RangeRef::parse).collect()),
            };
        let Some(ranges) = ranges else {
            return Ok(params);
        };
        let parts: Vec<_> = ranges.iter().map(|r| shown(sheet, *r)).collect();
        if parts.iter().all(Option::is_none) {
            return Ok(params);
        }
        let mut all: Vec<RangeRef> = parts
            .into_iter()
            .zip(&ranges)
            .flat_map(|(parts, whole)| parts.unwrap_or_else(|| vec![*whole]))
            .collect();
        if all.is_empty() {
            // Nothing of it is shown, so it was not picked from what is.
            return Ok(params);
        }
        if rows && all.len() > PIECES {
            // Each of them takes the engine as long as a delete of its own.
            return Err(TOO_MANY.into());
        }
        // Bold is turned on or off by the active cell, which the engine looks for first.
        let active = self.selection().active;
        if let Some(at) = all.iter().position(|r| r.contains(active)) {
            all[..=at].rotate_right(1);
        }
        let list =
            |of: &dyn Fn(&RangeRef) -> String| all.iter().map(of).collect::<Vec<_>>().join(",");
        if !params.is_object() {
            params = json!({});
        }
        if rows {
            params["rows"] = json!(list(&|r| format!("{}:{}", r.start.row + 1, r.end.row + 1)));
        } else {
            params["range"] = json!(list(&|r| r.a1()));
        }
        Ok(params)
    }

    /// Commands that are carried out in another way: on a filtered list so that what is hidden is
    /// not written over or deleted, and in each part of a selection where the engine takes only
    /// the first. Answers what [`Book::run`] does.
    pub(crate) fn instead(&mut self, id: &str, params: &Json) -> Option<Option<Json>> {
        let place = |key: &str| params[key].as_str().and_then(RangeRef::parse);
        if !params["sheet"].is_null() {
            return None;
        }
        let sheet = self.sheet()?;
        let done = match id {
            "edit.autoFill" => {
                let (source, target) = (place("source")?, place("target")?);
                let parts = shown(sheet, target)?;
                self.fill_shown(source, target, parts, params)
            }
            "edit.fillSeries" => {
                shown(sheet, place("range").unwrap_or(self.selection().current()))?;
                Err("A filter hides some of these rows. Show them all to fill a series.".into())
            }
            "home.deleteCells" | "home.insertCells" => {
                let ranges = match &params["range"] {
                    Json::Null => self.selection().ranges.clone(),
                    _ => vec![place("range")?],
                };
                let deletes = id == "home.deleteCells";
                let hides = ranges.iter().any(|r| shown(sheet, *r).is_some());
                let shift = params["shift"].as_str().unwrap_or_default();
                if deletes && (shift.ends_with("ow") || shift.ends_with("olumn")) {
                    let to = if shift.ends_with("ow") {
                        "home.deleteRows"
                    } else {
                        "home.deleteColumns"
                    };
                    return Some(self.run(to, lines(&ranges, to == "home.deleteRows")));
                }
                if deletes && hides && shift != "left" {
                    let why = "A filter hides some of these rows. Delete whole rows, which leaves the hidden ones, or show them all first.";
                    Err(why.into())
                } else if ranges.len() < 2 {
                    return None;
                } else {
                    self.in_each(id, ranges, params)
                }
            }
            _ => return None,
        };
        self.message = done.as_ref().err().cloned();
        Some(done.ok())
    }

    /// Fills the rows shown of `target`. Down and up a filtered list it copies, as there is no
    /// saying which rows a series would count.
    fn fill_shown(
        &mut self,
        source: RangeRef,
        target: RangeRef,
        parts: Vec<RangeRef>,
        params: &Json,
    ) -> Result<Json, String> {
        let across = source.start.row == target.start.row && source.end.row == target.end.row;
        let last = |range: RangeRef, back: bool| {
            let shown = parts.iter().filter_map(|p| p.intersection(&range));
            if back {
                shown.map(|r| r.start.row).min()
            } else {
                shown.map(|r| r.end.row).max()
            }
        };
        let down = source.start.row == target.start.row;
        let from = last(source, !down);
        let corner = |row: u32, col: u32| CellRef::new(row, col);
        self.together("Fill", "edit.autoFill", |session| {
            if across {
                for part in &parts {
                    let (Some(source), mut given) = (part.intersection(&source), params.clone())
                    else {
                        continue;
                    };
                    given["source"] = json!(source.a1());
                    given["target"] = json!(part.a1());
                    session.execute("edit.autoFill", given)?;
                }
            } else if let Some(from) = from {
                let (id, range) = if down {
                    (
                        "edit.fillDown",
                        RangeRef::new(corner(from, target.start.col), target.end),
                    )
                } else {
                    (
                        "edit.fillUp",
                        RangeRef::new(target.start, corner(from, target.end.col)),
                    )
                };
                session.execute(id, json!({"range": range.a1()}))?;
            }
            Ok(json!({}))
        })
    }

    /// AutoSum, over a filtered list as a subtotal of what is shown. For whole columns the totals
    /// go right below what is in them.
    pub(crate) fn auto_sum(&mut self, params: Json) {
        let whole = self.selection().current();
        let given = !params["range"].is_null();
        if given || whole.is_single() {
            self.run("formulas.autoSum", params);
            // The guess for one cell is to be corrected or entered.
            if let Some(Some(guess)) = &self.edit_request
                && let Some(better) = self.sheet().and_then(|s| subtotal(s, guess))
            {
                self.edit_request = Some(Some(better));
            }
            return;
        }
        let blocks = match self.sheet() {
            Some(sheet) if whole.end.row - whole.start.row == MAX_ROWS - 1 => blocks(sheet, whole),
            Some(_) => vec![whole],
            None => return,
        };
        let done = self.together("AutoSum", "formulas.autoSum", |session| {
            for block in blocks {
                sum_block(session, block, &params)?;
            }
            Ok(())
        });
        self.message = done.err();
    }
}

/// What there is in whole columns: the cells in use of those side by side, with the empty row
/// below them.
fn blocks(sheet: &Sheet, columns: RangeRef) -> Vec<RangeRef> {
    let mut rows: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
    for (at, cell) in sheet.cells.iter_range(columns) {
        if cell.has_content() {
            let (from, to) = rows.entry(at.col).or_insert((at.row, at.row));
            (*from, *to) = ((*from).min(at.row), (*to).max(at.row));
        }
    }
    let mut blocks: Vec<RangeRef> = Vec::new();
    for (col, (from, to)) in rows {
        let below = (to + 1).min(MAX_ROWS - 1);
        match blocks.last_mut().filter(|b| b.end.col + 1 == col) {
            Some(b) => {
                b.start.row = b.start.row.min(from);
                b.end = CellRef::new(b.end.row.max(below), col);
            }
            None => blocks.push(RangeRef::new(
                CellRef::new(from, col),
                CellRef::new(below, col),
            )),
        }
    }
    blocks
}

/// Has the engine total a block, and counts only the rows a filter shows of it.
fn sum_block(
    session: &mut Session,
    block: RangeRef,
    params: &Json,
) -> gridcraft_engine::Result<()> {
    // The totals are in its last row or the one below it.
    let below = RangeRef::new(
        CellRef::new(block.end.row, block.start.col),
        CellRef::new((block.end.row + 1).min(MAX_ROWS - 1), block.end.col),
    );
    let hides = session.active().is_some_and(|d| {
        let sheet = d.wb.sheet(d.sheet_index());
        sheet.is_some_and(|s| shown(s, block).is_some())
    });
    let had = if hides {
        formulas(session, below)
    } else {
        Vec::new()
    };
    let mut given = if params.is_object() {
        params.clone()
    } else {
        json!({})
    };
    given["range"] = json!(block.a1());
    session.execute("formulas.autoSum", given)?;
    if !hides {
        return Ok(());
    }
    for (cell, formula) in formulas(session, below) {
        let new = !had.iter().any(|(at, _)| *at == cell);
        let better = session.active().and_then(|d| {
            let sheet = d.wb.sheet(d.sheet_index())?;
            subtotal(sheet, &formula).filter(|_| new)
        });
        if let Some(better) = better {
            session.execute("cell.set", json!({"cell": cell.a1(), "input": better}))?;
        }
    }
    Ok(())
}

fn formulas(session: &Session, range: RangeRef) -> Vec<(CellRef, String)> {
    let Some(doc) = session.active() else {
        return Vec::new();
    };
    let sheet = doc.wb.sheet(doc.sheet_index());
    let cells = sheet.into_iter().flat_map(|s| s.cells.iter_range(range));
    let formula = cells.filter_map(|(at, c)| Some((at, c.formula.as_ref()?)));
    formula
        .map(|(at, f)| (at, format!("={}", f.text)))
        .collect()
}
