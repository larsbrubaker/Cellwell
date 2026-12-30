//! The dialogs of Data > Analysis and Data > Forecast.

use serde_json::{Value as Json, json};

use super::forms::{Field, Form, Kind, PLAIN, field, when};
use super::forms_home::{CHECK, NUMBER, RANGE, active};
use crate::Book;
use crate::dialogs::Dialog;

/// Runs a command and says what came of it.
fn tell(book: &mut Book, title: &str, id: &str, params: Json) -> Result<Json, String> {
    let result = book.ask(id, params)?;
    if let Some(text) = result["message"].as_str() {
        let mut text = text.to_string();
        if let Some(skipped) = result["skippedReports"].as_array() {
            for report in skipped {
                let (name, why) = (report["report"].as_str(), report["reason"].as_str());
                text += &format!(
                    "\n\nNo {} report: {}",
                    name.unwrap_or("such"),
                    why.unwrap_or_default()
                );
            }
        }
        book.show(Dialog::Notice {
            title: title.into(),
            text,
        });
    }
    Ok(result)
}

const METHOD: &str = "method";

pub static SOLVER: Form = Form {
    title: "Solver",
    command: "data.solver",
    ok: "Solve",
    note: "Changes cells until a formula is as large, as small or as close to a value as it \
           can be. Undo brings the cells back.",
    fields: &[
        field("objective", "Formula cell", RANGE),
        field(
            "goal",
            "Make it",
            Kind::Choice(&[
                ("As large as possible", "max"),
                ("As small as possible", "min"),
                ("This value", "value"),
            ]),
        ),
        when("goal", &["value"], field("value", "Value", NUMBER)),
        field("variables", "By changing cells", RANGE),
        field("constraints", "While, as B5 <= 10, B2 int", Kind::List),
        field(
            "nonNegative",
            "Cells with no limit stay at 0 or more",
            CHECK,
        ),
        field(
            METHOD,
            "Method",
            Kind::Choice(&[
                ("Smooth, not linear (GRG)", "grg"),
                ("Linear (Simplex)", "simplex"),
                ("Neither (Evolutionary)", "evolutionary"),
            ]),
        ),
        when(
            METHOD,
            &["evolutionary"],
            field("requireBounds", "Every changing cell has two limits", CHECK),
        ),
        field(
            "reports",
            "Report on a new sheet",
            Kind::Choice(&[
                ("None", "[]"),
                ("Answer", r#"["answer"]"#),
                (
                    "Answer, sensitivity and limits",
                    r#"["answer","sensitivity","limits"]"#,
                ),
            ]),
        ),
    ],
    initial: |book| {
        let cell = active(book);
        let formula = book
            .sheet()
            .and_then(|s| s.cell(cell))
            .is_some_and(|c| c.formula.is_some());
        json!({
            "objective": formula.then(|| cell.a1()),
            "nonNegative": true,
            "requireBounds": true,
        })
    },
    run: Some(|book, params| tell(book, "Solver", "data.solver", params)),
    ..PLAIN
};

pub static SOLVER_REPORT: Form = Form {
    title: "Solver Reports",
    command: "data.solverReport",
    note: "Reports on the values the cells hold now, on new sheets.",
    fields: &[field(
        "reports",
        "Report",
        Kind::Choice(&[
            ("Answer", r#"["answer"]"#),
            ("Sensitivity", r#"["sensitivity"]"#),
            ("Limits", r#"["limits"]"#),
            ("All three", r#"["answer","sensitivity","limits"]"#),
        ]),
    )],
    ..PLAIN
};

pub static SOLVER_SAVE: Form = Form {
    title: "Save Solver Model",
    command: "data.solverSaveModel",
    note: "Writes the sheet's Solver model down a column as formulas, to be loaded again later.",
    fields: &[
        field("to", "First cell", RANGE),
        field("overwrite", "Replace what is there", CHECK),
    ],
    initial: |book| json!({"to": active(book).a1()}),
    ..PLAIN
};

pub static SOLVER_LOAD: Form = Form {
    title: "Load Solver Model",
    command: "data.solverLoadModel",
    note: "Makes a model saved in cells the sheet's Solver model.",
    fields: &[field("from", "Its cells, or the first of them", RANGE)],
    initial: |book| json!({"from": active(book).a1()}),
    ..PLAIN
};

pub static FORECAST: Form = Form {
    title: "Forecast Sheet",
    command: "data.forecastSheet",
    ok: "Create",
    note: "Continues a series on a new sheet, with a chart.",
    fields: &[
        field("timeline", "Dates or steps", RANGE),
        field("values", "Values", RANGE),
        field("periods", "How many to forecast", NUMBER),
        field("confidence", "Confidence, percent", NUMBER),
        field("seasonality", "Season length (empty finds it)", NUMBER),
        field(
            "fillMissing",
            "Missing values",
            Kind::Choice(&[("Worked out between", "interpolate"), ("Zero", "zeros")]),
        ),
        field(
            "aggregate",
            "Several values at one time",
            Kind::Choice(&[
                ("Average", "average"),
                ("Sum", "sum"),
                ("Median", "median"),
                ("Max", "max"),
                ("Min", "min"),
                ("Count", "count"),
            ]),
        ),
        field(
            "chart",
            "Chart",
            Kind::Choice(&[("Line", "line"), ("Column", "column")]),
        ),
        field("statistics", "Add statistics", CHECK),
    ],
    initial: |book| {
        // The two columns of the data around the active cell.
        let region = gridcraft_engine::core::RangeRef::parse(&book.region_a1());
        let column = |i: u32| {
            let region = region.filter(|r| r.start.col + i <= r.end.col)?;
            let mut column = region;
            column.start.col += i;
            column.end.col = column.start.col;
            Some(column.a1())
        };
        json!({"timeline": column(0), "values": column(1), "confidence": 95})
    },
    ..PLAIN
};

const TOOL: &str = "tool";
/// The tools that work on one block of cells.
const BLOCK: &[&str] = &[
    "descriptive",
    "histogram",
    "movingAverage",
    "exponentialSmoothing",
    "correlation",
    "covariance",
    "rankPercentile",
    "anovaSingle",
    "anovaTwoFactorWith",
    "anovaTwoFactorWithout",
    "fourierAnalysis",
    "sampling",
];
const TWO: &[&str] = &[
    "tTestPaired",
    "tTestEqual",
    "tTestUnequal",
    "fTest",
    "zTest",
];
const ALPHA: &[&str] = &[
    "tTestPaired",
    "tTestEqual",
    "tTestUnequal",
    "fTest",
    "zTest",
    "anovaSingle",
    "anovaTwoFactorWith",
    "anovaTwoFactorWithout",
];
const LABELS: &[&str] = &[
    "descriptive",
    "histogram",
    "movingAverage",
    "exponentialSmoothing",
    "correlation",
    "covariance",
    "rankPercentile",
    "anovaSingle",
    "anovaTwoFactorWithout",
    "regression",
    "tTestPaired",
    "tTestEqual",
    "tTestUnequal",
    "fTest",
    "zTest",
];
const GROUPED: &[&str] = &[
    "descriptive",
    "correlation",
    "covariance",
    "rankPercentile",
    "anovaSingle",
];

pub static TOOLS: Form = Form {
    title: "Data Analysis",
    command: "data.analysisToolPak",
    fields: TOOL_FIELDS,
    initial: |book| {
        json!({
            TOOL: "descriptive",
            "range": book.region_a1(),
            "summary": true,
            "confidence": 95,
            "interval": 3,
            "damping": 0.3,
            "alpha": 0.05,
            "period": 2,
            "samples": 10,
        })
    },
    ..PLAIN
};

const TOOL_FIELDS: &[Field] = &[
    field(
        TOOL,
        "Tool",
        Kind::Choice(&[
            ("Descriptive statistics", "descriptive"),
            ("Histogram", "histogram"),
            ("Regression", "regression"),
            ("Correlation", "correlation"),
            ("Covariance", "covariance"),
            ("Moving average", "movingAverage"),
            ("Exponential smoothing", "exponentialSmoothing"),
            ("Rank and percentile", "rankPercentile"),
            ("t-Test: paired", "tTestPaired"),
            ("t-Test: equal variances", "tTestEqual"),
            ("t-Test: unequal variances", "tTestUnequal"),
            ("z-Test: two means", "zTest"),
            ("F-Test: two variances", "fTest"),
            ("Anova: single factor", "anovaSingle"),
            ("Anova: two factors, repeated", "anovaTwoFactorWith"),
            ("Anova: two factors, once each", "anovaTwoFactorWithout"),
            ("Fourier analysis", "fourierAnalysis"),
            ("Sampling", "sampling"),
        ]),
    ),
    when(TOOL, BLOCK, field("range", "Cells", RANGE)),
    when(TOOL, TWO, field("range1", "First cells", RANGE)),
    when(TOOL, TWO, field("range2", "Second cells", RANGE)),
    when(TOOL, &["regression"], field("inputY", "Y cells", RANGE)),
    when(TOOL, &["regression"], field("inputX", "X cells", RANGE)),
    when(
        TOOL,
        LABELS,
        field("labels", "The first cells are labels", CHECK),
    ),
    when(
        TOOL,
        GROUPED,
        field(
            "groupedBy",
            "Grouped by",
            Kind::Choice(&[("Columns", "columns"), ("Rows", "rows")]),
        ),
    ),
    when(TOOL, &["descriptive"], field("summary", "Summary", CHECK)),
    when(
        TOOL,
        &["descriptive", "regression"],
        field("confidence", "Confidence, percent", NUMBER),
    ),
    when(
        TOOL,
        &["histogram"],
        field("bins", "Bins (empty makes them)", RANGE),
    ),
    when(
        TOOL,
        &["histogram"],
        field("pareto", "Largest first", CHECK),
    ),
    when(
        TOOL,
        &["histogram"],
        field("cumulative", "Running percentage", CHECK),
    ),
    when(
        TOOL,
        &["regression"],
        field("constantZero", "Goes through zero", CHECK),
    ),
    when(
        TOOL,
        &["regression"],
        field("residuals", "Residuals", CHECK),
    ),
    when(
        TOOL,
        &["movingAverage"],
        field("interval", "Values in each average", NUMBER),
    ),
    when(
        TOOL,
        &["exponentialSmoothing"],
        field("damping", "Damping, 0 to 1", NUMBER),
    ),
    when(
        TOOL,
        &["movingAverage", "exponentialSmoothing"],
        field("standardErrors", "Standard errors", CHECK),
    ),
    when(
        TOOL,
        &["anovaTwoFactorWith"],
        field("rowsPerSample", "Rows for each sample", NUMBER),
    ),
    when(
        TOOL,
        &["zTest"],
        field("variance1", "First variance", NUMBER),
    ),
    when(
        TOOL,
        &["zTest"],
        field("variance2", "Second variance", NUMBER),
    ),
    when(
        TOOL,
        &["tTestPaired", "tTestEqual", "tTestUnequal", "zTest"],
        field("hypothesizedDifference", "Supposed difference", NUMBER),
    ),
    when(TOOL, ALPHA, field("alpha", "Alpha", NUMBER)),
    when(
        TOOL,
        &["fourierAnalysis"],
        field("inverse", "Inverse", CHECK),
    ),
    when(
        TOOL,
        &["sampling"],
        field(
            "method",
            "Take",
            Kind::Choice(&[("Every so many", "periodic"), ("At random", "random")]),
        ),
    ),
    when(
        TOOL,
        &["sampling"],
        field("period", "Every how many", NUMBER),
    ),
    when(
        TOOL,
        &["sampling"],
        field("samples", "How many, at random", NUMBER),
    ),
    field("output", "Write to (empty is a new sheet)", RANGE),
];
