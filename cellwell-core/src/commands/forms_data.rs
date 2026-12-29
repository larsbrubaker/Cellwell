//! The dialogs. Each is a [`Form`]: the command it runs and the fields that make its parameters.

use gridcraft_engine::core::CellRef;
use serde_json::{Value as Json, json};

use super::forms::{Field, Form, Kind, PLAIN, field};
use crate::Book;

const TEXT: Kind = Kind::Text;
const NUMBER: Kind = Kind::Number;
const RANGE: Kind = Kind::Range;
const LIST: Kind = Kind::List;
const CHECK: Kind = Kind::Check;

/// The selected range, for a dialog that says which cells it is about.
fn selected(book: &Book) -> Json {
    json!({"range": book.selection().a1()})
}

fn active(book: &Book) -> CellRef {
    book.selection().active
}

/// `A1:B2` as `$A$1:$B$2`.
fn absolute(range: &str) -> String {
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

/// Removes entries of `keys` that were given no column.
fn drop_empty_keys(mut params: Json) -> Json {
    if let Some(keys) = params.get_mut("keys").and_then(Json::as_array_mut) {
        keys.retain(|k| k.get("column").is_some());
    }
    params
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

pub static FIND: Form = Form {
    title: "Find",
    command: "edit.find",
    ok: "Find Next",
    fields: &[
        field("what", "Find what", TEXT),
        field("within", "Within", WITHIN),
        field(
            "lookIn",
            "Look in",
            Kind::Choice(&[("Formulas", "formulas"), ("Values", "values")]),
        ),
        field("matchCase", "Match case", CHECK),
        field("wholeCell", "Match entire cell contents", CHECK),
        field("byColumns", "By columns", CHECK),
    ],
    initial: |book| book.session.last_find.clone().unwrap_or(Json::Null),
    stays: true,
    ..PLAIN
};

pub static REPLACE: Form = Form {
    title: "Replace",
    command: "edit.replace",
    ok: "Replace All",
    fields: &[
        field("what", "Find what", TEXT),
        field("with", "Replace with", TEXT),
        field("within", "Within", WITHIN),
        field("matchCase", "Match case", CHECK),
        field("wholeCell", "Match entire cell contents", CHECK),
    ],
    initial: |book| book.session.last_find.clone().unwrap_or(Json::Null),
    finish: |mut p| {
        // Replacing with nothing is how text is removed.
        if p.get("with").is_none() {
            p["with"] = json!("");
        }
        p
    },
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

const ORDER: Kind = Kind::Choice(&[("A to Z", "asc"), ("Z to A", "desc")]);

pub static SORT: Form = Form {
    title: "Sort",
    command: "data.sort",
    fields: &[
        field("range", "Cells", RANGE),
        field("keys.0.column", "Sort by column", TEXT),
        field("keys.0.order", "Order", ORDER),
        field("keys.1.column", "Then by column", TEXT),
        field("keys.1.order", "Order", ORDER),
        field("keys.2.column", "Then by column", TEXT),
        field("keys.2.order", "Order", ORDER),
        field("header", "My data has headers", CHECK),
        field("matchCase", "Match case", CHECK),
    ],
    initial: |book| {
        let cell = active(book);
        json!({
            "range": book.region_a1(),
            "keys": [{"column": crate::geometry::col_name(cell.col), "order": "asc"}],
            "header": true,
        })
    },
    finish: drop_empty_keys,
    ..PLAIN
};

pub static REMOVE_DUPLICATES: Form = Form {
    title: "Remove Duplicates",
    command: "data.removeDuplicates",
    note: "Rows whose cells match in the columns named here are removed, all but the first. \
           Leave the columns empty to compare whole rows.",
    fields: &[
        field("range", "Cells", RANGE),
        field("columns", "Columns, as A, C", LIST),
        field("header", "My data has headers", CHECK),
    ],
    initial: |book| json!({"range": book.region_a1(), "header": true}),
    ..PLAIN
};

pub static TEXT_TO_COLUMNS: Form = Form {
    title: "Text to Columns",
    command: "data.textToColumns",
    fields: &[
        field("range", "Cells", RANGE),
        field(
            "delimiters",
            "Split at",
            Kind::Choice(&[
                ("Comma", r#"[","]"#),
                ("Tab", r#"["\t"]"#),
                ("Semicolon", r#"[";"]"#),
                ("Space", r#"[" "]"#),
                ("Only the text below", "[]"),
            ]),
        ),
        field("other", "Other", TEXT),
        field("treatConsecutive", "Treat several in a row as one", CHECK),
        field("destination", "Destination", RANGE),
    ],
    initial: |book| {
        let mut params = selected(book);
        params["destination"] = json!(active(book).a1());
        params
    },
    ..PLAIN
};

pub static VALIDATION: Form = Form {
    title: "Data Validation",
    command: "data.validation",
    fields: &[
        field("range", "Cells", RANGE),
        field(
            "type",
            "Allow",
            Kind::Choice(&[
                ("Any value", "any"),
                ("Whole number", "whole"),
                ("Decimal", "decimal"),
                ("List", "list"),
                ("Date", "date"),
                ("Time", "time"),
                ("Text length", "textLength"),
                ("Custom", "custom"),
            ]),
        ),
        field(
            "operator",
            "Data",
            Kind::Choice(&[
                ("between", "between"),
                ("not between", "notBetween"),
                ("equal to", "equal"),
                ("not equal to", "notEqual"),
                ("greater than", "greater"),
                ("less than", "less"),
                ("greater than or equal to", "greaterOrEqual"),
                ("less than or equal to", "lessOrEqual"),
            ]),
        ),
        field("formula1", "Minimum, value, list or formula", TEXT),
        field("formula2", "Maximum", TEXT),
        field("ignoreBlank", "Ignore blank", CHECK),
        field("dropdown", "Show the list in the cell", CHECK),
        field("inputTitle", "Input message title", TEXT),
        field("inputMessage", "Input message", TEXT),
        field(
            "errorStyle",
            "When it is wrong",
            Kind::Choice(&[
                ("Stop", "stop"),
                ("Warning", "warning"),
                ("Information", "information"),
            ]),
        ),
        field("errorTitle", "Error title", TEXT),
        field("errorMessage", "Error message", TEXT),
    ],
    initial: |book| {
        let mut params = selected(book);
        params["ignoreBlank"] = json!(true);
        params["dropdown"] = json!(true);
        params
    },
    ..PLAIN
};

pub static SUBTOTAL: Form = Form {
    title: "Subtotal",
    command: "data.subtotal",
    fields: &[
        field("range", "Cells", RANGE),
        field("groupBy", "At each change in column", TEXT),
        field("function", "Use function", FUNCTION),
        field("columns", "Add subtotals to columns, as C, D", LIST),
        field("header", "My data has headers", CHECK),
    ],
    initial: |book| {
        json!({
            "range": book.region_a1(),
            "groupBy": crate::geometry::col_name(active(book).col),
            "header": true,
        })
    },
    ..PLAIN
};

const FUNCTION: Kind = Kind::Choice(&[
    ("Sum", "sum"),
    ("Count", "count"),
    ("Average", "average"),
    ("Max", "max"),
    ("Min", "min"),
    ("Product", "product"),
]);

pub static CONSOLIDATE: Form = Form {
    title: "Consolidate",
    command: "data.consolidate",
    fields: &[
        field("function", "Function", FUNCTION),
        field("sources", "Ranges, as Sheet1!A1:B9, Sheet2!A1:B9", LIST),
        field("destination", "Destination", RANGE),
        field("topRow", "Labels in the top row", CHECK),
        field("leftColumn", "Labels in the left column", CHECK),
    ],
    initial: |book| json!({"destination": active(book).a1()}),
    ..PLAIN
};

pub static ADVANCED_FILTER: Form = Form {
    title: "Advanced Filter",
    command: "data.advancedFilter",
    fields: &[
        field("range", "List", RANGE),
        field("criteria", "Criteria", RANGE),
        field("copyTo", "Copy to (empty filters in place)", RANGE),
        field("unique", "Unique records only", CHECK),
    ],
    initial: |book| json!({"range": book.region_a1()}),
    ..PLAIN
};

pub static GOAL_SEEK: Form = Form {
    title: "Goal Seek",
    command: "data.goalSeek",
    fields: &[
        field("set", "Set cell", RANGE),
        field("to", "To value", NUMBER),
        field("changing", "By changing cell", RANGE),
    ],
    initial: |book| json!({"set": active(book).a1()}),
    ..PLAIN
};

pub static DATA_TABLE: Form = Form {
    title: "Data Table",
    command: "data.dataTable",
    note: "The results are written as values: they do not follow later changes.",
    fields: &[
        field("range", "Cells", RANGE),
        field("rowInput", "Row input cell", RANGE),
        field("columnInput", "Column input cell", RANGE),
    ],
    initial: selected,
    ..PLAIN
};

pub static ADD_SCENARIO: Form = Form {
    title: "Add Scenario",
    command: "data.scenarioAdd",
    note: "Keeps the values these cells hold now under a name.",
    fields: &[
        field("name", "Name", TEXT),
        field("changing", "Changing cells", RANGE),
        field("comment", "Comment", TEXT),
        field("replace", "Replace one with the same name", CHECK),
    ],
    initial: |book| json!({"changing": book.selection().a1()}),
    ..PLAIN
};

const SCENARIO: &[Field] = &[field("name", "Scenario", TEXT)];

pub static SHOW_SCENARIO: Form = Form {
    title: "Show Scenario",
    command: "data.scenarioShow",
    fields: SCENARIO,
    ..PLAIN
};

pub static DELETE_SCENARIO: Form = Form {
    title: "Delete Scenario",
    command: "data.scenarioDelete",
    ok: "Delete",
    fields: SCENARIO,
    ..PLAIN
};

pub static SCENARIO_SUMMARY: Form = Form {
    title: "Scenario Summary",
    command: "data.scenarioSummary",
    fields: &[field("resultCells", "Result cells", RANGE)],
    ..PLAIN
};

pub static OUTLINE: Form = Form {
    title: "Outline Settings",
    command: "data.outlineSettings",
    fields: &[
        field("summaryBelow", "Summary rows below detail", CHECK),
        field("summaryRight", "Summary columns to right of detail", CHECK),
    ],
    initial: |_| json!({"summaryBelow": true, "summaryRight": true}),
    ..PLAIN
};

pub static DEFINE_NAME: Form = Form {
    title: "Define Name",
    command: "formulas.defineName",
    fields: &[
        field("name", "Name", TEXT),
        field("refersTo", "Refers to", TEXT),
        field("scope", "Scope (empty is the workbook)", TEXT),
        field("comment", "Comment", TEXT),
    ],
    initial: |book| {
        let sheet = book.sheet().map_or("", |s| s.name.as_str());
        let quoted = sheet.replace('\'', "''");
        let range = book.selection().current().a1();
        json!({"refersTo": format!("='{quoted}'!{}", absolute(&range))})
    },
    ..PLAIN
};

pub static DELETE_NAME: Form = Form {
    title: "Delete Name",
    command: "formulas.deleteName",
    ok: "Delete",
    fields: &[field("name", "Name", TEXT)],
    ..PLAIN
};

pub static NAMES_FROM_SELECTION: Form = Form {
    title: "Create Names from Selection",
    command: "formulas.createFromSelection",
    note: "Names the selected cells after the labels beside them.",
    fields: &[
        field("top", "Top row", CHECK),
        field("left", "Left column", CHECK),
        field("bottom", "Bottom row", CHECK),
        field("right", "Right column", CHECK),
    ],
    initial: |_| json!({"top": true}),
    ..PLAIN
};

pub static CALCULATION: Form = Form {
    title: "Calculation Options",
    command: "formulas.calculationOptions",
    fields: &[
        field(
            "mode",
            "Recalculate",
            Kind::Choice(&[
                ("Automatically", "automatic"),
                ("Automatically except data tables", "automaticExceptTables"),
                ("When asked", "manual"),
            ]),
        ),
        field("iterative", "Allow circular formulas to repeat", CHECK),
        field("maxIterations", "Maximum iterations", NUMBER),
        field("maxChange", "Maximum change", NUMBER),
    ],
    initial: |_| json!({"mode": "automatic", "maxIterations": 100, "maxChange": 0.001}),
    ..PLAIN
};

pub static LINK: Form = Form {
    title: "Link",
    command: "insert.link",
    fields: &[
        field("target", "Address, file or cell", TEXT),
        field("text", "Text to show", TEXT),
        field("tooltip", "Tip", TEXT),
    ],
    initial: |book| json!({"text": book.cell_text(active(book))}),
    ..PLAIN
};

pub static SYMBOL: Form = Form {
    title: "Symbol",
    command: "insert.symbol",
    fields: &[field("char", "Character", TEXT)],
    ..PLAIN
};

const NOTE_TEXT: &[Field] = &[field("text", "Text", TEXT)];

pub static NOTE: Form = Form {
    title: "New Note",
    command: "review.newNote",
    fields: NOTE_TEXT,
    ..PLAIN
};

pub static COMMENT: Form = Form {
    title: "New Comment",
    command: "review.newComment",
    fields: NOTE_TEXT,
    ..PLAIN
};

pub static REPLY: Form = Form {
    title: "Reply",
    command: "review.replyComment",
    fields: NOTE_TEXT,
    ..PLAIN
};

pub static PROTECT_SHEET: Form = Form {
    title: "Protect Sheet",
    command: "review.protectSheet",
    note: "What people may still do on the protected sheet:",
    fields: &[
        field("password", "Password (optional)", Kind::Password),
        field("selectLockedCells", "Select locked cells", CHECK),
        field("selectUnlockedCells", "Select unlocked cells", CHECK),
        field("formatCells", "Format cells", CHECK),
        field("formatColumns", "Format columns", CHECK),
        field("formatRows", "Format rows", CHECK),
        field("insertColumns", "Insert columns", CHECK),
        field("insertRows", "Insert rows", CHECK),
        field("deleteColumns", "Delete columns", CHECK),
        field("deleteRows", "Delete rows", CHECK),
        field("sort", "Sort", CHECK),
        field("autofilter", "Use AutoFilter", CHECK),
    ],
    initial: |_| json!({"selectLockedCells": true, "selectUnlockedCells": true}),
    ..PLAIN
};

const PASSWORD: &[Field] = &[field("password", "Password", Kind::Password)];

pub static UNPROTECT_SHEET: Form = Form {
    title: "Unprotect Sheet",
    command: "review.unprotectSheet",
    note: "Leave the password empty if none was set.",
    fields: PASSWORD,
    ..PLAIN
};

pub static PROTECT_WORKBOOK: Form = Form {
    title: "Protect Workbook",
    command: "review.protectWorkbook",
    note: "Keeps sheets from being added, removed, renamed, moved or hidden. Run it again to \
           take the protection off.",
    fields: PASSWORD,
    ..PLAIN
};

pub static PROPERTIES: Form = Form {
    title: "Properties",
    command: "file.properties",
    fields: &[
        field("title", "Title", TEXT),
        field("subject", "Subject", TEXT),
        field("author", "Author", TEXT),
        field("company", "Company", TEXT),
        field("keywords", "Keywords", TEXT),
        field("description", "Description", TEXT),
    ],
    ..PLAIN
};

pub static ZOOM: Form = Form {
    title: "Zoom",
    command: "view.zoom",
    fields: &[field("percent", "Percent", NUMBER)],
    initial: |book| {
        let zoom = book.sheet().map_or(100.0, |s| f64::from(s.zoom));
        json!({"percent": zoom.round() as i64})
    },
    ..PLAIN
};

pub static PAGE_SETUP: Form = Form {
    title: "Page Setup",
    command: "pageLayout.pageSetup",
    fields: &[
        field(
            "orientation",
            "Orientation",
            Kind::Choice(&[("Portrait", "portrait"), ("Landscape", "landscape")]),
        ),
        field(
            "paper",
            "Paper size",
            Kind::Choice(&[
                ("Letter", "Letter"),
                ("Legal", "Legal"),
                ("Tabloid", "Tabloid"),
                ("A3", "A3"),
                ("A4", "A4"),
                ("A5", "A5"),
            ]),
        ),
        field("scale", "Scale, percent", NUMBER),
        field("header", "Header", TEXT),
        field("footer", "Footer", TEXT),
        field("titleRows", "Rows to repeat at top, as 1:2", TEXT),
        field("titleCols", "Columns to repeat at left, as A:A", TEXT),
        field("centerH", "Center horizontally", CHECK),
        field("centerV", "Center vertically", CHECK),
        field("gridlines", "Print gridlines", CHECK),
        field("headings", "Print headings", CHECK),
    ],
    initial: |_| json!({"scale": 100}),
    ..PLAIN
};

pub static SCALE_TO_FIT: Form = Form {
    title: "Scale to Fit",
    command: "pageLayout.scaleToFit",
    fields: &[
        field("width", "Pages wide", NUMBER),
        field("height", "Pages tall", NUMBER),
        field("scale", "Scale, percent", NUMBER),
    ],
    ..PLAIN
};

pub static HEADER_FOOTER: Form = Form {
    title: "Header & Footer",
    command: "pageLayout.headerFooter",
    note: "&L, &C and &R begin the left, center and right parts. &P is the page, &N the number \
           of pages, &D the date, &F the file and &A the sheet.",
    fields: &[
        field("header", "Header", TEXT),
        field("footer", "Footer", TEXT),
    ],
    ..PLAIN
};

pub static PRINT_TITLES: Form = Form {
    title: "Print Titles",
    command: "pageLayout.printTitles",
    fields: &[
        field("rows", "Rows to repeat at top, as 1:2", TEXT),
        field("cols", "Columns to repeat at left, as A:A", TEXT),
    ],
    ..PLAIN
};

pub static TABLE_NAME: Form = Form {
    title: "Table Name",
    command: "table.rename",
    fields: &[field("name", "Name", TEXT)],
    ..PLAIN
};

pub static TABLE_RANGE: Form = Form {
    title: "Resize Table",
    command: "table.resize",
    fields: &[field("range", "New range", RANGE)],
    initial: |book| json!({"range": book.region_a1()}),
    ..PLAIN
};
