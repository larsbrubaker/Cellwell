//! Splitting text into columns, asking before it writes over what is beside it.

use gridcraft_engine::core::RangeRef;
use gridcraft_engine::model::Workbook;
use gridcraft_engine::{DocState, Session, Trust};
use serde_json::{Value as Json, json};

use crate::Book;
use crate::commands::Invoke;
use crate::dialogs::Dialog;

const SPLIT: &str = "data.textToColumns";

impl Book {
    /// Splits as the dialog says, or asks whether to when there is something in the way.
    pub(crate) fn split_text(&mut self, params: Json) -> Result<Json, String> {
        if !self.splitting_covers(&params) {
            return self.ask(SPLIT, params);
        }
        self.show(Dialog::Confirm {
            text: "There's already data here. Do you want to replace it?".into(),
            yes: "Replace",
            then: Invoke::new(SPLIT, params),
        });
        Ok(Json::Null)
    }

    /// Whether the parts would come to be in cells that hold something. The engine splits a copy
    /// to find out.
    fn splitting_covers(&self, params: &Json) -> bool {
        let given = params["range"].as_str().and_then(RangeRef::parse);
        let range = given.unwrap_or(self.selection().current());
        let Some(sheet) = self.sheet() else {
            return false;
        };
        let mut copy = Workbook::new();
        if let Some(to) = copy.sheet_mut(0) {
            for (at, cell) in sheet.cells.iter_range(range) {
                to.set_value(at, cell.value.clone());
            }
        }
        let mut session = Session::new();
        session.add_document(DocState::new(copy, None, "Copy".into(), Trust::Local));
        let mut given = params.clone();
        given["range"] = json!(range.a1());
        if session.execute(SPLIT, given).is_err() {
            // It says why when it is carried out.
            return false;
        }
        let split = session.active().and_then(|d| d.wb.sheet(0));
        split.is_some_and(|split| {
            split.cells.iter().any(|(at, cell)| {
                let taken = || sheet.cell(at).is_some_and(|c| c.has_content());
                !range.contains(at) && cell.has_content() && taken()
            })
        })
    }
}
