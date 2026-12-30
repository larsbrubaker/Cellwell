//! What a person types, for the engine: its commands read numbers and dates the American way
//! whatever the region, and the interface translates.

use gridcraft_engine::calc::recalc::evaluate_expr;
use gridcraft_engine::core::parse::canonical_typed_input;
use gridcraft_engine::core::{CellRef, Value};
use gridcraft_engine::display;
use serde_json::json;

use crate::Book;

/// A value as a formula writes it. Lines of an array end in semicolons.
fn literal(value: &Value) -> String {
    match value {
        // An empty cell counts as nothing.
        Value::Empty => "0".into(),
        Value::Number(n) => n.to_string(),
        Value::Text(text) => format!("\"{}\"", text.replace('"', "\"\"")),
        Value::Bool(on) => if *on { "TRUE" } else { "FALSE" }.into(),
        Value::Error(why) => why.as_str().to_string(),
        Value::Array(array) => {
            let line = |row: &[Value]| row.iter().map(literal).collect::<Vec<_>>().join(",");
            let lines: Vec<String> = array.data.chunks(array.cols.max(1)).map(line).collect();
            format!("{{{}}}", lines.join(";"))
        }
    }
}

impl Book {
    /// What a part of a formula in this cell comes to, as a formula writes it.
    pub(crate) fn worked_out(&self, sheet: usize, cell: CellRef, part: &str) -> Option<String> {
        let read = gridcraft_engine::formula::parse(part).ok()?;
        let value = evaluate_expr(self.workbook()?, sheet, cell, &read);
        let written = literal(&value);
        // More than a cell can hold.
        (written.len() <= 8192).then_some(written)
    }

    /// `input` as the engine's commands read it: `1,5` typed in Germany is `1.5`.
    pub(crate) fn as_typed(&self, sheet: usize, cell: CellRef, input: &str) -> String {
        let translated = self.workbook().and_then(|wb| {
            let style = wb.sheet(sheet)?.style_id(cell);
            // A cell of text keeps what is typed.
            if wb.styles.get(style).num_fmt.as_str() == "@" {
                return None;
            }
            canonical_typed_input(input, wb.date_system, wb.region)
        });
        translated.unwrap_or_else(|| input.to_string())
    }

    /// Enters `input` in a cell as typed. The sheet is named because an editor left open can be
    /// committed after another sheet was picked.
    pub fn enter(&mut self, sheet: usize, cell: CellRef, input: &str) -> bool {
        let input = self.as_typed(sheet, cell, input);
        self.run(
            "cell.set",
            json!({"cell": cell.a1(), "sheet": sheet, "input": input}),
        )
        .is_some()
    }

    /// Which way Enter goes from a cell, in rows and columns; back with Shift.
    pub(crate) fn enter_step(&self, back: bool) -> (i64, i64) {
        let (dr, dc) = match self.session.prefs.enter_direction.as_str() {
            "right" => (0, 1),
            "up" => (-1, 0),
            "left" => (0, -1),
            "none" => (0, 0),
            _ => (1, 0),
        };
        if back { (-dr, -dc) } else { (dr, dc) }
    }

    /// The text an editor opens with: the formula, or the value as it would be typed.
    pub fn edit_text(&self, cell: CellRef) -> String {
        match (self.workbook(), self.sheet()) {
            (Some(wb), Some(sheet)) if !display::formula_hidden(wb, sheet, cell) => {
                display::edit_text(wb, sheet, cell)
            }
            _ => String::new(),
        }
    }

    /// What the bar shows for a cell that is not being edited.
    pub fn bar_text(&self, cell: CellRef) -> String {
        let text = self.edit_text(cell);
        let whole = self
            .sheet()
            .and_then(|s| s.cell(cell))
            .map(|c| c.bar_text());
        match whole {
            // A formula over several cells is in braces.
            Some(whole) if whole.starts_with("{=") && !text.is_empty() => whole,
            _ => text,
        }
    }

    /// The formula whose values run over into a cell that holds nothing itself.
    pub fn spilled_formula(&self, cell: CellRef) -> Option<String> {
        let from = self.sheet()?.spill_anchor(cell)?;
        let text = self.edit_text(from);
        (!text.is_empty()).then_some(text)
    }
}
