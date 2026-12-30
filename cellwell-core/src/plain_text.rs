//! What a file of plain text (CSV and the like) leaves out of a workbook.

use std::path::Path;

use gridcraft_engine::core::{Value, parse::parse_input};
use gridcraft_engine::display::cell_text;
use gridcraft_engine::model::{NumFmt, Style, Workbook};

/// Whether a file is one of plain text, by its name.
pub(crate) fn is_plain(path: &str) -> bool {
    let extension = Path::new(path).extension().and_then(|e| e.to_str());
    extension.is_some_and(|e| ["csv", "tsv", "tab", "txt"].contains(&e.to_lowercase().as_str()))
}

/// What a text file of the sheet in view would not hold, in words; empty when that is nothing.
pub(crate) fn left_out(wb: &Workbook) -> String {
    let active = wb.active_sheet();
    let Some(sheet) = wb.sheet(active) else {
        return String::new();
    };
    let mut others = wb.sheets.iter().enumerate().filter(|(i, _)| *i != active);
    let others = others.any(|(_, s)| {
        !s.charts.is_empty() || !s.images.is_empty() || s.cells.iter().any(|(_, c)| c.has_content())
    });
    let (mut formulas, mut formats, mut digits) = (false, false, false);
    for (at, cell) in sheet.cells.iter() {
        if !cell.has_content() {
            continue;
        }
        formulas |= cell.formula.is_some();
        let style = wb.styles.get(sheet.style_id(at));
        if !formats {
            let bare = Style {
                num_fmt: NumFmt::default(),
                ..style.clone()
            };
            formats = bare != Style::default();
        }
        if !digits && let Value::Number(n) = cell.value {
            let read = parse_input(&cell_text(wb, sheet, at), wb.date_system).value;
            digits = !matches!(read, Value::Number(m) if (m - n).abs() <= n.abs() * 1e-12);
        }
    }
    let objects = !(sheet.charts.is_empty() && sheet.images.is_empty() && sheet.shapes.is_empty());
    let more = !(sheet.tables.is_empty()
        && sheet.validations.is_empty()
        && sheet.cond_formats.is_empty()
        && sheet.comments.is_empty());
    let parts = [
        (others, "the other sheets"),
        (formulas, "formulas"),
        (formats, "formats"),
        (digits, "digits that are not shown"),
        (objects, "charts, pictures and shapes"),
        (more, "tables, rules and notes"),
    ];
    let parts: Vec<_> = parts.iter().filter(|p| p.0).map(|p| p.1).collect();
    match parts.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        Some((last, _)) => (*last).to_string(),
        None => String::new(),
    }
}
