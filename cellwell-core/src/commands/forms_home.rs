//! The dialogs of the Home menu: cells, sheets, formats, finding. Each is a [`Form`]: the command
//! it runs and the fields that make its parameters.

use gridcraft_engine::Selection;
use gridcraft_engine::core::{CellRef, RangeRef};
use serde_json::{Value as Json, json};

use super::forms::{Form, Found, Kind, PLAIN, field};
use crate::Book;

pub(super) const TEXT: Kind = Kind::Text;
pub(super) const NUMBER: Kind = Kind::Number;
pub(super) const RANGE: Kind = Kind::Range;
pub(super) const CHECK: Kind = Kind::Check;

/// The selected range, for a dialog that says which cells it is about.
pub(super) fn selected(book: &Book) -> Json {
    json!({"range": book.selection().a1()})
}

pub(super) fn active(book: &Book) -> CellRef {
    book.selection().active
}

/// `A1:B2` as `$A$1:$B$2`.
pub(super) fn absolute(range: &str) -> String {
    let mut out = String::new();
    let mut before = ':';
    for c in range.chars() {
        let starts = |is: fn(&char) -> bool| is(&c) && !is(&before);
        if starts(char::is_ascii_alphabetic) || starts(char::is_ascii_digit) {
            out.push('$');
        }
        out.push(c);
        before = c;
    }
    out
}

pub static ROW_HEIGHT: Form = Form {
    title: "Row Height",
    command: "home.rowHeight",
    fields: &[field("points", "Height in points", NUMBER)],
    initial: |book| {
        let row = active(book).row;
        let px = book.sheet().map_or(20.0, |s| s.row_height(row));
        json!({"points": (f64::from(px) * 75.0).round() / 100.0})
    },
    ..PLAIN
};

pub static COLUMN_WIDTH: Form = Form {
    title: "Column Width",
    command: "home.columnWidth",
    fields: &[field("width", "Width in pixels", NUMBER)],
    initial: |book| {
        let col = active(book).col;
        let px = book.sheet().map_or(64.0, |s| s.col_width(col));
        json!({"width": f64::from(px).round() as i64})
    },
    ..PLAIN
};

pub static DEFAULT_WIDTH: Form = Form {
    title: "Default Width",
    command: "home.defaultWidth",
    note: "Applies to every column whose width was not set.",
    fields: &[field("width", "Width in pixels", NUMBER)],
    initial: |_| json!({"width": 64}),
    ..PLAIN
};

pub static INSERT_CELLS: Form = Form {
    title: "Insert",
    command: "home.insertCells",
    fields: &[field(
        "shift",
        "Insert",
        Kind::Choice(&[
            ("Shift cells down", "down"),
            ("Shift cells right", "right"),
            ("Entire row", "row"),
            ("Entire column", "column"),
        ]),
    )],
    ..PLAIN
};

pub static DELETE_CELLS: Form = Form {
    title: "Delete",
    command: "home.deleteCells",
    fields: &[field(
        "shift",
        "Delete",
        Kind::Choice(&[
            ("Shift cells up", "up"),
            ("Shift cells left", "left"),
            ("Entire row", "row"),
            ("Entire column", "column"),
        ]),
    )],
    ..PLAIN
};

pub static RENAME_SHEET: Form = Form {
    title: "Rename Sheet",
    command: "sheet.rename",
    fields: &[field("name", "Name", TEXT)],
    initial: |book| json!({"name": book.sheet().map_or("", |s| s.name.as_str())}),
    ..PLAIN
};

pub static MOVE_SHEET: Form = Form {
    title: "Move or Copy Sheet",
    command: "sheet.move",
    fields: &[
        field("to", "Position (1 is first)", NUMBER),
        field("copy", "Create a copy", CHECK),
    ],
    initial: |book| json!({"to": book.key().sheet + 1}),
    finish: |mut p| {
        // People count from one, the engine from zero.
        if let Some(to) = p.get("to").and_then(Json::as_i64) {
            p["to"] = json!((to - 1).max(0));
        }
        p
    },
    ..PLAIN
};

pub static UNHIDE_SHEET: Form = Form {
    title: "Unhide Sheet",
    command: "sheet.unhide",
    fields: &[field("sheet", "Sheet", TEXT)],
    initial: |book| {
        use gridcraft_engine::model::Visibility;
        let hidden = book.workbook().and_then(|wb| {
            wb.sheets
                .iter()
                .find(|s| s.visibility != Visibility::Visible)
        });
        json!({"sheet": hidden.map_or("", |s| s.name.as_str())})
    },
    ..PLAIN
};

pub static SERIES: Form = Form {
    title: "Series",
    command: "edit.fillSeries",
    fields: &[
        field(
            "direction",
            "Series in",
            Kind::Choice(&[("Columns", "columns"), ("Rows", "rows")]),
        ),
        field(
            "type",
            "Type",
            Kind::Choice(&[
                ("Linear", "linear"),
                ("Growth", "growth"),
                ("Date", "date"),
                ("AutoFill", "autofill"),
            ]),
        ),
        field(
            "dateUnit",
            "Date unit",
            Kind::Choice(&[
                ("Day", "day"),
                ("Weekday", "weekday"),
                ("Month", "month"),
                ("Year", "year"),
            ]),
        ),
        field("step", "Step value", NUMBER),
        field("stop", "Stop value", NUMBER),
    ],
    initial: |_| json!({"step": 1}),
    ..PLAIN
};

pub static PASTE_SPECIAL: Form = Form {
    title: "Paste Special",
    command: "edit.pasteSpecial",
    fields: &[
        field(
            "what",
            "Paste",
            Kind::Choice(&[
                ("All", "all"),
                ("Formulas", "formulas"),
                ("Values", "values"),
                ("Formats", "formats"),
                ("Comments", "comments"),
                ("Validation", "validation"),
                ("All except borders", "allExceptBorders"),
                ("Column widths", "columnWidths"),
                ("Formulas and number formats", "formulasAndNumberFormats"),
                ("Values and number formats", "valuesAndNumberFormats"),
            ]),
        ),
        field(
            "operation",
            "Operation",
            Kind::Choice(&[
                ("None", "none"),
                ("Add", "add"),
                ("Subtract", "subtract"),
                ("Multiply", "multiply"),
                ("Divide", "divide"),
            ]),
        ),
        field("skipBlanks", "Skip blanks", CHECK),
        field("transpose", "Transpose", CHECK),
        field("link", "Paste link", CHECK),
    ],
    ..PLAIN
};

pub static GO_TO: Form = Form {
    title: "Go To",
    command: "edit.goTo",
    fields: &[field("reference", "Cell, range or name", RANGE)],
    ..PLAIN
};

pub static GO_TO_SPECIAL: Form = Form {
    title: "Go To Special",
    command: "edit.goToSpecial",
    fields: &[field(
        "kind",
        "Select",
        Kind::Choice(&[
            ("Blanks", "blanks"),
            ("Constants", "constants"),
            ("Formulas", "formulas"),
            ("Comments", "comments"),
            ("Errors", "errors"),
            ("Numbers", "numbers"),
            ("Text", "text"),
            ("Last cell", "lastCell"),
            ("Current region", "currentRegion"),
            ("Current array", "currentArray"),
            ("Visible cells only", "visible"),
            ("Conditional formats", "conditionalFormats"),
            ("Data validation", "dataValidation"),
        ]),
    )],
    ..PLAIN
};

const WITHIN: Kind = Kind::Choice(&[
    ("Sheet", "sheet"),
    ("Workbook", "workbook"),
    ("Selection", "selection"),
]);

/// Every place the text is found.
fn find_all(book: &mut Book, params: &Json) -> Result<Found, String> {
    let mut params = params.clone();
    params["all"] = json!(true);
    let found = book.ask("edit.find", params)?;
    let text = |item: &Json, key: &str| item[key].as_str().unwrap_or_default().to_string();
    let places: Vec<_> = found["results"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            let sheet = gridcraft_engine::core::quote_sheet(&text(r, "sheet"));
            (format!("{sheet}!{}", text(r, "cell")), text(r, "value"))
        })
        .collect();
    Ok(Found {
        say: match places.len() {
            1 => "1 cell found.".into(),
            n => format!("{n} cells found."),
        },
        places,
    })
}

fn replaced(result: &Json) -> String {
    let skipped = result["skipped"].as_u64().unwrap_or(0);
    let mut say = match result["replaced"].as_u64().unwrap_or(0) {
        1 => "1 cell changed.".to_string(),
        n => format!("{n} cells changed."),
    };
    if skipped > 0 {
        say.push_str(&format!(" {skipped} could not be."));
    }
    say
}

/// Replacing with nothing is how text is removed.
fn with_something(mut params: Json) -> Json {
    if params.get("with").is_none() {
        params["with"] = json!("");
    }
    params
}

/// Replaces in the active cell, and goes to the next place.
fn replace_one(book: &mut Book, params: &Json) -> Result<Found, String> {
    let mut one = with_something(params.clone());
    one["all"] = json!(false);
    let done = book.ask("edit.replace", one)?;
    book.reveal = true;
    // Nothing left to find is no failure of the replacing.
    let next = book.ask("edit.find", params.clone());
    let say = match (done["replaced"].as_u64(), next) {
        (Some(0), Err(why)) => return Err(why),
        (Some(0), Ok(_)) => String::new(),
        (_, Ok(_)) => replaced(&done),
        (_, Err(_)) => "That was the last one.".into(),
    };
    Ok(Found {
        say,
        ..Found::default()
    })
}

fn replace_all(book: &mut Book, params: &Json) -> Result<Found, String> {
    let done = book.ask("edit.replace", with_something(params.clone()))?;
    Ok(Found {
        say: replaced(&done),
        ..Found::default()
    })
}

/// What the last search was. Several selected cells are where the next one looks.
fn last_find(book: &Book) -> Json {
    let mut last = book.session.last_find.clone().unwrap_or(json!({}));
    let one = |s: &Selection| s.ranges.len() == 1 && s.current() == RangeRef::cell(s.active);
    if !one(&book.selection()) {
        last["within"] = json!("selection");
    } else if last["within"] == "selection" {
        last["within"] = json!("sheet");
    }
    last
}

const LOOK_IN: Kind = Kind::Choice(&[("Formulas", "formulas"), ("Values", "values")]);

pub static FIND: Form = Form {
    title: "Find",
    command: "edit.find",
    ok: "Find Next",
    fields: &[
        field("what", "Find what", TEXT),
        field("within", "Within", WITHIN),
        field("lookIn", "Look in", LOOK_IN),
        field("matchCase", "Match case", CHECK),
        field("wholeCell", "Match entire cell contents", CHECK),
        field("byColumns", "By columns", CHECK),
    ],
    initial: last_find,
    stays: true,
    more: &[("Find All", find_all)],
    ..PLAIN
};

pub static REPLACE: Form = Form {
    title: "Find and Replace",
    command: "edit.find",
    ok: "Find Next",
    fields: &[
        field("what", "Find what", TEXT),
        field("with", "Replace with", TEXT),
        field("within", "Within", WITHIN),
        field("matchCase", "Match case", CHECK),
        field("wholeCell", "Match entire cell contents", CHECK),
    ],
    initial: last_find,
    stays: true,
    more: &[
        ("Find All", find_all),
        ("Replace", replace_one),
        ("Replace All", replace_all),
    ],
    ..PLAIN
};

pub static FORMAT_CELLS: Form = Form {
    title: "Format Cells",
    command: "home.formatCells",
    note: "Only what you change here is applied to the selected cells.",
    fields: &[
        field("style.numFmt", "Number format", TEXT),
        field("style.font.name", "Font", TEXT),
        field("style.font.size", "Size", NUMBER),
        field("style.font.bold", "Bold", CHECK),
        field("style.font.italic", "Italic", CHECK),
        field("style.font.strike", "Strikethrough", CHECK),
        field(
            "style.font.underline",
            "Underline",
            Kind::Choice(&[
                ("None", "None"),
                ("Single", "Single"),
                ("Double", "Double"),
                ("Single accounting", "SingleAccounting"),
                ("Double accounting", "DoubleAccounting"),
            ]),
        ),
        field(
            "style.align.h",
            "Horizontal",
            Kind::Choice(&[
                ("General", "General"),
                ("Left", "Left"),
                ("Center", "Center"),
                ("Right", "Right"),
                ("Fill", "Fill"),
                ("Justify", "Justify"),
            ]),
        ),
        field(
            "style.align.v",
            "Vertical",
            Kind::Choice(&[("Top", "Top"), ("Center", "Center"), ("Bottom", "Bottom")]),
        ),
        field("style.align.wrap", "Wrap text", CHECK),
        field("style.protection.locked", "Locked", CHECK),
    ],
    initial: |book| {
        let Some((wb, sheet)) = book.workbook().zip(book.sheet()) else {
            return Json::Null;
        };
        let style = wb.styles.get(sheet.style_id(active(book)));
        let mut style = serde_json::to_value(style).unwrap_or(Json::Null);
        // The engine writes it as `num_fmt` and reads it as `numFmt`.
        if let Some(format) = style.get("num_fmt").cloned() {
            style["numFmt"] = format;
        }
        json!({"style": style})
    },
    changed_only: true,
    ..PLAIN
};

pub static NEW_STYLE: Form = Form {
    title: "New Cell Style",
    command: "home.newCellStyle",
    note: "Made from the format of the active cell.",
    fields: &[field("name", "Name", TEXT)],
    ..PLAIN
};

pub static ORIENTATION: Form = Form {
    title: "Orientation",
    command: "home.orientation",
    fields: &[field("angle", "Degrees, from -90 to 90", NUMBER)],
    initial: |_| json!({"angle": 0}),
    ..PLAIN
};
