//! Doing a command again on other cells, and copying cells by dragging them.

use gridcraft_engine::EngineError;
use gridcraft_engine::core::{CellRef, RangeRef};
use serde_json::{Value as Json, json};

use super::Invoke;
use crate::book::Book;
use crate::dialogs::Dialog;

/// Whether doing a command again on other cells makes sense.
pub(crate) fn repeats(id: &str) -> bool {
    const NOT: &[&str] = &[
        "home.formatAsTable",
        "home.newCellStyle",
        "home.insertCopiedCells",
        "home.deleteSheet",
    ];
    let edits = matches!(
        id,
        "edit.clearContents" | "edit.fillDown" | "edit.fillRight"
    );
    edits || (id.starts_with("home.") && !NOT.contains(&id))
}

/// The same command for whatever is selected.
pub(crate) fn on_selection(id: &str, mut params: Json) -> Invoke {
    if let Some(params) = params.as_object_mut() {
        for place in ["range", "cell", "rows", "cols", "sheet", "lose"] {
            params.remove(place);
        }
    }
    Invoke::new(id, params)
}

impl Book {
    /// Moves cells, or copies them with `copy`, asking first when others would be replaced.
    pub(crate) fn move_cells(&mut self, mut params: Json) {
        let done = if params["copy"] == json!(true) {
            self.copy_cells(&params)
        } else {
            self.session.execute("range.move", params.clone())
        };
        match done {
            Err(EngineError::Confirm(text)) => {
                params["overwrite"] = json!(true);
                self.show(Dialog::Confirm {
                    text,
                    yes: "Replace",
                    then: Invoke::new("range.move", params),
                });
            }
            Err(e) => self.message = Some(e.to_string()),
            Ok(_) => self.message = None,
        }
    }

    /// Copy and Paste, leaving what was on the clipboard there.
    fn copy_cells(&mut self, params: &Json) -> Result<Json, EngineError> {
        let place = |key: &str| params[key].as_str().and_then(RangeRef::parse);
        let (Some(from), Some(to)) = (place("range"), place("to")) else {
            return Ok(json!({}));
        };
        let (rows, cols) = (from.height() - 1, from.width() - 1);
        let end = CellRef::new(to.start.row + rows, to.start.col + cols);
        let there = RangeRef::new(to.start, end);
        let filled = self.sheet().is_some_and(|s| {
            let mut cells = s.cells.iter_range(there);
            cells.any(|(at, cell)| !from.contains(at) && cell.has_content())
        });
        if filled && params["overwrite"] != json!(true) {
            let text = "There's already data here. Do you want to replace it?";
            return Err(EngineError::Confirm(text.into()));
        }
        let kept = self.session.clipboard.take();
        let copied = self
            .session
            .execute("edit.copy", json!({"range": from.a1()}));
        let done = copied.and_then(|_| {
            let mut how = json!({"at": to.start.a1(), "what": "all"});
            for key in ["what", "link"] {
                if let Some(value) = params.get(key) {
                    how[key] = value.clone();
                }
            }
            self.session.execute("edit.pasteSpecial", how)
        });
        self.session.clipboard = kept;
        done
    }
}
