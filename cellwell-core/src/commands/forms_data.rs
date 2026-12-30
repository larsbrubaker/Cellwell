//! The dialogs of the other menus: data, formulas, review, pages, tables.

use serde_json::{Value as Json, json};

use super::forms::{Field, Form, Kind, PLAIN, field};
use super::forms_home::{CHECK, NUMBER, RANGE, TEXT, absolute, active, selected};

const LIST: Kind = Kind::List;

/// Removes entries of `keys` that were given no column.
fn drop_empty_keys(mut params: Json) -> Json {
    if let Some(keys) = params.get_mut("keys").and_then(Json::as_array_mut) {
        keys.retain(|k| k.get("column").is_some());
    }
    params
}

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
        field(
            "sources",
            "Ranges, as Sheet1!A1:B9, Sheet2!A1:B9",
            Kind::Ranges,
        ),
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
        let quoted = gridcraft_engine::core::quote_sheet(sheet);
        let range = book.selection().current().a1();
        json!({"refersTo": format!("={quoted}!{}", absolute(&range))})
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

pub static TOTAL: Form = Form {
    title: "Totals Function",
    command: "table.totalFunction",
    note: "What the total row says under a column of the table.",
    fields: &[
        field("column", "Column", TEXT),
        field(
            "function",
            "Function",
            Kind::Choice(&[
                ("Sum", "sum"),
                ("Average", "average"),
                ("Count", "count"),
                ("Count numbers", "countNums"),
                ("Max", "max"),
                ("Min", "min"),
                ("Standard deviation", "stdDev"),
                ("Variance", "var"),
                ("None", "none"),
            ]),
        ),
    ],
    initial: |book| {
        let cell = active(book);
        let table = book
            .sheet()
            .and_then(|s| s.tables.iter().find(|t| t.range.contains(cell)));
        let column = table.and_then(|t| t.columns.get((cell.col - t.range.start.col) as usize));
        json!({"column": column.map(|c| c.name.clone())})
    },
    ..PLAIN
};

pub static THEME_FONTS: Form = Form {
    title: "Theme Fonts",
    command: "pageLayout.themeFonts",
    fields: &[
        field("major", "Headings", TEXT),
        field("minor", "Everything else", TEXT),
    ],
    initial: |book| {
        let theme = book.workbook().map(|w| &w.theme);
        json!({"major": theme.map(|t| &t.major_font), "minor": theme.map(|t| &t.minor_font)})
    },
    ..PLAIN
};

pub static TABLE_RANGE: Form = Form {
    title: "Resize Table",
    command: "table.resize",
    fields: &[field("range", "New range", RANGE)],
    initial: |book| json!({"range": book.region_a1()}),
    ..PLAIN
};
