//! Sorting one column of a list by itself takes its cells away from the ones they belong to, so
//! that is asked about first.

use gridcraft_engine::core::RangeRef;
use gridcraft_engine::selection::current_region;
use serde_json::{Value as Json, json};

use crate::Book;
use crate::commands::forms::{Form, Kind, PLAIN, field};
use crate::geometry::col_name;

const ASK: Form = Form {
    title: "Sort",
    ok: "Sort",
    note: "There is more beside the cells you selected. Sorted by themselves, they no longer \
           belong to what is in the same row.",
    fields: &[field(
        "whole",
        "What to sort",
        Kind::Choice(&[
            ("The rows, with what is beside", "true"),
            ("Only the selected cells", "false"),
        ]),
    )],
    initial: |_| json!({"whole": true}),
    ..PLAIN
};

static UP: Form = Form {
    command: "data.sortAscending",
    run: Some(|book, params| sort(book, "data.sortAscending", &params)),
    ..ASK
};

static DOWN: Form = Form {
    command: "data.sortDescending",
    run: Some(|book, params| sort(book, "data.sortDescending", &params)),
    ..ASK
};

fn sort(book: &mut Book, id: &str, params: &Json) -> Result<Json, String> {
    let whole = params["whole"] != false && params["whole"] != "false";
    let range = book.beside().filter(|_| whole);
    let given = range.map_or_else(
        || json!({}),
        |range| {
            let column = col_name(book.selection().active.col);
            json!({"range": range.a1(), "column": column})
        },
    );
    book.ask(id, given)
}

impl Book {
    /// The list that cells of one selected column belong to, when it is wider than they are.
    pub(crate) fn beside(&self) -> Option<RangeRef> {
        let (sheet, selection) = (self.sheet()?, self.selection());
        let [chosen] = selection.ranges[..] else {
            return None;
        };
        let one = chosen.width() == 1 && chosen.height() > 1;
        // The engine sorts all of a table.
        let table = sheet.tables.iter().any(|t| t.range.intersects(&chosen));
        let filled = || {
            let mut cells = sheet.cells.iter_range(chosen);
            cells.find(|(_, c)| c.has_content()).map(|(at, _)| at)
        };
        let from = if one && !table {
            filled()?
        } else {
            return None;
        };
        let list = current_region(sheet, from);
        (list.width() > 1).then_some(list)
    }

    /// Asks how to sort one column that has others beside it.
    pub(crate) fn asks_to_sort(&mut self, id: &str) -> bool {
        let form = match id {
            "data.sortAscending" => &UP,
            "data.sortDescending" => &DOWN,
            _ => return false,
        };
        let asks = self.beside().is_some();
        if asks {
            self.open_form(form);
        }
        asks
    }
}
