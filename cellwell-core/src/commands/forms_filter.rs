//! The dialog that filters a column by a condition.

use gridcraft_engine::core::CellRef;
use gridcraft_engine::model::FilterCriterion;
use serde_json::{Value as Json, json};

use super::forms::{Form, Kind, PLAIN, field};
use crate::book::Book;
use crate::geometry::col_name;

const COMPARE: &[(&str, &str)] = &[
    ("equals", "="),
    ("does not equal", "<>"),
    ("is more than", ">"),
    ("is at least", ">="),
    ("is less than", "<"),
    ("is at most", "<="),
    ("begins with", "beginsWith"),
    ("ends with", "endsWith"),
    ("contains", "contains"),
    ("does not contain", "notContains"),
    ("is among the top", "top"),
    ("is among the top percent", "topPercent"),
    ("is among the bottom", "bottom"),
    ("is among the bottom percent", "bottomPercent"),
    ("is above average", "above"),
    ("is below average", "below"),
];

pub static FILTER: Form = Form {
    title: "Filter by Condition",
    command: "data.filterBy",
    note: "In text, * stands for any characters and ? for one.",
    fields: &[
        field("column", "Column", Kind::Text),
        field("custom.op", "Show rows where it", Kind::Choice(COMPARE)),
        field("custom.value", "Value", Kind::Text),
        field(
            "custom.and",
            "And also",
            Kind::Choice(&[("Nothing else", ""), ("And", "true"), ("Or", "false")]),
        ),
        field(
            "custom.op2",
            "Second: where it",
            // The comparisons of two values; the rest look at the whole column.
            Kind::Choice(COMPARE.split_at(10).0),
        ),
        field("custom.value2", "Second value", Kind::Text),
    ],
    initial: |book| condition(book, book.selection().active),
    finish: sent,
    ..PLAIN
};

/// The form's parameters as the command takes them.
fn sent(mut p: Json) -> Json {
    let text = |v: &Json| v.as_str().unwrap_or_default().trim().to_string();
    let (column, op) = (p["column"].clone(), text(&p["custom"]["op"]));
    let count = text(&p["custom"]["value"]).parse::<u64>().unwrap_or(10);
    let top = |bottom: bool, percent: bool| {
        let top = json!({"count": count, "bottom": bottom, "percent": percent});
        json!({"column": column, "top": top})
    };
    match op.as_str() {
        "top" => top(false, false),
        "topPercent" => top(false, true),
        "bottom" => top(true, false),
        "bottomPercent" => top(true, true),
        "above" | "below" => json!({"column": column, "aboveAverage": op == "above"}),
        _ => {
            if let Some(custom) = p["custom"].as_object_mut()
                && !custom.contains_key("and")
            {
                custom.remove("op2");
                custom.remove("value2");
            }
            p
        }
    }
}

/// The condition a column has now, as the form holds it.
pub fn condition(book: &Book, cell: CellRef) -> Json {
    let now = book.sheet().and_then(|sheet| {
        let filter = sheet.autofilter.as_ref()?;
        let offset = cell.col.checked_sub(filter.range.start.col)?;
        filter.criteria.iter().find(|(o, _)| *o == offset)
    });
    let custom = match now.map(|(_, criterion)| criterion) {
        Some(FilterCriterion::Custom { a, b, and }) => {
            let mut custom = json!({"op": a.0, "value": a.1});
            if let Some(b) = b {
                custom["and"] = json!(and);
                custom["op2"] = json!(b.0);
                custom["value2"] = json!(b.1);
            }
            custom
        }
        Some(FilterCriterion::Top10 {
            bottom,
            percent,
            count,
        }) => {
            let op = match (bottom, percent) {
                (false, false) => "top",
                (false, true) => "topPercent",
                (true, false) => "bottom",
                (true, true) => "bottomPercent",
            };
            json!({"op": op, "value": count.to_string()})
        }
        Some(FilterCriterion::AboveAverage(above)) => {
            json!({"op": if *above { "above" } else { "below" }})
        }
        _ => json!({}),
    };
    json!({"column": col_name(cell.col), "custom": custom})
}
