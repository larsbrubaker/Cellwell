//! The dialogs of PivotTables.

use serde_json::{Value as Json, json};

use super::forms::{Field, Form, Kind, PLAIN, field};
use super::forms_home::{CHECK, TEXT};
use crate::Book;
use crate::dialogs::manager::{OpenManager, Things};

/// Which PivotTable a dialog is about: the one the active cell was in when it opened.
const ABOUT: Field = field("pivot", "", Kind::Given);

const FUNC: Field = field(
    "func",
    "Sum up by",
    Kind::Choice(&[
        ("Sum", "sum"),
        ("Count", "count"),
        ("Average", "average"),
        ("Largest", "max"),
        ("Smallest", "min"),
        ("Product", "product"),
        ("Count of numbers", "countNumbers"),
        ("Count of different values", "distinctCount"),
        ("Standard deviation, sample", "stdDev"),
        ("Standard deviation, all", "stdDevP"),
        ("Variance, sample", "var"),
        ("Variance, all", "varP"),
    ]),
);

fn first_axis_field(book: &Book) -> Option<String> {
    let pivot = book.pivot()?;
    let field = pivot.rows.first().or(pivot.columns.first())?;
    Some(field.source_col.clone())
}

pub static NEW: Form = Form {
    title: "PivotTable",
    command: "insert.pivotTable",
    note: "Sums up a list by its columns. Leave the first field empty to use the cells around the \
           selection.",
    fields: &[
        field("source", "Cells or table", TEXT),
        field(
            "destination",
            "Put it at a cell, or on a \"new\" sheet",
            TEXT,
        ),
    ],
    initial: |_| json!({"destination": "new"}),
    run: Some(|book, params| {
        let made = book.ask("insert.pivotTable", params)?;
        book.read_pivot_fields();
        // The list of its fields is next.
        book.under = Some(OpenManager::new(Things::Fields));
        Ok(made)
    }),
    ..PLAIN
};

pub static VALUE: Form = Form {
    title: "Value Field",
    command: "pivot.valueSettings",
    fields: &[
        ABOUT,
        field("field", "Value field", TEXT),
        FUNC,
        field(
            "showAs",
            "Show as",
            Kind::Choice(&[
                ("The value itself", "normal"),
                ("% of the grand total", "percentOfGrandTotal"),
                ("% of the column's total", "percentOfColumnTotal"),
                ("% of the row's total", "percentOfRowTotal"),
                ("Running total", "runningTotal"),
                ("Rank", "rank"),
            ]),
        ),
        field("name", "Call it", TEXT),
        field("numberFormat", "Number format", TEXT),
    ],
    initial: |book| {
        let Some(pivot) = book.pivot() else {
            return Json::Null;
        };
        value_params(pivot, 0)
    },
    ..PLAIN
};

/// The settings of one of a PivotTable's value fields, as the dialog sends them.
pub fn value_params(pivot: &gridcraft_engine::model::PivotTable, index: usize) -> Json {
    use gridcraft_engine::model::{PivotFunc as F, PivotShowAs as S};
    let Some(value) = pivot.values.get(index) else {
        return json!({"pivot": pivot.id});
    };
    json!({
        "pivot": pivot.id,
        "field": value.name,
        "name": value.name,
        "numberFormat": value.number_format,
        "func": match value.func {
            F::Sum => "sum",
            F::Count => "count",
            F::Average => "average",
            F::Max => "max",
            F::Min => "min",
            F::Product => "product",
            F::CountNumbers => "countNumbers",
            F::DistinctCount => "distinctCount",
            F::StdDev => "stdDev",
            F::StdDevP => "stdDevP",
            F::Var => "var",
            F::VarP => "varP",
        },
        "showAs": match value.show_as {
            S::Normal => "normal",
            S::PercentOfGrandTotal => "percentOfGrandTotal",
            S::PercentOfColumnTotal => "percentOfColumnTotal",
            S::PercentOfRowTotal => "percentOfRowTotal",
            S::RunningTotal => "runningTotal",
            S::Rank => "rank",
        },
    })
}

pub static GROUP: Form = Form {
    title: "Group Dates",
    command: "pivot.group",
    fields: &[
        ABOUT,
        field("field", "Field of dates", TEXT),
        field(
            "by",
            "By",
            Kind::Choice(&[
                ("Years", "years"),
                ("Quarters", "quarters"),
                ("Months", "months"),
                ("Days", "days"),
                ("Not grouped", "none"),
            ]),
        ),
    ],
    initial: |book| json!({"pivot": book.pivot().map(|p| p.id), "field": first_axis_field(book)}),
    ..PLAIN
};

pub static COLLAPSE: Form = Form {
    title: "Expand or Collapse",
    command: "pivot.collapse",
    fields: &[
        ABOUT,
        field("field", "Field", TEXT),
        field("items", "Only these items", Kind::List),
        field("collapse", "Hide what is under them", CHECK),
    ],
    initial: |book| {
        json!({
            "pivot": book.pivot().map(|p| p.id), "field": first_axis_field(book),
            "collapse": true,
        })
    },
    ..PLAIN
};

pub static FILTER: Form = Form {
    title: "Items to Show",
    command: "pivot.filter",
    note: "Leave the items empty to show all of them.",
    fields: &[
        ABOUT,
        field("field", "Field", TEXT),
        field("selected", "Show only", Kind::List),
    ],
    initial: |book| filter_params(book, first_axis_field(book)),
    finish: |mut params| {
        if params.get("selected").is_none() {
            params["selected"] = Json::Null;
        }
        params
    },
    ..PLAIN
};

/// What a field shows now, as the dialog sends it.
pub fn filter_params(book: &Book, field: Option<String>) -> Json {
    let pivot = book.pivot();
    let same = |a: &str| field.as_deref().is_some_and(|f| f.eq_ignore_ascii_case(a));
    let filter = pivot.and_then(|p| p.filters.iter().find(|f| same(&f.source_col)));
    json!({
        "pivot": pivot.map(|p| p.id),
        "field": field,
        "selected": filter.and_then(|f| f.selected.clone()),
    })
}

pub static SORT: Form = Form {
    title: "Sort Items",
    command: "pivot.sort",
    fields: &[
        ABOUT,
        field("field", "Field", TEXT),
        field(
            "order",
            "Order",
            Kind::Choice(&[
                ("A to Z, or smallest first", "asc"),
                ("Z to A, or largest first", "desc"),
                ("As in the list", "none"),
            ]),
        ),
        field("by", "By this value, not by name", TEXT),
    ],
    initial: |book| json!({"pivot": book.pivot().map(|p| p.id), "field": first_axis_field(book)}),
    ..PLAIN
};

pub static SOURCE: Form = Form {
    title: "Change Data Source",
    command: "pivot.changeSource",
    fields: &[ABOUT, field("source", "Cells or table", TEXT)],
    initial: |book| json!({"pivot": book.pivot().map(|p| p.id), "source": book.pivot().map(|p| &p.source)}),
    ..PLAIN
};

pub static OPTIONS: Form = Form {
    title: "PivotTable Options",
    command: "pivot.options",
    fields: &[
        ABOUT,
        field(
            "enableShowDetails",
            "Show Details lists the records behind a value",
            CHECK,
        ),
    ],
    initial: |book| {
        json!({
            "pivot": book.pivot().map(|p| p.id),
            "enableShowDetails": book.pivot().is_some_and(|p| p.enable_show_details),
        })
    },
    ..PLAIN
};

pub static CALCULATED: Form = Form {
    title: "Calculated Field",
    command: "pivot.calculatedField",
    note: "A formula over the sums of other fields, such as =Sales*0.1.",
    fields: &[
        ABOUT,
        field("name", "Name", TEXT),
        field("formula", "Formula", TEXT),
    ],
    initial: |book| json!({"pivot": book.pivot().map(|p| p.id), "formula": "="}),
    ..PLAIN
};
