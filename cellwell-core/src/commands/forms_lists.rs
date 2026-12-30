//! The dialogs that go with the engine's lists, and those for its preferences.

use serde_json::{Value as Json, json};

use super::forms::{Field, Form, Kind, PLAIN, field};
use super::forms_home::{CHECK, NUMBER, TEXT};

/// Puts a named action among what is sent.
fn with(mut params: Json, action: &str) -> Json {
    params["action"] = json!(action);
    params
}

pub static RECORD: Form = Form {
    title: "Record Macro",
    command: "macro.record",
    note: "What you do from OK until Stop Recording is kept, to be run again from Macros or by its \
           keys, Ctrl+Shift and a letter.",
    fields: &[
        field("name", "Name", TEXT),
        field("shortcut", "Letter", TEXT),
        field("description", "What it does", TEXT),
        field(
            "relative",
            "Work from the selected cell when it is run",
            CHECK,
        ),
    ],
    initial: |_| json!({"relative": true}),
    ..PLAIN
};

pub static RENAME_MACRO: Form = Form {
    title: "Rename Macro",
    command: "macro.rename",
    fields: &[field("name", "", Kind::Given), field("to", "Name", TEXT)],
    ..PLAIN
};

/// One step of a macro. What it is told is written as the engine keeps it.
pub static CHANGE_STEP: Form = Form {
    title: "Change Step",
    note: "What the step is told is written as JSON, each name and its value.",
    fields: &[
        field("step", "", Kind::Given),
        field("id", "Command", TEXT),
        field("params", "What it is told", TEXT),
        field("note", "Note", TEXT),
        field("breakpoint", "Stop before it when running the rest", CHECK),
    ],
    run: Some(|book, params| {
        let told: Json = serde_json::from_str(params["params"].as_str().unwrap_or("{}"))
            .map_err(|e| format!("What it is told cannot be read: {e}"))?;
        book.edit_step(&params["step"], |steps, at| {
            let step = &mut steps[at];
            step["id"] = params["id"].clone();
            step["params"] = told;
            step["note"] = json!(params["note"].as_str().unwrap_or_default());
            step["breakpoint"] = json!(params["breakpoint"] == true);
        })
        .map(|()| Json::Null)
    }),
    ..PLAIN
};

pub static CHANGE_WORD: Form = Form {
    title: "Change Word",
    command: "review.changeSpelling",
    fields: &[
        field("cell", "", Kind::Given),
        field("word", "", Kind::Given),
        field("to", "Change it to", TEXT),
        field("all", "Everywhere on the sheet", CHECK),
    ],
    ..PLAIN
};

pub static SAVE_VIEW: Form = Form {
    title: "Save This View",
    command: "view.customViews",
    note: "Keeps the sheet shown, what is selected, the zoom and the frozen panes.",
    fields: &[field("save", "Name", TEXT)],
    ..PLAIN
};

pub static NEW_RANGE: Form = Form {
    title: "New Range",
    command: "review.allowEditRanges",
    fields: &[
        field("title", "Title", TEXT),
        field("range", "Cells", TEXT),
        field("password", "Password, if any", Kind::Password),
    ],
    initial: |book| json!({"range": book.selection().a1()}),
    finish: |params| with(params, "add"),
    ..PLAIN
};

pub static CHANGE_RANGE: Form = Form {
    title: "Change Range",
    command: "review.allowEditRanges",
    fields: &[
        field("title", "", Kind::Given),
        field("newTitle", "Title", TEXT),
        field("range", "Cells", TEXT),
        field("password", "New password, if any", Kind::Password),
    ],
    finish: |params| with(params, "modify"),
    ..PLAIN
};

pub static UNLOCK_RANGE: Form = Form {
    title: "Unlock Range",
    command: "review.allowEditRanges",
    fields: &[
        field("title", "", Kind::Given),
        field("password", "Password", Kind::Password),
    ],
    finish: |params| with(params, "unlock"),
    ..PLAIN
};

pub static STATUS_BAR: Form = Form {
    title: "Sums Below the Sheet",
    command: "view.statusBar",
    note: "Shown when more than one cell is selected.",
    fields: &[
        field("average", "Average", CHECK),
        field("count", "Count", CHECK),
        field("numericalCount", "Count of numbers", CHECK),
        field("minimum", "Smallest", CHECK),
        field("maximum", "Largest", CHECK),
        field("sum", "Sum", CHECK),
    ],
    initial: |book| serde_json::to_value(book.session.prefs.status_bar).unwrap_or_default(),
    ..PLAIN
};

pub static DEFAULT_ZOOM: Form = Form {
    title: "Zoom of New Workbooks",
    command: "view.defaultZoom",
    fields: &[field("percent", "Percent", NUMBER)],
    initial: |book| json!({"percent": book.session.prefs.default_zoom}),
    ..PLAIN
};

pub static COLUMN_WIDTH: Form = Form {
    title: "Column Width of New Workbooks",
    command: "options.newWorkbookColumnWidth",
    fields: &[field("width", "Pixels", NUMBER)],
    initial: |book| {
        let px = f64::from(book.session.prefs.default_column_width);
        json!({"width": px.round() as i64})
    },
    ..PLAIN
};

pub static ACCOUNTING: Form = Form {
    title: "Accounting Currency",
    command: "options.defaultAccounting",
    fields: &[
        field(
            "currency",
            "Currency",
            Kind::Choice(&[
                ("US dollar", "USD"),
                ("Euro", "EUR"),
                ("British pound", "GBP"),
                ("Swiss franc", "CHF"),
            ]),
        ),
        field(
            "position",
            "Its sign",
            Kind::Choice(&[
                ("As usual for it", "auto"),
                ("Before the number", "before"),
                ("After the number", "after"),
            ]),
        ),
    ],
    initial: |book| {
        let prefs = &book.session.prefs;
        json!({
            "currency": prefs.default_accounting_currency,
            "position": prefs.accounting_symbol_position,
        })
    },
    ..PLAIN
};

const REGION_FIELD: Field = field(
    "region",
    "Region",
    Kind::Usual(&[
        ("This computer's", "auto"),
        ("English (United States)", "en-US"),
        ("English (United Kingdom)", "en-GB"),
        ("German (Germany)", "de-DE"),
        ("French (France)", "fr-FR"),
        ("Spanish (Spain)", "es-ES"),
        ("Italian (Italy)", "it-IT"),
        ("Portuguese (Brazil)", "pt-BR"),
        ("Japanese (Japan)", "ja-JP"),
        ("Chinese (China)", "zh-CN"),
    ]),
);

pub static REGION: Form = Form {
    title: "Region",
    command: "app.region",
    note: "How dates and numbers are written.",
    fields: &[REGION_FIELD],
    initial: |book| json!({"region": book.session.prefs.region}),
    ..PLAIN
};

pub static OPTIONS: Form = Form {
    title: "Editing Options",
    fields: &[
        field(
            "enterDirection",
            "Enter goes",
            Kind::Choice(&[
                ("Down", "down"),
                ("Right", "right"),
                ("Up", "up"),
                ("Left", "left"),
                ("Nowhere", "none"),
            ]),
        ),
        field("autocomplete", "Complete words from their column", CHECK),
        field("userName", "Name on notes and workbooks", TEXT),
        field("sheetsInNewWorkbook", "Sheets in a new workbook", NUMBER),
    ],
    initial: |book| {
        let prefs = &book.session.prefs;
        json!({
            "enterDirection": prefs.enter_direction,
            "autocomplete": prefs.autocomplete,
            "userName": prefs.user_name,
            "sheetsInNewWorkbook": prefs.sheets_in_new_workbook,
        })
    },
    run: Some(|book, params| {
        let sheets = params["sheetsInNewWorkbook"].as_u64();
        let sheets = sheets
            .filter(|n| (1..=255).contains(n))
            .ok_or("A new workbook has from 1 to 255 sheets.")?;
        let prefs = &mut book.session.prefs;
        if let Some(way) = params["enterDirection"].as_str() {
            prefs.enter_direction = way.into();
        }
        prefs.autocomplete = params["autocomplete"] == true;
        prefs.user_name = params["userName"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .into();
        prefs.sheets_in_new_workbook = sheets as usize;
        Ok(Json::Null)
    }),
    ..PLAIN
};

pub static OPEN_PASSWORD: Form = Form {
    title: "Password",
    ok: "Open",
    note: "This workbook is protected. Saving it here takes its password away.",
    fields: &[
        field("path", "", Kind::Given),
        field("password", "Password", Kind::Password),
    ],
    run: Some(|book, params| book.unlock(params)),
    ..PLAIN
};

pub static MODIFY_PASSWORD: Form = Form {
    title: "Password to Change It",
    ok: "Open",
    note: "Its author asks for a password from those who change this workbook. It can be opened \
           only to read without one.",
    fields: &[
        field("path", "", Kind::Given),
        field("password", "", Kind::Given),
        field("readOnly", "Only to read", CHECK),
        field("modifyPassword", "Password", Kind::Password),
    ],
    run: Some(|book, params| book.unlock(params)),
    ..PLAIN
};
