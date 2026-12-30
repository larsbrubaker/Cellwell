//! What a person types, for the engine: its commands read numbers and dates the American way
//! whatever the region, and the interface translates.

use gridcraft_engine::core::CellRef;
use gridcraft_engine::core::parse::canonical_typed_input;
use serde_json::json;

use crate::Book;

impl Book {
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
}
