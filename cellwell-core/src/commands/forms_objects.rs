//! The dialogs of charts, sparklines and shapes.

use gridcraft_engine::model::LegendPos;
use serde_json::{Value as Json, json};

use super::forms::{Field, Form, Kind, PLAIN, field, when};
use super::forms_home::{CHECK, NUMBER, RANGE, TEXT, active};
use crate::Book;

/// Which chart a dialog is about: the one selected when it opened.
const ABOUT: Field = field("chart", "", Kind::Given);

/// The chart a dialog is about.
fn chart(book: &Book) -> Option<&gridcraft_engine::model::Chart> {
    let id = book.chart()?;
    book.sheet()?.charts.iter().find(|c| c.id == id)
}

/// The cells a chart's series are read from, and whether each is a row. A chart that came in a
/// file knows only its series.
fn charted(book: &Book, chart: &gridcraft_engine::model::Chart) -> Option<(String, bool)> {
    let wb = book.workbook()?;
    let data = gridcraft_engine::chart_data::chart_data(wb, book.key().sheet, chart)?;
    let beside = [data.categories, data.names].into_iter().flatten();
    let all = beside.fold(data.values, |all, part| all.union(&part));
    let sheet = gridcraft_engine::core::quote_sheet(&wb.sheets[data.sheet].name);
    Some((format!("{sheet}!{}", all.a1()), data.by_rows))
}

pub static CHART: Form = Form {
    title: "Chart",
    command: "chart.set",
    fields: &[
        ABOUT,
        field("title", "Title", TEXT),
        field("xTitle", "Title across", TEXT),
        field("yTitle", "Title along the side", TEXT),
        field(
            "legend",
            "Legend",
            Kind::Choice(&[
                ("At the bottom", "bottom"),
                ("At the top", "top"),
                ("On the left", "left"),
                ("On the right", "right"),
                ("None", "none"),
            ]),
        ),
        field("dataLabels", "Show the values", CHECK),
        field("gridlines", "Gridlines", CHECK),
        field("dataTable", "Table of the data under it", CHECK),
    ],
    initial: |book| {
        let Some(chart) = chart(book) else {
            return Json::Null;
        };
        json!({
            "chart": chart.id,
            "title": chart.title,
            "xTitle": chart.x_title,
            "yTitle": chart.y_title,
            "legend": match chart.legend {
                LegendPos::None => "none",
                LegendPos::Bottom => "bottom",
                LegendPos::Top => "top",
                LegendPos::Left => "left",
                LegendPos::Right => "right",
            },
            "dataLabels": chart.data_labels,
            "gridlines": chart.gridlines,
            "dataTable": chart.data_table.is_some(),
        })
    },
    // An emptied title is taken away, which leaving it out would not do.
    run: Some(|book, mut params| {
        for key in ["title", "xTitle", "yTitle"] {
            if params.get(key).is_none() {
                params[key] = json!("");
            }
        }
        let table = chart(book).is_some_and(|c| c.data_table.is_some());
        if params["dataTable"] == json!(table) {
            // Not every kind of chart can have one, and none is to be told so for nothing.
            if let Some(params) = params.as_object_mut() {
                params.remove("dataTable");
            }
        }
        book.ask("chart.set", params)
    }),
    ..PLAIN
};

pub static CHART_DATA: Form = Form {
    title: "Select Data",
    command: "chart.selectData",
    fields: &[
        ABOUT,
        field("range", "Chart these cells", RANGE),
        field(
            "byRows",
            "Each series is",
            Kind::Choice(&[("A column", "false"), ("A row", "true")]),
        ),
    ],
    initial: |book| {
        let Some(chart) = chart(book) else {
            return Json::Null;
        };
        let (range, by_rows) = match &chart.source {
            Some(source) => (Some(source.clone()), chart.by_rows),
            None => match charted(book, chart) {
                Some((range, by_rows)) => (Some(range), by_rows),
                None => (None, chart.by_rows),
            },
        };
        json!({"chart": chart.id, "range": range, "byRows": by_rows})
    },
    ..PLAIN
};

pub static CHART_MOVE: Form = Form {
    title: "Move Chart",
    command: "chart.move",
    fields: &[
        ABOUT,
        field("sheet", "To the sheet", TEXT),
        field("at", "At the cell", TEXT),
    ],
    initial: |book| {
        let id = book.chart();
        json!({"chart": id, "sheet": book.sheet().map(|s| &s.name), "at": "B2"})
    },
    ..PLAIN
};

pub static SERIES_COLOR: Form = Form {
    title: "Series Color",
    command: "chart.formatSelection",
    fields: &[
        ABOUT,
        field("series", "Series, counted from 1", NUMBER),
        field("color", "Color", Kind::Color("Automatic")),
    ],
    initial: |book| json!({"chart": book.chart(), "series": 1, "color": {"Rgb": 0x15_60_82}}),
    finish: |mut params| {
        if let Some(n) = params["series"].as_i64() {
            params["series"] = json!(n - 1);
        }
        params["color"] = super::forms_rules::hex(&params["color"]);
        params
    },
    ..PLAIN
};

pub static TRENDLINE: Form = Form {
    title: "Trendline",
    command: "chart.addElement",
    fields: &[
        ABOUT,
        field("element", "", Kind::Given),
        field(
            "type",
            "Kind",
            Kind::Choice(&[
                ("Straight", "linear"),
                ("Exponential", "exponential"),
                ("Logarithmic", "logarithmic"),
                ("Power", "power"),
                ("Polynomial", "polynomial"),
                ("Moving average", "movingAverage"),
            ]),
        ),
        when(
            "type",
            &["polynomial"],
            field("order", "Order, 2 to 6", NUMBER),
        ),
        when(
            "type",
            &["movingAverage"],
            field("period", "Values in each average", NUMBER),
        ),
        field("displayEquation", "Show its formula", CHECK),
        field("displayRSquared", "Show how well it fits (R\u{b2})", CHECK),
    ],
    initial: |book| json!({"chart": book.chart(), "element": "trendline", "order": 2, "period": 2}),
    ..PLAIN
};

pub static SPARKLINE: Form = Form {
    title: "Sparklines",
    command: "insert.sparkline",
    note: "A small chart of a row of cells, inside another cell.",
    fields: &[
        field("range", "Chart these cells", RANGE),
        field("location", "In the cell", RANGE),
        field(
            "type",
            "Kind",
            Kind::Choice(&[
                ("Line", "line"),
                ("Column", "column"),
                ("Win or loss", "winLoss"),
            ]),
        ),
        field("markers", "Mark the points of a line", CHECK),
    ],
    initial: |book| {
        let range = book.selection().current();
        if range.is_single() {
            return json!({"location": active(book).a1()});
        }
        // Beside the cells that are charted.
        let mut beside = range.end;
        beside.row = range.start.row;
        beside.col += 1;
        json!({"range": range.a1(), "location": beside.a1()})
    },
    ..PLAIN
};

pub static SHAPE_TEXT: Form = Form {
    title: "Text",
    command: "shape.setText",
    fields: &[field("id", "", Kind::Given), field("text", "Text", TEXT)],
    initial: |book| json!({"id": book.object().map(|o| o.id), "text": book.object_text()}),
    ..PLAIN
};

pub static SLICER: Form = Form {
    title: "Slicer",
    command: "insert.slicer",
    note: "Buttons for the values of one column of a table. Pressing them filters it.",
    fields: &[
        field("column", "Column of the table", TEXT),
        field("columns", "Buttons side by side", NUMBER),
    ],
    initial: |book| {
        let cell = active(book);
        let column = book.sheet().and_then(|s| {
            let table = s
                .tables
                .iter()
                .find(|t| t.range.contains(cell))
                .or(s.tables.first())?;
            let at = cell.col.saturating_sub(table.range.start.col);
            let column = table.columns.get(at as usize).or(table.columns.first())?;
            Some(column.name.clone())
        });
        json!({"column": column, "columns": 1})
    },
    ..PLAIN
};

pub static BUTTON: Form = Form {
    title: "Button",
    command: "insert.button",
    note: "Right-click it afterwards to say what it does.",
    fields: &[
        field("text", "What it says", TEXT),
        field("at", "At the cell", TEXT),
    ],
    initial: |book| json!({"text": "Button", "at": active(book).a1()}),
    ..PLAIN
};

const LINK: Field = field("link", "Cell with its value", TEXT);
const LEAST: Field = field("min", "Lowest value", NUMBER);
const MOST: Field = field("max", "Highest value", NUMBER);
const STEP: Field = field("step", "Step", NUMBER);
const PAGE: Field = field("page", "Page step", NUMBER);
const LEVEL: Field = field("horizontal", "Lies flat", CHECK);

pub static SLIDER: Form = Form {
    title: "Slider",
    command: "insert.slider",
    fields: &[
        field("at", "At the cell", TEXT),
        LINK,
        LEAST,
        MOST,
        STEP,
        PAGE,
        LEVEL,
    ],
    initial: |book| {
        json!({
            "at": active(book).a1(), "min": 0, "max": 100, "step": 1, "page": 10,
            "horizontal": true,
        })
    },
    ..PLAIN
};

pub static SPIN: Form = Form {
    title: "Spin Button",
    command: "insert.spinButton",
    fields: &[field("at", "At the cell", TEXT), LINK, LEAST, MOST, STEP],
    initial: |book| json!({"at": active(book).a1(), "min": 0, "max": 100, "step": 1}),
    ..PLAIN
};

/// The selected control, as its dialogs start out.
fn control(book: &Book) -> Json {
    let id = book.object().map(|o| o.id);
    let controls = book.sheet().map(|s| &s.controls);
    let Some(c) = controls.and_then(|all| all.iter().find(|c| Some(c.id) == id)) else {
        return Json::Null;
    };
    json!({
        "id": c.id, "text": c.text, "link": c.link.as_deref().unwrap_or(""), "min": c.min,
        "max": c.max, "step": c.step, "page": c.page, "horizontal": c.horizontal,
    })
}

/// An emptied link is taken away, which leaving it out would not do.
fn unlink(mut params: Json) -> Json {
    if params.get("link").is_none() {
        params["link"] = json!("");
    }
    params
}

pub static FORMAT_CONTROL: Form = Form {
    title: "Format Control",
    command: "control.format",
    fields: &[
        field("id", "", Kind::Given),
        LINK,
        LEAST,
        MOST,
        STEP,
        PAGE,
        LEVEL,
    ],
    initial: control,
    finish: unlink,
    ..PLAIN
};

pub static FORMAT_SPIN: Form = Form {
    title: "Format Control",
    command: "control.format",
    fields: &[field("id", "", Kind::Given), LINK, LEAST, MOST, STEP],
    initial: control,
    finish: unlink,
    ..PLAIN
};

pub static FORMAT_BUTTON: Form = Form {
    title: "Format Control",
    command: "control.format",
    fields: &[
        field("id", "", Kind::Given),
        field("text", "What it says", TEXT),
    ],
    initial: control,
    ..PLAIN
};

/// The dialog that has the settings of the selected control's kind.
pub fn format_control(book: &Book) -> &'static Form {
    use gridcraft_engine::model::ControlKind;
    let id = book.object().map(|o| o.id);
    let controls = book.sheet().map(|s| &s.controls);
    match controls
        .and_then(|all| all.iter().find(|c| Some(c.id) == id))
        .map(|c| c.kind)
    {
        Some(ControlKind::Button) => &FORMAT_BUTTON,
        Some(ControlKind::Spin) => &FORMAT_SPIN,
        _ => &FORMAT_CONTROL,
    }
}

pub static ASSIGN: Form = Form {
    title: "What the Button Does",
    command: "control.assign",
    fields: &[
        field("id", "", Kind::Given),
        field(
            "does",
            "Pressing it",
            Kind::Choice(&[
                ("Runs a command", "command"),
                ("Runs a macro", "macro"),
                ("Does nothing", "clear"),
            ]),
        ),
        when(
            "does",
            &["command"],
            field(
                "command",
                "Command",
                Kind::Usual(&[
                    ("Calculate now", "formulas.calculateNow"),
                    ("Clear the contents", "edit.clearContents"),
                    ("Refresh the PivotTables", "data.refreshAll"),
                    ("Sort A to Z", "data.sortAscending"),
                    ("Sort Z to A", "data.sortDescending"),
                    ("Go to the next sheet", "sheet.next"),
                ]),
            ),
        ),
        when("does", &["macro"], field("macro", "Macro", TEXT)),
    ],
    initial: |book| {
        use gridcraft_engine::model::ControlAction;
        let id = book.object().map(|o| o.id);
        let controls = book.sheet().map(|s| &s.controls);
        let control = controls.and_then(|all| all.iter().find(|c| Some(c.id) == id));
        match control.and_then(|c| c.action.clone()) {
            Some(ControlAction::Macro { name, .. }) => {
                json!({"id": id, "does": "macro", "macro": name})
            }
            Some(ControlAction::Command { id: command, .. }) => {
                json!({"id": id, "does": "command", "command": command})
            }
            None => json!({"id": id, "does": "command", "command": "formulas.calculateNow"}),
        }
    },
    finish: |mut params| {
        if params["does"] == "clear" {
            params["clear"] = json!(true);
        }
        if let Some(params) = params.as_object_mut() {
            params.remove("does");
        }
        params
    },
    ..PLAIN
};

const LATEX: Field = field(
    "latex",
    "Equation, as LaTeX",
    Kind::Usual(&[
        (
            "Quadratic formula",
            r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}",
        ),
        ("Pythagoras", "a^2 + b^2 = c^2"),
        ("Area of a circle", r"A = \pi r^2"),
        ("Sum of a series", r"\sum_{i=1}^{n} i = \frac{n(n+1)}{2}"),
        ("Integral", r"\int_a^b f(x)\,dx"),
        ("Matrix", r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}"),
    ]),
);

pub static EQUATION: Form = Form {
    title: "Equation",
    command: "insert.equation",
    fields: &[
        LATEX,
        field("size", "Size in points", NUMBER),
        field("color", "Color", Kind::Color("Automatic")),
    ],
    initial: |_| json!({"latex": r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}", "size": 14}),
    finish: |mut params| {
        params["color"] = match params["color"].is_object() {
            true => super::forms_rules::hex(&params["color"]),
            false => json!("auto"),
        };
        params
    },
    ..PLAIN
};

pub static EDIT_EQUATION: Form = Form {
    title: "Edit Equation",
    command: "equation.edit",
    fields: &[field("id", "", Kind::Given), LATEX],
    initial: |book| {
        let id = book.object().map(|o| o.id);
        let shapes = book.sheet().map(|s| &s.shapes);
        let shape = shapes.and_then(|all| all.iter().find(|s| Some(s.id) == id));
        json!({"id": id, "latex": shape.map(|s| &s.text)})
    },
    ..PLAIN
};
