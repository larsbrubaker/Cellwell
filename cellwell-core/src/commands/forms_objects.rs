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
        json!({"chart": chart.id, "range": chart.source, "byRows": chart.by_rows})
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
