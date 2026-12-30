//! How much there is to undo. The engine keeps steps within a number of bytes, but does not count
//! the rows and columns that have a size of their own. With a height set for every row of a sheet
//! each step holds a million of them, and sixty edits held 5 GB.

use gridcraft_engine::Session;
use gridcraft_engine::model::Workbook;
use serde_json::Value as Json;

use crate::Book;

/// What a row or column with a size of its own takes, about.
const LINE: usize = 90;
/// What the steps may take for them.
const MOST: usize = 512 << 20;
/// The latest steps are kept however large they are.
const LEAST: usize = 3;

/// What `older` holds for its lines that `newer` does not share with it.
fn lines(older: &Workbook, newer: &Workbook) -> usize {
    let shared = |s| newer.sheets.iter().any(|n| std::sync::Arc::ptr_eq(s, n));
    let own = older.sheets.iter().filter(|s| !shared(s));
    own.map(|s| (s.rows.len() + s.cols.len()) * LINE).sum()
}

impl Book {
    /// Runs commands as one step to undo, called `label` and shown as `id` shows itself; if one
    /// is refused none of them is kept.
    pub(crate) fn together<T>(
        &mut self,
        label: &str,
        id: &str,
        steps: impl FnOnce(&mut Session) -> gridcraft_engine::Result<T>,
    ) -> Result<T, String> {
        let before = self.key();
        let result = self.session.grouped(label, steps);
        self.note_change(id, before);
        for request in self.session.take_ui_requests() {
            self.answer(request);
        }
        result.map_err(|e| e.to_string())
    }

    /// Runs several commands as one step to undo; if one is refused none of them is kept.
    pub fn ask_together(
        &mut self,
        label: &str,
        steps: &[(&'static str, Json)],
    ) -> Result<Json, String> {
        let given = |(id, params): &(&'static str, Json)| {
            let params = self.for_shown(id, params.clone())?;
            Ok::<_, String>((*id, params))
        };
        let steps: Vec<_> = steps.iter().map(given).collect::<Result<_, _>>()?;
        self.together(label, steps.first().map_or("", |s| s.0), |session| {
            let mut last = Json::Null;
            for (id, params) in steps {
                last = session.execute(id, params)?;
            }
            Ok(last)
        })
    }

    /// Forgets the oldest steps when they hold too much. Not while a macro is gone through step
    /// by step, which counts on their number.
    pub(crate) fn trim_undo(&mut self) {
        let Some(doc) = self.doc() else { return };
        let mut held = 0;
        let mut newer = &doc.wb;
        let mut kept = 0;
        for step in doc.undo.iter().rev() {
            held += lines(&step.wb, newer);
            if held > MOST && kept >= LEAST {
                break;
            }
            newer = &step.wb;
            kept += 1;
        }
        let over = doc.undo.len() - kept;
        if over > 0
            && self.stepping().is_none()
            && let Some(doc) = self.session.active_mut()
        {
            doc.undo.drain(..over);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn steps_that_hold_every_row_are_few_and_others_are_all_kept() {
        let mut book = Book::new();
        let set = |book: &mut Book, i: usize| {
            assert!(
                book.run("cell.set", json!({"cell": "A1", "input": i.to_string()}))
                    .is_some()
            );
        };
        for i in 0..20 {
            set(&mut book, i);
        }
        assert_eq!(book.doc().unwrap().undo.len(), 20);
        let all = json!({"range": "A1:XFD1048576"});
        assert!(book.run("selection.set", all).is_some());
        assert!(
            book.run("home.rowHeight", json!({"height": 30.0}))
                .is_some()
        );
        for i in 0..12 {
            set(&mut book, i);
        }
        let left = book.doc().unwrap().undo.len();
        assert!((LEAST..=7).contains(&left), "{left}");
        assert!(book.run("edit.undo", json!({})).is_some());
        assert_eq!(
            book.cell_text(gridcraft_engine::core::CellRef::new(0, 0)),
            "10"
        );
    }
}
