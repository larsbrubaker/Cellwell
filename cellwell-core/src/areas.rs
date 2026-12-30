//! Commands on the several areas of a selection, and merging cells into one.

use gridcraft_engine::core::RangeRef;
use serde_json::{Value as Json, json};

use crate::Book;
use crate::commands::Invoke;
use crate::dialogs::Dialog;

const MERGING: &str = "Merging keeps only what is in the first of these cells that has something, and \
                       the rest is lost.";

impl Book {
    /// Asks before merging cells when that loses what is in some of them.
    pub(crate) fn asks_to_merge(&mut self, id: &str, params: &Json) -> bool {
        if !params["lose"].is_null() || !self.merging_loses(id == "home.mergeAcross") {
            return false;
        }
        let mut params = params.clone();
        params["lose"] = json!(true);
        self.show(Dialog::Confirm {
            text: MERGING.into(),
            yes: "Merge",
            then: Invoke::new(id, params),
        });
        true
    }

    /// Whether merging the selected cells loses what is in some of them.
    fn merging_loses(&self, across: bool) -> bool {
        let Some(sheet) = self.sheet() else {
            return false;
        };
        let ranges = &self.selection().ranges;
        if ranges.iter().all(|r| sheet.merges.contains(r)) {
            return false;
        }
        ranges.iter().any(|range| {
            let mut row = None;
            sheet.cells.iter_range(*range).any(|(at, cell)| {
                let merged = if across { at.row } else { 0 };
                cell.has_content() && row.replace(merged) == Some(merged)
            })
        })
    }

    /// Runs a command that moves cells in each part of a selection, the last first, so that none
    /// moves another before its turn.
    pub(crate) fn in_each(
        &mut self,
        id: &str,
        mut ranges: Vec<RangeRef>,
        params: &Json,
    ) -> Result<Json, String> {
        let meet = |(i, a): (usize, &RangeRef)| ranges[i + 1..].iter().any(|b| a.intersects(b));
        if ranges.iter().enumerate().any(meet) {
            return Err("The selected areas overlap.".into());
        }
        ranges.sort_by_key(|r| std::cmp::Reverse((r.start.row, r.start.col)));
        let label = if id == "home.deleteCells" {
            "Delete Cells"
        } else {
            "Insert Cells"
        };
        let done = self.together(label, id, |session| {
            for range in ranges {
                let mut given = if params.is_object() {
                    params.clone()
                } else {
                    json!({})
                };
                given["range"] = json!(range.a1());
                session.execute(id, given)?;
            }
            Ok(json!({}))
        });
        if done.is_ok() {
            self.last = Some(crate::commands::again::on_selection(id, params.clone()));
        }
        done
    }
}

/// The rows or columns of some cells, for a command that takes them.
pub(crate) fn lines(ranges: &[RangeRef], rows: bool) -> Json {
    let line = |r: &RangeRef| {
        if rows {
            format!("{}:{}", r.start.row + 1, r.end.row + 1)
        } else {
            RangeRef::cols(r.start.col, r.end.col).a1()
        }
    };
    let all: Vec<_> = ranges.iter().map(line).collect();
    json!({if rows { "rows" } else { "cols" }: all.join(",")})
}
